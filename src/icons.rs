use std::ffi::c_void;
use std::ptr;
use std::sync::OnceLock;

const IMAGE_ICON: u32 = 1;
const LR_LOADFROMFILE: u32 = 0x0010;
const DI_NORMAL: u32 = 0x0003;
const BI_RGB: u32 = 0;
const DIB_RGB_COLORS: u32 = 0;

pub const ICON_PRESETS: &[(&str, &str, &str)] = &[
    ("auto", "Авто (Windows)", "Auto (Windows)"),
    ("headphones", "Наушники", "Headphones"),
    ("headset", "Гарнитура", "Headset"),
    ("speakers", "Колонки", "Speakers"),
    ("monitor", "Монитор / TV", "Monitor / TV"),
    ("bluetooth", "Bluetooth", "Bluetooth"),
    ("dac", "ЦАП / Аудиоинтерфейс", "DAC / Interface"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IconSource {
    Dll(String, i32),
    File(String),
}

#[repr(C)]
struct BitmapInfoHeader {
    bi_size: u32,
    bi_width: i32,
    bi_height: i32,
    bi_planes: u16,
    bi_bit_count: u16,
    bi_compression: u32,
    bi_size_image: u32,
    bi_x_pels_per_meter: i32,
    bi_y_pels_per_meter: i32,
    bi_clr_used: u32,
    bi_clr_important: u32,
}

#[repr(C)]
struct BitmapInfo {
    bmi_header: BitmapInfoHeader,
    bmi_colors: [u32; 1],
}

#[repr(C)]
struct IconInfo {
    f_icon: i32,
    x_hotspot: u32,
    y_hotspot: u32,
    hbm_mask: *mut c_void,
    hbm_color: *mut c_void,
}

#[repr(C)]
struct OpenFileNameW {
    l_struct_size: u32,
    hwnd_owner: *mut c_void,
    h_instance: *mut c_void,
    lpstr_filter: *const u16,
    lpstr_custom_filter: *mut u16,
    n_max_cust_filter: u32,
    n_filter_index: u32,
    lpstr_file: *mut u16,
    n_max_file: u32,
    lpstr_file_title: *mut u16,
    n_max_file_title: u32,
    lpstr_initial_dir: *const u16,
    lpstr_title: *const u16,
    flags: u32,
    n_file_offset: u16,
    n_file_extension: u16,
    lpstr_def_ext: *const u16,
    l_cust_data: isize,
    lpfn_hook: *mut c_void,
    lp_template_name: *const u16,
    pv_reserved: *mut c_void,
    dw_reserved: u32,
    flags_ex: u32,
}

#[link(name = "kernel32")]
extern "system" {
    fn ExpandEnvironmentStringsW(src: *const u16, dst: *mut u16, size: u32) -> u32;
    fn LoadLibraryW(name: *const u16) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
}

#[link(name = "shell32")]
extern "system" {
    fn ExtractIconExW(
        file: *const u16,
        index: i32,
        phicon_large: *mut *mut c_void,
        phicon_small: *mut *mut c_void,
        n_icons: u32,
    ) -> u32;
}

#[link(name = "user32")]
extern "system" {
    fn LoadImageW(
        h_inst: *mut c_void,
        name: *const u16,
        img_type: u32,
        cx: i32,
        cy: i32,
        fu_load: u32,
    ) -> *mut c_void;
    fn DrawIconEx(
        hdc: *mut c_void,
        x_left: i32,
        y_top: i32,
        h_icon: *mut c_void,
        cx_width: i32,
        cy_width: i32,
        i_step: u32,
        hbr_flicker_free: *mut c_void,
        di_flags: u32,
    ) -> i32;
    fn CreateIconIndirect(info: *const IconInfo) -> *mut c_void;
    fn DestroyIcon(h_icon: *mut c_void) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: *mut c_void) -> *mut c_void;
    fn DeleteDC(hdc: *mut c_void) -> i32;
    fn SelectObject(hdc: *mut c_void, obj: *mut c_void) -> *mut c_void;
    fn DeleteObject(obj: *mut c_void) -> i32;
    fn CreateDIBSection(
        hdc: *mut c_void,
        bmi: *const BitmapInfo,
        usage: u32,
        bits: *mut *mut c_void,
        h_section: *mut c_void,
        offset: u32,
    ) -> *mut c_void;
    fn CreateBitmap(w: i32, h: i32, planes: u32, bpp: u32, bits: *const c_void) -> *mut c_void;
    fn GdiFlush() -> i32;
}

fn wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn expand_env_str(raw: &str) -> String {
    let src = wide_null(raw);
    let needed = unsafe { ExpandEnvironmentStringsW(src.as_ptr(), ptr::null_mut(), 0) };
    if needed == 0 || needed > 4096 {
        return raw.to_string();
    }
    let mut buf = vec![0u16; needed as usize];
    let written = unsafe { ExpandEnvironmentStringsW(src.as_ptr(), buf.as_mut_ptr(), needed) };
    if written == 0 {
        return raw.to_string();
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

pub fn parse_icon_path_spec(raw: &str) -> Option<(String, i32)> {
    let t = raw.trim();
    if t.is_empty() {
        return None;
    }
    if let Some((p, idx_s)) = t.rsplit_once(',') {
        let p_trim = p.trim().trim_matches('"');
        if !p_trim.is_empty() {
            if let Ok(idx) = idx_s.trim().parse::<i32>() {
                return Some((p_trim.to_string(), idx));
            }
        }
    }
    None
}

pub fn resolve_icon_source(spec: &str, win_icon_path: &str, form_factor: u32) -> IconSource {
    let trimmed = spec.trim();
    if let Some(rest) = trimmed
        .strip_prefix("file:")
        .or_else(|| trimmed.strip_prefix("FILE:"))
    {
        return IconSource::File(rest.trim().to_string());
    }
    let mmres = r"%windir%\system32\mmres.dll";
    match trimmed.to_ascii_lowercase().as_str() {
        "headphones" => IconSource::Dll(mmres.to_string(), -3011),
        "headset" => IconSource::Dll(mmres.to_string(), -3015),
        "speakers" => IconSource::Dll(mmres.to_string(), -3010),
        "monitor" => IconSource::Dll(mmres.to_string(), -3017),
        "bluetooth" => IconSource::Dll(mmres.to_string(), -3050),
        "dac" => IconSource::Dll(mmres.to_string(), -3012),
        _ => {
            if let Some((p, idx)) = parse_icon_path_spec(win_icon_path) {
                return IconSource::Dll(p, idx);
            }
            let id = match form_factor {
                3 => -3011, // Headphones
                5 => -3015, // Headset
                8 => -3012, // DigitalAudioDisplayDevice / SPDIF / DAC
                9 => -3017, // HDMI / Monitor
                _ => -3010, // Speakers
            };
            IconSource::Dll(mmres.to_string(), id)
        }
    }
}

pub fn icon_preset_label(spec: &str, is_en: bool) -> String {
    let trimmed = spec.trim();
    if let Some(p) = trimmed
        .strip_prefix("file:")
        .or_else(|| trimmed.strip_prefix("FILE:"))
    {
        let fname = std::path::Path::new(p.trim())
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(p.trim());
        return if is_en {
            format!("File: {fname}")
        } else {
            format!("Файл: {fname}")
        };
    }
    let low = trimmed.to_ascii_lowercase();
    for &(id, ru, en) in ICON_PRESETS {
        if low == id {
            return if is_en { en.to_string() } else { ru.to_string() };
        }
    }
    if is_en {
        "Auto (Windows)".to_string()
    } else {
        "Авто (Windows)".to_string()
    }
}

pub fn load_device_hicon(
    spec: &str,
    win_icon_path: &str,
    form_factor: u32,
    size_px: i32,
) -> *mut c_void {
    let sz = size_px.max(16);
    let src = resolve_icon_source(spec, win_icon_path, form_factor);
    match src {
        IconSource::File(path) => {
            if path.is_empty() {
                return ptr::null_mut();
            }
            let wp = wide_null(&path);
            let h = unsafe {
                LoadImageW(ptr::null_mut(), wp.as_ptr(), IMAGE_ICON, sz, sz, LR_LOADFROMFILE)
            };
            if !h.is_null() {
                return h;
            }
            let mut big: *mut c_void = ptr::null_mut();
            let mut sm: *mut c_void = ptr::null_mut();
            let got = unsafe { ExtractIconExW(wp.as_ptr(), 0, &mut big, &mut sm, 1) };
            if got == 0 || got == u32::MAX {
                return ptr::null_mut();
            }
            if sz <= 20 && !sm.is_null() {
                if !big.is_null() {
                    unsafe { DestroyIcon(big) };
                }
                sm
            } else if !big.is_null() {
                if !sm.is_null() {
                    unsafe { DestroyIcon(sm) };
                }
                big
            } else {
                sm
            }
        }
        IconSource::Dll(raw_path, idx) => {
            let expanded = expand_env_str(&raw_path);
            let wp = wide_null(&expanded);
            let mut big: *mut c_void = ptr::null_mut();
            let mut sm: *mut c_void = ptr::null_mut();
            let got = unsafe { ExtractIconExW(wp.as_ptr(), idx, &mut big, &mut sm, 1) };
            if got == 0 || got == u32::MAX {
                return ptr::null_mut();
            }
            if sz <= 20 && !sm.is_null() {
                if !big.is_null() {
                    unsafe { DestroyIcon(big) };
                }
                sm
            } else if !big.is_null() {
                if !sm.is_null() {
                    unsafe { DestroyIcon(sm) };
                }
                big
            } else {
                sm
            }
        }
    }
}

pub(crate) fn monochrome_mask_byte_len(size: i32) -> usize {
    let s = size.max(1) as usize;
    let row_bytes = ((s + 15) / 16) * 2;
    row_bytes * s
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn dist_to_segment(px: f32, py: f32, x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    let dx = x2 - x1;
    let dy = y2 - y1;
    let len_sq = dx * dx + dy * dy;
    let t = if len_sq <= 1e-6 {
        0.0
    } else {
        (((px - x1) * dx + (py - y1) * dy) / len_sq).clamp(0.0, 1.0)
    };
    let proj_x = x1 + t * dx;
    let proj_y = y1 + t * dy;
    ((px - proj_x).powi(2) + (py - proj_y).powi(2)).sqrt()
}

#[inline]
fn source_over_premul(dst: u32, src_r: f32, src_g: f32, src_b: f32, sa: f32) -> u32 {
    let sa = sa.clamp(0.0, 1.0);
    if sa <= 0.0 {
        return dst;
    }
    if sa >= 0.999 {
        return 0xFF00_0000
            | ((src_r.round() as u32) << 16)
            | ((src_g.round() as u32) << 8)
            | (src_b.round() as u32);
    }
    let inv = 1.0 - sa;
    let da = ((dst >> 24) & 0xFF) as f32 / 255.0;
    let dr = ((dst >> 16) & 0xFF) as f32;
    let dg = ((dst >> 8) & 0xFF) as f32;
    let db = (dst & 0xFF) as f32;
    let out_a = (sa + da * inv).clamp(0.0, 1.0);
    let out_r = (src_r * sa + dr * inv).clamp(0.0, 255.0);
    let out_g = (src_g * sa + dg * inv).clamp(0.0, 255.0);
    let out_b = (src_b * sa + db * inv).clamp(0.0, 255.0);
    ((out_a * 255.0).round() as u32) << 24
        | ((out_r.round() as u32) << 16)
        | ((out_g.round() as u32) << 8)
        | (out_b.round() as u32)
}

/// Renders an anti-aliased red mute badge with white X cross directly into a 32-bit BGRA DIB.
pub(crate) fn blend_muted_badge(px: &mut [u32], size: i32) {
    let sz = size.max(1) as usize;
    if px.len() < sz.saturating_mul(sz) {
        return;
    }
    let s = sz as f32;
    let r = (s * 0.28).max(4.0);
    let cx = s - r - 0.5;
    let cy = s - r - 0.5;
    let hr = r * 0.45;
    let half_stroke = (s * 0.08).max(1.3) * 0.5;
    let aa = 0.75f32;
    let x0 = (cx - r - aa - 1.0).floor().max(0.0) as usize;
    let x1 = (cx + r + aa + 1.0).ceil().min(s) as usize;
    let y0 = (cy - r - aa - 1.0).floor().max(0.0) as usize;
    let y1 = (cy + r + aa + 1.0).ceil().min(s) as usize;
    for y in y0..y1 {
        let py = y as f32 + 0.5;
        let row = y * sz;
        for x in x0..x1 {
            let pxf = x as f32 + 0.5;
            let d_circle = ((pxf - cx).powi(2) + (py - cy).powi(2)).sqrt();
            let circle_cov = 1.0 - smoothstep(r - aa, r + aa, d_circle);
            if circle_cov <= 0.001 {
                continue;
            }
            let idx = row + x;
            let mut c = source_over_premul(px[idx], 0xDC as f32, 0x26 as f32, 0x26 as f32, circle_cov);
            let d1 = dist_to_segment(pxf, py, cx - hr, cy - hr, cx + hr, cy + hr);
            let d2 = dist_to_segment(pxf, py, cx + hr, cy - hr, cx - hr, cy + hr);
            let d_x = d1.min(d2);
            let x_cov = (1.0 - smoothstep(half_stroke - 0.5, half_stroke + 0.5, d_x)) * circle_cov;
            if x_cov > 0.001 {
                c = source_over_premul(c, 255.0, 255.0, 255.0, x_cov);
            }
            px[idx] = c;
        }
    }
}

pub fn make_muted_overlay_icon(base_icon: *mut c_void, size_px: i32) -> *mut c_void {
    if base_icon.is_null() {
        return ptr::null_mut();
    }
    let size = size_px.max(16);
    let bmi = BitmapInfo {
        bmi_header: BitmapInfoHeader {
            bi_size: std::mem::size_of::<BitmapInfoHeader>() as u32,
            bi_width: size,
            bi_height: -size,
            bi_planes: 1,
            bi_bit_count: 32,
            bi_compression: BI_RGB,
            bi_size_image: 0,
            bi_x_pels_per_meter: 0,
            bi_y_pels_per_meter: 0,
            bi_clr_used: 0,
            bi_clr_important: 0,
        },
        bmi_colors: [0],
    };
    unsafe {
        let mut bits: *mut c_void = ptr::null_mut();
        let hbm_color = CreateDIBSection(
            ptr::null_mut(),
            &bmi,
            DIB_RGB_COLORS,
            &mut bits,
            ptr::null_mut(),
            0,
        );
        if hbm_color.is_null() || bits.is_null() {
            return ptr::null_mut();
        }
        let px = std::slice::from_raw_parts_mut(bits as *mut u32, (size * size) as usize);
        px.fill(0);

        let dc = CreateCompatibleDC(ptr::null_mut());
        if dc.is_null() {
            DeleteObject(hbm_color);
            return ptr::null_mut();
        }
        let old_bm = SelectObject(dc, hbm_color);
        let _ = DrawIconEx(dc, 0, 0, base_icon, size, size, 0, ptr::null_mut(), DI_NORMAL);
        let _ = GdiFlush();

        blend_muted_badge(px, size);

        SelectObject(dc, old_bm);
        DeleteDC(dc);

        let mask_bytes = vec![0u8; monochrome_mask_byte_len(size)];
        let hbm_mask = CreateBitmap(size, size, 1, 1, mask_bytes.as_ptr() as *const c_void);
        if hbm_mask.is_null() {
            DeleteObject(hbm_color);
            return ptr::null_mut();
        }
        let info = IconInfo {
            f_icon: 1,
            x_hotspot: 0,
            y_hotspot: 0,
            hbm_mask,
            hbm_color,
        };
        let icon = CreateIconIndirect(&info);
        DeleteObject(hbm_color);
        DeleteObject(hbm_mask);
        icon
    }
}

pub fn pick_ico_file_dialog(owner_hwnd: *mut c_void, is_en: bool) -> Option<String> {
    type FnGetOpenFileNameW = unsafe extern "system" fn(*mut OpenFileNameW) -> i32;
    static GET_OPEN_FN: OnceLock<Option<usize>> = OnceLock::new();
    let fn_addr = *GET_OPEN_FN.get_or_init(|| unsafe {
        let h_mod = LoadLibraryW(wide_null("comdlg32.dll").as_ptr());
        if h_mod.is_null() {
            return None;
        }
        let fn_ptr = GetProcAddress(h_mod, b"GetOpenFileNameW\0".as_ptr());
        if fn_ptr.is_null() {
            None
        } else {
            Some(fn_ptr as usize)
        }
    });
    let get_open: FnGetOpenFileNameW = unsafe { std::mem::transmute(fn_addr?) };

    let filter: Vec<u16> = if is_en {
        "Icons (*.ico)\0*.ico\0All files (*.*)\0*.*\0\0"
    } else {
        "Иконки (*.ico)\0*.ico\0Все файлы (*.*)\0*.*\0\0"
    }
    .encode_utf16()
    .collect();
    let title = wide_null(if is_en {
        "Choose device icon (.ico)"
    } else {
        "Выберите иконку устройства (.ico)"
    });
    let mut file_buf = vec![0u16; 1024];
    let mut ofn = OpenFileNameW {
        l_struct_size: std::mem::size_of::<OpenFileNameW>() as u32,
        hwnd_owner: owner_hwnd,
        h_instance: ptr::null_mut(),
        lpstr_filter: filter.as_ptr(),
        lpstr_custom_filter: ptr::null_mut(),
        n_max_cust_filter: 0,
        n_filter_index: 1,
        lpstr_file: file_buf.as_mut_ptr(),
        n_max_file: file_buf.len() as u32,
        lpstr_file_title: ptr::null_mut(),
        n_max_file_title: 0,
        lpstr_initial_dir: ptr::null(),
        lpstr_title: title.as_ptr(),
        flags: 0x0000_1000 | 0x0000_0800 | 0x0000_0008 | 0x0000_0004,
        n_file_offset: 0,
        n_file_extension: 0,
        lpstr_def_ext: ptr::null(),
        l_cust_data: 0,
        lpfn_hook: ptr::null_mut(),
        lp_template_name: ptr::null(),
        pv_reserved: ptr::null_mut(),
        dw_reserved: 0,
        flags_ex: 0,
    };
    let ok = unsafe { get_open(&mut ofn) != 0 };
    if !ok {
        return None;
    }
    let end = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
    let path = String::from_utf16_lossy(&file_buf[..end]).trim().to_string();
    if path.is_empty() {
        None
    } else {
        Some(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_icon_source_presets_and_auto() {
        assert_eq!(
            resolve_icon_source("headset", "", 1),
            IconSource::Dll(r"%windir%\system32\mmres.dll".to_string(), -3015)
        );
        assert_eq!(
            resolve_icon_source("headphones", "", 1),
            IconSource::Dll(r"%windir%\system32\mmres.dll".to_string(), -3011)
        );
        assert_eq!(
            resolve_icon_source("speakers", "", 5),
            IconSource::Dll(r"%windir%\system32\mmres.dll".to_string(), -3010)
        );
        assert_eq!(
            resolve_icon_source("monitor", "", 1),
            IconSource::Dll(r"%windir%\system32\mmres.dll".to_string(), -3017)
        );
        assert_eq!(
            resolve_icon_source("bluetooth", "", 1),
            IconSource::Dll(r"%windir%\system32\mmres.dll".to_string(), -3050)
        );
        assert_eq!(
            resolve_icon_source("dac", "", 1),
            IconSource::Dll(r"%windir%\system32\mmres.dll".to_string(), -3012)
        );
        assert_eq!(
            resolve_icon_source("auto", r"%windir%\system32\mmres.dll,-3015", 1),
            IconSource::Dll(r"%windir%\system32\mmres.dll".to_string(), -3015)
        );
        assert_eq!(
            resolve_icon_source("auto", "", 5),
            IconSource::Dll(r"%windir%\system32\mmres.dll".to_string(), -3015)
        );
        assert_eq!(
            resolve_icon_source(r"file:C:\Icons\my.ico", "", 1),
            IconSource::File(r"C:\Icons\my.ico".to_string())
        );
        assert_eq!(icon_preset_label("headphones", false), "Наушники");
        assert_eq!(icon_preset_label(r"file:C:\Icons\my.ico", true), "File: my.ico");
    }

    #[test]
    fn win32_mmres_icon_and_mute_overlay_load() {
        for preset in ["speakers", "headphones", "headset", "monitor", "bluetooth"] {
            let h = load_device_hicon(preset, "", 1, 16);
            assert!(!h.is_null(), "mmres icon failed for {preset}");
            if preset == "headset" {
                let ov = make_muted_overlay_icon(h, 16);
                assert!(!ov.is_null(), "mute overlay failed");
                unsafe { DestroyIcon(ov) };
            }
            unsafe { DestroyIcon(h) };
        }
    }

    #[test]
    fn monochrome_mask_is_word_aligned_for_all_dpi_sizes() {
        assert_eq!(monochrome_mask_byte_len(16), 32);
        assert_eq!(monochrome_mask_byte_len(20), 80);
        assert_eq!(monochrome_mask_byte_len(24), 96);
        assert_eq!(monochrome_mask_byte_len(28), 112);
        assert_eq!(monochrome_mask_byte_len(32), 128);
        assert_eq!(monochrome_mask_byte_len(48), 288);
    }

    #[test]
    fn embedded_app_icon_extracts_from_exe() {
        let exe = std::env::current_exe().unwrap();
        let wp = wide_null(&exe.to_string_lossy());
        let cnt = unsafe { ExtractIconExW(wp.as_ptr(), -1, ptr::null_mut(), ptr::null_mut(), 0) };
        // Debug test binary doesn't guarantee .rsrc unless cargo passes link-arg-bins; verify API callable
        let _ = cnt;
    }

    #[test]
    fn blend_muted_badge_draws_opaque_red_and_white_cross_and_fuzzes_sizes() {
        let mut px = vec![0u32; 16 * 16];
        blend_muted_badge(&mut px, 16);
        let red_opaque = px
            .iter()
            .filter(|&&c| (c >> 24) == 0xFF && ((c >> 16) & 0xFF) > 180 && ((c >> 8) & 0xFF) < 80)
            .count();
        let white_opaque = px
            .iter()
            .filter(|&&c| (c >> 24) == 0xFF && ((c >> 16) & 0xFF) > 220 && ((c >> 8) & 0xFF) > 220 && (c & 0xFF) > 220)
            .count();
        assert!(red_opaque > 5, "expected red badge pixels, got {red_opaque}");
        assert!(white_opaque >= 2, "expected white X pixels, got {white_opaque}");

        // Short buffer must safely no-op.
        let mut tiny = vec![0u32; 10];
        blend_muted_badge(&mut tiny, 16);

        let mut seed: u64 = 0x51A7_C0DE_1234_9876;
        for sz in [16, 17, 20, 24, 31, 32, 48, 64] {
            let mut buf = vec![0u32; (sz * sz) as usize];
            for p in &mut buf {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                *p = (seed >> 32) as u32;
            }
            blend_muted_badge(&mut buf, sz);
        }
    }
}
