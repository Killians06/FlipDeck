//! Informations système affichables sur le FIP : CPU, RAM, GPU, VRAM, réseau, disque, heure.
//! Un thread les mesure une fois par seconde, seulement si une page en affiche.
//! GPU et VRAM passent par les compteurs de performance de Windows (comme le Gestionnaire
//! des tâches) : ça marche avec les cartes NVIDIA, AMD et Intel, sans pilote particulier.

use parking_lot::RwLock;
use serde::Serialize;
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};
use sysinfo::{CpuRefreshKind, Disks, MemoryRefreshKind, Networks, RefreshKind, System};

pub const HISTORY: usize = 60;

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Metrics {
    /// 0..100
    pub cpu: Option<f32>,
    pub ram_used: u64,
    pub ram_total: u64,
    /// 0..100
    pub gpu: Option<f32>,
    pub gpu_name: Option<String>,
    pub vram_used: Option<u64>,
    pub vram_total: Option<u64>,
    /// Octets par seconde.
    pub net_down: f64,
    pub net_up: f64,
    /// Disque système.
    pub disk_free: u64,
    pub disk_total: u64,
    /// Historique (fractions 0..1) pour les petites courbes, du plus ancien au plus récent.
    #[serde(skip)]
    pub history: std::collections::HashMap<&'static str, VecDeque<f32>>,
}

/// Valeur prête à afficher pour une information.
pub struct Reading {
    pub label: String,
    pub value: String,
    pub detail: Option<String>,
    /// Remplissage de la barre (0..1) ; None : pas de barre.
    pub fraction: Option<f32>,
    /// La barre change de couleur au-delà de 75 % et 90 %.
    pub alert: bool,
}

fn gb(bytes: u64) -> String {
    let g = bytes as f64 / 1_073_741_824.0;
    if g >= 100.0 { format!("{g:.0}") } else { format!("{g:.1}").replace('.', ",") }
}

fn rate(bps: f64) -> String {
    let (v, unit) = if bps >= 1_048_576.0 { (bps / 1_048_576.0, "Mo/s") } else { (bps / 1024.0, "Ko/s") };
    if v >= 100.0 { format!("{v:.0} {unit}") } else { format!("{v:.1} {unit}").replace('.', ",") }
}

impl Metrics {
    pub fn reading(&self, id: &str) -> Reading {
        let frac = |used: u64, total: u64| if total > 0 { Some(used as f32 / total as f32) } else { None };
        let none = |label: &str| Reading { label: label.into(), value: "—".into(), detail: Some("indisponible".into()), fraction: None, alert: false };
        match id {
            "cpu" => match self.cpu {
                Some(c) => Reading { label: "CPU".into(), value: format!("{c:.0} %"), detail: None, fraction: Some(c / 100.0), alert: true },
                None => none("CPU"),
            },
            "ram" => Reading {
                label: "RAM".into(),
                value: format!("{} / {} Go", gb(self.ram_used), gb(self.ram_total)),
                detail: None,
                fraction: frac(self.ram_used, self.ram_total),
                alert: true,
            },
            "gpu" => match self.gpu {
                Some(g) => Reading { label: "GPU".into(), value: format!("{g:.0} %"), detail: self.gpu_name.clone(), fraction: Some(g / 100.0), alert: true },
                None => none("GPU"),
            },
            "vram" => match (self.vram_used, self.vram_total) {
                (Some(u), Some(t)) if t > 0 => Reading {
                    label: "VRAM".into(),
                    value: format!("{} / {} Go", gb(u), gb(t)),
                    detail: None,
                    fraction: frac(u, t),
                    alert: true,
                },
                (Some(u), _) => Reading { label: "VRAM".into(), value: format!("{} Go", gb(u)), detail: None, fraction: None, alert: false },
                _ => none("VRAM"),
            },
            "net" => {
                let peak = self.history.get("net").and_then(|h| h.iter().cloned().reduce(f32::max)).unwrap_or(0.0);
                Reading {
                    label: "Réseau".into(),
                    value: format!("↓ {}", rate(self.net_down)),
                    detail: Some(format!("↑ {}", rate(self.net_up))),
                    fraction: if peak > 0.0 { self.history.get("net").and_then(|h| h.back()).map(|v| v / peak) } else { Some(0.0) },
                    alert: false,
                }
            }
            "disk" => Reading {
                label: "Disque".into(),
                value: format!("{} Go libres", gb(self.disk_free)),
                detail: Some(format!("sur {} Go", gb(self.disk_total))),
                fraction: frac(self.disk_total.saturating_sub(self.disk_free), self.disk_total),
                alert: true,
            },
            "clock" => {
                let now = chrono::Local::now();
                const DAYS: [&str; 7] = ["lun.", "mar.", "mer.", "jeu.", "ven.", "sam.", "dim."];
                const MONTHS: [&str; 12] = ["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."];
                use chrono::Datelike;
                let date = format!("{} {} {}", DAYS[now.weekday().num_days_from_monday() as usize], now.day(), MONTHS[now.month0() as usize]);
                Reading { label: "Heure".into(), value: now.format("%H:%M").to_string(), detail: Some(date), fraction: None, alert: false }
            }
            other => none(other),
        }
    }

    fn push(&mut self, key: &'static str, v: f32) {
        let h = self.history.entry(key).or_default();
        if h.len() >= HISTORY {
            h.pop_front();
        }
        h.push_back(v);
    }
}

pub type Shared = Arc<RwLock<Metrics>>;

/// Lance la mesure. `wanted` dit si une page affiche des infos ; `on_update` est appelé après chaque mesure.
pub fn spawn(store: Shared, wanted: impl Fn() -> bool + Send + 'static, on_update: impl Fn() + Send + 'static) {
    std::thread::Builder::new()
        .name("flipdeck-metrics".into())
        .spawn(move || {
            let mut sampler: Option<Sampler> = None;
            loop {
                if wanted() {
                    let s = sampler.get_or_insert_with(Sampler::new);
                    s.sample(&store);
                    on_update();
                } else {
                    // Personne ne regarde : on libère tout (compteurs Windows compris).
                    sampler = None;
                }
                std::thread::sleep(Duration::from_secs(1));
            }
        })
        .expect("thread des mesures");
}

struct Sampler {
    sys: System,
    nets: Networks,
    disks: Disks,
    last: Instant,
    gpu: gpu::Gpu,
}

impl Sampler {
    fn new() -> Self {
        let sys = System::new_with_specifics(
            RefreshKind::nothing()
                .with_cpu(CpuRefreshKind::nothing().with_cpu_usage())
                .with_memory(MemoryRefreshKind::nothing().with_ram()),
        );
        Sampler { sys, nets: Networks::new_with_refreshed_list(), disks: Disks::new_with_refreshed_list(), last: Instant::now(), gpu: gpu::Gpu::new() }
    }

    fn sample(&mut self, store: &Shared) {
        self.sys.refresh_cpu_usage();
        self.sys.refresh_memory();
        self.nets.refresh(true);
        self.disks.refresh(true);
        let dt = self.last.elapsed().as_secs_f64().max(0.2);
        self.last = Instant::now();

        let (mut rx, mut tx) = (0u64, 0u64);
        for (_, d) in &self.nets {
            rx += d.received();
            tx += d.transmitted();
        }
        let sys_drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
        let disk = self
            .disks
            .list()
            .iter()
            .find(|d| d.mount_point().to_string_lossy().to_uppercase().starts_with(&sys_drive.to_uppercase()))
            .or_else(|| self.disks.list().iter().find(|d| d.mount_point() == std::path::Path::new("/")))
            .or_else(|| self.disks.list().first());
        let g = self.gpu.sample();

        let mut m = store.write();
        m.cpu = Some(self.sys.global_cpu_usage());
        m.ram_used = self.sys.used_memory();
        m.ram_total = self.sys.total_memory();
        m.net_down = rx as f64 / dt;
        m.net_up = tx as f64 / dt;
        if let Some(d) = disk {
            m.disk_free = d.available_space();
            m.disk_total = d.total_space();
        }
        m.gpu = g.usage;
        m.gpu_name = g.name;
        m.vram_used = g.vram_used;
        m.vram_total = g.vram_total;

        let cpu = m.cpu.unwrap_or(0.0) / 100.0;
        let ram = if m.ram_total > 0 { m.ram_used as f32 / m.ram_total as f32 } else { 0.0 };
        let gpu_f = m.gpu.unwrap_or(0.0) / 100.0;
        let vram = match (m.vram_used, m.vram_total) {
            (Some(u), Some(t)) if t > 0 => u as f32 / t as f32,
            _ => 0.0,
        };
        let net = (m.net_down + m.net_up) as f32;
        m.push("cpu", cpu);
        m.push("ram", ram);
        m.push("gpu", gpu_f);
        m.push("vram", vram);
        m.push("net", net);
    }
}

#[derive(Default)]
struct GpuSample {
    usage: Option<f32>,
    name: Option<String>,
    vram_used: Option<u64>,
    vram_total: Option<u64>,
}

#[cfg(windows)]
mod gpu {
    use super::GpuSample;
    use windows_sys::Win32::System::Performance::*;

    const PDH_MORE_DATA: u32 = 0x8000_07D2;
    const PDH_FMT_NOCAP100: u32 = 0x8000;
    /// Statuts acceptés : PDH_CSTATUS_VALID_DATA (0) et PDH_CSTATUS_NEW_DATA (1).
    const VALID: [u32; 2] = [0, 1];
    type PdhQuery = isize;
    type PdhCounter = isize;

    /// Compteurs « GPU Engine » et « GPU Adapter Memory » de Windows.
    pub struct Gpu {
        query: PdhQuery,
        engine: PdhCounter,
        memory: PdhCounter,
        name: Option<String>,
        total: Option<u64>,
    }


    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    impl Gpu {
        pub fn new() -> Self {
            let (name, total) = adapter_info();
            let mut g = Gpu { query: 0, engine: 0, memory: 0, name, total };
            unsafe {
                let r = PdhOpenQueryW(std::ptr::null(), 0, &mut g.query);
                if r != 0 {
                    log::warn!("GPU : PdhOpenQuery -> 0x{r:08X}");
                    g.query = 0;
                    return g;
                }
                let e = wide(r"\GPU Engine(*engtype_3D)\Utilization Percentage");
                let r = PdhAddEnglishCounterW(g.query, e.as_ptr(), 0, &mut g.engine);
                if r != 0 {
                    log::warn!("GPU : compteur « GPU Engine » indisponible (0x{r:08X})");
                    g.engine = 0;
                }
                let m = wide(r"\GPU Adapter Memory(*)\Dedicated Usage");
                let r = PdhAddEnglishCounterW(g.query, m.as_ptr(), 0, &mut g.memory);
                if r != 0 {
                    log::warn!("GPU : compteur « GPU Adapter Memory » indisponible (0x{r:08X})");
                    g.memory = 0;
                }
                PdhCollectQueryData(g.query);
                log::info!("GPU : {} — VRAM totale {}", g.name.as_deref().unwrap_or("carte inconnue"), g.total.map_or("inconnue".into(), |t| format!("{} Mo", t >> 20)));
            }
            g
        }

        pub fn sample(&mut self) -> GpuSample {
            let mut out = GpuSample { name: self.name.clone(), vram_total: self.total, ..Default::default() };
            if self.query == 0 || unsafe { PdhCollectQueryData(self.query) } != 0 {
                return out;
            }
            if self.engine != 0 {
                // Somme des moteurs 3D de tous les processus, comme le Gestionnaire des tâches.
                out.usage = sum(self.engine, PDH_FMT_DOUBLE).map(|v| (v as f32).clamp(0.0, 100.0));
            }
            if self.memory != 0 {
                out.vram_used = sum(self.memory, PDH_FMT_LARGE).map(|v| v as u64);
            }
            out
        }
    }

    impl Drop for Gpu {
        fn drop(&mut self) {
            if self.query != 0 {
                unsafe { PdhCloseQuery(self.query) };
            }
        }
    }

    fn sum(counter: PdhCounter, fmt: u32) -> Option<f64> {
        unsafe {
            let (mut size, mut count) = (0u32, 0u32);
            let r = PdhGetFormattedCounterArrayW(counter, fmt | PDH_FMT_NOCAP100, &mut size, &mut count, std::ptr::null_mut());
            if r != PDH_MORE_DATA || size == 0 {
                log::debug!("GPU : PdhGetFormattedCounterArray -> 0x{r:08X}, {size} octets");
                return None;
            }
            // Tampon aligné : il contient le tableau suivi des noms d'instances.
            let mut buf = vec![0u64; (size as usize).div_ceil(8)];
            let items = buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
            if PdhGetFormattedCounterArrayW(counter, fmt | PDH_FMT_NOCAP100, &mut size, &mut count, items) != 0 {
                return None;
            }
            let mut total = 0.0;
            for i in 0..count as usize {
                let v = &(*items.add(i)).FmtValue;
                if !VALID.contains(&v.CStatus) {
                    continue;
                }
                total += if fmt == PDH_FMT_LARGE { v.Anonymous.largeValue as f64 } else { v.Anonymous.doubleValue };
            }
            Some(total)
        }
    }

    /// Nom de la carte graphique et quantité de VRAM, lus dans le registre du pilote d'affichage
    /// (la plus grosse carte si plusieurs).
    fn adapter_info() -> (Option<String>, Option<u64>) {
        use winreg::enums::HKEY_LOCAL_MACHINE;
        use winreg::RegKey;
        let class = r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
        let Ok(root) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(class) else { return (None, None) };
        let mut best: (Option<String>, Option<u64>) = (None, None);
        for key in root.enum_keys().flatten() {
            let Ok(k) = root.open_subkey(&key) else { continue };
            let mem: Option<u64> = k
                .get_value::<u64, _>("HardwareInformation.qwMemorySize")
                .ok()
                .or_else(|| k.get_value::<u32, _>("HardwareInformation.MemorySize").ok().map(u64::from));
            let name: Option<String> = k.get_value("DriverDesc").ok();
            if mem.unwrap_or(0) > best.1.unwrap_or(0) {
                best = (name, mem);
            }
        }
        best
    }
}

#[cfg(not(windows))]
mod gpu {
    use super::GpuSample;
    pub struct Gpu;
    impl Gpu {
        pub fn new() -> Self {
            Gpu
        }
        pub fn sample(&mut self) -> GpuSample {
            GpuSample::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn readings() {
        let mut m = Metrics { cpu: Some(42.4), ram_used: 12 << 30, ram_total: 32 << 30, net_down: 2_500_000.0, ..Default::default() };
        m.push("net", 2_500_000.0);
        assert_eq!(m.reading("cpu").value, "42 %");
        assert_eq!(m.reading("ram").value, "12,0 / 32,0 Go");
        assert_eq!(m.reading("net").value, "↓ 2,4 Mo/s");
        assert_eq!(m.reading("gpu").value, "—");
        assert!(m.reading("clock").value.contains(':'));
    }

    #[test]
    fn sampler_runs() {
        let store: Shared = Default::default();
        let mut s = Sampler::new();
        s.sample(&store);
        assert!(store.read().ram_total > 0);
    }
}
