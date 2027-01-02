mod builder;
mod persist;
mod stickset;
mod clean;
mod catalog;
mod drivers;
mod deploy;
mod winget;
mod disks;
mod extents;
mod engine;
mod stick;
mod portable;
mod tools;
mod stickupd;
mod unattend;
mod util;
mod files;
mod job;
mod lock;
mod windl;
mod update;
mod health;
mod isoinfo;
mod netserver;
mod iscsi;
mod netcard;
mod netd;
mod relay;
mod wim;
mod wimedit;
mod udf;
mod secure;
mod securetheme;
mod netpanel;
mod pc;
mod client;
mod again;
mod agent;
mod apps;

pub fn netserver_main() -> i32 { netd::main() }
pub fn stick_main() -> i32 { stick::main() }
pub fn client_agent() -> i32 { agent::agent() }
#[cfg(windows)]
pub use agent::{install as client_install, install_quiet as client_install_quiet, is_setup as client_is_setup, remove as client_remove, watch as client_watch};

/// Het venster van de Flashr-Client: dezelfde app, kleiner.
pub fn run_client() {
    // Al open: dan niet nog een keer
    #[cfg(windows)]
    let Some(_first) = agent::first() else { return };
    let mut context = tauri::generate_context!();
    let c = context.config_mut();
    // Eigen map voor het venster, los van een gewone Flashr op dezelfde pc
    c.identifier = "com.compassbytes.flashr.client".into();
    c.app.windows.retain(|w| w.label == "main");
    for w in c.app.windows.iter_mut() {
        w.title = "Flashr Client".into(); w.url = tauri::WebviewUrl::App("index.html#client".into());
        (w.width, w.height, w.min_width, w.min_height) = (888.0, 588.0, Some(700.0), Some(480.0)); w.maximizable = false; w.visible = true;
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![agent::client_state, agent::client_check, agent::client_keep, agent::client_helped, agent::client_server, agent::client_restart, agent::client_app, agent::quick_assist, size_window, zoom_window])
        .run(context).expect("The Flashr Client could not start");
}

#[tauri::command(async)]
fn get_catalog() -> catalog::Catalog {
    catalog::load()
}

#[tauri::command]
async fn list_disks() -> Result<Vec<disks::UsbDisk>, String> {
    disks::list().await
}

#[tauri::command]
fn platform() -> &'static str {
    std::env::consts::OS
}

#[tauri::command]
async fn start_build(app: tauri::AppHandle, req: builder::BuildRequest) -> Result<(), String> {
    builder::run(app, req).await
}

#[tauri::command]
async fn installed_items(disk_id: String) -> Result<Vec<String>, String> {
    builder::installed(&disk_id).await
}

#[tauri::command]
async fn remove_item(disk_id: String, item_id: String) -> Result<(), String> {
    builder::remove(&disk_id, &item_id).await
}

#[tauri::command]
async fn prefetch(app: tauri::AppHandle, ids: Vec<String>, windows: Vec<builder::WinPick>, keep: bool, job: String) -> Result<builder::Prefetched, String> {
    job::run(&job, builder::prefetch(app, ids, windows, keep)).await
}

#[tauri::command(async)]
fn prefetch_clean(app: tauri::AppHandle) -> Result<(), String> {
    builder::prefetch_clean(&app)
}

#[tauri::command]
async fn netserver_status(disk_id: String) -> Result<netserver::NetStatus, String> {
    builder::netserver_status(&disk_id).await
}

#[tauri::command]
async fn netserver_set(app: tauri::AppHandle, disk_id: String, on: bool) -> Result<(), String> {
    builder::netserver_set(app, &disk_id, on).await
}

#[tauri::command]
async fn netserver_toggle(disk_id: String, on: bool) -> Result<(), String> {
    builder::netserver_toggle(&disk_id, on).await
}

#[tauri::command]
async fn persist_list(disk_id: String) -> Result<Vec<persist::PersistInfo>, String> {
    builder::persist_list(&disk_id).await
}

#[tauri::command]
async fn persist_set(disk_id: String, id: String, gb: u32) -> Result<(), String> {
    builder::persist_set(&disk_id, &id, gb).await
}

#[tauri::command]
async fn remove_own(disk_id: String, name: String) -> Result<(), String> {
    builder::remove_own(&disk_id, &name).await
}

#[tauri::command]
async fn outdated_items(app: tauri::AppHandle, disk_id: String) -> Result<Vec<builder::Outdated>, String> {
    builder::outdated(&disk_id, builder::auto_update(&app)).await
}

#[tauri::command]
async fn remove_old(disk_id: String, item_id: String) -> Result<(), String> {
    builder::remove_old(&disk_id, &item_id).await
}

#[tauri::command]
async fn verify_files(app: tauri::AppHandle, disk_id: String) -> Result<Vec<builder::FileCheck>, String> {
    builder::verify(app, &disk_id).await
}

#[tauri::command]
async fn hash_file(app: tauri::AppHandle, path: String, algo: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || isoinfo::hash_file(&app, &path, &algo)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn inspect_image(path: String) -> Result<isoinfo::ImageInfo, String> {
    tauri::async_runtime::spawn_blocking(move || isoinfo::inspect(&path)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn capacity_test(app: tauri::AppHandle, disk_id: String) -> Result<health::CapResult, String> {
    health::capacity_test(app, &disk_id).await
}

#[tauri::command]
async fn speed_test(app: tauri::AppHandle, disk_id: String) -> Result<builder::SpeedResult, String> {
    builder::speed_test(app, &disk_id).await
}

#[tauri::command]
async fn stick_status(disk_id: String) -> Result<builder::StickStatus, String> {
    builder::stick_status(&disk_id).await
}

#[tauri::command]
async fn update_stick(app: tauri::AppHandle, disk_id: String, style: Option<String>) -> Result<(), String> {
    builder::update_stick(app, &disk_id, style).await
}

#[tauri::command]
fn cancel_downloads(job: String, item: Option<String>) { job::cancel(&job, item); }

#[tauri::command]
fn cancel_check() {
    builder::CHECK_CANCEL.store(true, std::sync::atomic::Ordering::Relaxed);
}

#[tauri::command]
async fn smart_info(disk_id: String) -> Result<tools::Smart, String> {
    tools::smart(&disk_id).await
}

#[tauri::command]
async fn wipe_disk(app: tauri::AppHandle, disk_id: String, filesystem: String, label: String, gpt: bool, passes: Option<u8>) -> Result<(), String> {
    let passes = passes.unwrap_or(0).min(3);
    if passes > 0 { tools::overwrite(app, &disk_id, passes).await?; }
    tools::wipe_format(&disk_id, &filesystem, &label, gpt).await
}

/// Tekst (wisrapport, logboek, instellingen) opslaan op de plek die de gebruiker koos; geeft het pad terug.
#[tauri::command(async)]
fn save_report(path: std::path::PathBuf, content: String) -> Result<String, String> {
    let p = util::save_paths(&path, "txt", 1).remove(0);
    std::fs::write(&p, content).map_err(|e| e.to_string())?;
    Ok(p.to_string_lossy().to_string())
}

#[tauri::command(async)]
fn library_list(app: tauri::AppHandle) -> Result<Vec<builder::LibraryFile>, String> {
    builder::library(&app)
}

#[tauri::command(async)]
fn library_remove(app: tauri::AppHandle, file: String) -> Result<(), String> {
    builder::library_remove(&app, &file)
}

#[tauri::command]
async fn set_password(disk_id: String, password: Option<String>) -> Result<(), String> {
    builder::set_password(&disk_id, password).await
}

#[tauri::command]
async fn disk_contents(disk_id: String) -> Result<Vec<tools::Entry>, String> {
    tools::contents(&disk_id).await
}

#[tauri::command]
async fn stick_junk(disk_id: String) -> Result<Vec<clean::Junk>, String> { clean::stick_junk(&disk_id).await }
#[tauri::command]
async fn stick_clean(disk_id: String, names: Vec<String>) -> Result<u64, String> { clean::stick_clean(&disk_id, names).await }
#[tauri::command(async)]
fn pc_usage(app: tauri::AppHandle) -> Result<clean::PcUsage, String> { clean::pc_usage(&app) }
#[tauri::command(async)]
fn pc_clean(app: tauri::AppHandle, what: String) -> Result<(), String> { clean::pc_clean(&app, &what) }

#[tauri::command]
async fn eject_disk(disk_id: String) -> Result<(), String> {
    tools::eject(&disk_id).await
}

#[tauri::command]
async fn check_password(disk_id: String, password: String) -> Result<bool, String> {
    builder::check_password(&disk_id, &password).await
}

#[tauri::command]
async fn has_password(disk_id: String) -> Result<bool, String> {
    builder::has_password(&disk_id).await
}

#[tauri::command]
async fn win_languages(product: String) -> Result<windl::WinLangs, String> {
    windl::languages(&product).await
}

#[tauri::command]
async fn win_download(app: tauri::AppHandle, disk_id: String, product: String, session: String, sku: String, to_library: bool, job: String) -> Result<String, String> {
    job::run(&job, windl::download(app, &disk_id, &product, &session, &sku, to_library)).await
}

/// Eigen Windows 7/8.1-ISO in de offline map zetten.
#[tauri::command]
async fn library_add(app: tauri::AppHandle, product: String, path: String, job: String) -> Result<(), String> {
    use tauri::Emitter;
    let a = app.clone();
    job::run(&job, builder::library_add(&app, &product, &path, move |d, t| { let _ = a.emit("win-progress", serde_json::json!({ "done": d, "total": t })); })).await
}

#[tauri::command]
async fn library_fetch(app: tauri::AppHandle, ids: Vec<String>, job: String) -> Result<(), String> {
    job::run(&job, builder::library_fetch(app, ids)).await
}

/// Eigen bestanden (map "eigen") op een stick.
#[tauri::command]
async fn own_files(disk_id: String) -> Result<Vec<String>, String> {
    let Some(root) = builder::mount_of(&disk_id).await? else { return Ok(vec![]) };
    Ok(catalog::own_files(&root, &catalog::load()).iter().map(|p| p.file_name().unwrap_or_default().to_string_lossy().to_string()).collect())
}

/// Grootte van elk eigen bestand, voor de uitleg bij de stick.
#[tauri::command]
async fn own_sizes(disk_id: String) -> Result<std::collections::HashMap<String, u64>, String> {
    let Some(root) = builder::mount_of(&disk_id).await? else { return Ok(Default::default()) };
    Ok(catalog::own_files(&root, &catalog::load()).iter().map(|p| (p.file_name().unwrap_or_default().to_string_lossy().to_string(), std::fs::metadata(p).map(|m| m.len()).unwrap_or(0))).collect())
}

#[tauri::command]
async fn startup_check(app: tauri::AppHandle) -> update::StartupResult {
    // Restjes van een onderbroken download (app gesloten of pc uit) opruimen: ruimte vrij
    if let Ok(c) = builder::cache_dir(&app) {
        for d in ["stage", "multi", "netboot"] { let _ = std::fs::remove_dir_all(c.join(d)); }
    }
    update::startup(&app).await
}

#[tauri::command]
async fn check_updates(app: tauri::AppHandle) -> update::StartupResult { update::check_now(&app).await }

#[tauri::command]
fn auto_update(app: tauri::AppHandle) -> bool { builder::auto_update(&app) }

#[tauri::command]
fn set_auto_update(app: tauri::AppHandle, on: bool) -> Result<(), String> { builder::set_auto_update(&app, on) }

#[tauri::command]
fn pending_update() -> Option<update::UpdateInfo> {
    update::pending()
}

#[tauri::command]
async fn smart_app_control() -> bool { update::smart_app_control() }

#[tauri::command]
async fn install_update(app: tauri::AppHandle) -> Result<String, String> {
    job::run("update", update::install(app)).await
}

#[tauri::command]
async fn install_qemu() -> Result<(), String> {
    tools::install_qemu().await
}

#[tauri::command]
async fn test_boot(disk_id: String) -> Result<(), String> {
    tools::test_boot(&disk_id).await
}

#[tauri::command(async)]
fn library_location(app: tauri::AppHandle) -> Result<String, String> {
    builder::library_location(&app)
}

#[tauri::command(async)]
fn set_library_location(app: tauri::AppHandle, dir: Option<String>) -> Result<String, String> {
    builder::set_library_location(&app, dir)
}

/// Venster op maat (in echte pixels) en in het midden, zie src/fit.ts.
#[tauri::command]
fn size_window(window: tauri::WebviewWindow, w: u32, h: u32, min_w: u32, min_h: u32) -> Result<(), String> {
    use tauri::PhysicalSize as P;
    let go = || -> tauri::Result<()> {
        window.set_min_size(Some(P::new(min_w, min_h)))?;
        window.set_size(P::new(w, h))?;
        // Zelf uitrekenen: center() kent de nieuwe maat nog niet altijd
        let Some(m) = window.current_monitor()?.or(window.primary_monitor()?) else { return window.center() };
        let a = m.work_area();
        let mid = |start: i32, room: u32, size: u32| start + (room.saturating_sub(size) / 2) as i32;
        window.set_position(tauri::PhysicalPosition::new(mid(a.position.x, a.size.width, w), mid(a.position.y, a.size.height, h)))
    };
    go().map_err(|e| e.to_string())
}

#[tauri::command]
fn zoom_window(window: tauri::WebviewWindow, zoom: f64) -> Result<(), String> {
    window.set_zoom(zoom.clamp(0.5, 2.0)).map_err(|e| e.to_string())
}

/// Opstartschermpje klaar: hoofdvenster tonen en het schermpje sluiten.
#[tauri::command]
fn splash_done(app: tauri::AppHandle) {
    show_main(&app);
}

/// Kleinste maat van het hoofdvenster, gelijk aan minWidth en minHeight in tauri.conf.json.
#[cfg(not(windows))]
const MIN_SIZE: (f64, f64) = (900.0, 560.0);

/// Scherm kleiner dan het venster: venster kleiner, de app past zich aan met zoom (src/fit.ts).
#[cfg(not(windows))]
fn fit_screen(window: &tauri::WebviewWindow) {
    let monitor = window.current_monitor().ok().flatten().or_else(|| window.primary_monitor().ok().flatten());
    let (Some(m), Ok(now)) = (monitor, window.inner_size()) else { return };
    let (area, scale) = (m.work_area().size, m.scale_factor());
    if area.width == 0 || (now.width <= area.width && now.height <= area.height) { return }
    let min = |want: f64, have: u32| ((want * scale) as u32).min(have);
    let _ = size_window(window.clone(), now.width.min(area.width), now.height.min(area.height), min(MIN_SIZE.0, area.width), min(MIN_SIZE.1, area.height));
}

fn show_main(app: &tauri::AppHandle) {
    use tauri::Manager;
    if let Some(main) = app.get_webview_window("main") {
        #[cfg(not(windows))]
        fit_screen(&main);
        let _ = main.show();
        let _ = main.set_focus();
    }
    if let Some(splash) = app.get_webview_window("splash") {
        let _ = splash.close();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    portable::init();
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let _ = files::view_dir(app.handle()).map(|d| lock::clear(&d));
            if let Ok(d) = builder::data_dir(app.handle()) { catalog::set_cache(&d); }
            update::cleanup_old();
            update::watch(app.handle().clone());
            // Vangnet: toon het hoofdvenster altijd, ook als het schermpje hapert.
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(14));
                // Update loopt in het opstartscherm (met eigen Overslaan-knop): dan wachten tot die klaar is
                while update::UPDATING.load(std::sync::atomic::Ordering::Relaxed) { std::thread::sleep(std::time::Duration::from_millis(500)); }
                let h = handle.clone();
                let _ = handle.run_on_main_thread(move || {
                    use tauri::Manager;
                    if h.get_webview_window("splash").is_some() { show_main(&h); }
                });
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![stickset::set_read, stickset::set_save, stickset::set_started, size_window, zoom_window, files::fs_places, files::fs_list, files::fs_info, files::fs_image, files::fs_text, files::fs_open, files::backup_state, files::backup_setup, files::backup_mkdir, files::backup_rename, files::backup_move, files::backup_delete, files::backup_run, files::backup_restore, files::backup_lock_key, files::backup_lock_run, files::backup_lock_password, files::backup_lock_save, files::backup_unlock, files::backup_shut,
            check_updates, smart_app_control, auto_update, set_auto_update, netpanel::nb_interfaces, netpanel::nb_items, netpanel::nb_start, netpanel::nb_stop, netpanel::nb_state, netpanel::client_accept, netpanel::client_send, netpanel::client_again, netpanel::client_stop, netpanel::client_help, netpanel::client_offer, netpanel::client_look, agent::quick_assist, netpanel::client_forget, netpanel::nb_intune, netpanel::nb_set_notify, netpanel::nb_clean, netpanel::nb_menu, netpanel::nb_stop_after, netpanel::nb_health, netpanel::nb_stats, netpanel::nb_stats_clear, netpanel::nb_stats_export, netserver_status, netserver_set, netserver_toggle, cancel_downloads, prefetch, prefetch_clean, persist_list, persist_set, deploy::deploy_load, deploy::deploy_save, deploy::deploy_look, deploy::deploy_add, deploy::deploy_try, deploy::deploy_installed, deploy::deploy_status, deploy::deploy_put, splash_done, save_report, hash_file, inspect_image, capacity_test, startup_check, pending_update, install_update, install_qemu, win_languages, win_download, own_files, own_sizes, library_fetch, library_add, portable::is_portable, library_location, set_library_location, test_boot, smart_info, wipe_disk, library_list, library_remove, set_password, has_password, check_password, eject_disk, disk_contents, stick_junk, stick_clean, pc_usage, pc_clean, outdated_items, remove_old, verify_files, speed_test,
            cancel_check, stick_status, update_stick, get_catalog, list_disks, platform, start_build, pc::pc_info, pc::pc_updates, pc::pc_install, installed_items, remove_item, remove_own])
        .build(tauri::generate_context!())
        .expect("Flashr could not start")
        // Ontsleutelde kopieën om te bekijken blijven niet op de pc staan
        .run(|app, e| if let tauri::RunEvent::Exit = e { let _ = files::view_dir(app).map(|d| lock::clear(&d)); });
}
