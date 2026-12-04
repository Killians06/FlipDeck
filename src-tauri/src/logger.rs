//! Journal : fichier `flipdeck.log`, console, et flux vers l'interface.

use parking_lot::Mutex;
use serde::Serialize;
use std::collections::VecDeque;
use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;
use tauri::{AppHandle, Emitter};

#[derive(Clone, Serialize)]
pub struct LogLine {
    pub time: String,
    pub level: String,
    pub message: String,
}

struct Logger {
    file: Mutex<Option<std::fs::File>>,
    ring: Mutex<VecDeque<LogLine>>,
    debug: bool,
}

static LOGGER: OnceLock<Logger> = OnceLock::new();
static APP: OnceLock<AppHandle> = OnceLock::new();

pub fn init(path: PathBuf, debug: bool) {
    // On repart d'un fichier neuf au-delà de 2 Mo.
    if std::fs::metadata(&path).map(|m| m.len() > 2_000_000).unwrap_or(false) {
        let _ = std::fs::rename(&path, path.with_extension("log.old"));
    }
    let file = std::fs::OpenOptions::new().create(true).append(true).open(&path).ok();
    let _ = LOGGER.set(Logger { file: Mutex::new(file), ring: Mutex::new(VecDeque::new()), debug });
    let _ = log::set_logger(LOGGER.get().unwrap());
    log::set_max_level(if debug { log::LevelFilter::Debug } else { log::LevelFilter::Info });
}

pub fn attach(app: AppHandle) {
    let _ = APP.set(app);
}

pub fn recent() -> Vec<LogLine> {
    LOGGER.get().map(|l| l.ring.lock().iter().cloned().collect()).unwrap_or_default()
}

impl log::Log for Logger {
    fn enabled(&self, m: &log::Metadata) -> bool {
        let ours = m.target().starts_with("flipdeck");
        (ours && (self.debug || m.level() <= log::Level::Info)) || m.level() <= log::Level::Warn
    }

    fn log(&self, r: &log::Record) {
        if !self.enabled(r.metadata()) {
            return;
        }
        let line = LogLine {
            time: chrono::Local::now().format("%H:%M:%S%.3f").to_string(),
            level: r.level().to_string(),
            message: r.args().to_string(),
        };
        let text = format!("{} {:5} {}", line.time, line.level, line.message);
        println!("{text}");
        if let Some(f) = self.file.lock().as_mut() {
            let _ = writeln!(f, "{text}");
        }
        {
            let mut ring = self.ring.lock();
            if ring.len() >= 800 {
                ring.pop_front();
            }
            ring.push_back(line.clone());
        }
        if let Some(app) = APP.get() {
            let _ = app.emit("log", line);
        }
    }

    fn flush(&self) {}
}
