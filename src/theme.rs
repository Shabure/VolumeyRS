use crate::config::ThemeMode;
use std::ffi::c_void;
use std::ptr;
use std::sync::OnceLock;

const HKEY_CURRENT_USER: isize = -2147483647;
const KEY_READ: u32 = 0x20019;
const REG_DWORD: u32 = 4;

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryW(name: *const u16) -> *mut c_void;
    fn GetProcAddress(hmod: *mut c_void, name: *const u8) -> *mut c_void;
}

#[link(name = "advapi32")]
extern "system" {
    fn RegOpenKeyExW(
        hkey: isize,
        subkey: *const u16,
        options: u32,
        sam: u32,
        result: *mut isize,
    ) -> i32;
    fn RegQueryValueExW(
        hkey: isize,
        name: *const u16,
        reserved: *mut u32,
        typ: *mut u32,
        data: *mut u8,
        len: *mut u32,
    ) -> i32;
    fn RegCloseKey(hkey: isize) -> i32;
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn read_hkcu_dword(subkey: &str, name: &str) -> Option<u32> {
    unsafe {
        let mut hk: isize = 0;
        if RegOpenKeyExW(HKEY_CURRENT_USER, wide(subkey).as_ptr(), 0, KEY_READ, &mut hk) != 0 {
            return None;
        }
        let mut typ = 0u32;
        let mut val = 0u32;
        let mut len = 4u32;
        let rc = RegQueryValueExW(
            hk,
            wide(name).as_ptr(),
            ptr::null_mut(),
            &mut typ,
            &mut val as *mut u32 as *mut u8,
            &mut len,
        );
        RegCloseKey(hk);
        if rc == 0 && typ == REG_DWORD {
            Some(val)
        } else {
            None
        }
    }
}

pub fn is_light_taskbar() -> bool {
    read_hkcu_dword(
        "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
        "SystemUsesLightTheme",
    )
    .map(|v| v == 1)
    .unwrap_or(false)
}

pub fn is_light_apps() -> bool {
    read_hkcu_dword(
        "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
        "AppsUseLightTheme",
    )
    .map(|v| v == 1)
    .unwrap_or(false)
}

pub fn effective_is_dark(mode: ThemeMode) -> bool {
    match mode {
        ThemeMode::Light => false,
        ThemeMode::Dark => true,
        ThemeMode::Auto => !is_light_apps(),
    }
}

pub fn read_system_accent_rgb(dark: bool) -> (u8, u8, u8) {
    if let Some(abgr) = read_hkcu_dword("Software\\Microsoft\\Windows\\DWM", "AccentColor") {
        let r = (abgr & 0xFF) as u8;
        let g = ((abgr >> 8) & 0xFF) as u8;
        let b = ((abgr >> 16) & 0xFF) as u8;
        let lum = 0.299 * (r as f32) + 0.587 * (g as f32) + 0.114 * (b as f32);
        // Ensure strong contrast against light/dark card backgrounds
        if (!dark && lum < 190.0) || (dark && lum > 70.0) {
            return (r, g, b);
        }
    }
    if dark {
        (96, 205, 255) // Fluent Dark accent (#60CDFF)
    } else {
        (0, 103, 192) // Fluent Light accent (#0067C0)
    }
}

/// Loads dwmapi.dll ONCE and caches DwmSetWindowAttribute pointer (zero refcount leak).
pub fn apply_dwm_frame(hwnd: *mut c_void, dark: bool) {
    type FnDwmSetAttr = unsafe extern "system" fn(*mut c_void, u32, *const c_void, u32) -> i32;
    static FN_PTR: OnceLock<Option<usize>> = OnceLock::new();
    let ptr_opt = FN_PTR.get_or_init(|| unsafe {
        let h = LoadLibraryW(wide("dwmapi.dll").as_ptr());
        if h.is_null() {
            return None;
        }
        let p = GetProcAddress(h, b"DwmSetWindowAttribute\0".as_ptr());
        if p.is_null() {
            None
        } else {
            Some(p as usize)
        }
    });
    if let Some(addr) = ptr_opt {
        unsafe {
            let func: FnDwmSetAttr = std::mem::transmute(*addr);
            let dark_val: i32 = if dark { 1 } else { 0 };
            let _ = func(hwnd, 20, &dark_val as *const _ as *const c_void, 4);
            let corner: i32 = 2; // DWMWCP_ROUND on Win11; safely ignored on Win10
            let _ = func(hwnd, 33, &corner as *const _ as *const c_void, 4);
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub const fn colorref(self) -> u32 {
        (self.r as u32) | ((self.g as u32) << 8) | ((self.b as u32) << 16)
    }

    pub const fn argb(self, a: u8) -> u32 {
        ((a as u32) << 24) | ((self.r as u32) << 16) | ((self.g as u32) << 8) | (self.b as u32)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg: Rgb,
    pub card: Rgb,
    pub card_hover: Rgb,
    pub card_selected: Rgb,
    pub card_selected_hover: Rgb,
    pub border: Rgb,
    pub border_hover: Rgb,
    pub border_selected: Rgb,
    pub track: Rgb,
    pub accent: Rgb,
    pub accent_hover: Rgb,
    pub accent_soft: Rgb,
    pub danger: Rgb,
    pub danger_bg: Rgb,
    pub danger_hover: Rgb,
    pub text: Rgb,
    pub text_dim: Rgb,
    pub text_on_accent: Rgb,
    pub thumb_ring: Rgb,
    pub header_btn_bg: Rgb,
    pub header_btn_hover: Rgb,
    pub header_btn_pressed: Rgb,
    pub scrollbar: Rgb,
}

impl Palette {
    pub fn for_mode(dark: bool) -> Self {
        let (ar, ag, ab) = read_system_accent_rgb(dark);
        let accent = Rgb::new(ar, ag, ab);
        let accent_lum = 0.299 * (ar as f32) + 0.587 * (ag as f32) + 0.114 * (ab as f32);
        let text_on_accent = if accent_lum > 150.0 {
            Rgb::new(16, 20, 26)
        } else {
            Rgb::new(255, 255, 255)
        };
        if dark {
            let accent_hover = Rgb::new(
                ar.saturating_add(24),
                ag.saturating_add(24),
                ab.saturating_add(24),
            );
            Self {
                bg: Rgb::new(32, 32, 36),
                card: Rgb::new(43, 44, 50),
                card_hover: Rgb::new(54, 56, 64),
                card_selected: Rgb::new(47, 63, 86),
                card_selected_hover: Rgb::new(56, 76, 104),
                border: Rgb::new(62, 64, 74),
                border_hover: Rgb::new(110, 118, 138),
                border_selected: accent,
                track: Rgb::new(72, 75, 86),
                accent,
                accent_hover,
                accent_soft: Rgb::new(42, 66, 92),
                danger: Rgb::new(248, 113, 113),
                danger_bg: Rgb::new(74, 34, 36),
                danger_hover: Rgb::new(98, 42, 46),
                text: Rgb::new(242, 244, 248),
                text_dim: Rgb::new(166, 171, 184),
                text_on_accent,
                thumb_ring: Rgb::new(58, 60, 68),
                header_btn_bg: Rgb::new(49, 50, 58),
                header_btn_hover: Rgb::new(66, 68, 78),
                header_btn_pressed: Rgb::new(36, 38, 46),
                scrollbar: Rgb::new(112, 116, 128),
            }
        } else {
            let accent_hover = Rgb::new(
                ar.saturating_sub(18),
                ag.saturating_sub(18),
                ab.saturating_sub(18),
            );
            Self {
                bg: Rgb::new(243, 244, 247),
                card: Rgb::new(255, 255, 255),
                card_hover: Rgb::new(247, 249, 252),
                card_selected: Rgb::new(232, 242, 252),
                card_selected_hover: Rgb::new(216, 232, 250),
                border: Rgb::new(221, 224, 231),
                border_hover: Rgb::new(148, 158, 178),
                border_selected: accent,
                track: Rgb::new(210, 214, 223),
                accent,
                accent_hover,
                accent_soft: Rgb::new(224, 237, 251),
                danger: Rgb::new(196, 43, 28),
                danger_bg: Rgb::new(253, 231, 229),
                danger_hover: Rgb::new(249, 210, 206),
                text: Rgb::new(24, 26, 32),
                text_dim: Rgb::new(98, 103, 116),
                text_on_accent,
                thumb_ring: Rgb::new(255, 255, 255),
                header_btn_bg: Rgb::new(234, 236, 242),
                header_btn_hover: Rgb::new(222, 226, 234),
                header_btn_pressed: Rgb::new(206, 212, 224),
                scrollbar: Rgb::new(168, 174, 186),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accent_text_contrast_is_readable() {
        let p_light = Palette::for_mode(false);
        let p_dark = Palette::for_mode(true);
        for p in [p_light, p_dark] {
            let a_lum = 0.299 * (p.accent.r as f32) + 0.587 * (p.accent.g as f32) + 0.114 * (p.accent.b as f32);
            let t_lum = 0.299 * (p.text_on_accent.r as f32)
                + 0.587 * (p.text_on_accent.g as f32)
                + 0.114 * (p.text_on_accent.b as f32);
            if a_lum > 150.0 {
                assert!(t_lum < 40.0, "expected dark text on bright accent a_lum={a_lum} t_lum={t_lum}");
            } else {
                assert!(t_lum > 240.0, "expected white text on dark accent a_lum={a_lum} t_lum={t_lum}");
            }
        }
    }
}
