//! Sorties audio de Windows : liste, sortie par défaut, volume.
//! - La liste et le volume passent par l'API officielle MMDevice (COM).
//! - Changer la sortie par défaut n'a pas d'API publique : comme EarTrumpet ou SoundSwitch,
//!   on passe par l'interface interne IPolicyConfig, stable depuis Windows 7.
//! Tout l'accès COM se fait sur un seul thread, qui interroge Windows toutes les 2 secondes.

use parking_lot::RwLock;
use serde::Serialize;
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AudioDevice {
    /// Identifiant Windows du point de terminaison (stable d'un démarrage à l'autre).
    pub id: String,
    /// Nom court, celui affiché dans les paramètres de son (« Haut-parleurs », « Casque »…).
    pub name: String,
    /// Carte ou appareil (« Realtek(R) Audio »).
    pub detail: String,
    /// speakers | headphones | headset | hdmi | spdif | other
    pub kind: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AudioSnapshot {
    pub available: bool,
    pub devices: Vec<AudioDevice>,
    /// Volume de la sortie par défaut, 0..1.
    pub volume: Option<f32>,
    pub muted: bool,
}

impl AudioSnapshot {
    pub fn default_device(&self) -> Option<&AudioDevice> {
        self.devices.iter().find(|d| d.is_default)
    }
    pub fn name_of(&self, id: &str) -> Option<&str> {
        self.devices.iter().find(|d| d.id == id).map(|d| d.name.as_str())
    }
}

pub enum AudioCmd {
    /// Sortie précise.
    Set(String),
    /// Bascule entre ces sorties (la suivante de la liste après celle en cours).
    Toggle(Vec<String>),
    /// Sortie suivante parmi toutes les sorties actives.
    Next,
}

pub struct AudioService {
    snapshot: RwLock<Arc<AudioSnapshot>>,
    tx: Sender<AudioCmd>,
}

impl AudioService {
    /// Démarre le thread audio. `on_change` est appelé quand la liste, la sortie ou le volume change.
    pub fn start(on_change: impl Fn() + Send + 'static) -> Arc<Self> {
        let (tx, rx) = mpsc::channel::<AudioCmd>();
        let svc = Arc::new(AudioService { snapshot: RwLock::new(Arc::new(AudioSnapshot::default())), tx });
        let weak = Arc::downgrade(&svc);
        std::thread::Builder::new()
            .name("flipdeck-audio".into())
            .spawn(move || {
                let backend = imp::Backend::new();
                let mut last = AudioSnapshot::default();
                let mut first = true;
                loop {
                    let cmd = rx.recv_timeout(Duration::from_secs(2));
                    let Some(svc) = weak.upgrade() else { break };
                    if let Ok(cmd) = cmd {
                        backend.run(cmd, &last);
                        // Laisse Windows prendre en compte le changement avant de relire.
                        std::thread::sleep(Duration::from_millis(80));
                    } else if let Err(mpsc::RecvTimeoutError::Disconnected) = cmd {
                        break;
                    }
                    let snap = backend.snapshot();
                    if first || snap != last {
                        first = false;
                        *svc.snapshot.write() = Arc::new(snap.clone());
                        last = snap;
                        on_change();
                    }
                }
            })
            .expect("thread audio");
        svc
    }

    pub fn snapshot(&self) -> Arc<AudioSnapshot> {
        self.snapshot.read().clone()
    }

    pub fn send(&self, cmd: AudioCmd) {
        let _ = self.tx.send(cmd);
    }
}

/// Sur une page Son, les boutons configurés gardent leur ligne et les lignes libres
/// affichent les sorties, à partir de `offset` (défilement à la molette gauche).
#[derive(Debug, Default, Clone)]
pub struct AudioLayout {
    pub row_device: [Option<AudioDevice>; 6],
    pub more_above: bool,
    pub more_below: bool,
    pub first_free: Option<usize>,
    pub last_free: Option<usize>,
}

impl AudioLayout {
    pub fn free_rows(page: &crate::config::Page) -> Vec<usize> {
        (0..6).filter(|&r| page.buttons[r].is_empty()).collect()
    }

    /// Décalage maximal utile pour cette page.
    pub fn max_offset(page: &crate::config::Page, snap: &AudioSnapshot) -> usize {
        snap.devices.len().saturating_sub(Self::free_rows(page).len())
    }

    pub fn compute(page: &crate::config::Page, snap: &AudioSnapshot, offset: usize) -> Self {
        let mut l = AudioLayout::default();
        let free = Self::free_rows(page);
        l.first_free = free.first().copied();
        l.last_free = free.last().copied();
        let start = offset.min(Self::max_offset(page, snap));
        for (i, &row) in free.iter().enumerate() {
            l.row_device[row] = snap.devices.get(start + i).cloned();
        }
        l.more_above = start > 0;
        l.more_below = start + free.len() < snap.devices.len();
        l
    }
}

/// Prochaine sortie d'une bascule : celle qui suit la sortie actuelle dans la liste.
pub fn toggle_target(list: &[String], current: Option<&str>) -> Option<String> {
    if list.is_empty() {
        return None;
    }
    let i = current.and_then(|c| list.iter().position(|d| d == c));
    Some(match i {
        Some(i) => list[(i + 1) % list.len()].clone(),
        None => list[0].clone(),
    })
}

#[cfg(windows)]
mod imp {
    use super::{toggle_target, AudioCmd, AudioDevice, AudioSnapshot};
    use std::ffi::c_void;

    type Hr = i32;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Guid(u32, u16, u16, [u8; 8]);

    const fn guid(v: u128) -> Guid {
        Guid((v >> 96) as u32, (v >> 80) as u16, (v >> 64) as u16, (v as u64).to_be_bytes())
    }

    const CLSID_MM_DEVICE_ENUMERATOR: Guid = guid(0xBCDE0395_E52F_467C_8E3D_C4579291692E);
    const IID_IMM_DEVICE_ENUMERATOR: Guid = guid(0xA95664D2_9614_4F35_A746_DE8DB63617E6);
    const IID_IAUDIO_ENDPOINT_VOLUME: Guid = guid(0x5CDF2C82_841E_4546_9722_0CF74078229A);
    const CLSID_POLICY_CONFIG_CLIENT: Guid = guid(0x870AF99C_171D_4F9E_AF0D_E63DF40C2BC9);
    const IID_IPOLICY_CONFIG: Guid = guid(0xF8679F50_850A_41CF_9C72_430F290290C8);

    #[repr(C)]
    struct PropertyKey {
        fmtid: Guid,
        pid: u32,
    }
    /// Nom choisi par l'utilisateur (« Haut-parleurs », « Casque »).
    const PKEY_DEVICE_DESC: PropertyKey = PropertyKey { fmtid: guid(0xA45C254E_DF1C_4EFD_8020_67D146A850E0), pid: 2 };
    /// Nom de la carte ou de l'appareil (« Realtek(R) Audio »).
    const PKEY_INTERFACE_NAME: PropertyKey = PropertyKey { fmtid: guid(0x026E516E_B814_414B_83CD_856D6FEF4822), pid: 2 };
    const PKEY_FORM_FACTOR: PropertyKey = PropertyKey { fmtid: guid(0x1DA5D803_D492_4EDD_8C23_E0C0FFEE7F0E), pid: 0 };

    const E_RENDER: i32 = 0;
    const DEVICE_STATE_ACTIVE: u32 = 1;
    const CLSCTX_ALL: u32 = 0x17;
    const STGM_READ: u32 = 0;
    const VT_UI4: u16 = 19;
    const VT_LPWSTR: u16 = 31;

    /// PROPVARIANT réduit à ce qu'on lit (type + valeur), taille réelle 24 octets en 64 bits.
    #[repr(C)]
    struct PropVariant {
        vt: u16,
        _r: [u16; 3],
        data: usize,
        _pad: usize,
    }

    #[link(name = "ole32")]
    extern "system" {
        fn CoInitializeEx(reserved: *const c_void, coinit: u32) -> Hr;
        fn CoCreateInstance(clsid: *const Guid, outer: *mut c_void, ctx: u32, iid: *const Guid, out: *mut *mut c_void) -> Hr;
        fn CoTaskMemFree(p: *const c_void);
        fn PropVariantClear(p: *mut PropVariant) -> Hr;
    }

    // ───── Tables de méthodes des interfaces COM utilisées ─────

    type Release = unsafe extern "system" fn(*mut c_void) -> u32;

    #[repr(C)]
    struct EnumeratorVtbl {
        _qi: usize,
        _add_ref: usize,
        release: Release,
        enum_audio_endpoints: unsafe extern "system" fn(*mut c_void, i32, u32, *mut *mut c_void) -> Hr,
        get_default_audio_endpoint: unsafe extern "system" fn(*mut c_void, i32, i32, *mut *mut c_void) -> Hr,
    }
    #[repr(C)]
    struct CollectionVtbl {
        _qi: usize,
        _add_ref: usize,
        release: Release,
        get_count: unsafe extern "system" fn(*mut c_void, *mut u32) -> Hr,
        item: unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> Hr,
    }
    #[repr(C)]
    struct DeviceVtbl {
        _qi: usize,
        _add_ref: usize,
        release: Release,
        activate: unsafe extern "system" fn(*mut c_void, *const Guid, u32, *mut c_void, *mut *mut c_void) -> Hr,
        open_property_store: unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> Hr,
        get_id: unsafe extern "system" fn(*mut c_void, *mut *mut u16) -> Hr,
    }
    #[repr(C)]
    struct PropertyStoreVtbl {
        _qi: usize,
        _add_ref: usize,
        release: Release,
        _get_count: usize,
        _get_at: usize,
        get_value: unsafe extern "system" fn(*mut c_void, *const PropertyKey, *mut PropVariant) -> Hr,
    }
    #[repr(C)]
    struct EndpointVolumeVtbl {
        _qi: usize,
        _add_ref: usize,
        release: Release,
        _register: usize,
        _unregister: usize,
        _get_channel_count: usize,
        _set_master_level: usize,
        _set_master_scalar: usize,
        _get_master_level: usize,
        get_master_scalar: unsafe extern "system" fn(*mut c_void, *mut f32) -> Hr,
        _set_channel_level: usize,
        _set_channel_scalar: usize,
        _get_channel_level: usize,
        _get_channel_scalar: usize,
        _set_mute: usize,
        get_mute: unsafe extern "system" fn(*mut c_void, *mut i32) -> Hr,
    }
    /// IPolicyConfig : seule SetDefaultEndpoint (11e méthode après IUnknown) nous sert.
    #[repr(C)]
    struct PolicyConfigVtbl {
        _qi: usize,
        _add_ref: usize,
        release: Release,
        _unused: [usize; 10],
        set_default_endpoint: unsafe extern "system" fn(*mut c_void, *const u16, i32) -> Hr,
    }

    /// Pointeur d'interface COM, relâché automatiquement.
    struct Com<V>(*mut c_void, std::marker::PhantomData<V>);

    impl<V> Com<V> {
        fn from(p: *mut c_void) -> Option<Self> {
            (!p.is_null()).then(|| Com(p, std::marker::PhantomData))
        }
        fn vtbl(&self) -> &V {
            unsafe { &**(self.0 as *const *const V) }
        }
    }

    impl<V> Drop for Com<V> {
        fn drop(&mut self) {
            // Toutes nos tables commencent par QueryInterface, AddRef, Release.
            unsafe {
                let release = *((*(self.0 as *const *const usize)).add(2) as *const Release);
                release(self.0);
            }
        }
    }

    pub struct Backend {
        enumerator: Option<Com<EnumeratorVtbl>>,
    }

    impl Backend {
        pub fn new() -> Self {
            unsafe {
                CoInitializeEx(std::ptr::null(), 0); // COINIT_MULTITHREADED
                let mut p = std::ptr::null_mut();
                let hr = CoCreateInstance(&CLSID_MM_DEVICE_ENUMERATOR, std::ptr::null_mut(), CLSCTX_ALL, &IID_IMM_DEVICE_ENUMERATOR, &mut p);
                if hr < 0 {
                    log::warn!("Audio : énumération des périphériques impossible (0x{hr:08X})");
                }
                Backend { enumerator: Com::from(p) }
            }
        }

        fn default_id(&self) -> Option<String> {
            let e = self.enumerator.as_ref()?;
            unsafe {
                let mut p = std::ptr::null_mut();
                if (e.vtbl().get_default_audio_endpoint)(e.0, E_RENDER, 0, &mut p) < 0 {
                    return None;
                }
                let dev = Com::<DeviceVtbl>::from(p)?;
                device_id(&dev)
            }
        }

        pub fn snapshot(&self) -> AudioSnapshot {
            let Some(e) = self.enumerator.as_ref() else { return AudioSnapshot::default() };
            let default = self.default_id();
            let mut out = AudioSnapshot { available: true, ..Default::default() };
            unsafe {
                let mut p = std::ptr::null_mut();
                if (e.vtbl().enum_audio_endpoints)(e.0, E_RENDER, DEVICE_STATE_ACTIVE, &mut p) < 0 {
                    return out;
                }
                let Some(coll) = Com::<CollectionVtbl>::from(p) else { return out };
                let mut n = 0u32;
                (coll.vtbl().get_count)(coll.0, &mut n);
                for i in 0..n {
                    let mut p = std::ptr::null_mut();
                    if (coll.vtbl().item)(coll.0, i, &mut p) < 0 {
                        continue;
                    }
                    let Some(dev) = Com::<DeviceVtbl>::from(p) else { continue };
                    let Some(id) = device_id(&dev) else { continue };
                    let (name, detail, form) = properties(&dev);
                    let is_default = default.as_deref() == Some(id.as_str());
                    if is_default {
                        let (v, m) = volume(&dev);
                        out.volume = v;
                        out.muted = m;
                    }
                    out.devices.push(AudioDevice {
                        id,
                        name: if name.is_empty() { "Sortie audio".into() } else { name },
                        detail,
                        kind: kind_of(form).into(),
                        is_default,
                    });
                }
            }
            out
        }

        pub fn run(&self, cmd: AudioCmd, last: &AudioSnapshot) {
            let current = self.default_id();
            let target = match cmd {
                AudioCmd::Set(id) => Some(id),
                AudioCmd::Toggle(list) => {
                    // On ignore les sorties débranchées.
                    let list: Vec<String> = list.into_iter().filter(|id| last.devices.iter().any(|d| &d.id == id)).collect();
                    toggle_target(&list, current.as_deref())
                }
                AudioCmd::Next => {
                    let all: Vec<String> = last.devices.iter().map(|d| d.id.clone()).collect();
                    toggle_target(&all, current.as_deref())
                }
            };
            let Some(target) = target else { return };
            if Some(&target) == current.as_ref() {
                return;
            }
            match set_default(&target) {
                Ok(()) => log::info!("Audio : sortie « {} »", last.name_of(&target).unwrap_or(&target)),
                Err(hr) => log::warn!("Audio : changement de sortie refusé (0x{hr:08X})"),
            }
        }
    }

    unsafe fn device_id(dev: &Com<DeviceVtbl>) -> Option<String> {
        let mut s: *mut u16 = std::ptr::null_mut();
        if (dev.vtbl().get_id)(dev.0, &mut s) < 0 || s.is_null() {
            return None;
        }
        let id = wide_to_string(s);
        CoTaskMemFree(s as *const c_void);
        Some(id)
    }

    unsafe fn wide_to_string(p: *const u16) -> String {
        let mut len = 0;
        while *p.add(len) != 0 {
            len += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(p, len))
    }

    unsafe fn properties(dev: &Com<DeviceVtbl>) -> (String, String, u32) {
        let mut p = std::ptr::null_mut();
        if (dev.vtbl().open_property_store)(dev.0, STGM_READ, &mut p) < 0 {
            return (String::new(), String::new(), 10);
        }
        let Some(store) = Com::<PropertyStoreVtbl>::from(p) else { return (String::new(), String::new(), 10) };
        let text = |key: &PropertyKey| -> String {
            let mut v = PropVariant { vt: 0, _r: [0; 3], data: 0, _pad: 0 };
            let mut s = String::new();
            if (store.vtbl().get_value)(store.0, key, &mut v) >= 0 && v.vt == VT_LPWSTR && v.data != 0 {
                s = wide_to_string(v.data as *const u16);
            }
            PropVariantClear(&mut v);
            s
        };
        let name = text(&PKEY_DEVICE_DESC);
        let detail = text(&PKEY_INTERFACE_NAME);
        let mut v = PropVariant { vt: 0, _r: [0; 3], data: 0, _pad: 0 };
        let mut form = 10;
        if (store.vtbl().get_value)(store.0, &PKEY_FORM_FACTOR, &mut v) >= 0 && v.vt == VT_UI4 {
            form = v.data as u32;
        }
        PropVariantClear(&mut v);
        (name, detail, form)
    }

    unsafe fn volume(dev: &Com<DeviceVtbl>) -> (Option<f32>, bool) {
        let mut p = std::ptr::null_mut();
        if (dev.vtbl().activate)(dev.0, &IID_IAUDIO_ENDPOINT_VOLUME, CLSCTX_ALL, std::ptr::null_mut(), &mut p) < 0 {
            return (None, false);
        }
        let Some(vol) = Com::<EndpointVolumeVtbl>::from(p) else { return (None, false) };
        let mut level = 0f32;
        let mut mute = 0i32;
        let ok = (vol.vtbl().get_master_scalar)(vol.0, &mut level) >= 0;
        (vol.vtbl().get_mute)(vol.0, &mut mute);
        (ok.then_some(level), mute != 0)
    }

    fn set_default(id: &str) -> Result<(), Hr> {
        unsafe {
            let mut p = std::ptr::null_mut();
            let hr = CoCreateInstance(&CLSID_POLICY_CONFIG_CLIENT, std::ptr::null_mut(), CLSCTX_ALL, &IID_IPOLICY_CONFIG, &mut p);
            let Some(pc) = Com::<PolicyConfigVtbl>::from(p) else { return Err(hr) };
            let w: Vec<u16> = id.encode_utf16().chain(std::iter::once(0)).collect();
            // Les trois rôles : console, multimédia et communications (appels, Discord…).
            for role in 0..3 {
                let hr = (pc.vtbl().set_default_endpoint)(pc.0, w.as_ptr(), role);
                if hr < 0 {
                    return Err(hr);
                }
            }
            Ok(())
        }
    }

    /// EndpointFormFactor de Windows.
    fn kind_of(form: u32) -> &'static str {
        match form {
            1 => "speakers",
            3 => "headphones",
            5 | 6 => "headset",
            9 => "hdmi",
            8 => "spdif",
            _ => "other",
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::{AudioCmd, AudioSnapshot};
    pub struct Backend;
    impl Backend {
        pub fn new() -> Self {
            Backend
        }
        pub fn snapshot(&self) -> AudioSnapshot {
            AudioSnapshot::default()
        }
        pub fn run(&self, _: AudioCmd, _: &AudioSnapshot) {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn toggle() {
        let l = vec!["a".to_string(), "b".to_string()];
        assert_eq!(toggle_target(&l, Some("a")).as_deref(), Some("b"));
        assert_eq!(toggle_target(&l, Some("b")).as_deref(), Some("a"));
        assert_eq!(toggle_target(&l, Some("z")).as_deref(), Some("a"));
        assert_eq!(toggle_target(&[], Some("a")), None);
    }
}
