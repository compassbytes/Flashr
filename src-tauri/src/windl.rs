//! Windows 10/11 rechtstreeks bij Microsoft ophalen, op dezelfde manier als de downloadpagina van Microsoft
//! (en Rufus/Fido): tijdelijke officiële link per taal. Flashr host zelf niets.
use serde::Serialize;
use tauri::{AppHandle, Emitter};

// Zelfde aanpak als Fido (pbatard/Fido): PowerShell-achtige user agent, vaste org-, profiel- en instance-id.
const UA: &str = "Mozilla/5.0 (Windows NT; Windows NT 10.0; en-US) WindowsPowerShell/5.1.19041.4648";
const ORG_ID: &str = "y6jn8c31";
const INSTANCE_ID: &str = "560dc9f3-1aa5-4a2f-b63c-9e18f8d0e175";
const PROFILE: &str = "606624d44113";

/// Referer zoals Fido die meestuurt bij het opvragen van de downloadlink.
fn referer(product: &str) -> &'static str {
    if product == "win10" { "https://www.microsoft.com/software-download/windows10ISO" } else { "https://www.microsoft.com/software-download/windows11" }
}

fn page(product: &str) -> Result<&'static str, String> {
    match product {
        "win11" => Ok("https://www.microsoft.com/en-us/software-download/windows11"),
        "win10" => Ok("https://www.microsoft.com/en-us/software-download/windows10ISO"),
        _ => Err("Unknown Windows version.".into()),
    }
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder().user_agent(UA).timeout(std::time::Duration::from_secs(30)).build().map_err(|e| e.to_string())
}

fn session_id() -> String {
    use sha2::{Digest, Sha256};
    let seed = format!("{:?}{}{:p}{}", std::time::SystemTime::now(), std::process::id(), &PROFILE, std::time::Instant::now().elapsed().as_nanos());
    let h = hex::encode(Sha256::digest(seed.as_bytes()));
    // GUID versie 4, net als [guid]::NewGuid() in Fido
    format!("{}-{}-4{}-a{}-{}", &h[0..8], &h[8..12], &h[13..16], &h[17..20], &h[20..32])
}

/// Microsofts downloadbeveiliging: sessie aanmelden bij vlscppe en ov-df (stappen uit Fido).
async fn whitelist(c: &reqwest::Client, sid: &str) -> Result<(), String> {
    c.get(format!("https://vlscppe.microsoft.com/tags?org_id={ORG_ID}&session_id={sid}")).send().await
        .map_err(|e| format!("Could not reach vlscppe.microsoft.com ({e})."))?;
    let js = c.get(format!("https://ov-df.microsoft.com/mdt.js?instanceId={INSTANCE_ID}&PageId=si&session_id={sid}")).send().await
        .map_err(|e| format!("Could not reach ov-df.microsoft.com ({e})."))?.text().await.unwrap_or_default();
    let w = js.split(['?', '&']).find_map(|p| p.strip_prefix("w=")).map(|v| v.chars().take_while(|c| c.is_ascii_hexdigit() && !c.is_ascii_lowercase()).collect::<String>()).filter(|v| !v.is_empty());
    let rticks = js.split("rticks=\"").nth(1).map(|v| v.trim_start_matches('+').chars().take_while(|c| c.is_ascii_digit()).collect::<String>()).filter(|v| !v.is_empty());
    let (Some(w), Some(rticks)) = (w, rticks) else { return Err("Microsoft download check (ov-df) gave no data.".into()) };
    let mdt = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    c.get(format!("https://ov-df.microsoft.com/?session_id={sid}&CustomerId={INSTANCE_ID}&PageId=si&w={w}&mdt={mdt}&rticks={rticks}")).send().await
        .map_err(|e| format!("Could not reach ov-df.microsoft.com ({e})."))?;
    Ok(())
}

/// Foutmelding van Microsoft leesbaar maken (Errors[0]); type 9 = code 715-123130 (geblokkeerd).
fn ms_error(v: &serde_json::Value, sid: &str) -> Option<String> {
    let e = v["Errors"].as_array()?.first()?;
    let msg = e["Value"].as_str().unwrap_or("unknown error");
    if e["Type"].as_i64() == Some(9) || msg.to_lowercase().contains("sentinel") {
        return Some(format!("{BLOCKED} {HARD} (code 715-123130, session {sid})"));
    }
    Some(if false {
        format!("{BLOCKED} Microsoft answered: code 715-123130 (download blocked for this connection; session {sid}). {msg}")
    } else {
        format!("{BLOCKED} Microsoft answered: {msg}")
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WinLang { pub id: String, pub language: String, pub label: String }

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WinLangs { pub session: String, pub langs: Vec<WinLang> }

/// Zoekt een taal op naam. Microsoft wijzigt die soms ("English International" heet nu "English (United Kingdom)"
/// en staat alleen nog als weergavenaam in de lijst), dus beide namen tellen.
pub fn find_lang<'a>(langs: &'a [WinLang], want: &str) -> Option<&'a WinLang> {
    let key = |s: &str| s.to_lowercase().replace(['(', ')'], "");
    let w = key(want);
    langs.iter().find(|l| key(&l.language) == w).or_else(|| langs.iter().find(|l| key(&l.label) == w))
        .or_else(|| (w == "english international").then(|| langs.iter().find(|l| key(&l.language).starts_with("english"))).flatten())
}

/// Harde blokkade: opnieuw proberen maakt het erger, dus meteen stoppen.
const HARD: &str = "Microsoft temporarily blocks this connection after several tries. Wait about an hour and try again. Windows 10 often still works, or use the Microsoft page or your own ISO.";
const BLOCKED: &str = "Microsoft did not give a download right now (this happens with VPNs or after many tries). Try again later, or use the Microsoft page.";

/// Talen voor de nieuwste Windows-ISO.
pub async fn languages(product: &str) -> Result<WinLangs, String> {
    let c = client()?;
    // De downloadpagina zelf met een niet-Windows-browser openen: met een Windows-UA toont Microsoft
    // voor Windows 10 alleen de Media Creation Tool en geen ISO-keuze.
    let html = reqwest::Client::builder().user_agent("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36")
        .timeout(std::time::Duration::from_secs(30)).build().map_err(|e| e.to_string())?
        .get(page(product)?).send().await.map_err(|_| "Could not reach microsoft.com.".to_string())?
        .text().await.map_err(|e| e.to_string())?;
    // Productversie uit de pagina zelf: <option value="3813">Windows 11 (multi-edition ISO …)
    let edition = html.split("<option value=\"").skip(1)
        .filter_map(|p| { let (id, rest) = p.split_once("\">")?; (id.chars().all(|c| c.is_ascii_digit()) && rest.contains("ISO")).then(|| id.to_string()) })
        .next().ok_or("Microsoft changed its download page. Use the Microsoft page for now.")?;
    let sid = session_id();
    whitelist(&c, &sid).await?;
    // Kan een paar pogingen nodig hebben (zoals Fido): 3x met 2 s ertussen
    let mut v = serde_json::Value::Null;
    let mut why = String::from("no answer");
    for attempt in 0..3 {
        if attempt > 0 { tokio::time::sleep(std::time::Duration::from_secs(2)).await; }
        let r = c.get(format!("https://www.microsoft.com/software-download-connector/api/getskuinformationbyproductedition?profile={PROFILE}&productEditionId={edition}&SKU=undefined&friendlyFileName=undefined&Locale=en-US&sessionID={sid}"))
            .send().await;
        let body = match r { Ok(r) => r.text().await.unwrap_or_default(), Err(e) => { why = e.to_string(); continue } };
        match serde_json::from_str::<serde_json::Value>(&body) {
            Ok(j) if j["Errors"].is_array() => { why = ms_error(&j, &sid).unwrap_or_default(); if why.contains(HARD) { break; } }
            Ok(j) if j["Skus"].is_array() => { v = j; break; }
            _ => why = format!("unexpected answer: {}", body.chars().take(160).collect::<String>()),
        }
    }
    if v.is_null() { return Err(if why.starts_with(BLOCKED) { why } else { format!("{BLOCKED} Details: {why}") }); }
    let langs: Vec<WinLang> = v["Skus"].as_array().cloned().unwrap_or_default().iter().filter_map(|s| Some(WinLang {
        id: s["Id"].as_str()?.to_string(),
        language: s["Language"].as_str()?.to_string(),
        label: s["LocalizedLanguage"].as_str().unwrap_or_default().to_string(),
    })).collect();
    if langs.is_empty() { return Err(BLOCKED.into()); }
    Ok(WinLangs { session: sid, langs })
}

/// Haalt de tijdelijke link op en downloadt de ISO naar de cachemap. Geeft het pad terug.
/// Eén Windows-download tegelijk: twee sticks of taken tegelijk delen zo dezelfde ISO
/// en Microsoft ziet niet meerdere aanvragen naast elkaar.
static WIN_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
/// Laatst opgehaalde ISO per taal (sku), zodat een tweede stick hem uit de cache neemt.
static WIN_DONE: std::sync::Mutex<Vec<(String, std::path::PathBuf)>> = std::sync::Mutex::new(Vec::new());

async fn link(c: &reqwest::Client, product: &str, session: &str, sku: &str, on_note: &mut impl FnMut(String)) -> Result<String, String> {
    let mut last = BLOCKED.to_string();
    let job = crate::job::current();
    let mut patience = crate::job::Patience::default();
    // Microsoft weigert soms even; twee keer opnieuw proberen met wachttijd. Is de verbinding weg, dan wachten tot die terug is
    let mut waits = [0u64, 5, 15].into_iter();
    let mut offline = false;
    loop {
        if !std::mem::take(&mut offline) {
            let Some(wait) = waits.next() else { break };
            job.sleep(std::time::Duration::from_secs(wait)).await?;
        }
        let res = c.get(format!("https://www.microsoft.com/software-download-connector/api/GetProductDownloadLinksBySku?profile={PROFILE}&productEditionId=undefined&SKU={sku}&friendlyFileName=undefined&Locale=en-US&sessionID={session}"))
            .header("Referer", referer(product)).send().await;
        let body = match res { Ok(r) => r.text().await.unwrap_or_default(), Err(e) => {
            on_note(crate::util::WAITING.into());
            patience.wait(&job, format!("Could not reach microsoft.com ({e}).")).await?;
            on_note(String::new());
            offline = true;
            continue;
        } };
        patience.reset(&job);
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&body) else {
            last = format!("{BLOCKED} Details: unexpected answer: {}", body.chars().take(160).collect::<String>());
            continue;
        };
        if let Some(e) = ms_error(&v, session) { if e.contains(HARD) { return Err(e); } last = e; continue; }
        let opts = v["ProductDownloadOptions"].as_array().cloned().unwrap_or_default();
        if let Some(u) = opts.iter().filter_map(|o| o["Uri"].as_str()).find(|u| u.contains("x64")).or_else(|| opts.iter().filter_map(|o| o["Uri"].as_str()).next()) {
            return Ok(u.to_string());
        }
        last = format!("{BLOCKED} Details: no download links in the answer.");
    }
    Err(last)
}

pub async fn download(app: AppHandle, disk_id: &str, product: &str, session: &str, sku: &str, to_library: bool) -> Result<String, String> {
    let a2 = app.clone();
    let mut last = std::time::Instant::now();
    let lib = if to_library { Some(crate::builder::library_dir(&app)?) } else { None };
    download_with(&app, disk_id, product, session, sku, lib.as_deref(), move |d, t| {
        if (last.elapsed().as_millis() > 400 || d == t) && t > 0 {
            last = std::time::Instant::now();
            let _ = a2.emit("win-progress", serde_json::json!({ "done": d, "total": t }));
        }
    }, |_| {}).await
}

/// Zelfde download, met eigen voortgang (gebruikt tijdens het maken van een stick).
/// `to_dir`: map op de stick om direct naartoe te downloaden (scheelt een tweede kopie); None = cachemap op de pc.
pub async fn download_with(app: &AppHandle, disk_id: &str, product: &str, session: &str, sku: &str, to_dir: Option<&std::path::Path>, mut on_p: impl FnMut(u64, u64), mut on_note: impl FnMut(String)) -> Result<String, String> {
    let _one = WIN_LOCK.lock().await;
    if to_dir.is_none() { if let Some(p) = WIN_DONE.lock().unwrap().iter().find(|(s, p)| s == sku && p.exists()).map(|(_, p)| p.clone()) {
        on_p(1, 1);
        return Ok(p.to_string_lossy().to_string());
    }
    }
    let c = client()?;
    let uri = link(&c, product, session, sku, &mut on_note).await?;
    // Alleen https van Microsoft zelf
    let host = uri.strip_prefix("https://").and_then(|r| r.split('/').next()).unwrap_or_default().to_lowercase();
    if !(host == "microsoft.com" || host.ends_with(".microsoft.com")) {
        return Err("The download link does not come from Microsoft, so Flashr stopped.".into());
    }
    let file = uri.split('?').next().and_then(|p| p.rsplit('/').next()).filter(|f| f.to_lowercase().ends_with(".iso") && !f.contains(".."))
        .unwrap_or("Windows.iso").to_string();
    // Staat precies deze ISO (zelfde versie en taal) al op de stick? Dan niet opnieuw.
    if let Ok(Some(root)) = crate::builder::mount_of(disk_id).await {
        if root.join(crate::catalog::own_dir(&file)).join(&file).exists() { return Err(format!("ALREADY:{file}")); }
    }
    // Naar een stick, en al in de offline map: die gebruiken
    if to_dir.is_none() { if let Some(p) = crate::builder::windows_in_library(app, &file) {
        on_p(1, 1);
        return Ok(p.to_string_lossy().to_string());
    } }
    let dest = match to_dir { Some(d) => d.join(&file), None => crate::builder::cache_dir(app)?.join("windows").join(&file) };
    // Staat dezelfde ISO al compleet in de offline map (met eigen controlegetal)? Dan niet opnieuw downloaden.
    if to_dir.is_some() && dest.exists() && std::fs::read_to_string(crate::util::sidecar(&dest)).map(|h| h.trim().len() == 64).unwrap_or(false) {
        on_p(1, 1);
        return Ok(dest.to_string_lossy().to_string());
    }
    // Ruimtecheck vooraf (een Windows-ISO is ongeveer 7 GB)
    if let Some(d) = dest.parent() { crate::util::ensure_room(d, 7_000_000_000).await?; }
    crate::util::download_verified_noted(&uri, "", &dest, &mut on_p, &mut on_note).await?;
    if to_dir.is_none() { WIN_DONE.lock().unwrap().push((sku.to_string(), dest.clone())); }
    Ok(dest.to_string_lossy().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_renamed_languages() {
        let l = |a: &str, b: &str| WinLang { id: a.into(), language: a.into(), label: b.into() };
        let v = [l("Dutch", "Dutch"), l("English", "English (United States)"), l("English (United Kingdom)", "English International"), l("Chinese (Simplified)", "Chinese Simplified")];
        assert_eq!(find_lang(&v, "English International").unwrap().id, "English (United Kingdom)");
        assert_eq!(find_lang(&v, "dutch").unwrap().id, "Dutch");
        assert_eq!(find_lang(&v, "English").unwrap().id, "English");
        assert_eq!(find_lang(&v, "Chinese Simplified").unwrap().id, "Chinese (Simplified)");
        assert!(find_lang(&v, "Klingon").is_none());
    }
}
