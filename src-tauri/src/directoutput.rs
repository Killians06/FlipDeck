//! Accès à DirectOutput.dll (driver Logitech Flight Instrument Panel x64, v8.0.134.0).
//! La DLL est chargée dynamiquement à partir du chemin indiqué dans le registre.
//! Les callbacks du driver ne font que poster un message au moteur ([`crate::engine`]).

use crate::engine::Msg;
use std::sync::mpsc::Sender;
use std::sync::OnceLock;

pub type Device = usize;

static TX: OnceLock<Sender<Msg>> = OnceLock::new();

fn post(m: Msg) {
    if let Some(tx) = TX.get() {
        let _ = tx.send(m);
    }
}

#[cfg(windows)]
mod imp {
    use super::*;
    use anyhow::{anyhow, bail, Result};
    use libloading::Library;
    use std::ffi::c_void;

    pub const S_OK: i32 = 0;
    /// Le driver refuse de dessiner sur une page qui n'est pas affichée.
    const E_PAGE_NOT_ACTIVE: i32 = 0xFF040001u32 as i32;
    const FLAG_SET_AS_ACTIVE: u32 = 0x1;

    #[repr(C)]
    #[derive(Default, Clone, Copy, PartialEq, Eq)]
    pub struct Guid {
        d1: u32,
        d2: u16,
        d3: u16,
        d4: [u8; 8],
    }

    /// {3E083CD8-6A37-4A58-80A8-3D6A2C07513E}
    pub const FIP_TYPE: Guid = Guid { d1: 0x3E083CD8, d2: 0x6A37, d3: 0x4A58, d4: [0x80, 0xA8, 0x3D, 0x6A, 0x2C, 0x07, 0x51, 0x3E] };

    impl std::fmt::Display for Guid {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            let d = self.d4;
            write!(f, "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}", self.d1, self.d2, self.d3, d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7])
        }
    }

    type DeviceCb = extern "system" fn(*mut c_void, u8, *mut c_void);
    type EnumCb = extern "system" fn(*mut c_void, *mut c_void);
    type PageCb = extern "system" fn(*mut c_void, u32, u8, *mut c_void);
    type SoftButtonCb = extern "system" fn(*mut c_void, u32, *mut c_void);

    struct Api {
        _lib: Library,
        deinitialize: unsafe extern "system" fn() -> i32,
        register_page_cb: unsafe extern "system" fn(*mut c_void, PageCb, *mut c_void) -> i32,
        register_button_cb: unsafe extern "system" fn(*mut c_void, SoftButtonCb, *mut c_void) -> i32,
        get_device_type: unsafe extern "system" fn(*mut c_void, *mut Guid) -> i32,
        // Absents des très anciennes versions du driver : facultatifs.
        get_serial: Option<unsafe extern "system" fn(*mut c_void, *mut u16, u32) -> i32>,
        get_instance: Option<unsafe extern "system" fn(*mut c_void, *mut Guid) -> i32>,
        // Signature réelle (exemple officiel du SDK) : pas de nom de page, malgré l'en-tête.
        add_page: unsafe extern "system" fn(*mut c_void, u32, u32) -> i32,
        remove_page: unsafe extern "system" fn(*mut c_void, u32) -> i32,
        set_led: unsafe extern "system" fn(*mut c_void, u32, u32, u32) -> i32,
        set_image: unsafe extern "system" fn(*mut c_void, u32, u32, u32, *const c_void) -> i32,
    }

    static API: OnceLock<Api> = OnceLock::new();

    fn api() -> Result<&'static Api> {
        API.get().ok_or_else(|| anyhow!("DirectOutput non initialisé"))
    }

    pub fn find_dll() -> Result<std::path::PathBuf> {
        use winreg::enums::HKEY_LOCAL_MACHINE;
        use winreg::RegKey;
        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
        for key in [r"SOFTWARE\Logitech\DirectOutput", r"SOFTWARE\Saitek\DirectOutput"] {
            if let Ok(k) = hklm.open_subkey(key) {
                if let Ok(p) = k.get_value::<String, _>("DirectOutput") {
                    let p = std::path::PathBuf::from(p);
                    if p.exists() {
                        return Ok(p);
                    }
                }
            }
        }
        let fallback = std::path::PathBuf::from(r"C:\Program Files\Logitech\DirectOutput\DirectOutput.dll");
        if fallback.exists() {
            return Ok(fallback);
        }
        bail!("DirectOutput.dll introuvable. Installe le driver Logitech « Flight Instrument Panel » x64 (8.0.134.0).")
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Charge la DLL, initialise le driver et énumère les périphériques.
    /// Renvoie les périphériques présents au démarrage.
    pub fn init(tx: Sender<Msg>) -> Result<Vec<Device>> {
        let _ = TX.set(tx);
        let path = find_dll()?;
        log::info!("DirectOutput.dll : {}", path.display());
        unsafe {
            let lib = Library::new(&path)?;
            macro_rules! sym {
                ($name:literal) => {
                    *lib.get(concat!($name, "\0").as_bytes())
                        .map_err(|e| anyhow!("{} absent de la DLL : {e}", $name))?
                };
            }
            let initialize: unsafe extern "system" fn(*const u16) -> i32 = sym!("DirectOutput_Initialize");
            let register_device_cb: unsafe extern "system" fn(DeviceCb, *mut c_void) -> i32 = sym!("DirectOutput_RegisterDeviceCallback");
            let enumerate: unsafe extern "system" fn(EnumCb, *mut c_void) -> i32 = sym!("DirectOutput_Enumerate");
            let api = Api {
                deinitialize: sym!("DirectOutput_Deinitialize"),
                register_page_cb: sym!("DirectOutput_RegisterPageCallback"),
                register_button_cb: sym!("DirectOutput_RegisterSoftButtonCallback"),
                get_device_type: sym!("DirectOutput_GetDeviceType"),
                get_serial: lib.get(b"DirectOutput_GetSerialNumber\0").ok().map(|f| *f),
                get_instance: lib.get(b"DirectOutput_GetDeviceInstance\0").ok().map(|f| *f),
                add_page: sym!("DirectOutput_AddPage"),
                remove_page: sym!("DirectOutput_RemovePage"),
                set_led: sym!("DirectOutput_SetLed"),
                set_image: sym!("DirectOutput_SetImage"),
                _lib: lib,
            };
            let _ = API.set(api);

            let name = wide("FlipDeck");
            let hr = initialize(name.as_ptr());
            log::info!("DirectOutput_Initialize -> 0x{hr:08X}");
            if hr != S_OK {
                bail!("DirectOutput_Initialize a échoué (0x{hr:08X})");
            }
            let hr = register_device_cb(on_device, std::ptr::null_mut());
            log::info!("RegisterDeviceCallback -> 0x{hr:08X}");

            ENUMERATED.lock().clear();
            let hr = enumerate(on_enumerate, std::ptr::null_mut());
            let found = ENUMERATED.lock().clone();
            log::info!("Enumerate -> 0x{hr:08X}, {} périphérique(s)", found.len());
            Ok(found)
        }
    }

    static ENUMERATED: parking_lot::Mutex<Vec<Device>> = parking_lot::Mutex::new(Vec::new());

    extern "system" fn on_enumerate(dev: *mut c_void, _ctx: *mut c_void) {
        ENUMERATED.lock().push(dev as Device);
    }

    extern "system" fn on_device(dev: *mut c_void, added: u8, _ctx: *mut c_void) {
        let added = added != 0;
        log::info!("Périphérique 0x{:X} {}", dev as usize, if added { "branché" } else { "débranché" });
        post(if added { Msg::DeviceAdded(dev as Device) } else { Msg::DeviceRemoved(dev as Device) });
    }

    extern "system" fn on_buttons(dev: *mut c_void, buttons: u32, _ctx: *mut c_void) {
        post(Msg::Buttons(dev as Device, buttons));
    }

    extern "system" fn on_page(dev: *mut c_void, page: u32, activated: u8, _ctx: *mut c_void) {
        post(Msg::PageActivated(dev as Device, page, activated != 0));
    }

    /// Identifiant stable du FIP : numéro de série, sinon GUID d'instance DirectInput.
    pub fn serial(dev: Device) -> String {
        if let Ok(a) = api() {
            if let Some(f) = a.get_serial {
                let mut buf = [0u16; 64];
                let hr = unsafe { f(dev as *mut c_void, buf.as_mut_ptr(), buf.len() as u32) };
                let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
                let s = String::from_utf16_lossy(&buf[..len]).trim().to_string();
                if hr == S_OK && !s.is_empty() {
                    return s;
                }
            }
            if let Some(f) = a.get_instance {
                let mut g = Guid::default();
                if unsafe { f(dev as *mut c_void, &mut g) } == S_OK && g != Guid::default() {
                    return g.to_string();
                }
            }
        }
        format!("handle-{dev:X}")
    }

    pub fn is_fip(dev: Device) -> bool {
        let Ok(a) = api() else { return false };
        let mut g = Guid::default();
        unsafe { (a.get_device_type)(dev as *mut c_void, &mut g) };
        log::info!("Type du périphérique 0x{dev:X} : {g}");
        g == FIP_TYPE
    }

    /// Branche les callbacks boutons et pages du périphérique.
    pub fn register(dev: Device) -> Result<()> {
        let a = api()?;
        let d = dev as *mut c_void;
        unsafe {
            check((a.register_button_cb)(d, on_buttons, std::ptr::null_mut()), "RegisterSoftButtonCallback");
            check((a.register_page_cb)(d, on_page, std::ptr::null_mut()), "RegisterPageCallback");
        }
        Ok(())
    }

    /// Ajoute une page DirectOutput (éventuellement active).
    pub fn add_page(dev: Device, page: u32, active: bool) -> Result<()> {
        let a = api()?;
        let hr = unsafe { (a.add_page)(dev as *mut c_void, page, if active { FLAG_SET_AS_ACTIVE } else { 0 }) };
        if hr != S_OK {
            bail!("AddPage({page}) a échoué (0x{hr:08X})");
        }
        log::debug!("AddPage({page}, actif={active}) OK");
        Ok(())
    }

    pub fn remove_page(dev: Device, page: u32) {
        if let Ok(a) = api() {
            let hr = unsafe { (a.remove_page)(dev as *mut c_void, page) };
            log::debug!("RemovePage({page}) -> 0x{hr:08X}");
        }
    }

    pub fn set_led(dev: Device, page: u32, index: u32, on: bool) {
        if let Ok(a) = api() {
            unsafe { (a.set_led)(dev as *mut c_void, page, index, on as u32) };
        }
    }

    /// `bgr` : 320×240 BGR 24 bits, lignes de bas en haut.
    pub fn set_image(dev: Device, page: u32, bgr: &[u8]) {
        if let Ok(a) = api() {
            let hr = unsafe { (a.set_image)(dev as *mut c_void, page, 0, bgr.len() as u32, bgr.as_ptr() as *const c_void) };
            if hr == E_PAGE_NOT_ACTIVE {
                log::debug!("SetImage({page}) : page inactive");
            } else if hr != S_OK {
                log::warn!("SetImage -> 0x{hr:08X}");
            }
        }
    }

    pub fn deinit() {
        if let Ok(a) = api() {
            unsafe { (a.deinitialize)() };
        }
    }

    fn check(hr: i32, what: &str) {
        if hr != S_OK {
            log::warn!("{what} -> 0x{hr:08X}");
        } else {
            log::info!("{what} OK");
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    pub fn init(tx: Sender<Msg>) -> anyhow::Result<Vec<Device>> {
        let _ = TX.set(tx);
        anyhow::bail!("Le Flight Instrument Panel n'est géré que sous Windows")
    }
    pub fn is_fip(_: Device) -> bool {
        false
    }
    pub fn serial(dev: Device) -> String {
        format!("handle-{dev:X}")
    }
    pub fn register(_: Device) -> anyhow::Result<()> {
        Ok(())
    }
    pub fn add_page(_: Device, _: u32, _: bool) -> anyhow::Result<()> {
        Ok(())
    }
    pub fn remove_page(_: Device, _: u32) {}
    pub fn set_led(_: Device, _: u32, _: u32, _: bool) {}
    pub fn set_image(_: Device, _: u32, _: &[u8]) {}
    pub fn deinit() {}
}

pub use imp::*;
