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

fn linearize_srgb(c: u8) -> f32 {
    let s = (c as f32) / 255.0;
    if s <= 0.04045 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

pub fn relative_luminance(c: Rgb) -> f32 {
    0.2126 * linearize_srgb(c.r) + 0.7152 * linearize_srgb(c.g) + 0.0722 * linearize_srgb(c.b)
}

pub fn wcag_contrast(a: Rgb, b: Rgb) -> f32 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

fn best_text_on(bg: Rgb) -> Rgb {
    let dark_txt = Rgb::new(16, 20, 26);
    let light_txt = Rgb::new(255, 255, 255);
    let c_dark = wcag_contrast(bg, dark_txt);
    let c_light = wcag_contrast(bg, light_txt);
    let best = if c_dark >= c_light { dark_txt } else { light_txt };
    if c_dark.max(c_light) >= 4.5 {
        best
    } else {
        // Pure black maximizes worst-case WCAG contrast (>= 4.58:1 for every sRGB mid-luminance color).
        let pure_black = Rgb::new(0, 0, 0);
        if wcag_contrast(bg, pure_black) >= c_light {
            pure_black
        } else {
            light_txt
        }
    }
}

fn blend_rgb(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let k = t.clamp(0.0, 1.0);
    Rgb::new(
        (a.r as f32 + (b.r as f32 - a.r as f32) * k).round() as u8,
        (a.g as f32 + (b.g as f32 - a.g as f32) * k).round() as u8,
        (a.b as f32 + (b.b as f32 - a.b as f32) * k).round() as u8,
    )
}

fn ensure_button_accent_trio(raw: Rgb, dark_mode: bool) -> (Rgb, Rgb, Rgb, Rgb) {
    let white = Rgb::new(255, 255, 255);
    let black = Rgb::new(0, 0, 0);
    // Prefer crisp white text on mid-tone accents (e.g. #0078D7) by nudging luminance slightly darker.
    let mut base = raw;
    if wcag_contrast(raw, white) >= 3.6 && wcag_contrast(raw, white) < 4.9 {
        for step in 1..=20 {
            let cand = blend_rgb(raw, black, (step as f32) * 0.03);
            if wcag_contrast(cand, white) >= 4.9 {
                base = cand;
                break;
            }
        }
    }
    let text = best_text_on(base);
    let mut hover = if dark_mode {
        if text == white {
            blend_rgb(base, black, 0.14)
        } else {
            blend_rgb(base, white, 0.16)
        }
    } else if text == white {
        blend_rgb(base, black, 0.14)
    } else {
        blend_rgb(base, white, 0.14)
    };
    if wcag_contrast(hover, text) < 4.5 {
        let dir = if text == white { black } else { white };
        for step in 1..=20 {
            let cand = blend_rgb(hover, dir, (step as f32) * 0.05);
            if wcag_contrast(cand, text) >= 4.6 {
                hover = cand;
                break;
            }
        }
    }
    let press_dir = if text == white { black } else { white };
    let mut pressed = blend_rgb(base, press_dir, 0.24);
    if wcag_contrast(pressed, text) < 4.6 {
        for step in 1..=20 {
            let cand = blend_rgb(pressed, press_dir, (step as f32) * 0.04);
            if wcag_contrast(cand, text) >= 4.6 {
                pressed = cand;
                break;
            }
        }
    }
    (base, hover, pressed, text)
}

fn ensure_accent_text_contrast(accent: Rgb, bgs: &[Rgb], dark_mode: bool) -> Rgb {
    let mut cur = accent;
    let target = if dark_mode {
        Rgb::new(255, 255, 255)
    } else {
        Rgb::new(10, 14, 22)
    };
    for step in 0..=20 {
        if bgs.iter().all(|&bg| wcag_contrast(cur, bg) >= 4.6) {
            return cur;
        }
        let t = (step as f32) / 20.0;
        cur = blend_rgb(accent, target, t);
    }
    target
}

fn ensure_slider_accent_contrast(raw: Rgb, track: Rgb, thumb_ring: Rgb, dark_mode: bool) -> Rgb {
    if dark_mode {
        let white = Rgb::new(255, 255, 255);
        for step in 0..=25 {
            let cand = blend_rgb(raw, white, (step as f32) * 0.04);
            if wcag_contrast(cand, track) >= 3.5 && wcag_contrast(cand, thumb_ring) >= 4.5 {
                return cand;
            }
        }
        Rgb::new(96, 205, 255)
    } else {
        let ink = Rgb::new(10, 14, 22);
        for step in 0..=25 {
            let cand = blend_rgb(raw, ink, (step as f32) * 0.04);
            if wcag_contrast(cand, track) >= 3.0 && wcag_contrast(cand, thumb_ring) >= 4.5 {
                return cand;
            }
        }
        Rgb::new(0, 90, 170)
    }
}

pub fn read_system_accent_rgb(dark: bool) -> (u8, u8, u8) {
    if let Some(abgr) = read_hkcu_dword("Software\\Microsoft\\Windows\\DWM", "AccentColor") {
        let r = (abgr & 0xFF) as u8;
        let g = ((abgr >> 8) & 0xFF) as u8;
        let b = ((abgr >> 16) & 0xFF) as u8;
        let c = Rgb::new(r, g, b);
        let lum = relative_luminance(c);
        // Ensure visible accent saturation against light/dark card backgrounds.
        if (!dark && lum < 0.55) || (dark && lum > 0.06) {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub bg: Rgb,
    pub card: Rgb,
    pub card_hover: Rgb,
    pub card_selected: Rgb,
    pub card_selected_hover: Rgb,
    pub border: Rgb,
    pub border_hover: Rgb,
    pub track: Rgb,
    pub accent: Rgb,
    pub accent_hover: Rgb,
    pub accent_pressed: Rgb,
    pub accent_soft: Rgb,
    pub accent_text: Rgb,
    pub slider_accent: Rgb,
    pub warning_text: Rgb,
    pub warning_bar: Rgb,
    pub danger: Rgb,
    pub danger_bg: Rgb,
    pub danger_hover: Rgb,
    pub danger_on_fill: Rgb,
    pub text: Rgb,
    pub text_dim: Rgb,
    pub text_on_accent: Rgb,
    pub thumb_ring: Rgb,
    pub header_btn_bg: Rgb,
    pub header_btn_hover: Rgb,
    pub header_btn_pressed: Rgb,
    pub scrollbar: Rgb,
}

fn ensure_dark_surface_text_contrast(card: Rgb, accent: Rgb, max_alpha: f32, text: Rgb) -> Rgb {
    let mut a = max_alpha;
    while a >= 0.06 {
        let cand = blend_rgb(card, accent, a);
        if wcag_contrast(text, cand) >= 4.6 {
            return cand;
        }
        a -= 0.02;
    }
    blend_rgb(card, accent, 0.06)
}

impl Palette {
    pub fn for_mode(dark: bool) -> Self {
        let (ar, ag, ab) = read_system_accent_rgb(dark);
        Self::for_mode_with_accent(dark, Rgb::new(ar, ag, ab))
    }

    pub(crate) fn for_mode_with_accent(dark: bool, raw_accent: Rgb) -> Self {
        let (accent, accent_hover, accent_pressed, text_on_accent) = ensure_button_accent_trio(raw_accent, dark);
        if dark {
            let card = Rgb::new(43, 44, 50);
            let track = Rgb::new(72, 75, 86);
            let thumb_ring = Rgb::new(48, 50, 58);
            let header_btn_bg = Rgb::new(49, 50, 58);
            let header_btn_hover = Rgb::new(66, 68, 78);
            let text_primary = Rgb::new(242, 244, 248);
            let accent_soft = ensure_dark_surface_text_contrast(card, accent, 0.24, text_primary);
            let card_selected = ensure_dark_surface_text_contrast(card, accent, 0.28, text_primary);
            let card_selected_hover = ensure_dark_surface_text_contrast(card, accent, 0.36, text_primary);
            let accent_text = ensure_accent_text_contrast(
                accent,
                &[accent_soft, card, card_selected, card_selected_hover, header_btn_bg, header_btn_hover],
                true,
            );
            let slider_accent = ensure_slider_accent_contrast(raw_accent, track, thumb_ring, true);
            let text_dim = ensure_accent_text_contrast(
                Rgb::new(166, 171, 184),
                &[card, accent_soft, card_selected, header_btn_bg, header_btn_hover],
                true,
            );
            let warning_text = ensure_accent_text_contrast(
                Rgb::new(252, 211, 77),
                &[card, accent_soft],
                true,
            );
            let danger = ensure_accent_text_contrast(
                Rgb::new(252, 138, 138),
                &[card, header_btn_bg, header_btn_hover],
                true,
            );
            let danger_bg = Rgb::new(66, 26, 28);
            let danger_hover = Rgb::new(82, 32, 35);
            let danger_on_fill = best_text_on(danger);
            Self {
                bg: Rgb::new(32, 32, 36),
                card,
                card_hover: Rgb::new(54, 56, 64),
                card_selected,
                card_selected_hover,
                border: Rgb::new(62, 64, 74),
                border_hover: Rgb::new(110, 118, 138),
                track,
                accent,
                accent_hover,
                accent_pressed,
                accent_soft,
                accent_text,
                slider_accent,
                warning_text,
                warning_bar: Rgb::new(245, 158, 11),
                danger,
                danger_bg,
                danger_hover,
                danger_on_fill,
                text: Rgb::new(242, 244, 248),
                text_dim,
                text_on_accent,
                thumb_ring,
                header_btn_bg,
                header_btn_hover,
                header_btn_pressed: Rgb::new(36, 38, 46),
                scrollbar: Rgb::new(112, 116, 128),
            }
        } else {
            let card = Rgb::new(255, 255, 255);
            let track = Rgb::new(210, 214, 223);
            let thumb_ring = Rgb::new(255, 255, 255);
            let header_btn_bg = Rgb::new(234, 236, 242);
            let header_btn_hover = Rgb::new(222, 226, 234);
            let header_btn_pressed = Rgb::new(206, 212, 224);
            let accent_soft = blend_rgb(card, accent, 0.14);
            let card_selected = blend_rgb(card, accent, 0.11);
            let card_selected_hover = blend_rgb(card, accent, 0.18);
            let accent_text = ensure_accent_text_contrast(
                accent,
                &[accent_soft, card, card_selected, card_selected_hover, header_btn_bg, header_btn_hover],
                false,
            );
            let slider_accent = ensure_slider_accent_contrast(accent, track, thumb_ring, false);
            let text_dim = ensure_accent_text_contrast(
                Rgb::new(98, 103, 116),
                &[card, accent_soft, card_selected, header_btn_bg, header_btn_hover, header_btn_pressed],
                false,
            );
            let warning_text = ensure_accent_text_contrast(
                Rgb::new(146, 64, 14),
                &[card, accent_soft],
                false,
            );
            let danger = Rgb::new(180, 32, 22);
            let danger_bg = Rgb::new(253, 234, 232);
            let danger_hover = Rgb::new(249, 219, 216);
            let danger_on_fill = best_text_on(danger);
            Self {
                bg: Rgb::new(243, 244, 247),
                card,
                card_hover: Rgb::new(247, 249, 252),
                card_selected,
                card_selected_hover,
                border: Rgb::new(221, 224, 231),
                border_hover: Rgb::new(148, 158, 178),
                track,
                accent,
                accent_hover,
                accent_pressed,
                accent_soft,
                accent_text,
                slider_accent,
                warning_text,
                warning_bar: Rgb::new(180, 83, 9),
                danger,
                danger_bg,
                danger_hover,
                danger_on_fill,
                text: Rgb::new(24, 26, 32),
                text_dim,
                text_on_accent,
                thumb_ring,
                header_btn_bg,
                header_btn_hover,
                header_btn_pressed,
                scrollbar: Rgb::new(168, 174, 186),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wcag_contrast_passes_for_accents_and_warnings() {
        // Pure green and yellow must pick dark text under true WCAG relative luminance.
        assert_eq!(best_text_on(Rgb::new(0, 255, 0)), Rgb::new(16, 20, 26));
        assert!(wcag_contrast(Rgb::new(0, 255, 0), best_text_on(Rgb::new(0, 255, 0))) >= 4.5);
        assert!(wcag_contrast(Rgb::new(255, 230, 0), best_text_on(Rgb::new(255, 230, 0))) >= 4.5);
        let win_blue = Rgb::new(0, 120, 212);
        assert!(wcag_contrast(win_blue, best_text_on(win_blue)) >= 4.5);
        let fixed_dark = ensure_accent_text_contrast(win_blue, &[Rgb::new(42, 66, 92), Rgb::new(43, 44, 50)], true);
        let fixed_light = ensure_accent_text_contrast(win_blue, &[Rgb::new(224, 237, 251), Rgb::new(255, 255, 255)], false);
        assert!(wcag_contrast(fixed_dark, Rgb::new(42, 66, 92)) >= 4.5);
        assert!(wcag_contrast(fixed_light, Rgb::new(224, 237, 251)) >= 4.5);
        let fb_light = Rgb::new(0, 103, 192);
        let fb_card = Rgb::new(255, 255, 255);
        let fb_sel_hov = blend_rgb(fb_card, fb_light, 0.18);
        let fb_txt = ensure_accent_text_contrast(fb_light, &[fb_card, fb_sel_hov], false);
        assert!(wcag_contrast(fb_txt, fb_sel_hov) >= 4.5);

        // Exact live Windows accent #0078D7 must get white text on nudged blue with >= 4.5:1 on base, hover & pressed.
        let (acc_l, hov_l, prs_l, txt_l) = ensure_button_accent_trio(Rgb::new(0, 120, 215), false);
        assert_eq!(txt_l, Rgb::new(255, 255, 255));
        assert!(wcag_contrast(acc_l, txt_l) >= 4.5);
        assert!(wcag_contrast(hov_l, txt_l) >= 4.5);
        assert!(wcag_contrast(prs_l, txt_l) >= 4.5);

        for dark in [false, true] {
            let p = Palette::for_mode(dark);
            assert!(
                wcag_contrast(p.accent, p.text_on_accent) >= 4.5,
                "dark={dark} accent/text_on_accent contrast too low"
            );
            assert!(
                wcag_contrast(p.accent_hover, p.text_on_accent) >= 4.5,
                "dark={dark} accent_hover/text_on_accent contrast too low"
            );
            assert!(
                wcag_contrast(p.accent_pressed, p.text_on_accent) >= 4.5,
                "dark={dark} accent_pressed/text_on_accent contrast too low"
            );
            assert!(
                wcag_contrast(p.accent_text, p.accent_soft) >= 4.5,
                "dark={dark} accent_text/accent_soft contrast too low"
            );
            assert!(
                wcag_contrast(p.accent_text, p.card) >= 4.5,
                "dark={dark} accent_text/card contrast too low"
            );
            assert!(
                wcag_contrast(p.accent_text, p.card_selected) >= 4.5,
                "dark={dark} accent_text/card_selected contrast too low"
            );
            assert!(
                wcag_contrast(p.accent_text, p.card_selected_hover) >= 4.5,
                "dark={dark} accent_text/card_selected_hover contrast too low"
            );
            assert!(
                wcag_contrast(p.slider_accent, p.track) >= 3.0,
                "dark={dark} slider_accent/track contrast too low"
            );
            assert!(
                wcag_contrast(p.slider_accent, p.thumb_ring) >= 4.5,
                "dark={dark} slider_accent/thumb_ring contrast too low"
            );
            assert!(
                wcag_contrast(p.danger, p.danger_bg) >= 4.5,
                "dark={dark} danger/danger_bg contrast too low"
            );
            assert!(
                wcag_contrast(p.danger, p.danger_hover) >= 4.5,
                "dark={dark} danger/danger_hover contrast too low"
            );
            assert!(
                wcag_contrast(p.danger, p.danger_on_fill) >= 4.5,
                "dark={dark} danger/danger_on_fill contrast too low"
            );
            assert!(
                wcag_contrast(p.warning_text, p.accent_soft) >= 4.5,
                "dark={dark} warning_text/accent_soft contrast too low"
            );
            assert!(
                wcag_contrast(p.warning_text, p.card) >= 4.5,
                "dark={dark} warning_text/card contrast too low"
            );
            assert!(
                wcag_contrast(p.warning_bar, p.track) >= 3.0,
                "dark={dark} warning_bar/track contrast too low"
            );
        }
    }

    #[test]
    fn wcag_contrast_passes_for_synthetic_windows_accents() {
        let accents = [
            Rgb::new(0x00, 0x78, 0xD7),
            Rgb::new(0x00, 0xCC, 0x00),
            Rgb::new(0xE0, 0xC8, 0x00),
            Rgb::new(0x00, 0x33, 0x66),
            Rgb::new(0x00, 0x67, 0xC0),
            Rgb::new(0xDC, 0x3C, 0x8C),
            Rgb::new(0xFF, 0xFF, 0xFF),
            Rgb::new(0xE8, 0xF0, 0xFF),
        ];
        for dark in [false, true] {
            for acc in accents {
                let p = Palette::for_mode_with_accent(dark, acc);
                assert!(wcag_contrast(p.accent, p.text_on_accent) >= 4.5, "dark={dark} acc={acc:?} base");
                assert!(wcag_contrast(p.accent_hover, p.text_on_accent) >= 4.5, "dark={dark} acc={acc:?} hover");
                assert!(wcag_contrast(p.accent_pressed, p.text_on_accent) >= 4.5, "dark={dark} acc={acc:?} pressed");
                assert!(wcag_contrast(p.accent_text, p.accent_soft) >= 4.5, "dark={dark} acc={acc:?} accent_text/soft");
                assert!(wcag_contrast(p.accent_text, p.card) >= 4.5, "dark={dark} acc={acc:?} accent_text/card");
                assert!(wcag_contrast(p.accent_text, p.card_selected) >= 4.5, "dark={dark} acc={acc:?} accent_text/sel");
                assert!(wcag_contrast(p.accent_text, p.card_selected_hover) >= 4.5, "dark={dark} acc={acc:?} accent_text/sel_hov");
                assert!(wcag_contrast(p.slider_accent, p.track) >= 3.0, "dark={dark} acc={acc:?} slider/track");
                assert!(wcag_contrast(p.slider_accent, p.thumb_ring) >= 4.5, "dark={dark} acc={acc:?} slider/ring");
                assert!(wcag_contrast(p.text, p.accent_soft) >= 4.5, "dark={dark} acc={acc:?} text/soft");
                assert!(wcag_contrast(p.text, p.card_selected) >= 4.5, "dark={dark} acc={acc:?} text/sel");
                assert!(wcag_contrast(p.text, p.card_selected_hover) >= 4.5, "dark={dark} acc={acc:?} text/sel_hov");
                assert!(wcag_contrast(p.text_dim, p.accent_soft) >= 4.5, "dark={dark} acc={acc:?} dim/soft");
                assert!(wcag_contrast(p.warning_text, p.accent_soft) >= 4.5, "dark={dark} acc={acc:?} warn/soft");
            }
        }
    }
}
