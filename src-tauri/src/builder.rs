//! Het stappenplan dat een Flashr-stick maakt. Stuurt voortgang naar de UI
//! via het event "build-progress".

use crate::{catalog, disks, engine};
use include_dir::{include_dir, Dir};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Emitter, Manager};

pub(crate) static THEME: Dir = include_dir!("$CARGO_MANIFEST_DIR/theme/flashr");
pub(crate) static THEME_DARK: Dir = include_dir!("$CARGO_MANIFEST_DIR/theme/flashr-dark");
/// Skins (kerst, ruimte, ...): alleen wat anders is dan de stijl waarop ze bouwen. Zie tools/build_theme.py.
pub(crate) static SKINS: Dir = include_dir!("$CARGO_MANIFEST_DIR/theme/skins");
/// Onbekend = licht. Navy bestond tot 0.2.5 en wordt donker.
fn norm_style(s: &str) -> &str { match s { "dark" | "navy" => "dark", _ if skin(s).is_some() => s, _ => "light" } }
/// De basisstijl (light/dark) waarop een uiterlijk bouwt.
pub(crate) fn base_style(s: &str) -> &'static str { if std::ptr::eq(look(s).base, &THEME_DARK) { "dark" } else { "light" } }
fn skin(s: &str) -> Option<&'static Dir<'static>> { SKINS.dirs().find(|d| d.path().to_str() == Some(s)) }

/// Alles wat bij een uiterlijk van het bootmenu hoort: de basisstijl en eventueel een skin eroverheen.
pub(crate) struct Look { pub base: &'static Dir<'static>, pub mute: String, skin: Option<&'static Dir<'static>> }

pub(crate) fn look(style: &str) -> Look {
    let of = |s: &str| if norm_style(s) == "dark" { (&THEME_DARK, "#A5ABB5") } else { (&THEME, "#566176") };
    let Some(dir) = skin(style) else { let (base, mute) = of(style); return Look { base, mute: mute.into(), skin: None } };
    let info: serde_json::Value = dir.get_file(dir.path().join("skin.json")).and_then(|f| serde_json::from_slice(f.contents()).ok()).unwrap_or_default();
    let (base, mute) = of(info["base"].as_str().unwrap_or("light"));
    Look { base, mute: info["mute"].as_str().unwrap_or(mute).into(), skin: Some(dir) }
}

/// Plek van het bredere versielabel (netchip.webp) in de achtergrond voor netboot.
const NET_CHIP: (i64, i64) = (1524, 72);

/// Stukken van netserver.webp: plek in dat plaatje en grootte, en waar ze in de achtergrond horen.
const SERVER_PARTS: [((u32, u32, u32, u32), (i64, i64)); 2] = [((0, 0, 980, 136), (520, 76)), ((0, 136, 424, 232), (64, 600))];

impl Look {
    /// Een bestand uit het thema: eerst uit de skin, anders uit de basisstijl.
    pub fn file(&self, name: &str) -> Option<&'static [u8]> {
        self.skin.and_then(|d| d.get_file(d.path().join(name))).or_else(|| self.base.get_file(name)).map(|f| f.contents())
    }

    /// Achtergrond van het FlashrNet-tekstscherm (1024x768) als PNG, want iPXE leest geen WebP.
    /// `net`: versie en adres van de FlashrNet-server, als die bekend zijn.
    pub fn text_background(&self, net: Option<&str>) -> Result<Vec<u8>, String> {
        let mut img = image::load_from_memory(self.file("netboot.webp").ok_or("netboot.webp is missing")?).map_err(|e| e.to_string())?.to_rgb8();
        let _ = crate::securetheme::net_labels(self, &mut img, net);
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).map_err(|e| e.to_string())?;
        Ok(out.into_inner())
    }

    /// Achtergrond van het scherm van de FlashrNet-server op de stick (1920x1080) als PNG.
    pub fn server_background(&self) -> Result<Vec<u8>, String> {
        let read = |n: &str| Ok::<_, String>(image::load_from_memory(self.file(n).ok_or(format!("{n} is missing"))?).map_err(|e| e.to_string())?.to_rgb8());
        let mut big = read(if self.skin.is_some() { "background.webp" } else { "background.png" })?;
        let parts = read("netserver.webp")?;
        for ((x, y, w, h), (to_x, to_y)) in SERVER_PARTS {
            image::imageops::replace(&mut big, &image::imageops::crop_imm(&parts, x, y, w, h).to_image(), to_x, to_y);
        }
        let mut out = std::io::Cursor::new(Vec::new());
        big.write_to(&mut out, image::ImageFormat::Png).map_err(|e| e.to_string())?;
        Ok(out.into_inner())
    }

    /// Verandert mee met het uiterlijk.
    pub fn sum(&self) -> String { format!("{THEME_VERSION}{:?}", self.skin.map(|d| d.path()).unwrap_or(Path::new(if std::ptr::eq(self.base, &THEME_DARK) { "dark" } else { "light" }))) }

    /// Gemiddelde kleur van de hoek rechtsonder in de achtergrond.
    fn corner(&self) -> String {
        let bytes = self.file("background.webp").or_else(|| self.file("background.png")).unwrap_or_default();
        let Ok(img) = image::load_from_memory(bytes).map(|i| i.to_rgb8()) else { return "#808080".into() };
        let (w, h) = img.dimensions();
        let (mut sum, mut n) = ([0u32; 3], 0);
        for y in h.saturating_sub(28)..h { for x in w.saturating_sub(30)..w { let p = img.get_pixel(x, y); for i in 0..3 { sum[i] += p[i] as u32; } n += 1; } }
        let c = sum.map(|v| v / n.max(1));
        format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
    }

    /// De achtergrond van een skin als PNG, want GRUB leest geen WebP. None = de basisstijl heeft zijn eigen PNG.
    pub fn background(&self, net: bool) -> Option<Result<Vec<u8>, String>> {
        let dir = self.skin?;
        let read = |name: &str| dir.get_file(dir.path().join(name)).ok_or_else(|| format!("{name} is missing"))
            .and_then(|f| image::load_from_memory_with_format(f.contents(), image::ImageFormat::WebP).map_err(|e| e.to_string())).map(|i| i.to_rgb8());
        Some((|| {
            let mut big = read("background.webp")?;
            if net { image::imageops::replace(&mut big, &read("netchip.webp")?, NET_CHIP.0, NET_CHIP.1); }
            let mut out = std::io::Cursor::new(Vec::new());
            big.write_to(&mut out, image::ImageFormat::Png).map_err(|e| e.to_string())?;
            Ok(out.into_inner())
        })())
    }
}

/// Uiterlijk uit flashr.json. "style" is altijd light of dark, want de netserver op de stick kent geen skins; de skin staat ernaast.
fn style_of(m: &serde_json::Value) -> String {
    let s = |k: &str| m[k].as_str().filter(|s| !s.is_empty());
    norm_style(s("skin").filter(|k| skin(k).is_some()).or(s("style")).unwrap_or("light")).into()
}
fn skin_id(style: &str) -> Option<&str> { skin(style).map(|_| style) }

/// Uiterlijk van het bootmenu op de stick. Licht is standaard.
pub(crate) fn stick_style(root: &Path) -> String {
    let m: serde_json::Value = std::fs::read_to_string(root.join("flashr.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    style_of(&m)
}
fn set_style(root: &Path, style: &str) {
    let p = root.join("flashr.json");
    let mut m: serde_json::Value = std::fs::read_to_string(&p).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| serde_json::json!({}));
    m["style"] = serde_json::json!(base_style(style));
    m["skin"] = serde_json::json!(skin_id(style));
    let _ = std::fs::write(&p, serde_json::to_string_pretty(&m).unwrap_or_default());
}
/// Sticks waar nu aan gewerkt wordt: per stick één taak, verschillende sticks mogen tegelijk.
static BUSY: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
pub(crate) struct BusyGuard(String);
impl BusyGuard {
    pub(crate) fn take(disk: &str) -> Result<Self, String> {
        let mut b = BUSY.lock().unwrap();
        if b.iter().any(|d| d == disk) { return Err("Flashr is already making a stick.".into()); }
        b.push(disk.to_string());
        Ok(BusyGuard(disk.to_string()))
    }
}
impl Drop for BusyGuard {
    fn drop(&mut self) { BUSY.lock().unwrap().retain(|d| d != &self.0); }
}
/// Zet de gezondheidscheck stop (knop Annuleren).
pub static CHECK_CANCEL: AtomicBool = AtomicBool::new(false);
fn cancelled() -> Result<(), String> {
    if CHECK_CANCEL.load(Ordering::Relaxed) { Err("cancelled".into()) } else { Ok(()) }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildRequest {
    pub disk_id: String,
    pub item_ids: Vec<String>,
    pub custom_isos: Vec<String>,
    /// "fresh" = wissen en opnieuw indelen, "keep" = installeren zonder wissen,
    /// "update" = bestaande Flashr-stick alleen aanvullen.
    pub mode: String,
    pub gpt: bool,
    pub secure_boot: bool,
    pub filesystem: String,
    pub reserve_mb: u32,
    /// Stick klonen: kopieer alles van deze (Flashr-)stick in plaats van te downloaden.
    #[serde(default)]
    pub clone_from: Option<String>,
    /// Offline modus: downloads ook in de bibliotheek op de pc bewaren (en daar eerst zoeken).
    #[serde(default)]
    pub use_library: bool,
    /// Windows bij Microsoft ophalen tijdens de downloadstap (na het opzetten van de stick).
    #[serde(default)]
    pub windows: Vec<WinPick>,
    /// Meerdere sticks: alles is al één keer gedownload en gecontroleerd in deze map.
    #[serde(default)]
    pub from_dir: Option<String>,
    /// Lege map voor eigen spullen van de gebruiker, in zijn eigen taal ("Extra bestanden").
    #[serde(default)]
    pub extra_dir: Option<String>,
    /// Bootmenu licht of donker ("light"/"dark"); leeg = wat de stick al had (standaard licht).
    #[serde(default)]
    pub boot_style: Option<String>,
    /// Flashr-Deployer meenemen, met de teksten voor het venster op de nieuwe pc; leeg = wat de stick al had.
    #[serde(default)]
    pub deploy: Option<std::collections::HashMap<String, String>>,
    /// Naam van de taak voor de knop Annuleren; sticks die samen gemaakt worden hebben dezelfde.
    #[serde(default)]
    pub job: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WinPick { pub product: String, pub session: String, pub sku: String, pub label: String }

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    /// Voor welke stick (meerdere sticks tegelijk)
    pub disk: String,
    pub step: &'static str,
    /// "running", "done", "skipped" of "error"
    pub state: &'static str,
    pub progress: f64,
    pub message: String,
}

struct Reporter {
    app: AppHandle,
    disk: String,
    last: std::time::Instant,
}

impl Reporter {
    fn send(&mut self, step: &'static str, state: &'static str, progress: f64, message: impl Into<String>) {
        let progress = progress.clamp(0.0, 1.0);
        let throttled = state == "running" && progress > 0.0 && progress < 1.0;
        if throttled && self.last.elapsed().as_millis() < 150 {
            return;
        }
        self.last = std::time::Instant::now();
        let _ = self.app.emit(
            "build-progress",
            Progress { disk: self.disk.clone(), step, state, progress, message: message.into() },
        );
    }
}

fn gb(b: u64) -> String {
    format!("{:.1}", b as f64 / 1_073_741_824.0)
}

static ENGINE_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub async fn run(app: AppHandle, req: BuildRequest) -> Result<(), String> {
    let _busy = BusyGuard::take(&req.disk_id)?;
    let job = req.job.clone();
    crate::job::run(&job, run_inner(app, req)).await
}

async fn run_inner(app: AppHandle, req: BuildRequest) -> Result<(), String> {
    let mut r = Reporter { app: app.clone(), disk: req.disk_id.clone(), last: std::time::Instant::now() };
    let cat = catalog::load();
    let cache = cache_dir(&app)?;
    // Veiligheid: alleen USB-sticks (geen interne schijven), ook als bron bij klonen.
    crate::tools::ensure_usb(&req.disk_id).await?;
    if let Some(src) = &req.clone_from { crate::tools::ensure_usb(src).await?; }
    // Downloads naar de pc starten meteen, terwijl de motor en de stick worden klaargezet
    let mut stager = if req.clone_from.is_none() { Some(Stager::spawn(&app, &req, &cat, None)?) } else { None };

    // 1 + 2. Motor ophalen en stick indelen
    let fresh_engine = req.mode != "update";
    let mount: String = if fresh_engine {
        r.send("engine", "running", 0.0, "Fetching Flashr Core");
        let dir = {
            let mut cb = |d: u64, t: u64| {
                if t > 0 {
                    r.send("engine", "running", d as f64 / t as f64, "Fetching Flashr Core");
                }
            };
            let _one = ENGINE_LOCK.lock().await;
            engine::ensure(&cat.engine, &cache, &mut cb).await
        };
        let dir = dir.map_err(|e| fail(&mut r, "engine", e))?;
        r.send("engine", "done", 1.0, "Flashr Core ready and verified");

        let label = if req.mode == "keep" { "Installing Flashr without wiping" } else { "Wiping and partitioning the stick" };
        r.send("prepare", "running", 0.0, label);
        let opts = engine::InstallOptions {
            gpt: req.gpt,
            secure_boot: req.secure_boot,
            filesystem: req.filesystem.clone(),
            reserve_mb: req.reserve_mb,
            keep_data: req.mode == "keep",
            update: false,
        };
        let res = {
            // Meerdere sticks: de motor-installer één voor één (kort), het schrijven daarna tegelijk
            r.send("prepare", "running", 0.0, "Waiting for the other stick");
            let _one = ENGINE_LOCK.lock().await;
            let mut cb = |p: f64| r.send("prepare", "running", p, label);
            engine::install(&dir, &req.disk_id, &opts, &mut cb).await
        };
        res.map_err(|e| fail(&mut r, "prepare", e))?;
        r.send("prepare", "running", 1.0, "Waiting for the stick to appear");
        let m = disks::wait_for_mount(&req.disk_id).await.map_err(|e| fail(&mut r, "prepare", e))?;
        r.send("prepare", "done", 1.0, format!("Stick ready at {m}"));
        m
    } else {
        r.send("engine", "skipped", 1.0, "Adding to existing stick");
        r.send("prepare", "skipped", 1.0, "Not wiped");
        disks::wait_for_mount(&req.disk_id).await.map_err(|e| fail(&mut r, "prepare", e))?
    };
    let root = PathBuf::from(&mount);
    disks::name_flashr(&mount).await;
    if fresh_engine { set_manifest_engine(&root, &cat.engine.version); }

    // 3. Direct het Flashr-uiterlijk erop, zodat de stick al opstart met Flashr-menu
    r.send("theme", "running", 0.5, "Adding the Flashr boot menu and theme");
    if let Some(st) = req.boot_style.as_deref().filter(|s| !s.is_empty()) { set_style(&root, st); }
    let mut left_out = String::new();
    if let Some(t) = &req.deploy {
        let done = crate::deploy::with_build(&app, &root, t, |p, m| r.send("theme", "running", 0.5 + p * 0.4, format!("Programs for the new PC · {m}"))).await;
        left_out = match done {
            Ok(s) => s.iter().map(|s| s.name.clone()).collect::<Vec<_>>().join(", "),
            // Zonder internet gaat de stick gewoon door; de programma's kunnen er later bij
            Err(e) if crate::util::is_net(&e) => "all programs".into(),
            Err(e) => return Err(fail(&mut r, "theme", e)),
        };
    }
    write_theme(&root).map_err(|e| fail(&mut r, "theme", e))?;
    write_config(&root, &cat).map_err(|e| fail(&mut r, "theme", e))?;
    if let Some(x) = req.extra_dir.as_deref().map(str::trim).filter(|x| !x.is_empty() && x.len() < 40 && !x.contains(['/', '\\', ':', '.'])) {
        let _ = std::fs::create_dir_all(root.join(x));
    }
    r.send("theme", "done", 1.0, if left_out.is_empty() { "Stick now boots into the Flashr menu".into() } else { format!("Could not be downloaded now, add later: {left_out}") });

    // 4. Downloads met checksum-controle (of kopiëren van de bronstick bij klonen)
    let src_root = match &req.clone_from {
        Some(src) => Some(stick_root(src).await.map_err(|e| fail(&mut r, "downloads", e))?),
        None => None,
    };
    let mut req = req;
    if let Some(src) = &src_root {
        req.item_ids = cat.items.iter().filter(|i| i.path_on(&src).exists()).map(|i| i.id.clone()).collect();
        req.custom_isos = catalog::own_files(src, &cat).into_iter().map(|p| p.to_string_lossy().to_string()).collect();
    }
    // Downloads gaan NOOIT rechtstreeks naar de stick (te traag): altijd eerst naar de pc
    // (offline map of tijdelijke map), daarna kopiëren, teruglezen en controleren.
    let mut st = match stager.take() {
        Some(s) => s,
        None => Stager::spawn(&app, &req, &cat, src_root.clone()).map_err(|e| fail(&mut r, "downloads", e))?,
    };
    let plan = st.plan.take().ok_or_else(|| "internal".to_string())?.await
        .unwrap_or_else(|_| Err("The download stopped unexpectedly.".into()));
    let (owned, skipped) = plan.map_err(|e| fail(&mut r, "downloads", e))?;
    // Afgekeurde of verdwenen downloads: melden en overslaan, de rest gaat gewoon door
    let mut failed: Vec<(String, String, String)> = vec![];
    let job = crate::job::current();
    let items: Vec<&catalog::Item> = owned.iter().collect();
    // Vooraf controleren: past het, en kan het bestandssysteem zulke grote bestanden aan?
    {
        let info = disks::list().await.ok().and_then(|l| l.into_iter().find(|d| d.id == req.disk_id));
        let fsys = info.as_ref().and_then(|d| d.filesystem.clone()).unwrap_or_default().to_lowercase();
        let total: u64 = items.iter().map(|i| i.size_bytes).sum();
        let own: u64 = req.custom_isos.iter().map(|p| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)).sum();
        let biggest = items.iter().map(|i| i.size_bytes).chain(req.custom_isos.iter().map(|p| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0))).max().unwrap_or(0);
        if (fsys == "fat32" || fsys == "vfat" || fsys == "fat") && (biggest >= 4 * 1024 * 1024 * 1024 || !req.windows.is_empty()) {
            return Err(fail(&mut r, "downloads", "This stick uses FAT32, which cannot hold files larger than 4 GB. Make the stick again with exFAT (the default) and try again.".into()));
        }
        let already: u64 = items.iter().filter(|i| i.path_on(&root).exists()).map(|i| i.size_bytes).sum();
        if let Some(free) = info.and_then(|d| d.free_bytes) {
            let need = (total + own).saturating_sub(already);
            if need > free {
                return Err(fail(&mut r, "downloads", format!("Not enough space on the stick: {} GB needed, {} GB free.", gb(need), gb(free))));
            }
        }
    }
    let jobs = req.windows.len() + items.len();
    if jobs == 0 {
        r.send("downloads", "skipped", 1.0, "Nothing chosen from the catalog");
    } else {
        let done = st.done.clone();
        let dl_total = st.total.clone();
        let label = st.label.clone();
        // Balk: helft downloaden (loopt vooruit), helft naar de stick schrijven en controleren
        let bar = |n: usize, f: f64| {
            let d = done.load(Ordering::Relaxed) as f64 / dl_total.load(Ordering::Relaxed).max(1) as f64;
            0.5 * d.min(1.0) + 0.5 * (n as f64 + f) / jobs as f64
        };
        // Eerst ALLES op de pc downloaden en controleren; pas daarna gaat er iets naar de stick.
        // (Nooit tegelijk downloaden en naar de stick schrijven.)
        let mut staged = Vec::with_capacity(jobs);
        while staged.len() < jobs {
            let got = loop {
                tokio::select! {
                    m = st.rx.recv() => break m,
                    _ = tokio::time::sleep(std::time::Duration::from_millis(400)) => {
                        let l = label.lock().unwrap().clone();
                        // Melding van de controle of een nieuwe poging: die zelf tonen
                        let msg = if l.contains(" · ") { l } else { format!("Downloading to this PC · {} · {} of {} GB", l, gb(done.load(Ordering::Relaxed)), gb(dl_total.load(Ordering::Relaxed))) };
                        r.send("downloads", "running", bar(0, 0.0), msg);
                    }
                }
            };
            staged.push(got.unwrap_or_else(|| Err("The download stopped unexpectedly.".into())).map_err(|e| fail(&mut r, "downloads", e))?);
        }
        // Is er niets gelukt, dan is het een gewone fout met de reden erbij
        let whys: Vec<&String> = staged.iter().filter_map(|s| if let Staged::Failed { why, .. } = s { Some(why) } else { None }).collect();
        if req.custom_isos.is_empty() && whys.len() == staged.len() {
            let why = whys.into_iter().find(|w| *w != crate::job::SKIPPED).cloned().unwrap_or(crate::job::STOPPED.into());
            return Err(fail(&mut r, "downloads", why));
        }
        let from: Vec<FileEntry> = src_root.as_deref().map(read_manifest_files).unwrap_or_default();
        let mut written = 0usize;
        for (n, got) in staged.into_iter().enumerate() {
            match got {
                Staged::Win { path: None, .. } => {}
                Staged::Win { label: name, path: Some(p), ours } => {
                    let file = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                    let want = std::fs::read_to_string(crate::util::sidecar(&p)).unwrap_or_default();
                    if want.trim().is_empty() { return Err(fail(&mut r, "downloads", format!("{name}: download incomplete, please try again."))); }
                    let dest = root.join(catalog::own_dir(&file)).join(&file);
                    let sha = match put_on_stick(&mut r, &p, &dest, want.trim(), &name, true, |f| bar(n, f)).await {
                        Err(e) if e.starts_with(MISCOPIED) => { if ours { st.forget(&p); } failed.push((String::new(), name, e)); continue; }
                        g => g.map_err(|e| fail(&mut r, "downloads", e))?,
                    };
                    stamp_own(&root, OwnSum::of(&dest, sha));
                    if ours { st.forget(&p); }
                    written += 1;
                }
                Staged::Failed { id, name, why } => failed.push((id, name, why)),
                Staged::Item { item, path, ours } => {
                    // Intussen alleen dit systeem geannuleerd
                    match job.start(&item.id) {
                        Err(e) if e == crate::job::SKIPPED => { if ours { st.forget(&path); } failed.push((item.id, item.name, e)); continue; }
                        r2 => r2.map_err(|e| fail(&mut r, "downloads", e))?,
                    }
                    let dest = item.path_on(&root);
                    let name = format!("{} {} ({} of {})", item.name, item.version, n + 1, jobs);
                    let mut entry = FileEntry::new(&item);
                    if src_root.is_some() {
                        // Klonen: de bron kan een oudere uitgave zijn, dan geldt het controlegetal van die uitgave
                        entry = from.iter().find(|e| e.file == item.file).cloned().unwrap_or(FileEntry { sha256: String::new(), added: 0, ..entry });
                        let fixed = cat.items.iter().any(|c| c.id == item.id && c.fixed_sha());
                        if entry.sha256.is_empty() && !entry.stale && entry.version == item.version && fixed { entry.sha256 = item.sha256.clone(); }
                    }
                    let got = put_on_stick(&mut r, &path, &dest, &entry.sha256, &name, src_root.is_none(), |f| bar(n, f)).await;
                    let got = match got {
                        Err(e) if e == crate::job::SKIPPED => { let _ = std::fs::remove_file(&dest); if ours { st.forget(&path); } failed.push((item.id, item.name, e)); continue; }
                        Err(e) if e.starts_with(MISCOPIED) => { if ours { st.forget(&path); } failed.push((item.id, item.name, e)); continue; }
                        g => g.map_err(|e| fail(&mut r, "downloads", e))?,
                    };
                    if entry.sha256.is_empty() && got.eq_ignore_ascii_case(&item.sha256) { entry.sha256 = got; }
                    stamp_file(&root, entry);
                    // Offline modus uit: de kopie op de pc meteen weg, ruimte vrij
                    if ours { st.forget(&path); }
                    written += 1;
                }
            }
        }
        let _ = job.start("");
        r.send("downloads", "done", 1.0, format!("{written} file(s) verified with SHA-256"));
    }
    let items: Vec<&catalog::Item> = items.into_iter().filter(|i| !failed.iter().any(|(id, ..)| *id == i.id)).collect();
    drop(st);

    // 5. Eigen ISO's kopiëren
    if req.custom_isos.is_empty() {
        r.send("custom", "skipped", 1.0, "No own files");
    } else {
        let n = req.custom_isos.len();
        for (i, src) in req.custom_isos.iter().enumerate() {
            let src = Path::new(src);
            let name = src.file_name().unwrap_or_default().to_string_lossy().to_string();
            let dest = root.join(catalog::own_dir(&name)).join(&name);
            let res = copy_whole(src, &dest, &name, |f, msg| r.send("custom", "running", (i as f64 + f) / n as f64, msg)).await;
            let src_sha = match res {
                Err(e) if e.starts_with(MISCOPIED) => {
                    // Zelf gedownloade Windows weg als offline modus uit staat; een eigen bestand van de gebruiker nooit
                    if src.starts_with(cache.join("windows")) && !req.use_library { let _ = std::fs::remove_file(src); let _ = std::fs::remove_file(crate::util::sidecar(src)); }
                    failed.push((String::new(), name, e));
                    continue;
                }
                g => g.map_err(|e| fail(&mut r, "custom", e))?,
            };
            // Download zonder officiële checksum (Windows): bron moet gelijk zijn aan wat binnenkwam
            if let Ok(want) = std::fs::read_to_string(crate::util::sidecar(src)) {
                if !want.trim().eq_ignore_ascii_case(&src_sha) {
                    let _ = std::fs::remove_file(&dest);
                    let _ = std::fs::remove_file(src);
                    return Err(fail(&mut r, "custom", format!("{name} was damaged on this PC after downloading. Flashr removed it; please try again.")));
                }
            }
            stamp_own(&root, OwnSum::of(&dest, src_sha.clone()));
            // Windows uit de catalogus (tijdelijk op de pc): offline modus aan = naar de offline map, uit = weg
            if src.starts_with(cache.join("windows")) {
                if req.use_library {
                    if let Ok(lib) = library_dir(&app) {
                        let to = lib.join(&name);
                        if std::fs::rename(src, &to).is_err() && std::fs::copy(src, &to).is_ok() { let _ = std::fs::remove_file(src); }
                        let _ = std::fs::write(crate::util::sidecar(&to), &src_sha);
                    }
                } else { let _ = std::fs::remove_file(src); }
                let _ = std::fs::remove_file(crate::util::sidecar(src));
            }
        }
        r.send("custom", "done", 1.0, format!("{n} own file(s) copied"));
    }

    // 6. Updating the menu met nette namen voor alles wat erop staat
    r.send("finish", "running", 0.5, "Updating the menu and the start files for Secure Boot");
    write_config(&root, &cat).map_err(|e| fail(&mut r, "finish", e))?;
    // Eindcontrole: staat alles echt op de stick? Anders geen "klaar" melden.
    let mut missing = vec![];
    for f in ["ventoy/ventoy.json", "ventoy/theme/flashr/theme.txt", "ventoy/theme/flashr/background.png"] {
        if !root.join(f).exists() { missing.push(f.to_string()); }
    }
    for i in &items {
        let p = i.path_on(&root);
        if std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0) == 0 { missing.push(format!("{}/{}", i.dir(), i.file)); }
    }
    for src in &req.custom_isos {
        let name = Path::new(src).file_name().unwrap_or_default().to_string_lossy().to_string();
        if failed.iter().any(|(id, x, _)| id.is_empty() && *x == name) { continue; }
        let d = catalog::own_dir(&name);
        if !root.join(d).join(&name).exists() { missing.push(format!("{d}/{name}")); }
    }
    if !missing.is_empty() {
        return Err(fail(&mut r, "finish", format!("Some files are not on the stick: {}", missing.join(", "))));
    }
    if !skipped.is_empty() { r.send("skipped", "done", 1.0, skipped.join(", ")); }
    // Per reden melden: afgekeurd of weg bij de maker, niet goed op de stick gekomen, verbinding te lang weg, of zelf geannuleerd
    for step in ["failed", "miscopied", "offline", "leftout"] {
        let names: Vec<&str> = failed.iter().filter(|(.., why)| reason(why) == step).map(|(_, n, _)| n.as_str()).collect();
        if !names.is_empty() { r.send(step, "done", 1.0, names.join(", ")); }
    }
    // Welke systemen alleen starten als Secure Boot uit staat
    let m: serde_json::Value = std::fs::read(root.join("flashr.json")).ok().and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default();
    for step in ["unsigned", "sbfull", "sbbad"] {
        let names: Vec<&str> = m["secureBoot"]["not"].as_array().into_iter().flatten()
            .filter(|x| crate::secure::step(x[1].as_str().unwrap_or_default()) == step).filter_map(|x| x[0].as_str()).collect();
        if !names.is_empty() { r.send(step, "done", 1.0, names.join(", ")); }
    }
    r.send("finish", "done", 1.0, "Ready to boot");
    Ok(())
}

fn reason(why: &str) -> &'static str {
    if why == crate::job::SKIPPED { "leftout" } else if why.starts_with(MISCOPIED) { "miscopied" } else if crate::util::is_net(why) { "offline" } else { "failed" }
}

/// Wat de downloader op de pc heeft klaargezet (of de bron bij klonen / meerdere sticks).
enum Staged {
    /// path None = deze Windows staat al op de stick
    Win { label: String, path: Option<PathBuf>, ours: bool },
    /// ours = tijdelijke kopie, na de controle op de stick weghalen
    Item { item: catalog::Item, path: PathBuf, ours: bool },
    /// Download afgekeurd, niet te krijgen of geannuleerd
    Failed { id: String, name: String, why: String },
}

type Plan = Result<(Vec<catalog::Item>, Vec<String>), String>;

/// Downloadt op de achtergrond naar de pc, steeds hooguit één bestand vooruit,
/// terwijl de stick het vorige bestand krijgt. Tijdelijke bestanden gaan weg bij Drop (ook bij fouten).
struct Stager {
    plan: Option<tokio::sync::oneshot::Receiver<Plan>>,
    rx: tokio::sync::mpsc::Receiver<Result<Staged, String>>,
    done: std::sync::Arc<std::sync::atomic::AtomicU64>,
    total: std::sync::Arc<std::sync::atomic::AtomicU64>,
    label: std::sync::Arc<std::sync::Mutex<String>>,
    temp: std::sync::Arc<std::sync::Mutex<Vec<PathBuf>>>,
    task: Option<tauri::async_runtime::JoinHandle<()>>,
}

fn rm_staged(p: &Path) {
    if p.is_dir() { let _ = std::fs::remove_dir_all(p); return; }
    let _ = std::fs::remove_file(p);
    let _ = std::fs::remove_file(p.with_extension("part"));
    let _ = std::fs::remove_file(crate::util::sidecar(p));
}

impl Stager {
    fn spawn(app: &AppHandle, req: &BuildRequest, cat: &catalog::Catalog, src_root: Option<PathBuf>) -> Result<Self, String> {
        use std::sync::{atomic::AtomicU64, Arc, Mutex};
        let keep = req.use_library;
        let safe: String = req.disk_id.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
        let tmp = cache_dir(app)?.join("stage").join(if safe.is_empty() { "x".into() } else { safe });
        // Offline modus aan: de offline map. Uit: de gekozen offline map als die er is (daarna opruimen), anders een tijdelijke map.
        let chosen = settings(app)["libraryDir"].as_str().map(PathBuf::from);
        let stage = if keep { library_dir(app)? } else { chosen.unwrap_or_else(|| tmp.clone()) };
        let lib = library_dir(app)?;
        std::fs::create_dir_all(&stage).map_err(|e| e.to_string())?;
        let items: Vec<catalog::Item> = cat.items.iter().filter(|i| req.item_ids.contains(&i.id) && i.manual.is_none()).cloned().collect();
        let windows = req.windows.clone();
        let from_dir = req.from_dir.clone().map(PathBuf::from);
        let already = if req.mode == "update" { req.disk_id.clone() } else { String::new() };
        let (plan_tx, plan_rx) = tokio::sync::oneshot::channel::<Plan>();
        let (tx, rx) = tokio::sync::mpsc::channel(1);
        let done = Arc::new(AtomicU64::new(0));
        let total = Arc::new(AtomicU64::new(1));
        let label = Arc::new(Mutex::new(String::new()));
        // Tijdelijke map altijd opruimen
        let temp = Arc::new(Mutex::new(vec![tmp.clone()]));
        let (app, d2, t2, l2, tmp2) = (app.clone(), done.clone(), total.clone(), label.clone(), temp.clone());
        let job = crate::job::current();
        let task = tauri::async_runtime::spawn(crate::job::within(job.clone(), async move {
            let (done, total, label, temp) = (d2, t2, l2, tmp2);
            let mut kept = vec![]; let mut skipped = vec![];
            for mut it in items {
                // Klonen leest van de bronstick en heeft de lijst van de maker niet nodig
                if src_root.is_some() { let _ = catalog::resolve_sha(&mut it, false).await; kept.push(it); continue; }
                match resolve_offline(&app, &mut it).await {
                    Ok(()) => kept.push(it),
                    Err(e) if e.starts_with(catalog::SOURCE_DOWN) => skipped.push(it.name.clone()),
                    Err(e) => { let _ = plan_tx.send(Err(e)); return; }
                }
            }
            total.store((kept.iter().map(|i| i.size_bytes).sum::<u64>() + 6_500_000_000 * windows.len() as u64).max(1), Ordering::Relaxed);
            // Ruimtecheck vooraf: past alles wat nog gedownload moet worden op de pc?
            if src_root.is_none() {
                let have = |it: &catalog::Item| {
                    from_dir.as_ref().is_some_and(|d| d.join(&it.file).exists())
                        || [&lib, &stage].iter().any(|d| d.join(&it.file).is_file()
                            && std::fs::read_to_string(d.join(format!("{}.sha256", it.file))).map(|h| h.trim().eq_ignore_ascii_case(&it.sha256)).unwrap_or(false))
                };
                let need: u64 = kept.iter().filter(|i| !have(i)).map(|i| i.size_bytes).sum::<u64>() + 7_000_000_000 * windows.len() as u64;
                if let Err(e) = crate::util::ensure_room(&stage, need).await { let _ = plan_tx.send(Err(e)); return; }
            }
            let _ = plan_tx.send(Ok((kept.clone(), skipped)));
            let mut base = 0u64;
            enum Todo { Win(WinPick), Item(catalog::Item) }
            // Viel de verbinding te lang weg? Dan aan het einde nog één keer, verder waar hij gebleven was.
            let mut todo: std::collections::VecDeque<(Todo, bool)> = windows.into_iter().map(Todo::Win).chain(kept.into_iter().map(Todo::Item)).map(|t| (t, false)).collect();
            while let Some((it, again)) = todo.pop_front() {
                let (id, name, size) = match &it {
                    Todo::Win(w) => (w.product.clone(), w.label.split(" · ").next().unwrap_or_default().to_string(), 6_500_000_000),
                    Todo::Item(i) => (i.id.clone(), i.name.clone(), i.size_bytes),
                };
                let title = match &it { Todo::Win(w) => format!("{} (Microsoft)", w.label), Todo::Item(i) => format!("{} {}", i.name, i.version) };
                *label.lock().unwrap() = title.clone();
                // Lege melding = weer gewoon aan het downloaden
                let note = |n: String| *label.lock().unwrap() = if n.is_empty() { title.clone() } else { n };
                let on_p = |x: u64, _: u64| done.store(base + x, Ordering::Relaxed);
                let staged: Result<Staged, String> = async {
                    job.start(&id)?;
                    let it = match &it {
                        Todo::Item(it) => it,
                        Todo::Win(w) => {
                            // Offline modus aan: Windows blijft ook in de offline map (de ISO blijft geldig, alleen de link verloopt)
                            let win_dir = if keep { stage.clone() } else { tmp.join("win") };
                            return match crate::windl::download_with(&app, &already, &w.product, &w.session, &w.sku, Some(&win_dir), on_p, note).await {
                                Ok(p) => Ok(Staged::Win { label: w.label.clone(), path: Some(PathBuf::from(p)), ours: !keep }),
                                Err(e) if e.starts_with("ALREADY:") => Ok(Staged::Win { label: w.label.clone(), path: None, ours: false }),
                                Err(e) => Err(e),
                            };
                        }
                    };
                    let staged = |path: PathBuf, ours: bool| Ok(Staged::Item { item: it.clone(), path, ours });
                    if let Some(src) = &src_root { return staged(it.path_on(src), false); }
                    if let Some(p) = from_dir.as_ref().map(|d| d.join(&it.file)).filter(|p| p.exists()) { return staged(p, false); }
                    // Staat hij al (goed) in de offline map? Dan niet opnieuw downloaden, ook als offline modus uit staat
                    if library_has(&lib, it, note).await { return staged(lib.join(&it.file), false); }
                    let p = stage.join(&it.file);
                    let side = stage.join(format!("{}.sha256", it.file));
                    // Al eerder gedownload en gecontroleerd: meteen gebruiken (de kopie wordt onderweg opnieuw gecontroleerd)
                    let known = !it.sha256.is_empty() && p.exists()
                        && std::fs::read_to_string(&side).map(|h| h.trim().eq_ignore_ascii_case(&it.sha256)).unwrap_or(false);
                    if known { return staged(p, false); }
                    let ours = !keep && !p.exists();
                    if ours { temp.lock().unwrap().push(p.clone()); }
                    crate::util::download_item(it, &p, on_p, note).await?;
                    if keep && !it.sha256.is_empty() { let _ = std::fs::write(&side, &it.sha256); }
                    staged(p, ours)
                }.await;
                let msg = match staged {
                    Err(e) if !again && !todo.is_empty() && crate::util::is_net(&e) => { todo.push_back((it, true)); continue; }
                    Err(why) if !crate::util::stops_all(&why) => Ok(Staged::Failed { id, name, why }),
                    m => m,
                };
                base += size; done.store(base, Ordering::Relaxed);
                let stop = msg.is_err();
                if tx.send(msg).await.is_err() || stop { return; }
            }
        }));
        Ok(Stager { plan: Some(plan_rx), rx, done, total, label, temp, task: Some(task) })
    }

    /// Tijdelijk bestand staat veilig op de stick: nu weghalen.
    fn forget(&self, p: &Path) {
        rm_staged(p);
        self.temp.lock().unwrap().retain(|x| x != p);
    }
}

impl Drop for Stager {
    fn drop(&mut self) {
        let list: Vec<PathBuf> = std::mem::take(&mut *self.temp.lock().unwrap());
        let task = self.task.take();
        tauri::async_runtime::spawn(async move {
            // Eerst de downloader stoppen (open bestanden), dan opruimen
            if let Some(t) = task { t.abort(); let _ = t.await; }
            for p in list { rm_staged(&p); }
        });
    }
}

/// Kopieert van de pc naar de stick en controleert onderweg wat er van de pc komt (SHA-256). De stick zelf wordt niet
/// teruggelezen (keuze: veel sneller); de gezondheidscheck kan dat later alsnog, met hetzelfde controlegetal.
async fn put_on_stick(r: &mut Reporter, src: &Path, dest: &Path, want: &str, name: &str, own_src: bool, bar: impl Fn(f64) -> f64) -> Result<String, String> {
    let src_sha = copy_whole(src, dest, name, |f, msg| r.send("downloads", "running", bar(f), msg)).await?;
    if !want.is_empty() && !src_sha.eq_ignore_ascii_case(want) {
        let _ = std::fs::remove_file(dest);
        if own_src { rm_staged(src); let _ = std::fs::remove_file(src.with_file_name(format!("{}.sha256", src.file_name().unwrap_or_default().to_string_lossy()))); }
        return Err(format!("{name} was damaged on this PC after downloading. Flashr removed it; please try again."));
    }
    Ok(src_sha)
}

/// Begin van de fout als een bestand na drie keer nog niet goed op de stick staat. Alleen dat bestand valt dan af.
const MISCOPIED: &str = "Not copied correctly";
/// Kopieert en kijkt of het bestand compleet op de stick staat. Zo niet, dan opnieuw, hooguit 3 keer. Geeft de SHA-256 van de bron.
async fn copy_whole(src: &Path, dest: &Path, name: &str, mut show: impl FnMut(f64, String)) -> Result<String, String> {
    let mut tries = 0;
    loop {
        tries += 1;
        let again = if tries > 1 { format!(" · attempt {tries} of 3") } else { String::new() };
        let mut cb = |d: u64, t: u64| show(0.98 * d as f64 / t.max(1) as f64, format!("{name} · PC → stick · {} of {} GB{again}", gb(d), gb(t)));
        let run = crate::util::copy_hashed(src, dest, &mut cb).await;
        let run = match run {
            Ok(sha) => { show(0.98, format!("{name} · finishing the write{again}")); settle(src, dest).await.map(|_| sha) }
            e => e,
        };
        let Err(e) = run else { return run };
        let _ = std::fs::remove_file(dest);
        // Gestopt, stick vol (Linux 28, Windows 112) of eruit gehaald: opnieuw proberen helpt niet
        let full = ["os error 28)", "os error 112)"].iter().any(|x| e.contains(x));
        if e == crate::job::STOPPED || e == crate::job::SKIPPED || full || !dest.parent().is_some_and(|d| d.is_dir()) { return Err(e); }
        if tries == 3 { return Err(format!("{MISCOPIED}: {name}, also after 3 tries. {e}")); }
    }
}

/// Wacht tot alles echt naar de stick geschreven is en even groot is als de bron. Pas daarna mag de kopie op de pc weg.
async fn settle(src: &Path, dest: &Path) -> Result<(), String> {
    let run = async {
        tokio::fs::OpenOptions::new().write(true).open(dest).await?.sync_all().await?;
        Ok::<_, std::io::Error>(tokio::fs::metadata(dest).await?.len() == tokio::fs::metadata(src).await?.len())
    };
    let bad = match run.await { Ok(true) => return Ok(()), Ok(false) => "the file on the stick is incomplete".to_string(), Err(e) => e.to_string() };
    let _ = std::fs::remove_file(dest);
    Err(format!("Write failed: {bad}"))
}

fn fail(r: &mut Reporter, step: &'static str, e: String) -> String {
    r.send(step, "error", 0.0, e.clone());
    e
}

/// Ventoy kijkt alleen naar een key die korter is dan de bestandsnaam: de hele naam geeft geen icoon.
fn class_key(file: &str) -> &str {
    file.char_indices().last().map_or(file, |(i, _)| &file[..i])
}

fn write_theme(root: &Path) -> Result<(), String> {
    let base = root.join("ventoy").join("theme").join("flashr");
    // Oude iconen eerst weg: een achtergebleven vtoyiso.png zou alle eigen iconen verdringen
    let _ = std::fs::remove_dir_all(base.join("icons"));
    std::fs::create_dir_all(&base).map_err(|e| e.to_string())?;
    let theme = look(&stick_style(root));
    // Alle bestanden, ook in submappen (icons/)
    fn put(dir: &include_dir::Dir, base: &Path, top: &Path) -> Result<(), String> {
        for f in dir.files().filter(|f| !matches!(f.path().extension().and_then(|e| e.to_str()), Some("webp" | "json"))) {
            let dest = base.join(f.path().strip_prefix(top).unwrap_or(f.path()));
            if let Some(p) = dest.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
            // Versienummer in het bootmenu invullen
            let bytes = if f.path().file_name().map_or(false, |n| n == "theme.txt") {
                String::from_utf8_lossy(f.contents()).replace("@FLASHR_VERSION@", env!("CARGO_PKG_VERSION")).into_bytes()
            } else { f.contents().to_vec() };
            std::fs::write(&dest, bytes).map_err(|e| format!("Could not write {}: {e}", dest.display()))?;
        }
        for d in dir.dirs() { put(d, base, top)?; }
        Ok(())
    }
    put(theme.base, &base, Path::new(""))?;
    if let Some(dir) = theme.skin { put(dir, &base, dir.path())?; }
    if let Some(png) = theme.background(false) {
        let dest = base.join("background.png");
        std::fs::write(&dest, png?).map_err(|e| format!("Could not write {}: {e}", dest.display()))?;
    }
    // Voor de FlashrNet-server op de stick. In een eigen map: die server pakt de rest van het thema in voor GRUB, met beperkte ruimte.
    let dest = base.join("netboot").join("text.png");
    std::fs::create_dir_all(base.join("netboot")).map_err(|e| e.to_string())?;
    std::fs::write(&dest, theme.text_background(None)?).map_err(|e| format!("Could not write {}: {e}", dest.display()))?;
    let dest = base.join("netboot").join("server.png");
    std::fs::write(&dest, theme.server_background()?).map_err(|e| format!("Could not write {}: {e}", dest.display()))?;
    Ok(())
}

/// Verhoog dit getal als het bootmenu-thema verandert; sticks met een lager getal krijgen een update.
pub const THEME_VERSION: &str = "36";

fn theme_stamp() -> String { format!("{}.{THEME_VERSION}", env!("CARGO_PKG_VERSION")) }

fn set_manifest_engine(root: &Path, v: &str) {
    let p = root.join("flashr.json");
    let mut m: serde_json::Value = std::fs::read_to_string(&p).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| serde_json::json!({}));
    m["engine"] = serde_json::json!(v);
    let _ = std::fs::write(&p, serde_json::to_string_pretty(&m).unwrap_or_default());
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StickStatus { pub engine: Option<String>, pub engine_latest: String, pub theme: Option<String>, pub theme_latest: String, pub style: String }

/// Motor- en themaversie op de stick tegenover de nieuwste.
pub async fn stick_status(disk_id: &str) -> Result<StickStatus, String> {
    let cat = catalog::load();
    let m: serde_json::Value = match mount_of(disk_id).await? {
        Some(root) => std::fs::read_to_string(root.join("flashr.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default(),
        None => serde_json::Value::Null,
    };
    Ok(StickStatus {
        engine: m["engine"].as_str().map(String::from),
        engine_latest: cat.engine.version.clone(),
        // Met de versie van Flashr erbij: die staat in het bootmenu en moet na een update van de app ook kloppen
        theme: m["theme"].as_str().map(|t| format!("{}.{t}", m["flashr"].as_str().unwrap_or("?"))),
        theme_latest: theme_stamp(),
        style: style_of(&m),
    })
}

/// Stick bijwerken zonder bestanden te wissen: nieuwste motor (indien nodig) en nieuwste thema.
pub async fn update_stick(app: AppHandle, disk_id: &str, style: Option<String>) -> Result<(), String> {
    let _busy = BusyGuard::take(disk_id)?;
    let res = async {
        crate::tools::ensure_usb(disk_id).await?;
        let cat = catalog::load();
        let st = stick_status(disk_id).await?;
        if st.engine.as_deref() != Some(cat.engine.version.as_str()) {
            let dir = engine::ensure(&cat.engine, &cache_dir(&app)?, |_, _| {}).await?;
            let opts = engine::InstallOptions { gpt: false, secure_boot: true, filesystem: String::new(), reserve_mb: 0, keep_data: true, update: true };
            engine::install(&dir, disk_id, &opts, |_| {}).await?;
        }
        let root = PathBuf::from(disks::wait_for_mount(disk_id).await?);
        if let Some(st) = style.as_deref().filter(|s| !s.is_empty()) { set_style(&root, st); }
        write_theme(&root)?;
        write_config(&root, &cat)?;
        set_manifest_engine(&root, &cat.engine.version);
        // Netwerkserver op de stick? Dan ook die naar de nieuwste versie.
        if crate::netserver::on_stick(&root) {
            if let Some(n) = catalog::netserver() {
                if crate::netserver::version_on(&root).as_deref() != Some(n.version.as_str()) { netserver_put(&app, &root, &cat).await?; }
            }
        }
        Ok::<(), String>(())
    }.await;
    res
}

pub(crate) fn write_config(root: &Path, cat: &catalog::Catalog) -> Result<(), String> {
    migrate_legacy(root, cat);
    // Thema op de stick ouder dan deze app? Eerst bijwerken (anders ontbreken nieuwe iconen, zoals FlashrNet).
    let stamped: serde_json::Value = std::fs::read_to_string(root.join("flashr.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    if stamped["theme"].as_str() != Some(THEME_VERSION) || stamped["flashr"].as_str() != Some(env!("CARGO_PKG_VERSION")) || !root.join("ventoy/theme/flashr/icons/netserver.png").exists() {
        write_theme(root)?;
    }
    // Menunamen, iconen en tips voor alles wat al op de stick staat (ook van eerdere keren).
    let mut aliases = vec![];
    let mut classes = vec![];
    let mut tips = vec![];
    let mut boot_count = 0;
    let mut start = vec![]; // voor het menu met Secure Boot aan
    let mut starts = |image: &str, name: String, class: &str| start.push(crate::secure::Item { image: image.into(), name, class: class.into(), answer: None });
    for item in &cat.items {
        let p = item.path_on(&root);
        if item.bootable() && p.exists() {
            boot_count += 1;
            let rel = p.strip_prefix(root).unwrap_or(&p).to_string_lossy().replace('\\', "/");
            let image = format!("/{rel}");
            aliases.push(serde_json::json!({ "image": image, "alias": format!("{} {}", item.name, item.version) }));
            starts(&image, format!("{} {}", item.name, item.version), &item.id);
            // App-tegel in de kleur van het product (icons/<id>.png in het thema)
            classes.push(serde_json::json!({ "key": class_key(&item.file), "class": item.id }));
            tips.push(serde_json::json!({
                "image": image,
                "tip": format!("{} - official download, checked by Flashr", item.summary.trim_end_matches('.'))
            }));
        }
    }
    // Eigen bestanden: nette naam (zonder extensie en streepjes) en een herkenbaar icoon.
    for p in catalog::own_files(root, cat) {
        boot_count += 1;
        let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
        let rel = p.strip_prefix(root).unwrap_or(&p).to_string_lossy().replace('\\', "/");
        let image = format!("/{rel}");
        aliases.push(serde_json::json!({ "image": image, "alias": pretty_name(&name) }));
        starts(&image, pretty_name(&name), own_class(&name));
        classes.push(serde_json::json!({ "key": class_key(&name), "class": own_class(&name) }));
    }
    // Wat iemand zelf op de stick sleept, ook buiten de mappen van Flashr
    let seen = start_files(root);
    for (image, ..) in &seen {
        let name = image.rsplit('/').next().unwrap_or_default();
        if !aliases.iter().any(|a| a["image"] == image.as_str()) && name != crate::netserver::FILE { starts(image, pretty_name(name), own_class(name)); }
    }
    // Netwerkserver (FlashrNet) in de root: eigen naam, icoon en tip.
    if crate::netserver::on_stick(root) {
        let image = format!("/{}", crate::netserver::FILE);
        aliases.push(serde_json::json!({ "image": image, "alias": crate::netserver::ALIAS }));
        classes.push(serde_json::json!({ "key": class_key(crate::netserver::FILE), "class": "netserver" }));
        tips.push(serde_json::json!({ "image": image, "tip": crate::netserver::TIP }));
    }
    // Ventoy zoekt de key als stukje van de bestandsnaam en neemt de eerste treffer:
    // langste eerst, anders krijgt "kubuntu-…" het icoon van "ubuntu-…".
    classes.sort_by_key(|c| std::cmp::Reverse(c["key"].as_str().map(|k| k.len()).unwrap_or(0)));
    // Mappen (boomweergave): nette naam, eigen icoon en tip per categorie.
    for (dir, alias, class, tip) in MENU_FOLDERS {
        aliases.push(serde_json::json!({ "dir": format!("/{dir}"), "alias": alias }));
        classes.push(serde_json::json!({ "dir": format!("/{dir}"), "class": class }));
        tips.push(serde_json::json!({ "dir": format!("/{dir}"), "tip": tip }));
    }
    // Altijd mappen (ook bij weinig items); F3 wisselt naar één lijst.
    let tree = boot_count > 0;
    // Een ingesteld bootwachtwoord blijft bewaard.
    let old: serde_json::Value = std::fs::read_to_string(root.join("ventoy").join("ventoy.json"))
        .ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let mut config = serde_json::json!({
        "theme": {
            "file": "/ventoy/theme/flashr/theme.txt",
            "gfxmode": "1920x1080",
            // Kan het scherm geen 1920x1080? Dan de dichtstbijzijnde resolutie kiezen in plaats van tekstmodus
            "resolution_fit": 1,
            "display_mode": "GUI",
            // Het regeltje "ventoy.net" gaat nooit helemaal van het scherm: Ventoy schuift het terug. In de hoek
            // rechtsonder blijven drie tekens over, en die krijgen de kleur van de achtergrond.
            "ventoy_left": "105%",
            "ventoy_top": "105%",
            "ventoy_color": look(&stick_style(root)).corner(),
            "fonts": [
                "/ventoy/theme/flashr/inter-regular-18.pf2",
                "/ventoy/theme/flashr/inter-regular-24.pf2",
                "/ventoy/theme/flashr/inter-semibold-24.pf2"
            ]
        },
        "menu_alias": aliases,
        "menu_class": classes,
        "menu_tip": { "left": "29%", "top": "16%", "color": look(&stick_style(root)).mute, "tips": tips },
        "control": [
            { "VTOY_FILT_DOT_UNDERSCORE_FILE": "1" },
            { "VTOY_DEFAULT_MENU_MODE": if tree { "1" } else { "0" } },
            { "VTOY_TREE_VIEW_MENU_STYLE": "1" }
        ]
    });
    if old.get("password").is_some() {
        config["password"] = old["password"].clone();
    }
    // Linux-persistentie: bewaarbestanden in /persistence horen bij hun systeem.
    let pers = crate::persist::config_entries(root, cat);
    if !pers.is_empty() { config["persistence"] = serde_json::Value::Array(pers); }
    // Windows op maat: antwoordbestanden voor de Windows-ISO's.
    let auto = crate::unattend::config_entries(root)?;
    if !auto.is_empty() { config["auto_install"] = serde_json::Value::Array(auto); }
    let dir = root.join("ventoy");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(&config).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("ventoy.json"), text).map_err(|e| e.to_string())?;
    crate::drivers::sync(root)?;

    // Hetzelfde menu nog eens voor pc's met Secure Boot aan (alleen als de stick daar een startdeel voor heeft)
    let place = |i: &crate::secure::Item| (MENU_FOLDERS.iter().position(|f| i.image.starts_with(&format!("/{}/", f.0))).unwrap_or(9), i.name.to_lowercase());
    start.sort_by_key(place);
    for i in &mut start {
        i.answer = config["auto_install"].as_array().into_iter().flatten().find(|a| a["image"] == i.image.as_str()).and_then(|a| a["template"][0].as_str()).map(String::from);
    }
    let secure = crate::secure::sync(root, &start, &look(&stick_style(root)))?;

    let old_m: serde_json::Value = std::fs::read_to_string(root.join("flashr.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let manifest = serde_json::json!({
        "flashr": env!("CARGO_PKG_VERSION"),
        "catalog": cat.version,
        // De motor op de stick verandert alleen bij installeren of bijwerken, niet bij het toevoegen van apps
        "engine": old_m["engine"].as_str().unwrap_or(&cat.engine.version),
        "theme": THEME_VERSION,
        "style": base_style(&stick_style(root)),
        "skin": skin_id(&stick_style(root)),
        "secureBoot": secure,
        "startFiles": seen,
        "netserver": if crate::netserver::on_stick(root) { old_m["netserver"].clone() } else { serde_json::Value::Null },
        "netserverSha": if crate::netserver::on_stick(root) { old_m["netserverSha"].clone() } else { serde_json::Value::Null },
        "items": cat.items.iter().filter(|i| i.path_on(&root).exists()).map(|i| i.id.clone()).collect::<Vec<_>>(),
        "files": manifest_files(root, cat),
        // Eigen bestanden (map /eigen), zodat de app ze ook kent
        "ownSums": own_sums(root).into_iter().filter(|o| root.join(catalog::own_dir(&o.file)).join(&o.file).exists()).collect::<Vec<_>>(),
        "own": catalog::own_files(root, cat).iter().map(|p| p.file_name().unwrap_or_default().to_string_lossy().to_string()).collect::<Vec<_>>(),
    });
    std::fs::write(root.join("flashr.json"), serde_json::to_string_pretty(&manifest).unwrap())
        .map_err(|e| e.to_string())?;
    Ok(())
}


/// Alle ISO's op de stick waar het menu ze vindt: (plek, grootte, tijd).
fn start_files(root: &Path) -> Vec<(String, u64, u64)> {
    let mut out = vec![];
    let mut look = |dir: &Path, at: &str| {
        let mut dirs = vec![];
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let Ok(m) = e.metadata() else { continue };
            if m.is_dir() { dirs.push((e.path(), format!("{at}/{name}"))); }
            else if name.to_lowercase().ends_with(".iso") && !name.starts_with('.') {
                let time = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
                out.push((format!("{at}/{name}"), m.len(), time));
            }
        }
        dirs
    };
    for (dir, at) in look(root, "") {
        if !["/ventoy", "/system volume information", "/$recycle.bin"].contains(&at.to_lowercase().as_str()) && !at.starts_with("/.") { look(&dir, &at); }
    }
    out.sort();
    out
}

/// Is er buiten Flashr om een ISO bij gezet of weggehaald? Dan het menu en de startbestanden voor Secure Boot bijwerken.
async fn catch_up(disk_id: &str, root: &Path, cat: &catalog::Catalog) {
    let m: serde_json::Value = std::fs::read(root.join("flashr.json")).ok().and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default();
    if m["secureBoot"].is_null() || m["startFiles"] == serde_json::json!(start_files(root)) { return; }
    let Ok(busy) = BusyGuard::take(disk_id) else { return };
    let (root, cat) = (root.to_path_buf(), cat.clone());
    let _ = tokio::task::spawn_blocking(move || { let _busy = busy; write_config(&root, &cat) }).await;
}

/// Map op de stick, naam in het menu, icoonklasse en tip.
const MENU_FOLDERS: [(&str, &str, &str, &str); 5] = [
    ("Windows", "Windows", "folder-windows", "Windows installers"),
    ("Linux", "Linux", "folder-linux", "Linux desktops - try live or install"),
    ("Server", "Server & NAS", "folder-server", "Server, NAS and homelab systems"),
    ("Tools", "Tools & rescue", "folder-tools", "Repair, backup, disk and wipe tools"),
    ("eigen", "My own ISOs", "folder-own", "Files you added yourself"),
];

/// Bestanden van voor 0.1.32 (alles in /flashr) naar hun categoriemap verplaatsen.
fn migrate_legacy(root: &Path, cat: &catalog::Catalog) {
    let old = root.join(catalog::LEGACY_DIR);
    let Ok(rd) = std::fs::read_dir(&old) else { return };
    let known: std::collections::HashMap<String, String> = read_manifest_files(root).into_iter().map(|e| (e.file, e.id)).collect();
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let item = cat.items.iter().find(|i| i.file == name)
            .or_else(|| known.get(&name).and_then(|id| cat.items.iter().find(|i| &i.id == id)));
        if let Some(i) = item.filter(|i| i.bootable()) {
            let dir = root.join(i.dir());
            let _ = std::fs::create_dir_all(&dir);
            let dest = dir.join(&name);
            if !dest.exists() { let _ = std::fs::rename(e.path(), dest); }
        }
    }
    // Lege oude map opruimen (remove_dir faalt vanzelf als er nog iets in staat)
    let _ = std::fs::remove_dir(&old);
}

/// "Win11_24H2_Dutch_x64.iso" -> "Win11 24H2 Dutch x64"
/// "Windows11_Client_x64_en-us_26300.9457.iso" -> "Windows 11 (en-us, build 26300.9457)"
fn pretty_name(file: &str) -> String {
    let stem = match file.rfind('.') { Some(i) if i > 0 => &file[..i], _ => file };
    let low = stem.to_lowercase();
    let win = if low.starts_with("windows11") || low.starts_with("win11") { Some("Windows 11") }
        else if low.starts_with("windows10") || low.starts_with("win10") { Some("Windows 10") } else { None };
    if let Some(w) = win {
        let parts: Vec<&str> = stem.split(['_', ' ']).collect();
        let lang = parts.iter().find(|p| p.len() == 5 && p.as_bytes()[2] == b'-' && p.chars().all(|c| c.is_ascii_alphabetic() || c == '-'));
        let build = parts.iter().find(|p| p.len() >= 5 && p.chars().next().is_some_and(|c| c.is_ascii_digit()) && p.chars().all(|c| c.is_ascii_digit() || c == '.'));
        let release = parts.iter().find(|p| p.len() == 4 && p.to_uppercase().ends_with("H2") || p.to_uppercase().ends_with("H1") && p.len() == 4);
        let extra: Vec<String> = [lang.map(|l| l.to_string()), release.map(|r| r.to_uppercase()), build.map(|b| format!("build {b}"))].into_iter().flatten().collect();
        return if extra.is_empty() { w.to_string() } else { format!("{w} ({})", extra.join(", ")) };
    }
    stem.replace(['_', '-'], " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Icoon voor een eigen bestand: Windows-ISO's krijgen het Windows-icoon.
fn own_class(file: &str) -> &'static str {
    let n = file.to_lowercase();
    if let Some(id) = windows_id(file) { id } else if n.starts_with("win11") { "win11" } else if n.starts_with("win10") { "win10" }
    else if n.starts_with("win8") { "win81" } else if n.starts_with("win7") { "win7" }
    else if n.starts_with("win") { "folder-windows" } else { "flashr-own" }
}

pub async fn mount_of(disk_id: &str) -> Result<Option<PathBuf>, String> {
    let list = disks::list().await?;
    let d = list.into_iter().find(|d| d.id == disk_id).ok_or("Stick not found.")?;
    #[cfg(target_os = "linux")]
    if d.mount.is_none() {
        // Alleen kijken, zonder wachtwoordvraag: proberen stil te koppelen.
        if let Some(part) = disks::data_partition(disk_id).await {
            if disks::udisks_mount(&part, false).await.is_ok() {
                let again = disks::list().await?;
                return Ok(again.into_iter().find(|x| x.id == disk_id).and_then(|x| x.mount).map(PathBuf::from));
            }
        }
    }
    Ok(d.mount.map(PathBuf::from))
}

/// Schrijfbaar pad van de stick; koppelt en wacht zo nodig (Windows en Linux).
pub async fn stick_root(disk_id: &str) -> Result<PathBuf, String> {
    disks::ensure_mounted(disk_id, 20).await.map(PathBuf::from)
}

/// Welke catalogus-items staan al op de stick?
pub async fn installed(disk_id: &str) -> Result<Vec<String>, String> {
    let Some(root) = mount_of(disk_id).await? else { return Ok(vec![]) };
    let cat = catalog::load();
    catch_up(disk_id, &root, &cat).await;
    Ok(cat.items.iter().filter(|i| i.path_on(&root).exists()).map(|i| i.id.clone()).collect())
}

/// Haalt een item van de stick en werkt het menu bij.
pub async fn remove(disk_id: &str, item_id: &str) -> Result<(), String> {
    let root = stick_root(disk_id).await?;
    let cat = catalog::load();
    let item = cat.items.iter().find(|i| i.id == item_id).ok_or("Unknown item.")?;
    let file = item.path_on(&root);
    let part = file.with_extension("part");
    let _ = std::fs::remove_file(&part);
    // Bewaarbestand (persistentie) hoort bij dit systeem en gaat mee weg.
    let _ = std::fs::remove_file(crate::persist::file_of(&root, item));
    if file.exists() {
        std::fs::remove_file(&file).map_err(|e| format!("Could not delete {}: {e}", item.file))?;
    }
    if file.exists() {
        return Err(format!("{} is still on the stick.", item.file));
    }
    write_config(&root, &cat)
}

/// Verwijdert een eigen bestand of Windows-ISO (alleen namen uit /eigen of /Windows) en controleert dat het weg is.
pub async fn remove_own(disk_id: &str, name: &str) -> Result<(), String> {
    let root = stick_root(disk_id).await?;
    let cat = catalog::load();
    let file = catalog::own_files(&root, &cat).into_iter()
        .find(|p| p.file_name().map(|f| f.to_string_lossy() == name).unwrap_or(false))
        .ok_or("This file is not on the stick.")?;
    std::fs::remove_file(&file).map_err(|e| format!("Could not delete {name}: {e}"))?;
    if file.exists() { return Err(format!("{name} is still on the stick.")); }
    write_config(&root, &cat)
}

pub async fn persist_list(disk_id: &str) -> Result<Vec<crate::persist::PersistInfo>, String> {
    let Some(root) = mount_of(disk_id).await? else { return Ok(vec![]) };
    Ok(crate::persist::list(&root, &catalog::load()))
}

pub async fn persist_set(disk_id: &str, id: &str, gb: u32) -> Result<(), String> {
    let root = stick_root(disk_id).await?;
    let cat = catalog::load();
    let item = cat.items.iter().find(|i| i.id == id).cloned().ok_or("Unknown system.")?;
    let r2 = root.clone();
    tokio::task::spawn_blocking(move || crate::persist::set(&r2, &item, gb)).await.map_err(|e| e.to_string())??;
    write_config(&root, &cat)
}

/// Bestanden op de stick met hun versie. Oude versies blijven bekend zolang het bestand er staat,
/// zodat Flashr kan melden dat er een update is.
/// Een bekend bestand houdt zijn versie en controlegetal: die veranderen alleen bij het echt schrijven.
fn manifest_files(root: &Path, cat: &catalog::Catalog) -> Vec<FileEntry> {
    let mut out: Vec<FileEntry> = read_manifest_files(root)
        .into_iter()
        .filter(|e| entry_path(root, cat, &e.id, &e.file).exists())
        .collect();
    for i in &cat.items {
        if i.path_on(root).exists() && !out.iter().any(|e| e.file == i.file) {
            out.push(FileEntry { sha256: String::new(), added: 0, ..FileEntry::new(i) });
        }
    }
    out
}

/// Vastleggen welke uitgave er nu op de stick staat.
fn stamp_file(root: &Path, entry: FileEntry) {
    let p = root.join("flashr.json");
    let mut m: serde_json::Value = std::fs::read_to_string(&p).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| serde_json::json!({}));
    let mut files = read_manifest_files(root);
    files.retain(|e| e.file != entry.file);
    files.push(entry);
    m["files"] = serde_json::json!(files);
    let _ = std::fs::write(&p, serde_json::to_string_pretty(&m).unwrap_or_default());
}

fn entry_path(root: &Path, cat: &catalog::Catalog, id: &str, file: &str) -> PathBuf {
    match cat.items.iter().find(|i| i.id == id) {
        Some(i) => i.file_on(root, file),
        None => root.join(catalog::LEGACY_DIR).join(file),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct FileEntry {
    pub id: String,
    pub version: String,
    pub file: String,
    /// Controlegetal van het bestand op de stick; leeg = onbekend (sticks van voor 0.2.2).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sha256: String,
    /// Wanneer het op de stick kwam (seconden sinds 1970); 0 = onbekend.
    #[serde(default)]
    pub added: u64,
    /// De bestandscontrole vond een andere uitgave dan de nieuwste.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stale: bool,
}

impl FileEntry {
    fn new(i: &catalog::Item) -> Self {
        FileEntry { id: i.id.clone(), version: i.version.clone(), file: i.file.clone(), sha256: i.sha256.to_lowercase(), added: now(), stale: false }
    }
}

/// Controlegetal van een eigen bestand (ook Windows), vastgelegd bij het schrijven of bij de eerste controle.
/// Grootte en tijd erbij: is het bestand buiten Flashr om vervangen, dan geldt het controlegetal niet meer.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct OwnSum { file: String, sha256: String, size: u64, time: u64 }

impl OwnSum {
    fn of(p: &Path, sha256: String) -> Self {
        let m = std::fs::metadata(p).ok();
        let time = m.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
        OwnSum { file: p.file_name().unwrap_or_default().to_string_lossy().to_string(), sha256, size: m.map_or(0, |m| m.len()), time }
    }
    /// Hetzelfde bestand? Windows en Linux kunnen de tijd op een stick hele (halve) uren anders lezen.
    fn same(&self, now: &OwnSum) -> bool {
        let d = self.time.abs_diff(now.time) % 1800;
        self.size == now.size && (d <= 2 || d >= 1798)
    }
}

fn own_sums(root: &Path) -> Vec<OwnSum> {
    let Ok(text) = std::fs::read_to_string(root.join("flashr.json")) else { return vec![] };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else { return vec![] };
    serde_json::from_value(v["ownSums"].clone()).unwrap_or_default()
}

fn stamp_own(root: &Path, entry: OwnSum) {
    let p = root.join("flashr.json");
    let mut m: serde_json::Value = std::fs::read_to_string(&p).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| serde_json::json!({}));
    let mut list = own_sums(root);
    list.retain(|o| o.file != entry.file);
    list.push(entry);
    m["ownSums"] = serde_json::json!(list);
    let _ = std::fs::write(&p, serde_json::to_string_pretty(&m).unwrap_or_default());
}

/// Uitslag voor een eigen bestand. None = nog niet eerder vastgelegd (of vervangen), dus nog niets om mee te vergelijken.
fn judge_own(known: Option<&OwnSum>, now: &OwnSum) -> Option<bool> {
    if now.sha256.is_empty() { return Some(false); }
    known.filter(|k| k.same(now)).map(|k| k.sha256.eq_ignore_ascii_case(&now.sha256))
}

fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }

/// Systemen zonder versienummer krijgen soms elke dag een nieuwe uitgave: pas na zoveel seconden een update melden.
const ROLLING_WAIT: u64 = 14 * 24 * 3600;

/// Is het bestand op de stick ouder dan de catalogus, bij dezelfde bestandsnaam?
/// `latest` = controlegetal van nu, None = niet te bepalen.
fn same_name_outdated(e: &FileEntry, i: &catalog::Item, latest: Option<&str>, now: u64) -> bool {
    if e.stale || e.version != i.version { return true; }
    if e.sha256.is_empty() { return false; }
    match latest {
        Some(l) if !l.eq_ignore_ascii_case(&e.sha256) => i.fixed_sha() || now.saturating_sub(e.added) >= ROLLING_WAIT,
        _ => false,
    }
}

pub(crate) fn read_manifest_files(root: &Path) -> Vec<FileEntry> {
    let Ok(text) = std::fs::read_to_string(root.join("flashr.json")) else { return vec![] };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else { return vec![] };
    serde_json::from_value(v["files"].clone()).unwrap_or_default()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outdated { pub id: String, pub old_version: String, pub new_version: String }

/// Welke items staan in een oudere versie op de stick dan in de catalogus?
/// `online` = ook bij de makers kijken of er een nieuwe uitgave is van systemen zonder versienummer.
pub async fn outdated(disk_id: &str, online: bool) -> Result<Vec<Outdated>, String> {
    let Some(root) = mount_of(disk_id).await? else { return Ok(vec![]) };
    let cat = catalog::load();
    let mut out = vec![];
    let entries = read_manifest_files(&root);
    let t = now();
    // Alleen vragen stellen waar het antwoord iets uitmaakt, en alles tegelijk
    let ask = entries.iter().filter_map(|e| cat.items.iter().find(|i| i.id == e.id && i.file == e.file && !i.fixed_sha())
        .filter(|_| online && !e.sha256.is_empty() && t.saturating_sub(e.added) >= ROLLING_WAIT));
    let latest: std::collections::HashMap<String, String> = futures_util::future::join_all(ask.map(|i| async move { catalog::latest_sha(i).await.map(|s| (i.id.clone(), s)) }))
        .await.into_iter().flatten().collect();
    for e in entries {
        // Zelf opgehaalde ISO's (Windows, Kali Live) kan Flashr niet bijwerken
        if let Some(i) = cat.items.iter().find(|i| i.id == e.id && i.manual.is_none()) {
            let old = if i.file == e.file {
                let now_sha = if i.fixed_sha() { Some(i.sha256.as_str()) } else { latest.get(&i.id).map(String::as_str) };
                i.path_on(&root).exists() && same_name_outdated(&e, i, now_sha, t)
            } else { i.path_on(&root).with_file_name(&e.file).exists() };
            if old && !out.iter().any(|o: &Outdated| o.id == e.id) {
                out.push(Outdated { id: e.id, old_version: e.version, new_version: i.version.clone() });
            }
        }
    }
    Ok(out)
}

/// Na een update: oude versies van dit item van de stick halen.
pub async fn remove_old(disk_id: &str, item_id: &str) -> Result<(), String> {
    let root = stick_root(disk_id).await?;
    let cat = catalog::load();
    let current = cat.items.iter().find(|i| i.id == item_id).map(|i| i.file.clone()).unwrap_or_default();
    for e in read_manifest_files(&root) {
        if e.id == item_id && e.file != current {
            let _ = std::fs::remove_file(entry_path(&root, &cat, &e.id, &e.file));
        }
    }
    write_config(&root, &cat)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileCheck {
    pub name: String,
    pub ok: bool,
    /// Niet te beoordelen: een oudere uitgave, of de lijst van de maker was niet bereikbaar.
    pub unsure: bool,
    /// Eigen bestand dat nu voor het eerst is gelezen: het controlegetal is vastgelegd voor de volgende keer.
    pub first: bool,
}

/// Controleert alle catalogusbestanden op de stick opnieuw met hun SHA-256.
pub async fn verify(app: AppHandle, disk_id: &str) -> Result<Vec<FileCheck>, String> {
    CHECK_CANCEL.store(false, Ordering::Relaxed);
    let root = stick_root(disk_id).await?;
    let cat = catalog::load();
    let mut owned: Vec<catalog::Item> = cat.items.iter().filter(|i| i.manual.is_none() && i.path_on(&root).exists()).cloned().collect();
    let known = read_manifest_files(&root);
    let entry = |i: &catalog::Item| known.iter().find(|e| e.file == i.file);
    for it in owned.iter_mut() {
        // Controlegetal van het schrijven bekend: dan is de lijst van de maker niet nodig
        if entry(it).is_none_or(|e| e.sha256.is_empty()) { let _ = catalog::resolve_sha(it, false).await; }
    }
    let items: Vec<&catalog::Item> = owned.iter().collect();
    let mut out = vec![];
    use sha2::{Digest, Sha256};
    use tokio::io::AsyncReadExt;
    let own = catalog::own_files(&root, &cat);
    let total: u64 = items.iter().map(|i| i.path_on(&root)).chain(own.iter().cloned()).map(|p| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)).sum::<u64>().max(1);
    let mut done: u64 = 0;
    let mut last = std::time::Instant::now();
    // Leeg = niet te openen of niet helemaal te lezen
    let mut hash = async |path: &Path, name: &str| -> Result<String, String> {
        let mut h = Sha256::new();
        let Ok(mut f) = tokio::fs::File::open(path).await else { return Ok(String::new()) };
        let mut buf = vec![0u8; 4 << 20];
        loop {
            cancelled()?;
            let Ok(n) = f.read(&mut buf).await else { return Ok(String::new()) };
            if n == 0 { return Ok(hex::encode(h.finalize())); }
            h.update(&buf[..n]);
            done += n as u64;
            if last.elapsed().as_millis() > 400 {
                last = std::time::Instant::now();
                let _ = app.emit("check-progress", serde_json::json!({ "step": "files", "progress": done as f64 / total as f64, "message": name, "done": done, "total": total }));
            }
        }
    };
    for i in &items {
        let got = hash(&i.path_on(&root), &i.name).await?;
        let e = entry(i).cloned().unwrap_or(FileEntry { sha256: String::new(), added: 0, ..FileEntry::new(i) });
        let name = format!("{} {}", i.name, e.version);
        let (ok, unsure) = judge(&e, i, cat.items.iter().any(|c| c.id == i.id && c.fixed_sha()), &got);
        if ok && e.sha256.is_empty() { stamp_file(&root, FileEntry { version: i.version.clone(), sha256: got, stale: false, ..e }); }
        // Andere uitgave dan de nieuwste: vanaf nu als update aanbieden
        else if unsure && !i.sha256.is_empty() && !e.stale { stamp_file(&root, FileEntry { stale: true, ..e }); }
        out.push(FileCheck { name, ok, unsure, first: false });
    }
    // Windows en eigen bestanden: vergelijken met wat er bij het schrijven op de stick kwam
    let sums = own_sums(&root);
    for p in &own {
        let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
        let now = OwnSum::of(p, hash(p, &name).await?);
        let res = judge_own(sums.iter().find(|o| o.file == name), &now);
        if res.is_none() { stamp_own(&root, now); }
        out.push(FileCheck { name, ok: res == Some(true), unsure: false, first: res.is_none() });
    }
    Ok(out)
}

/// Uitslag van de bestandscontrole: (goed, niet te beoordelen). `fixed` = vast controlegetal in de catalogus.
fn judge(e: &FileEntry, i: &catalog::Item, fixed: bool, got: &str) -> (bool, bool) {
    if got.is_empty() { return (false, false); }
    if !e.sha256.is_empty() { return (got.eq_ignore_ascii_case(&e.sha256), false); }
    if got.eq_ignore_ascii_case(&i.sha256) { return (true, false); }
    (false, i.sha256.is_empty() || !fixed || e.version != i.version)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeedResult { pub write_mbps: f64, pub read_mbps: f64, pub data_ok: bool }

/// Snelheids- en schrijftest: schrijft 256 MB testdata, leest die terug en vergelijkt.
pub async fn speed_test(app: AppHandle, disk_id: &str) -> Result<SpeedResult, String> {
    use sha2::{Digest, Sha256};
    use tokio::io::AsyncWriteExt;
    // Meteen aan het begin: wie tijdens het openen van de stick al annuleert, wordt ook gehoord
    CHECK_CANCEL.store(false, Ordering::Relaxed);
    let root = stick_root(disk_id).await?;
    let path = root.join("flashr-speedtest.tmp");
    const MB: usize = 1 << 20;
    const TOTAL: usize = 256;
    let mut block = vec![0u8; 4 * MB];
    let mut seed: u32 = 0x9E37_79B9;
    for b in block.iter_mut() { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; *b = seed as u8; }
    let mut h = Sha256::new();
    let t = std::time::Instant::now();
    {
        let mut f = tokio::fs::File::create(&path).await.map_err(|e| e.to_string())?;
        for i in 0..TOTAL / 4 {
            if CHECK_CANCEL.load(Ordering::Relaxed) { drop(f); let _ = tokio::fs::remove_file(&path).await; return Err("cancelled".into()); }
            if i % 4 == 0 { let _ = app.emit("check-progress", serde_json::json!({ "step": "speed", "progress": i as f64 / (TOTAL / 2) as f64 })); }
            block[0] = i as u8;
            h.update(&block);
            f.write_all(&block).await.map_err(|e| format!("Write failed: {e}"))?;
        }
        f.sync_all().await.map_err(|e| e.to_string())?;
    }
    let write = TOTAL as f64 / t.elapsed().as_secs_f64();
    let expect = h.finalize();
    // Teruglezen buiten de cache om, anders meet je het RAM-geheugen en niet de stick
    let t = std::time::Instant::now();
    let p2 = path.clone(); let app2 = app.clone();
    let got_hash = tauri::async_runtime::spawn_blocking(move || -> Result<Vec<u8>, String> {
        let mut h = Sha256::new();
        let mut f = crate::health::open_direct(&p2).map_err(|e| e.to_string())?;
        let mut buf = crate::health::Aligned::new(4 * MB);
        let mut got = 0usize;
        loop {
            let n = crate::health::read_full(&mut f, buf.buf()).map_err(|e| e.to_string())?;
            if n == 0 { break; }
            h.update(&buf.buf()[..n]);
            got += n;
            if got % (16 * MB) == 0 { let _ = app2.emit("check-progress", serde_json::json!({ "step": "speed", "progress": 0.5 + got as f64 / (2 * TOTAL * MB) as f64 })); }
        }
        Ok(h.finalize().to_vec())
    }).await.map_err(|e| e.to_string())??;
    let read = TOTAL as f64 / t.elapsed().as_secs_f64();
    let _ = tokio::fs::remove_file(&path).await;
    Ok(SpeedResult { write_mbps: write, read_mbps: read, data_ok: got_hash.as_slice() == expect.as_slice() })
}

/// Waar de offline bibliotheek staat. Standaard in de app-map; de gebruiker kan een eigen map
/// kiezen (ook een map die door OneDrive, Dropbox of Google Drive wordt gesynchroniseerd).
/// Later kan hier een echte cloud-koppeling achter komen ("storage provider").
pub fn library_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let d = settings(app)["libraryDir"].as_str().map(PathBuf::from)
        .unwrap_or(data_dir(app)?.join("library"));
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    Ok(d)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryFile { pub id: Option<String>, pub file: String, pub path: String, pub size_bytes: u64 }

/// Welke Windows is dit? Microsoft noemt de bestanden bv. Win11_26H2_Dutch_x64.iso of Windows11_Client_x64_en-us_26300.9457.iso.
pub(crate) fn windows_id(file: &str) -> Option<&'static str> {
    let n = file.to_lowercase();
    if !n.ends_with(".iso") { return None; }
    let n = n.strip_prefix("windows").map(|r| format!("win{}", r.trim_start_matches([' ', '_', '-']))).unwrap_or(n);
    [("win11", "win11"), ("win10", "win10"), ("win8.1", "win81"), ("win81", "win81"), ("win7", "win7")]
        .into_iter().find(|(p, _)| n.starts_with(p)).map(|(_, id)| id)
}

/// Staat deze Windows-ISO al compleet (met controlegetal) in de offline map?
pub(crate) fn windows_in_library(app: &AppHandle, file: &str) -> Option<PathBuf> {
    let p = library_dir(app).ok()?.join(file);
    let whole = std::fs::read_to_string(crate::util::sidecar(&p)).map(|h| h.trim().len() == 64).unwrap_or(false);
    (whole && p.is_file()).then_some(p)
}

/// Eigen Windows-ISO (7 en 8.1 biedt Microsoft niet meer aan) naar de offline map kopiëren en nalezen.
pub async fn library_add(app: &AppHandle, product: &str, path: &str, on_p: impl FnMut(u64, u64)) -> Result<(), String> {
    let prefix = match product { "win7" => "Win7", "win81" => "Win8.1", _ => return Err("Unknown choice.".into()) };
    let src = Path::new(path);
    let name = src.file_name().unwrap_or_default().to_string_lossy().to_string();
    if !name.to_lowercase().ends_with(".iso") { return Err("Please choose an ISO file.".into()); }
    let file = if windows_id(&name) == Some(product) { name } else { format!("{prefix}_{name}") };
    if windows_in_library(app, &file).is_some() { return Ok(()); }
    let dir = library_dir(app)?;
    let (to, part) = (dir.join(&file), dir.join(format!("{file}.part")));
    if src == to {
        let sum = crate::util::sha256_file(&to).await?;
        return std::fs::write(crate::util::sidecar(&to), sum).map_err(|e| e.to_string());
    }
    crate::util::ensure_room(&dir, std::fs::metadata(src).map_err(|e| e.to_string())?.len()).await?;
    let res = async {
        let sum = crate::util::copy_hashed(src, &part, on_p).await?;
        if crate::util::sha256_file(&part).await? != sum { return Err(format!("{file} was damaged while copying. Please try again.")); }
        std::fs::rename(&part, &to).map_err(|e| e.to_string())?;
        std::fs::write(crate::util::sidecar(&to), sum).map_err(|e| e.to_string())
    }.await;
    if res.is_err() { let _ = std::fs::remove_file(&part); }
    res
}

/// Vooruit downloaden naar de offline map (zonder stick). Controleert elke download met de officiële checksum.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Prefetched {
    pub dir: String,
    pub windows: Vec<String>,
    pub skipped: Vec<String>,
    pub failed: Vec<LeftOut>,
}

/// Niet gedownload, met de reden: "failed" (afgekeurd of verdwenen), "offline" of "leftout" (zelf geannuleerd).
#[derive(Serialize)]
pub struct LeftOut { pub id: String, pub reason: &'static str }

/// Voortgang van één download doorgeven aan het scherm, hooguit drie keer per seconde.
struct Line<F> { size: u64, show: F, state: std::sync::Mutex<(u64, Option<std::time::Instant>, bool)> }
impl<F: Fn(u64, &str)> Line<F> {
    fn new(size: u64, show: F) -> Self { Line { size, show, state: Default::default() } }
    fn at(&self, d: u64) {
        let mut s = self.state.lock().unwrap();
        s.0 = d.min(self.size);
        // Zolang de verbinding weg is, blijft die melding staan
        if s.2 || s.1.is_some_and(|l| l.elapsed().as_millis() < 300) { return; }
        s.1 = Some(std::time::Instant::now());
        (self.show)(s.0, "");
    }
    fn note(&self, n: &str) {
        let mut s = self.state.lock().unwrap();
        s.2 = n == crate::util::WAITING;
        (self.show)(s.0, n);
    }
}

fn multi_dir(app: &AppHandle) -> Result<PathBuf, String> { Ok(cache_dir(app)?.join("multi")) }

/// Meerdere sticks: alles één keer downloaden en controleren (offline modus: in de bibliotheek,
/// anders in een tijdelijke map), daarna schrijft elke stick tegelijk vanaf de pc.
pub async fn prefetch(app: AppHandle, ids: Vec<String>, windows: Vec<WinPick>, keep: bool) -> Result<Prefetched, String> {
    let cat = catalog::load();
    let dir = if keep { library_dir(&app)? } else { multi_dir(&app)? };
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let emit = |p: f64, msg: String, done: u64, total: u64| { let _ = app.emit("prefetch-progress", serde_json::json!({ "progress": p.clamp(0.0, 1.0), "message": msg, "done": done, "total": total })); };
    // Motor alvast in de cache, zodat de sticks hem niet tegelijk ophalen
    emit(0.0, "Fetching Flashr Core".into(), 0, 0);
    { let _one = ENGINE_LOCK.lock().await; engine::ensure(&cat.engine, &cache_dir(&app)?, |_, _| {}).await?; }
    let mut items = vec![]; let mut skipped = vec![];
    for mut it in cat.items.iter().filter(|i| ids.contains(&i.id) && i.manual.is_none()).cloned() {
        match resolve_offline(&app, &mut it).await {
            Ok(()) => items.push(it),
            Err(e) if e.starts_with(catalog::SOURCE_DOWN) => skipped.push(it.name.clone()),
            Err(e) => return Err(e),
        }
    }
    let win_guess: u64 = 7_000_000_000 * windows.len() as u64;
    let need: u64 = items.iter().filter(|i| !dir.join(&i.file).is_file()).map(|i| i.size_bytes).sum::<u64>() + win_guess;
    crate::util::ensure_room(&dir, need).await?;
    let total: u64 = items.iter().map(|i| i.size_bytes).sum::<u64>() + win_guess;
    let mut before = 0u64;
    let mut win_paths = vec![];
    let mut failed: Vec<LeftOut> = vec![];
    let mut why = String::new();
    // Offline modus aan: Windows blijft in de offline map, anders tijdelijke map
    let win_dir = if keep { dir.clone() } else { multi_dir(&app)?.join("win") };
    let job = crate::job::current();
    let jobs = windows.len() + items.len();
    enum Todo<'a> { Win(&'a WinPick), Item(&'a catalog::Item, usize) }
    // Viel de verbinding te lang weg? Dan aan het einde nog één keer, verder waar hij gebleven was.
    let mut todo: std::collections::VecDeque<(Todo, bool)> = windows.iter().map(Todo::Win).chain(items.iter().enumerate().map(|(n, i)| Todo::Item(i, n + 1))).map(|t| (t, false)).collect();
    while let Some((it, again)) = todo.pop_front() {
        let (id, size, label) = match &it {
            Todo::Win(w) => (&w.product, 7_000_000_000, format!("{} · Microsoft → PC", w.label)),
            Todo::Item(i, n) => (&i.id, i.size_bytes, format!("{} {} ({n} of {})", i.name, i.version, items.len())),
        };
        let line = Line::new(size, |at, m| emit((before + at) as f64 / total.max(1) as f64, if m.is_empty() { label.clone() } else { m.into() }, before + at, total));
        let (on_p, note) = (|d, _| line.at(d), |n: String| line.note(&n));
        let res = async {
            job.start(id)?;
            match &it {
                Todo::Win(w) => win_paths.push(crate::windl::download_with(&app, "", &w.product, &w.session, &w.sku, Some(&win_dir), on_p, note).await?),
                Todo::Item(it, _) => {
                    // Al goed in de offline map: niet opnieuw downloaden
                    if keep && library_has(&dir, it, note).await { return Ok(()); }
                    crate::util::download_item(it, &dir.join(&it.file), on_p, note).await?;
                    if keep { let _ = std::fs::write(dir.join(format!("{}.sha256", it.file)), &it.sha256); }
                }
            }
            Ok::<(), String>(())
        }.await;
        match res {
            Err(e) if !again && !todo.is_empty() && crate::util::is_net(&e) => { todo.push_back((it, true)); continue; }
            Err(e) if !crate::util::stops_all(&e) => { failed.push(LeftOut { id: id.clone(), reason: reason(&e) }); if why.is_empty() || why == crate::job::SKIPPED { why = e; } }
            r => r?,
        }
        before += size;
    }
    if !failed.is_empty() && failed.len() == jobs { return Err(if why == crate::job::SKIPPED { crate::job::STOPPED.into() } else { why }); }
    emit(1.0, "Downloaded and checked".into(), total, total);
    Ok(Prefetched { dir: dir.to_string_lossy().to_string(), windows: win_paths, skipped, failed })
}

/// Tijdelijke downloads van meerdere sticks weghalen (de bibliotheek blijft).
pub fn prefetch_clean(app: &AppHandle) -> Result<(), String> {
    let d = multi_dir(app)?;
    if d.exists() { std::fs::remove_dir_all(&d).map_err(|e| e.to_string())?; }
    Ok(())
}

pub async fn library_fetch(app: AppHandle, ids: Vec<String>) -> Result<(), String> {
    let cat = catalog::load();
    let dir = library_dir(&app)?;
    let mut failed: Vec<String> = vec![];
    let mut items: Vec<catalog::Item> = vec![];
    for mut it in cat.items.iter().filter(|i| ids.contains(&i.id) && i.manual.is_none()).cloned() {
        match resolve_offline(&app, &mut it).await {
            Ok(()) => items.push(it),
            Err(e) if e.starts_with(catalog::SOURCE_DOWN) => failed.push(e),
            Err(e) => return Err(e),
        }
    }
    let total: u64 = items.iter().map(|i| i.size_bytes).sum::<u64>().max(1);
    // Ruimtecheck vooraf (bestanden die er al staan tellen niet mee)
    let need: u64 = items.iter().filter(|i| !dir.join(&i.file).is_file()).map(|i| i.size_bytes).sum();
    crate::util::ensure_room(&dir, need).await?;
    let job = crate::job::current();
    let mut before = 0u64;
    let mut left_out = 0;
    // Viel de verbinding te lang weg? Dan aan het einde nog één keer, verder waar hij gebleven was.
    let mut todo: std::collections::VecDeque<(&catalog::Item, bool)> = items.iter().map(|i| (i, false)).collect();
    while let Some((it, again)) = todo.pop_front() {
        let line = Line::new(it.size_bytes, |at, m| { let _ = app.emit("lib-progress", serde_json::json!({ "progress": (before + at) as f64 / total as f64, "message": if m.is_empty() { &it.name } else { m } })); });
        let note = |n: String| line.note(&n);
        let res = async {
            job.start(&it.id)?;
            // Al (goed) in de offline map: overslaan
            if library_has(&dir, it, note).await { return Ok(()); }
            crate::util::download_item(it, &dir.join(&it.file), |d, _| line.at(d), note).await?;
            // Checksum ernaast bewaren, zodat de controle later ook zonder internet werkt
            let _ = std::fs::write(dir.join(format!("{}.sha256", it.file)), &it.sha256);
            Ok::<(), String>(())
        }.await;
        match res {
            Err(e) if !again && !todo.is_empty() && crate::util::is_net(&e) => { todo.push_back((it, true)); continue; }
            Err(e) if e == crate::job::SKIPPED => left_out += 1,
            Err(e) if !crate::util::stops_all(&e) => failed.push(format!("{}: {e}", it.name)),
            r => r?,
        }
        before += it.size_bytes;
    }
    if left_out > 0 && left_out == items.len() { return Err(crate::job::STOPPED.into()); }
    if failed.is_empty() { Ok(()) } else { Err(failed.join(" ")) }
}

/// Staat dit item al compleet en goed in de offline map? Met controlegetal ernaast = meteen ja.
/// Zonder (of verouderd) controlegetal: één keer controleren; beschadigd = weghalen en melden.
pub(crate) async fn library_has(dir: &Path, it: &catalog::Item, mut note: impl FnMut(String)) -> bool {
    let p = dir.join(&it.file);
    if it.sha256.is_empty() || !p.is_file() { return false; }
    let side = dir.join(format!("{}.sha256", it.file));
    if std::fs::read_to_string(&side).map(|h| h.trim().eq_ignore_ascii_case(&it.sha256)).unwrap_or(false) { return true; }
    note(format!("{} · checking the copy in the offline folder", it.name));
    match crate::util::sha256_file(&p).await {
        Ok(h) if h.eq_ignore_ascii_case(&it.sha256) => { let _ = std::fs::write(&side, &it.sha256); true }
        Ok(_) => {
            note(format!("{} in the offline folder is damaged · downloading it again", it.name));
            let _ = std::fs::remove_file(&p); let _ = std::fs::remove_file(&side);
            false
        }
        Err(_) => false,
    }
}

/// Checksum van een item: vast, uit de officiële lijst, of (offline) uit de map naast de download.
pub(crate) async fn resolve_offline(app: &AppHandle, it: &mut catalog::Item) -> Result<(), String> {
    let side = library_dir(app)?.join(format!("{}.sha256", it.file));
    // Al in de offline map: dan niet lang op de lijst wachten, het controlegetal staat ernaast
    match catalog::resolve_sha(it, !side.exists()).await {
        Ok(()) => Ok(()),
        Err(e) => {
            match std::fs::read_to_string(side) {
                Ok(h) if h.trim().len() == 64 => { it.sha256 = h.trim().to_lowercase(); Ok(()) }
                _ => Err(e),
            }
        }
    }
}

/// Wat staat er in de offline bibliotheek op deze pc?
pub fn library(app: &AppHandle) -> Result<Vec<LibraryFile>, String> {
    let cat = catalog::load();
    let dir = library_dir(app)?;
    let mut out = vec![];
    for e in std::fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten() {
        let file = e.file_name().to_string_lossy().to_string();
        if file.ends_with(".part") || file.ends_with("sha256") { continue; }
        let size_bytes = e.metadata().map(|m| m.len()).unwrap_or(0);
        let id = cat.items.iter().find(|i| i.file == file).map(|i| i.id.clone()).or_else(|| windows_id(&file).map(String::from));
        out.push(LibraryFile { id, path: e.path().to_string_lossy().to_string(), file, size_bytes });
    }
    Ok(out)
}

pub fn library_remove(app: &AppHandle, file: &str) -> Result<(), String> {
    if file.contains(['/', '\\']) || file.contains("..") { return Err("Invalid file name.".into()); }
    let _ = std::fs::remove_file(library_dir(app)?.join(format!("{file}.sha256")));
    let _ = std::fs::remove_file(crate::util::sidecar(&library_dir(app)?.join(file)));
    std::fs::remove_file(library_dir(app)?.join(file)).map_err(|e| e.to_string())
}

/// Optioneel wachtwoord voor het bootmenu (Ventoy-plugin "password"). None = wachtwoord weghalen.
pub async fn set_password(disk_id: &str, password: Option<String>) -> Result<(), String> {
    use md5::{Digest, Md5};
    let root = stick_root(disk_id).await?;
    let path = root.join("ventoy").join("ventoy.json");
    let mut v: serde_json::Value = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| serde_json::json!({}));
    match password.filter(|p| !p.is_empty()) {
        Some(p) => { v["password"] = serde_json::json!({ "bootpwd": format!("md5#{}", hex::encode(Md5::digest(p.as_bytes()))) }); }
        None => { if let Some(o) = v.as_object_mut() { o.remove("password"); } }
    }
    std::fs::write(&path, serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

/// Klopt het ingevoerde wachtwoord met het bootwachtwoord op de stick? (zelfde md5 als Ventoy)
pub async fn check_password(disk_id: &str, password: &str) -> Result<bool, String> {
    use md5::{Digest, Md5};
    let Some(root) = mount_of(disk_id).await? else { return Ok(false) };
    let v: serde_json::Value = std::fs::read_to_string(root.join("ventoy").join("ventoy.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    match v.pointer("/password/bootpwd").and_then(|x| x.as_str()) {
        None => Ok(true),
        Some(stored) => Ok(stored.eq_ignore_ascii_case(&format!("md5#{}", hex::encode(Md5::digest(password.as_bytes()))))),
    }
}

pub async fn has_password(disk_id: &str) -> Result<bool, String> {
    let Some(root) = mount_of(disk_id).await? else { return Ok(false) };
    let v: serde_json::Value = std::fs::read_to_string(root.join("ventoy").join("ventoy.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    Ok(v.get("password").is_some())
}

fn settings_path(app: &AppHandle) -> Result<PathBuf, String> {
    let d = data_dir(app)?;
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    Ok(d.join("settings.json"))
}

fn settings(app: &AppHandle) -> serde_json::Value {
    settings_path(app).ok().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| serde_json::json!({}))
}

/// Bij het opstarten zelf op updates controleren? Standaard aan; uit te zetten in Over Flashr.
pub fn auto_update(app: &AppHandle) -> bool { settings(app)["autoUpdate"].as_bool().unwrap_or(true) }

pub fn set_auto_update(app: &AppHandle, on: bool) -> Result<(), String> {
    let mut s = settings(app);
    s["autoUpdate"] = serde_json::json!(on);
    std::fs::write(settings_path(app)?, serde_json::to_string_pretty(&s).unwrap()).map_err(|e| e.to_string())
}

pub fn library_location(app: &AppHandle) -> Result<String, String> {
    Ok(library_dir(app)?.to_string_lossy().to_string())
}

/// Nieuwe plek voor de bibliotheek. None = terug naar de standaardmap.
pub fn set_library_location(app: &AppHandle, dir: Option<String>) -> Result<String, String> {
    let mut s = settings(app);
    match dir {
        Some(d) => {
            let p = PathBuf::from(&d);
            std::fs::create_dir_all(&p).map_err(|e| format!("Could not use this folder: {e}"))?;
            let probe = p.join(".flashr-write-test");
            std::fs::write(&probe, b"ok").map_err(|e| format!("Flashr cannot write to this folder: {e}"))?;
            let _ = std::fs::remove_file(probe);
            s["libraryDir"] = serde_json::json!(d);
        }
        None => { if let Some(o) = s.as_object_mut() { o.remove("libraryDir"); } }
    }
    std::fs::write(settings_path(app)?, serde_json::to_string_pretty(&s).unwrap()).map_err(|e| e.to_string())?;
    library_location(app)
}

/// Gegevensmap: naast de exe in portable modus, anders de gewone app-map.
pub(crate) fn data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    match crate::portable::dir() {
        Some(d) => Ok(d),
        None => app.path().app_data_dir().map_err(|e| e.to_string()),
    }
}

/// Map waar Flashr de motor (Ventoy) en tijdelijke bestanden bewaart (portable op een USB-stick: op de pc).
pub fn cache_dir(app: &AppHandle) -> Result<PathBuf, String> {
    match crate::portable::cache_dir() {
        Some(d) => Ok(d),
        None => app.path().app_cache_dir().map_err(|e| e.to_string()),
    }
}



/// Netwerkserver op de stick: aan of uit, met versie.
pub async fn netserver_status(disk_id: &str) -> Result<crate::netserver::NetStatus, String> {
    let root = mount_of(disk_id).await?;
    Ok(crate::netserver::status(root.as_deref()))
}

/// Netwerkserver aanzetten (eerst downloaden en controleren op de pc, dan naar de stick en teruglezen)
/// of uitzetten (bestand weg). Daarna het bootmenu bijwerken.
pub async fn netserver_set(app: AppHandle, disk_id: &str, on: bool) -> Result<(), String> {
    let _busy = BusyGuard::take(disk_id)?;
    let root = stick_root(disk_id).await?;
    let cat = catalog::load();
    let dest = root.join(crate::netserver::FILE);
    if !on {
        for f in [dest.clone(), root.join(crate::netserver::OFF_FILE)] {
            if f.exists() { std::fs::remove_file(&f).map_err(|e| format!("Could not delete the FlashrNet server: {e}"))?; }
        }
        return write_config(&root, &cat);
    }
    netserver_put(&app, &root, &cat).await
}

/// FlashrNet op een al ingestelde stick aan/uit: alleen hernoemen, het bootmenu toont hem dan wel of niet.
pub async fn netserver_toggle(disk_id: &str, on: bool) -> Result<(), String> {
    let _busy = BusyGuard::take(disk_id)?;
    let root = stick_root(disk_id).await?;
    let (a, b) = (root.join(crate::netserver::FILE), root.join(crate::netserver::OFF_FILE));
    let (from, to) = if on { (b, a) } else { (a, b) };
    if from.exists() { std::fs::rename(&from, &to).map_err(|e| format!("Could not change the FlashrNet server: {e}"))?; }
    else if !to.exists() { return Err("This stick is not set up for FlashrNet yet.".into()); }
    write_config(&root, &catalog::load())
}

async fn netserver_put(app: &AppHandle, root: &Path, cat: &catalog::Catalog) -> Result<(), String> {
    let dest = root.join(crate::netserver::FILE);
    let n = catalog::netserver().ok_or("The FlashrNet server is not available in this version.")?;
    let cache = cache_dir(&app)?.join("netserver");
    let src = cache.join(&n.file);
    crate::util::ensure_room(&cache, 60 << 20).await?;
    let a2 = app.clone();
    crate::util::download_verified(&n.url, &n.sha256, &src, move |d, t| {
        let _ = a2.emit("netserver-progress", serde_json::json!({ "step": "download", "done": d, "total": t }));
    }).await?;
    let a3 = app.clone();
    let tmp = root.join(format!("{}.part", crate::netserver::FILE));
    let got = crate::util::copy_hashed(&src, &tmp, move |d, t| {
        let _ = a3.emit("netserver-progress", serde_json::json!({ "step": "copy", "done": d, "total": t }));
    }).await?;
    let back = crate::health::sha256_direct(&tmp, |_| {}).await?;
    if !got.eq_ignore_ascii_case(&n.sha256) || !back.eq_ignore_ascii_case(&n.sha256) {
        let _ = std::fs::remove_file(&tmp);
        return Err("The FlashrNet server did not read back correctly from the stick. Try again.".into());
    }
    if dest.exists() { let _ = std::fs::remove_file(&dest); }
    let _ = std::fs::remove_file(root.join(crate::netserver::OFF_FILE));
    std::fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
    write_config(root, cat)?;
    let p = root.join("flashr.json");
    let mut m: serde_json::Value = std::fs::read_to_string(&p).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| serde_json::json!({}));
    m["netserver"] = serde_json::json!(n.version);
    m["netserverSha"] = serde_json::json!(n.sha256.to_lowercase());
    std::fs::write(&p, serde_json::to_string_pretty(&m).unwrap_or_default()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod update_tests {
    use super::*;

    fn item(id: &str) -> catalog::Item { catalog::load().items.into_iter().find(|i| i.id == id).unwrap() }
    fn put(root: &Path, i: &catalog::Item) { let p = i.path_on(root); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, b"x").unwrap(); }
    const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    #[tokio::test]
    async fn settles_only_when_complete() {
        let d = std::env::temp_dir().join(format!("flashr-settle-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (src, dest) = (d.join("pc.iso"), d.join("stick.iso"));
        std::fs::write(&src, b"12345678").unwrap();
        std::fs::write(&dest, b"12345678").unwrap();
        assert!(settle(&src, &dest).await.is_ok() && dest.exists());
        // Afgekapt op de stick: weg ermee, en de kopie op de pc blijft
        std::fs::write(&dest, b"1234").unwrap();
        assert!(settle(&src, &dest).await.unwrap_err().starts_with("Write failed") && !dest.exists() && src.exists());
        assert!(settle(&src, &dest).await.is_err(), "niets op de stick");
        // Lukt het kopiëren, dan is er één poging; een kapotte bron geeft na drie keer een nette melding
        let mut seen = vec![];
        copy_whole(&src, &dest, "x", |_, m| seen.push(m)).await.unwrap();
        assert!(dest.exists() && !seen.iter().any(|m| m.contains("attempt")));
        seen.clear();
        std::fs::remove_file(&dest).unwrap();
        std::fs::create_dir(&dest).unwrap();
        let e = copy_whole(&src, &dest, "x", |_, m| seen.push(m)).await.unwrap_err();
        assert!(e.starts_with(MISCOPIED) && reason(&e) == "miscopied" && !crate::util::stops_all(&e));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn same_name() {
        let (arch, boot) = (item("arch"), item("bootrepair"));
        let e = FileEntry { sha256: A.into(), added: 1000, ..FileEntry::new(&arch) };
        let later = 1000 + ROLLING_WAIT;
        assert!(same_name_outdated(&e, &arch, Some(B), later));
        assert!(!same_name_outdated(&e, &arch, Some(B), later - 1));
        assert!(!same_name_outdated(&e, &arch, Some(A), later));
        assert!(!same_name_outdated(&e, &arch, None, later));
        let e = FileEntry { sha256: A.into(), added: 1000, ..FileEntry::new(&boot) };
        assert!(same_name_outdated(&e, &boot, Some(&boot.sha256), 1000));
        assert!(!same_name_outdated(&FileEntry::new(&boot), &boot, Some(&boot.sha256), 1000));
        assert!(same_name_outdated(&FileEntry { version: "old".into(), sha256: String::new(), ..e }, &boot, None, 0));
    }

    #[test]
    fn check_result() {
        let mut arch = item("arch");
        let e = FileEntry { sha256: String::new(), ..FileEntry::new(&arch) };
        assert_eq!(judge(&e, &arch, false, A), (false, true));
        arch.sha256 = B.into();
        assert_eq!(judge(&e, &arch, false, A), (false, true));
        assert_eq!(judge(&e, &arch, false, B), (true, false));
        assert_eq!(judge(&FileEntry { sha256: A.into(), ..e.clone() }, &arch, false, A), (true, false));
        assert_eq!(judge(&FileEntry { sha256: A.into(), ..e }, &arch, false, B), (false, false));
        let boot = item("bootrepair");
        assert_eq!(judge(&FileEntry { sha256: String::new(), ..FileEntry::new(&boot) }, &boot, true, A), (false, false));
    }

    /// Een oude stick houdt zijn versie, ook als het menu opnieuw geschreven wordt; pas na het schrijven verandert die.
    #[test]
    fn manifest_keeps_version() {
        let root = std::env::temp_dir().join(format!("flashr-manifest-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let (cat, boot) = (catalog::load(), item("bootrepair"));
        put(&root, &boot);
        let old = serde_json::json!({ "style": "dark", "files": [{ "id": boot.id, "version": "old", "file": boot.file }] });
        std::fs::write(root.join("flashr.json"), old.to_string()).unwrap();
        write_config(&root, &cat).unwrap();
        let f = read_manifest_files(&root);
        assert_eq!((f.len(), f[0].version.as_str(), f[0].sha256.as_str()), (1, "old", ""));
        stamp_file(&root, FileEntry::new(&boot));
        write_config(&root, &cat).unwrap();
        let f = read_manifest_files(&root);
        assert_eq!((f.len(), &f[0].version, &f[0].sha256), (1, &boot.version, &boot.sha256));
        assert_eq!(stick_style(&root), "dark");
        std::fs::remove_file(boot.path_on(&root)).unwrap();
        write_config(&root, &cat).unwrap();
        assert!(read_manifest_files(&root).is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn skip_only_bad_files() {
        use crate::util::{is_net, stops_all};
        for (e, all, net) in [
            ("Verification failed for x", false, false),
            ("Download failed: HTTP status client error (404 Not Found) for url (https://x)", false, false),
            ("Download failed: HTTP status server error (503 Service Unavailable) for url (https://x)", false, true),
            ("Connection lost: x", false, true),
            (crate::job::SKIPPED, false, false),
            (crate::job::STOPPED, true, false),
            ("Not enough space on this PC", true, false),
        ] { assert_eq!((stops_all(e), is_net(e)), (all, net), "{e}"); }
    }

    #[test]
    fn own_files_are_judged() {
        let a = OwnSum { file: "Win11.iso".into(), sha256: A.into(), size: 5, time: 10_000 };
        let read = |sha: &str, size, time| OwnSum { sha256: sha.into(), size, time, ..a.clone() };
        assert_eq!(judge_own(None, &a), None);
        assert_eq!(judge_own(Some(&a), &read(A, 5, 10_000 + 7201)), Some(true));
        assert_eq!(judge_own(Some(&a), &read(B, 5, 10_000)), Some(false));
        assert_eq!(judge_own(Some(&a), &read(B, 6, 10_000)), None, "vervangen");
        assert_eq!(judge_own(Some(&a), &read("", 5, 10_000)), Some(false), "onleesbaar");
    }
}

#[cfg(test)]
mod library_tests {
    #[test]
    fn knows_windows_by_file_name() {
        for (f, id) in [("Win11_26H2_Dutch_x64.iso", Some("win11")), ("Windows11_Client_x64_en-us_26300_9457.iso", Some("win11")), ("win10_22H2.ISO", Some("win10")), ("Win8.1_en.iso", Some("win81")), ("Win7_x.iso", Some("win7")), ("Win7_x.iso.part", None), ("debian.iso", None),
            ("Windows11_Client_x64_en-us_26300.9457.iso", Some("win11")), ("Windows 10 22H2.iso", Some("win10")), ("Windows Server 2025.iso", None)] {
            assert_eq!(super::windows_id(f), id, "{f}");
        }
    }

    #[test]
    fn every_skin_is_complete() {
        use crate::builder::*;
        assert_eq!(SKINS.dirs().count(), 20);
        for d in SKINS.dirs() {
            let id = d.path().to_str().unwrap();
            let root = std::env::temp_dir().join(format!("flashr-skin-{id}-{}", std::process::id()));
            std::fs::create_dir_all(&root).unwrap();
            set_style(&root, id);
            assert_eq!(stick_style(&root), id);
            let m: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(root.join("flashr.json")).unwrap()).unwrap();
            assert!(m["style"] == "light" || m["style"] == "dark", "{id}");
            write_theme(&root).unwrap();
            let t = root.join("ventoy/theme/flashr");
            let png = std::fs::read(t.join("background.png")).unwrap();
            assert_eq!(png, look(id).background(false).unwrap().unwrap(), "{id}");
            let img = image::load_from_memory(&look(id).background(true).unwrap().unwrap()).unwrap();
            assert_eq!((img.width(), img.height()), (1920, 1080), "{id}");
            // GRUB hangt op een ontbrekend bestand als het thema over het netwerk komt
            for part in ["nw", "n", "ne", "w", "c", "e", "sw", "s", "se"] { assert!(t.join(format!("select_{part}.png")).exists(), "{id} {part}"); }
            assert!(t.join("icons/netserver.png").exists());
            let text = image::load_from_memory(&std::fs::read(t.join("netboot/text.png")).unwrap()).unwrap();
            assert_eq!((text.width(), text.height()), (1024, 768), "{id}");
            let server = image::load_from_memory(&std::fs::read(t.join("netboot/server.png")).unwrap()).unwrap();
            assert_eq!((server.width(), server.height()), (1920, 1080), "{id}");
            assert!(!t.join("background.webp").exists() && !t.join("skin.json").exists());
            let txt = std::fs::read_to_string(t.join("theme.txt")).unwrap();
            assert!(txt.contains(&format!("({id})")) && !txt.contains("@FLASHR_VERSION@"));
            std::fs::remove_dir_all(&root).unwrap();
        }
        assert_eq!((norm_style("nope"), norm_style("navy")), ("light", "dark"));
        assert_eq!(style_of(&serde_json::json!({ "style": "dark", "skin": null })), "dark");
    }
}
