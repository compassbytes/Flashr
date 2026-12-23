//! Lopende taken: elke taak heeft een eigen stopknop, zodat Annuleren alleen de gekozen taak
//! (of één systeem daaruit) stopt en de rest gewoon doorgaat.

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const STOPPED: &str = "Stopped by you.";
/// Alleen dit systeem is geannuleerd.
pub const SKIPPED: &str = "Left out by you.";

/// Wat er per deel (`util::PIECE`) al van een download binnen is, om later verder te gaan waar hij bleef.
pub struct Pieces { pub total: u64, pub done: Vec<AtomicU64> }

#[derive(Default)]
pub struct Job {
    key: String,
    stop: AtomicBool,
    skip: Mutex<HashSet<String>>,
    now: Mutex<String>,
    /// De verbinding was te lang weg: niet bij elk volgend bestand weer minuten wachten.
    net_down: AtomicBool,
    waiting: AtomicUsize,
    parts: Mutex<HashMap<PathBuf, Arc<Pieces>>>,
}

tokio::task_local! { static JOB: Arc<Job>; }
static JOBS: Mutex<Vec<Arc<Job>>> = Mutex::new(Vec::new());

/// De taak waar deze code bij hoort. Buiten een taak: een lege, die niemand kan stoppen.
pub fn current() -> Arc<Job> { JOB.try_with(Arc::clone).unwrap_or_default() }

/// Voert `f` uit als taak met deze naam. Halve downloads die blijven liggen, gaan aan het einde weg.
pub async fn run<T>(key: &str, f: impl Future<Output = T>) -> T {
    let job = Arc::new(Job { key: key.into(), ..Default::default() });
    JOBS.lock().unwrap().push(job.clone());
    struct Done(Arc<Job>);
    impl Drop for Done {
        fn drop(&mut self) {
            JOBS.lock().unwrap().retain(|j| !Arc::ptr_eq(j, &self.0));
            for p in self.0.parts.lock().unwrap().drain() { let _ = std::fs::remove_file(p.0); }
        }
    }
    let _done = Done(job.clone());
    JOB.scope(job, f).await
}

/// Werk dat los draait (spawn), maar wel bij deze taak hoort.
pub fn within<F: Future>(job: Arc<Job>, f: F) -> impl Future<Output = F::Output> { JOB.scope(job, f) }

/// Knop Annuleren: de hele taak, of met `item` alleen dat systeem.
pub fn cancel(key: &str, item: Option<String>) {
    for j in JOBS.lock().unwrap().iter().filter(|j| j.key == key) {
        match &item {
            Some(i) => { j.skip.lock().unwrap().insert(i.clone()); }
            None => j.stop.store(true, Ordering::Relaxed),
        }
    }
}

impl Job {
    #[cfg(test)]
    pub fn halt(&self) { self.stop.store(true, Ordering::Relaxed); }
    /// Fout zodra de gebruiker deze taak, of het systeem waar hij nu mee bezig is, heeft geannuleerd.
    pub fn check(&self) -> Result<(), String> {
        if self.stop.load(Ordering::Relaxed) { return Err(STOPPED.into()); }
        let skip = self.skip.lock().unwrap();
        if !skip.is_empty() && skip.contains(self.now.lock().unwrap().as_str()) { return Err(SKIPPED.into()); }
        Ok(())
    }
    /// Vanaf nu bezig met dit systeem.
    pub fn start(&self, item: &str) -> Result<(), String> { *self.now.lock().unwrap() = item.into(); self.check() }
    pub fn waiting(&self) -> bool { self.waiting.load(Ordering::Relaxed) > 0 }
    pub fn net_down(&self) -> bool { self.net_down.load(Ordering::Relaxed) }
    pub fn set_net(&self, up: bool) { self.net_down.store(!up, Ordering::Relaxed); }

    /// Half bestand bewaren om er later in deze taak mee verder te gaan. Buiten een taak kan dat niet.
    pub fn keep_part(&self, p: &Path, pieces: Arc<Pieces>) -> bool {
        if self.key.is_empty() { return false; }
        self.parts.lock().unwrap().insert(p.into(), pieces);
        true
    }
    pub fn take_part(&self, p: &Path, total: u64) -> Option<Arc<Pieces>> {
        let old = self.parts.lock().unwrap().remove(p)?;
        (old.total == total && std::fs::metadata(p).is_ok_and(|m| m.len() == total)).then_some(old)
    }

    /// Wachten zonder de knop Annuleren te missen.
    pub async fn sleep(&self, d: Duration) -> Result<(), String> {
        let end = Instant::now() + d;
        while Instant::now() < end { self.check()?; tokio::time::sleep(Duration::from_millis(250).min(d)).await; }
        self.check()
    }
}

/// Zo lang blijft een download wachten tot de verbinding terug is.
const PATIENCE: Duration = Duration::from_secs(if cfg!(test) { 6 } else { 300 });
/// Is een eerder bestand daar al op gestrand, dan korter.
const SHORT: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 20 });

/// Geduld bij een weggevallen verbinding: steeds opnieuw proberen, en opgeven als het te lang duurt.
#[derive(Default)]
pub struct Patience { since: Option<Instant>, tries: u32 }

impl Patience {
    /// Er komt weer iets binnen.
    pub fn reset(&mut self, job: &Job) { if self.since.take().is_some() || job.net_down() { self.tries = 0; job.set_net(true); } }
    /// Even wachten voor een nieuwe poging. Geeft `err` terug als het lang genoeg geduurd heeft.
    pub async fn wait(&mut self, job: &Job, err: String) -> Result<(), String> {
        let since = *self.since.get_or_insert_with(Instant::now);
        if since.elapsed() >= if job.net_down() { SHORT } else { PATIENCE } { job.set_net(false); return Err(err); }
        self.tries += 1;
        job.waiting.fetch_add(1, Ordering::Relaxed);
        let r = job.sleep(Duration::from_secs(2 * u64::from(self.tries.min(5)))).await;
        job.waiting.fetch_sub(1, Ordering::Relaxed);
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    use std::io::{BufRead, Write};

    /// Webserver met een netwerkkabel: `up` uit = alles valt weg.
    struct Server { url: String, up: AtomicBool, sent: AtomicU64, ranges: bool, data: Vec<u8> }

    fn serve(mb: usize, ranges: bool) -> (Arc<Server>, String) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let data: Vec<u8> = (0..mb << 20).map(|i| (i ^ (i >> 9) ^ (i >> 20)) as u8).collect();
        let sha = hex::encode(Sha256::digest(&data));
        let s = Arc::new(Server { url: format!("http://{}/x.iso", l.local_addr().unwrap()), up: AtomicBool::new(true), sent: AtomicU64::new(0), ranges, data });
        let s2 = s.clone();
        std::thread::spawn(move || for c in l.incoming().flatten() { let s = s2.clone(); std::thread::spawn(move || s.answer(c)); });
        (s, sha)
    }

    impl Server {
        fn up(&self) -> bool { self.up.load(Ordering::Relaxed) }
        fn sent_mb(&self) -> u64 { self.sent.load(Ordering::Relaxed) >> 20 }
        fn answer(&self, mut c: std::net::TcpStream) -> Option<()> {
            let mut r = std::io::BufReader::new(c.try_clone().ok()?);
            loop {
                let mut range = None;
                loop {
                    let mut l = String::new();
                    if r.read_line(&mut l).ok()? == 0 || !self.up() { return None; }
                    if l.trim().is_empty() { break; }
                    if let Some((_, v)) = l.to_lowercase().split_once("range: bytes=") {
                        let (a, b) = v.trim().split_once('-')?;
                        range = Some((a.parse().ok()?, b.parse().unwrap_or(self.data.len() - 1)));
                    }
                }
                let n = self.data.len();
                let (a, b) = range.filter(|_| self.ranges).unwrap_or((0usize, n - 1));
                let head = if self.ranges { format!("206 Partial Content\r\nContent-Range: bytes {a}-{b}/{n}") } else { "200 OK".into() };
                write!(c, "HTTP/1.1 {head}\r\nContent-Length: {}\r\n\r\n", b - a + 1).ok()?;
                for part in self.data[a..=b].chunks(256 << 10) {
                    if !self.up() { return None; }
                    c.write_all(part).ok()?;
                    self.sent.fetch_add(part.len() as u64, Ordering::Relaxed);
                    std::thread::sleep(Duration::from_millis(3));
                }
            }
        }
    }

    fn block<T>(f: impl Future<Output = T>) -> T { tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(f) }
    fn file(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("flashr-net-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d.join("x.iso")
    }
    async fn get(s: &Server, sha: &str, to: &Path, notes: &Mutex<Vec<String>>) -> Result<(), String> {
        crate::util::download_verified_noted(&s.url, sha, to, |_, _| {}, |n| notes.lock().unwrap().push(n)).await
    }
    async fn until(f: impl Fn() -> bool) { while !f() { tokio::time::sleep(Duration::from_millis(20)).await; } }

    #[test]
    fn goes_on_after_a_short_outage() {
        for ranges in [true, false] {
            let (s, sha) = serve(80, ranges);
            let to = file(if ranges { "short" } else { "short1" });
            let notes = Mutex::new(vec![]);
            let r = block(run("a", async { tokio::join!(get(&s, &sha, &to, &notes), async {
                until(|| s.sent_mb() > 30).await;
                s.up.store(false, Ordering::Relaxed);
                tokio::time::sleep(Duration::from_secs(4)).await;
                s.up.store(true, Ordering::Relaxed);
            }) })).0;
            assert_eq!(r, Ok(()));
            assert!(to.exists() && !to.with_extension("part").exists());
            assert!(notes.lock().unwrap().iter().any(|n| n == crate::util::WAITING), "melding");
            // Met delen hoeft er bijna niets opnieuw
            assert!(s.sent_mb() < if ranges { 100 } else { 160 }, "{} MB", s.sent_mb());
            std::fs::remove_dir_all(to.parent().unwrap()).unwrap();
        }
    }

    #[test]
    fn resumes_later_in_the_same_job() {
        let (s, sha) = serve(80, true);
        let to = file("later");
        block(run("a", async {
            let n = Mutex::new(vec![]);
            let (r, _) = tokio::join!(get(&s, &sha, &to, &n), async { until(|| s.sent_mb() > 40).await; s.up.store(false, Ordering::Relaxed); });
            assert!(crate::util::is_net(&r.unwrap_err()));
            assert!(current().net_down() && to.with_extension("part").exists());
            // Het volgende bestand wacht niet weer minuten
            let t = Instant::now();
            assert!(get(&s, &sha, &to.with_file_name("y.iso"), &n).await.is_err());
            assert!(t.elapsed() < Duration::from_secs(5));
            s.up.store(true, Ordering::Relaxed);
            assert_eq!(get(&s, &sha, &to, &n).await, Ok(()));
            assert!(!current().net_down() && s.sent_mb() < 100, "{} MB", s.sent_mb());
        }));
        std::fs::remove_dir_all(to.parent().unwrap()).unwrap();
    }

    #[test]
    fn leaves_nothing_behind() {
        let (s, sha) = serve(80, true);
        let to = file("gone");
        block(run("a", async {
            let n = Mutex::new(vec![]);
            let (r, _) = tokio::join!(get(&s, &sha, &to, &n), async { until(|| s.sent_mb() > 40).await; s.up.store(false, Ordering::Relaxed); });
            assert!(r.is_err());
        }));
        assert_eq!(std::fs::read_dir(to.parent().unwrap()).unwrap().count(), 0);
    }

    #[test]
    fn cancels_only_what_was_chosen() {
        let (s, sha) = serve(80, true);
        let files = ["one", "two", "three"].map(file);
        let n = Mutex::new(vec![]);
        let (a, b, _) = block(async { tokio::join!(
            run("catalog", async {
                let job = current();
                job.start("mint").unwrap();
                let first = get(&s, &sha, &files[0], &n).await;
                job.start("debian").unwrap();
                (first, get(&s, &sha, &files[1], &n).await)
            }),
            run("wizard", get(&s, &sha, &files[2], &n)),
            async {
                until(|| s.sent_mb() > 20).await;
                cancel("catalog", Some("mint".into()));
                until(|| s.sent_mb() > 90).await;
                cancel("wizard", None);
            },
        ) });
        assert_eq!(a, (Err(SKIPPED.into()), Ok(())));
        assert_eq!(b, Err(STOPPED.into()));
        assert!(JOBS.lock().unwrap().iter().all(|j| j.key != "catalog"));
        for (f, left) in files.iter().zip([0, 2, 0]) { assert_eq!(std::fs::read_dir(f.parent().unwrap()).unwrap().count(), left, "{f:?}"); }
        let _ = files.map(|f| std::fs::remove_dir_all(f.parent().unwrap()));
    }
}
