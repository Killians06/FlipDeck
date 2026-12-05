//! FlipDeck — un mini Stream Deck sur Logitech Flight Instrument Panel.

mod audio;
mod config;
mod directoutput;
mod discord;
mod voice;
mod engine;
mod input;
mod logger;
mod metrics;
mod render;

use base64::Engine as _;
use config::{Action, DeckConfig};
use discord::{DiscordService, DiscordSnapshot};
use engine::{EngineStatus, Msg};
use parking_lot::{Mutex, RwLock};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WindowEvent};

pub struct Paths {
    pub dir: PathBuf,
    pub config_file: PathBuf,
    pub icons_dir: PathBuf,
    pub token_file: PathBuf,
    pub log_file: PathBuf,
}

pub struct Shared {
    pub app: AppHandle,
    pub config: RwLock<Arc<DeckConfig>>,
    pub paths: Paths,
    pub discord: DiscordService,
    pub status: RwLock<EngineStatus>,
    pub tx: Sender<Msg>,
    preview: Mutex<render::Renderer>,
    watcher: Mutex<Option<notify::RecommendedWatcher>>,
    engine: Mutex<Option<std::thread::JoinHandle<()>>>,
    pub metrics: metrics::Shared,
    pub audio: Arc<audio::AudioService>,
}

type S<'a> = State<'a, Arc<Shared>>;

// ───────────────────────── Config ─────────────────────────

fn apply_config(shared: &Arc<Shared>, cfg: DeckConfig, notify_ui: bool) {
    *shared.config.write() = Arc::new(cfg.clone());
    shared.discord.configure(&cfg.discord);
    shared.preview.lock().clear_icons();
    let _ = shared.tx.send(Msg::ConfigChanged);
    if notify_ui {
        let _ = shared.app.emit("config-reloaded", cfg);
    }
}

fn reload_from_disk(shared: &Arc<Shared>) {
    match DeckConfig::load(&shared.paths.config_file) {
        Ok(c) => {
            if **shared.config.read() != c {
                log::info!("Config rechargée : {} FIP, {} page(s)", c.decks.len(), c.decks.iter().map(|d| d.pages.len()).sum::<usize>());
                apply_config(shared, c, true);
            }
        }
        Err(e) => {
            log::warn!("config.json non rechargé : {e:#}");
            let _ = shared.app.emit("config-error", format!("{e:#}"));
        }
    }
}

fn watch_config(shared: &Arc<Shared>) {
    use notify::{RecursiveMode, Watcher};
    let (tx, rx) = mpsc::channel::<()>();
    let file_name = shared.paths.config_file.file_name().map(|s| s.to_os_string());
    let watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        if let Ok(ev) = res {
            if ev.paths.iter().any(|p| p.file_name().map(|s| s.to_os_string()) == file_name) {
                let _ = tx.send(());
            }
        }
    });
    let mut watcher = match watcher {
        Ok(w) => w,
        Err(e) => {
            log::warn!("Surveillance de config.json impossible : {e}");
            return;
        }
    };
    if let Err(e) = watcher.watch(&shared.paths.dir, RecursiveMode::NonRecursive) {
        log::warn!("Surveillance de config.json impossible : {e}");
        return;
    }
    *shared.watcher.lock() = Some(watcher);
    let s = shared.clone();
    std::thread::spawn(move || {
        // Anti-rebond : on attend 300 ms de calme après la dernière modification.
        while rx.recv().is_ok() {
            while rx.recv_timeout(std::time::Duration::from_millis(300)).is_ok() {}
            reload_from_disk(&s);
        }
    });
}

// ───────────────────────── Commandes ─────────────────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StatusPayload {
    engine: EngineStatus,
    discord: DiscordSnapshot,
    audio: audio::AudioSnapshot,
    config_dir: String,
    version: String,
}

#[tauri::command]
fn get_config(s: S) -> DeckConfig {
    (**s.config.read()).clone()
}

#[tauri::command]
fn save_config(s: S, config: DeckConfig) -> Result<DeckConfig, String> {
    let mut cfg = config;
    cfg.normalize();
    cfg.save(&s.paths.config_file).map_err(|e| format!("{e:#}"))?;
    apply_config(&s, cfg.clone(), false);
    Ok(cfg)
}

#[tauri::command]
fn reset_config(s: S) -> Result<DeckConfig, String> {
    save_config(s, DeckConfig::default_config())
}

#[tauri::command]
fn import_config(s: S, path: String) -> Result<DeckConfig, String> {
    let cfg = DeckConfig::load(std::path::Path::new(&path)).map_err(|e| format!("Fichier illisible : {e:#}"))?;
    // Les icônes de l'ancien FipDeck sont à côté de son config.json : on les récupère.
    if let Some(dir) = std::path::Path::new(&path).parent().map(|d| d.join("icons")) {
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().map_or(false, |x| x.eq_ignore_ascii_case("png")) {
                    let _ = std::fs::copy(&p, s.paths.icons_dir.join(e.file_name()));
                }
            }
        }
    }
    log::info!("Config importée depuis {path}");
    save_config(s, cfg)
}

#[tauri::command]
fn export_config(s: S, path: String) -> Result<(), String> {
    s.config.read().save(std::path::Path::new(&path)).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
fn get_status(s: S) -> StatusPayload {
    StatusPayload {
        engine: s.status.read().clone(),
        discord: (*s.discord.snapshot()).clone(),
        audio: (*s.audio.snapshot()).clone(),
        config_dir: s.paths.dir.display().to_string(),
        version: env!("CARGO_PKG_VERSION").into(),
    }
}

/// Aperçu de l'écran du FIP pour une config (éventuellement non enregistrée).
#[tauri::command]
fn render_preview(s: S, config: DeckConfig, deck: String, page: usize, highlight: Option<usize>, pressed: Option<usize>) -> String {
    let mut cfg = config;
    cfg.normalize();
    let snap = s.discord.snapshot();
    let selected = snap.members.first().map(|m| m.id.clone());
    let deck = cfg.deck(&deck).unwrap_or(&cfg.decks[0]);
    let (pm, _) = s.preview.lock().render(&render::Frame {
        cfg: &cfg,
        deck,
        page_index: page.min(deck.pages.len() - 1),
        pressed_row: pressed,
        discord: &snap,
        selected_member: selected.as_deref(),
        highlight_row: highlight,
        metrics: &s.metrics.read().clone(),
        audio: &s.audio.snapshot(),
        audio_offset: 0,
    });
    let png = pm.encode_png().unwrap_or_default();
    format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png))
}

#[tauri::command]
fn test_action(s: S, action: Action) -> Result<(), String> {
    if let Action::Keys { keys } = &action {
        input::parse_combo(keys).map_err(|e| e.to_string())?;
    }
    engine::run_action(&s, &action, None);
    Ok(())
}

/// Affiche une page sur tous les FIP branchés.
#[tauri::command]
fn show_page(s: S, deck: String, page: usize) {
    let _ = s.tx.send(Msg::GoToPage { origin: None, deck: Some(deck), target: (page + 1).to_string() });
}

/// Affiche le nom du deck en grand sur son FIP pendant quelques secondes.
#[tauri::command]
fn identify(s: S, deck: String) {
    let _ = s.tx.send(Msg::Identify(deck));
}

/// Deck associé à ce FIP (numéro de série). S'il n'y en a pas, le premier deck libre
/// lui est associé, ou un nouveau deck est créé. La config est enregistrée si elle change.
pub fn bind_deck(shared: &Arc<Shared>, serial: &str) -> String {
    let current = shared.config.read().clone();
    if let Some(d) = current.decks.iter().find(|d| d.serial.as_deref() == Some(serial)) {
        return d.id.clone();
    }
    let mut cfg = (*current).clone();
    let idx = match cfg.decks.iter().position(|d| d.serial.is_none()) {
        Some(i) => i,
        None => {
            cfg.decks.push(config::Deck::new(format!("FIP {}", cfg.decks.len() + 1)));
            cfg.decks.len() - 1
        }
    };
    cfg.decks[idx].serial = Some(serial.to_string());
    cfg.normalize();
    let id = cfg.decks[idx].id.clone();
    log::info!("FIP n° {serial} associé à « {} »", cfg.decks[idx].name);
    if let Err(e) = cfg.save(&shared.paths.config_file) {
        log::warn!("Enregistrement de l'association impossible : {e:#}");
    }
    *shared.config.write() = Arc::new(cfg.clone());
    let _ = shared.app.emit("config-updated", cfg);
    id
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct IconInfo {
    name: String,
    data_url: String,
}

#[tauri::command]
fn list_icons(s: S) -> Vec<IconInfo> {
    let mut out = vec![];
    if let Ok(rd) = std::fs::read_dir(&s.paths.icons_dir) {
        for e in rd.flatten() {
            let p = e.path();
            if !p.extension().map_or(false, |x| x.eq_ignore_ascii_case("png")) {
                continue;
            }
            if let Ok(bytes) = std::fs::read(&p) {
                out.push(IconInfo {
                    name: e.file_name().to_string_lossy().into(),
                    data_url: format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)),
                });
            }
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

#[tauri::command]
fn import_icon(s: S, path: String) -> Result<String, String> {
    let src = PathBuf::from(&path);
    let img = image::open(&src).map_err(|e| format!("Image illisible : {e}"))?;
    // On normalise en PNG carré de 96 px max.
    let img = img.thumbnail(96, 96);
    let stem = src.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "icone".into());
    let clean: String = stem.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).collect();
    let mut name = format!("{clean}.png");
    let mut n = 2;
    while s.paths.icons_dir.join(&name).exists() {
        name = format!("{clean}-{n}.png");
        n += 1;
    }
    img.save(s.paths.icons_dir.join(&name)).map_err(|e| e.to_string())?;
    s.preview.lock().clear_icons();
    Ok(name)
}

#[tauri::command]
fn delete_icon(s: S, name: String) -> Result<(), String> {
    let p = s.paths.icons_dir.join(&name);
    if p.parent() != Some(s.paths.icons_dir.as_path()) {
        return Err("nom invalide".into());
    }
    std::fs::remove_file(p).map_err(|e| e.to_string())?;
    s.preview.lock().clear_icons();
    let _ = s.tx.send(Msg::ConfigChanged);
    Ok(())
}

#[tauri::command]
fn get_logs() -> Vec<logger::LogLine> {
    logger::recent()
}

#[tauri::command]
fn open_config_dir(s: S) -> Result<(), String> {
    input::shell_open(&s.paths.dir.display().to_string(), "").map_err(|e| e.to_string())
}

#[tauri::command]
fn open_url(url: String) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("URL refusée".into());
    }
    input::shell_open(&url, "").map_err(|e| e.to_string())
}

#[tauri::command]
fn discord_set_volume(s: S, user_id: String, volume: i32) {
    s.discord.set_volume(&user_id, volume);
}

#[tauri::command]
fn discord_toggle_user_mute(s: S, user_id: String) {
    s.discord.toggle_user_mute(&user_id);
}

#[tauri::command]
fn discord_toggle(s: S, what: String) {
    match what.as_str() {
        "mute" => s.discord.toggle_self_mute(),
        "deaf" => s.discord.toggle_self_deaf(),
        _ => {}
    }
}

#[tauri::command]
fn discord_reset_auth(s: S) {
    s.discord.reset_auth();
}

// ───────────────────────── Application ─────────────────────────

// ───────────────────────── Position de la fenêtre ─────────────────────────

/// Fichier où le plugin window-state mémorise la taille et la position de la fenêtre.
const WINDOW_STATE_FILE: &str = "window-state.json";

fn window_state_flags() -> tauri_plugin_window_state::StateFlags {
    use tauri_plugin_window_state::StateFlags;
    StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED
}

/// Écrit la position de la fenêtre sur le disque. Appelé à la fermeture de la fenêtre et en
/// quittant : FlipDeck termine son processus franchement, le plugin n'aurait pas le temps de le faire.
fn save_window_position(app: &AppHandle) {
    use tauri_plugin_window_state::AppHandleExt;
    if let Err(e) = app.save_window_state(window_state_flags()) {
        log::warn!("Position de la fenêtre non enregistrée : {e}");
    }
}

/// Premier lancement (aucune position mémorisée) : centre la fenêtre sur l'écran où se trouve
/// la souris. Le centrage automatique de Windows/Tauri peut viser le mauvais écran quand les
/// écrans n'ont pas la même mise à l'échelle.
fn center_on_cursor_monitor(w: &tauri::WebviewWindow) {
    let app = w.app_handle();
    let (Ok(cursor), Ok(monitors)) = (app.cursor_position(), app.available_monitors()) else { return };
    let contains = |m: &&tauri::Monitor| {
        let (p, s) = (m.position(), m.size());
        cursor.x >= p.x as f64 && cursor.x < p.x as f64 + s.width as f64 && cursor.y >= p.y as f64 && cursor.y < p.y as f64 + s.height as f64
    };
    let Some(m) = monitors.iter().find(contains).or_else(|| monitors.first()) else { return };
    let Ok(size) = w.outer_size() else { return };
    // Taille de la fenêtre convertie à l'échelle de l'écran visé.
    let logical = size.to_logical::<f64>(w.scale_factor().unwrap_or(1.0));
    let target = logical.to_physical::<f64>(m.scale_factor());
    let (p, s) = (m.position(), m.size());
    let x = p.x as f64 + (s.width as f64 - target.width).max(0.0) / 2.0;
    let y = p.y as f64 + (s.height as f64 - target.height).max(0.0) / 2.0;
    let _ = w.set_position(tauri::PhysicalPosition::new(x.round() as i32, y.round() as i32));
}

/// Affiche la fenêtre principale, en la recréant si elle a été fermée.
/// Fermer la fenêtre la détruit (le moteur du FIP continue de tourner) : on évite ainsi
/// les fenêtres cachées puis réaffichées, que Windows/WebView2 gère mal (fenêtre figée).
fn show_main(app: &AppHandle) {
    let w = match app.get_webview_window("main") {
        Some(w) => w,
        None => {
            let Some(cfg) = app.config().app.windows.iter().find(|w| w.label == "main").cloned() else { return };
            match tauri::WebviewWindowBuilder::from_config(app, &cfg).and_then(|b| b.build()) {
                Ok(w) => w,
                Err(e) => {
                    log::error!("Impossible d'ouvrir la fenêtre : {e}");
                    return;
                }
            }
        }
    };
    // Fenêtre jamais affichée et aucune position mémorisée : on choisit l'écran nous-mêmes.
    // Sinon, le plugin window-state a déjà remis la fenêtre là où elle avait été fermée.
    let first_time = !w.is_visible().unwrap_or(true)
        && !app.path().app_config_dir().map(|d| d.join(WINDOW_STATE_FILE).exists()).unwrap_or(false);
    if first_time {
        center_on_cursor_monitor(&w);
    }
    let _ = w.unminimize();
    let _ = w.show();
    let _ = w.set_focus();
}

/// Arrêt complet, dans l'ordre : Discord, moteur du FIP (DirectOutput), icône de notification.
/// Le processus est ensuite terminé franchement : sinon le déchargement de DirectOutput.dll
/// peut rester bloqué et laisser un processus fantôme (qui empêche aussi l'instance unique).
fn quit_app(app: &AppHandle, shared: &Arc<Shared>) {
    log::info!("Arrêt demandé");
    shared.discord.stop();
    let _ = shared.tx.send(Msg::Shutdown);
    if let Some(handle) = shared.engine.lock().take() {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = handle.join();
            let _ = tx.send(());
        });
        if rx.recv_timeout(std::time::Duration::from_secs(3)).is_err() {
            log::warn!("Le moteur du FIP ne s'est pas arrêté à temps");
        }
    }
    save_window_position(app);
    log::info!("Arrêt normal");
    app.cleanup_before_exit();
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
        TerminateProcess(GetCurrentProcess(), 0);
    }
    app.exit(0);
}

fn build_tray(app: &tauri::App) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Ouvrir FlipDeck", true, None::<&str>)?;
    let reload = MenuItem::with_id(app, "reload", "Recharger la config", true, None::<&str>)?;
    let folder = MenuItem::with_id(app, "folder", "Ouvrir le dossier", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quitter", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&open, &reload, &folder, &sep, &quit])?;

    let mut tray = TrayIconBuilder::with_id("main")
        .tooltip("FlipDeck")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, ev| {
            let shared = app.state::<Arc<Shared>>().inner().clone();
            match ev.id().as_ref() {
                "open" => show_main(app),
                "reload" => reload_from_disk(&shared),
                "folder" => {
                    let _ = input::shell_open(&shared.paths.dir.display().to_string(), "");
                }
                "quit" => quit_app(app, &shared),
                _ => {}
            }
        })
        .on_tray_icon_event(|tray, ev| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let args: Vec<String> = std::env::args().collect();
    let debug = args.iter().any(|a| a == "--debug");
    let minimized = args.iter().any(|a| a == "--minimized");

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec!["--minimized"])))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_filename(WINDOW_STATE_FILE)
                .with_state_flags(window_state_flags())
                .build(),
        )
        .on_window_event(|window, event| {
            // La fenêtre va être détruite : on mémorise sa position tant qu'elle existe.
            if let WindowEvent::CloseRequested { .. } = event {
                save_window_position(window.app_handle());
            }
        })
        .setup(move |app| {
            let dir = app.path().app_config_dir()?;
            let paths = Paths {
                config_file: dir.join("config.json"),
                icons_dir: dir.join("icons"),
                token_file: dir.join("discord_token.json"),
                log_file: dir.join("flipdeck.log"),
                dir,
            };
            std::fs::create_dir_all(&paths.icons_dir)?;
            logger::init(paths.log_file.clone(), debug);
            logger::attach(app.handle().clone());
            log::info!("FlipDeck {} — dossier {}", env!("CARGO_PKG_VERSION"), paths.dir.display());

            let config = if paths.config_file.exists() {
                DeckConfig::load(&paths.config_file).unwrap_or_else(|e| {
                    log::error!("config.json invalide ({e:#}), config par défaut utilisée");
                    let bak = paths.config_file.with_extension("json.invalide");
                    let _ = std::fs::copy(&paths.config_file, bak);
                    DeckConfig::default_config()
                })
            } else {
                let c = DeckConfig::default_config();
                let _ = c.save(&paths.config_file);
                c
            };
            log::info!("Config chargée : {} FIP, {} page(s)", config.decks.len(), config.decks.iter().map(|d| d.pages.len()).sum::<usize>());

            let (tx, rx) = mpsc::channel();
            let discord = {
                let (tx, app) = (tx.clone(), app.handle().clone());
                let token = paths.token_file.clone();
                // Le service n'existe pas encore quand la closure est créée : l'instantané est relu via l'état.
                DiscordService::new(token, move || {
                    let _ = tx.send(Msg::DiscordChanged);
                    if let Some(s) = app.try_state::<Arc<Shared>>() {
                        let _ = app.emit("discord", (*s.discord.snapshot()).clone());
                    }
                })
            };

            let audio = {
                let (tx, app) = (tx.clone(), app.handle().clone());
                audio::AudioService::start(move || {
                    let _ = tx.send(Msg::AudioChanged);
                    if let Some(s) = app.try_state::<Arc<Shared>>() {
                        let _ = app.emit("audio", (*s.audio.snapshot()).clone());
                    }
                })
            };

            let shared = Arc::new(Shared {
                app: app.handle().clone(),
                config: RwLock::new(Arc::new(config.clone())),
                preview: Mutex::new(render::Renderer::new(paths.icons_dir.clone())),
                paths,
                discord,
                status: RwLock::new(EngineStatus::default()),
                tx,
                watcher: Mutex::new(None),
                engine: Mutex::new(None),
                metrics: Default::default(),
                audio,
            });
            app.manage(shared.clone());

            shared.discord.configure(&config.discord);
            *shared.engine.lock() = Some(engine::spawn(shared.clone(), rx));
            {
                // Mesures système : seulement si une page en affiche.
                let (s1, s2) = (shared.clone(), shared.clone());
                metrics::spawn(
                    shared.metrics.clone(),
                    move || s1.config.read().decks.iter().any(|d| d.pages.iter().any(|p| p.buttons.iter().any(|b| b.metric.is_some()))),
                    move || {
                        let _ = s2.tx.send(Msg::MetricsChanged);
                        let _ = s2.app.emit("metrics", ());
                    },
                );
            }
            watch_config(&shared);
            build_tray(app)?;

            if minimized {
                // Démarrage avec Windows : pas de fenêtre, seulement l'icône de notification.
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.destroy();
                }
            } else {
                show_main(app.handle());
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_config,
            save_config,
            reset_config,
            import_config,
            export_config,
            get_status,
            render_preview,
            test_action,
            show_page,
            identify,
            list_icons,
            import_icon,
            delete_icon,
            get_logs,
            open_config_dir,
            open_url,
            discord_reset_auth,
            discord_set_volume,
            discord_toggle_user_mute,
            discord_toggle,
        ])
        .build(tauri::generate_context!())
        .expect("erreur au lancement de FlipDeck")
        .run(|_app, event| {
            // Fermer la fenêtre ne quitte pas FlipDeck : il reste dans la zone de notification.
            // Seul « Quitter » (app.exit, avec un code) arrête l'application.
            if let RunEvent::ExitRequested { code: None, api, .. } = event {
                api.prevent_exit();
            }
        });
}
