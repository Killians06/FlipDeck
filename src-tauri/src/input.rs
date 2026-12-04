//! Envoi de touches, de texte et lancement de programmes (Windows).

use anyhow::{anyhow, bail, Result};

pub fn parse_key(token: &str) -> Result<u16> {
    let t = token.trim().to_uppercase();
    let named = match t.as_str() {
        "CTRL" | "CONTROL" => 0x11,
        "SHIFT" => 0x10,
        "ALT" => 0x12,
        "WIN" | "LWIN" | "META" | "SUPER" => 0x5B,
        "ENTER" | "RETURN" => 0x0D,
        "ESC" | "ESCAPE" => 0x1B,
        "TAB" => 0x09,
        "SPACE" => 0x20,
        "BACKSPACE" => 0x08,
        "DELETE" | "DEL" => 0x2E,
        "INSERT" | "INS" => 0x2D,
        "HOME" => 0x24,
        "END" => 0x23,
        "PAGEUP" => 0x21,
        "PAGEDOWN" => 0x22,
        "LEFT" => 0x25,
        "UP" => 0x26,
        "RIGHT" => 0x27,
        "DOWN" => 0x28,
        "PRINTSCREEN" => 0x2C,
        "PAUSE" => 0x13,
        "CAPSLOCK" => 0x14,
        "NUMLOCK" => 0x90,
        "SCROLLLOCK" => 0x91,
        "PLAYPAUSE" => 0xB3,
        "NEXT" => 0xB0,
        "PREV" => 0xB1,
        "STOP" => 0xB2,
        "MUTE" => 0xAD,
        "VOLDOWN" => 0xAE,
        "VOLUP" => 0xAF,
        "NUMMUL" => 0x6A,
        "NUMADD" => 0x6B,
        "NUMSUB" => 0x6D,
        "NUMDOT" => 0x6E,
        "NUMDIV" => 0x6F,
        _ => 0,
    };
    if named != 0 {
        return Ok(named);
    }
    if let Some(n) = t.strip_prefix("NUM").and_then(|d| d.parse::<u16>().ok()) {
        if n <= 9 {
            return Ok(0x60 + n);
        }
    }
    let chars: Vec<char> = t.chars().collect();
    if chars.len() == 1 && (chars[0].is_ascii_uppercase() || chars[0].is_ascii_digit()) {
        return Ok(chars[0] as u16);
    }
    if let Some(n) = t.strip_prefix('F').and_then(|d| d.parse::<u16>().ok()) {
        if (1..=24).contains(&n) {
            return Ok(0x70 + n - 1);
        }
    }
    if let Some(h) = t.strip_prefix("0X") {
        return u16::from_str_radix(h, 16).map_err(|_| anyhow!("Touche inconnue : '{token}'"));
    }
    bail!("Touche inconnue : '{token}'")
}

pub fn parse_combo(combo: &str) -> Result<Vec<u16>> {
    combo.split('+').filter(|s| !s.trim().is_empty()).map(parse_key).collect()
}

#[cfg(windows)]
mod imp {
    use super::*;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

    const EXTENDED: [u16; 20] = [0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x2D, 0x2E, 0x5B, 0x6F, 0x2C, 0xAD, 0xAE, 0xAF, 0xB0, 0xB1, 0xB2, 0xB3];

    fn key(vk: u16, up: bool) -> INPUT {
        let mut flags = if up { KEYEVENTF_KEYUP } else { 0 };
        if EXTENDED.contains(&vk) {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
        }
    }

    fn unicode(c: u16, up: bool) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT { wVk: 0, wScan: c, dwFlags: KEYEVENTF_UNICODE | if up { KEYEVENTF_KEYUP } else { 0 }, time: 0, dwExtraInfo: 0 },
            },
        }
    }

    fn send(inputs: &[INPUT]) {
        if inputs.is_empty() {
            return;
        }
        let sent = unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32) };
        if sent as usize != inputs.len() {
            log::warn!("SendInput : {sent}/{} événements envoyés ({})", inputs.len(), std::io::Error::last_os_error());
        }
    }

    /// Modificateurs d'abord, relâchés dans l'ordre inverse.
    pub fn send_combo(keys: &[u16]) {
        let mut v: Vec<INPUT> = keys.iter().map(|&k| key(k, false)).collect();
        v.extend(keys.iter().rev().map(|&k| key(k, true)));
        send(&v);
    }

    pub fn send_text(text: &str) {
        let mut v = Vec::new();
        for ch in text.chars() {
            match ch {
                '\r' => continue,
                '\n' => {
                    v.push(key(0x0D, false));
                    v.push(key(0x0D, true));
                }
                _ => {
                    let mut buf = [0u16; 2];
                    for &u in ch.encode_utf16(&mut buf).iter() {
                        v.push(unicode(u, false));
                        v.push(unicode(u, true));
                    }
                }
            }
        }
        send(&v);
    }

    pub fn shell_open(file: &str, args: &str) -> Result<()> {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let w = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
        let (op, f, a) = (w("open"), w(file), w(args));
        let r = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                op.as_ptr(),
                f.as_ptr(),
                if args.is_empty() { std::ptr::null() } else { a.as_ptr() },
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        if (r as isize) <= 32 {
            bail!("impossible d'ouvrir « {file} » (code {})", r as isize);
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    pub fn send_combo(keys: &[u16]) {
        log::info!("(simulation) touches {keys:?}");
    }
    pub fn send_text(text: &str) {
        log::info!("(simulation) texte {text:?}");
    }
    pub fn shell_open(file: &str, args: &str) -> Result<()> {
        std::process::Command::new("xdg-open").arg(file).args(args.split_whitespace()).spawn()?;
        Ok(())
    }
}

pub use imp::*;

/// Développe les variables `%NOM%` (comme Windows).
pub fn expand_env(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('%') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        match after.find('%') {
            Some(j) if j > 0 => {
                let name = &after[..j];
                match std::env::var(name) {
                    Ok(v) => out.push_str(&v),
                    Err(_) => {
                        out.push('%');
                        out.push_str(name);
                        out.push('%');
                    }
                }
                rest = &after[j + 1..];
            }
            _ => {
                out.push('%');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keys() {
        assert_eq!(parse_combo("CTRL+SHIFT+M").unwrap(), vec![0x11, 0x10, b'M' as u16]);
        assert_eq!(parse_key("f13").unwrap(), 0x7C);
        assert_eq!(parse_key("num5").unwrap(), 0x65);
        assert!(parse_key("BLA").is_err());
    }
    #[test]
    fn env() {
        std::env::set_var("FD_TEST", "x");
        assert_eq!(expand_env("a%FD_TEST%b%NOPE_ZZ%c 100%"), "axb%NOPE_ZZ%c 100%");
    }
}
