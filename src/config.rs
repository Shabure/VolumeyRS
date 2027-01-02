use std::ffi::c_void;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

pub const MOD_ALT: u32 = 0x0001;
pub const MOD_CONTROL: u32 = 0x0002;
pub const MOD_SHIFT: u32 = 0x0004;
pub const MOD_WIN: u32 = 0x0008;
pub const MOD_NOREPEAT: u32 = 0x4000;

const MOVEFILE_REPLACE_EXISTING: u32 = 0x1;
const MOVEFILE_WRITE_THROUGH: u32 = 0x8;
const MAX_LOG_BYTES: u64 = 512 * 1024;
const HKEY_CURRENT_USER: isize = -2147483647;
const KEY_READ: u32 = 0x20019;
const KEY_SET_VALUE: u32 = 0x0002;
const REG_SZ: u32 = 1;
const ERROR_FILE_NOT_FOUND: i32 = 2;
const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

#[link(name = "kernel32")]
extern "system" {
    fn MoveFileExW(src: *const u16, dst: *const u16, flags: u32) -> i32;
    fn MultiByteToWideChar(
        code_page: u32,
        dw_flags: u32,
        lp_multi_byte_str: *const u8,
        cb_multi_byte: i32,
        lp_wide_char_str: *mut u16,
        cch_wide_char: i32,
    ) -> i32;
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
    fn RegSetValueExW(
        hkey: isize,
        name: *const u16,
        reserved: u32,
        dw_type: u32,
        lp_data: *const u8,
        cb_data: u32,
    ) -> i32;
    fn RegDeleteValueW(hkey: isize, name: *const u16) -> i32;
    fn RegCloseKey(hkey: isize) -> i32;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Auto,
    Light,
    Dark,
}

impl ThemeMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            ThemeMode::Auto => "auto",
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "light" => ThemeMode::Light,
            "dark" => ThemeMode::Dark,
            _ => ThemeMode::Auto,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppLang {
    Ru,
    En,
}

impl AppLang {
    pub fn as_str(&self) -> &'static str {
        match self {
            AppLang::Ru => "ru",
            AppLang::En => "en",
        }
    }

    pub fn parse(s: &str) -> Self {
        if s.trim().eq_ignore_ascii_case("en") {
            AppLang::En
        } else {
            AppLang::Ru
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsdPosition {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl OsdPosition {
    pub fn as_str(&self) -> &'static str {
        match self {
            OsdPosition::TopLeft => "top_left",
            OsdPosition::TopRight => "top_right",
            OsdPosition::BottomLeft => "bottom_left",
            OsdPosition::BottomRight => "bottom_right",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "top_left" | "topleft" => OsdPosition::TopLeft,
            "top_right" | "topright" => OsdPosition::TopRight,
            "bottom_left" | "bottomleft" => OsdPosition::BottomLeft,
            _ => OsdPosition::BottomRight,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotkeySpec {
    pub raw: String,
    pub modifiers: u32,
    pub vk: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CycleDeviceEntry {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceMicLink {
    pub output_id: String,
    pub output_name: String,
    pub mic_id: String,
    pub mic_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntityHotkey {
    pub target_key: String,
    pub label: String,
    pub primary_hotkey: String, // up_hotkey for app, activate_hotkey for device
    pub secondary_hotkey: String, // down_hotkey for app, mute_hotkey for device
    pub mute_hotkey: String, // mute_hotkey for app, unused for device
    pub vol_up_hotkey: String, // device volume up hotkey
    pub vol_down_hotkey: String, // device volume down hotkey
}

pub const MIN_VOLUME_STEP: u32 = 1;
pub const MAX_VOLUME_STEP: u32 = 100;
pub const MIN_VOLUME_LIMIT: u32 = 0;
pub const MAX_VOLUME_LIMIT: u32 = 100;
pub const MIN_AGC_DB: i32 = -96;
pub const MAX_AGC_DB: i32 = 0;
pub const MIN_AGC_GAIN_DB: u32 = 0;
/// Intentional unlimited click-to-type cap (96 dB) per user request (see ADR-01);
/// runtime WASAPI ISimpleAudioVolume attenuation and loopback compensation enforce
/// the physical safety floor `agc::MIN_ATTEN_FACTOR = 0.01` (-40 dB) to prevent float32
/// quantization collapse and 100x+ noise-floor amplification.
pub const MAX_AGC_GAIN_DB: u32 = 96;
/// Physical WASAPI attenuation ceiling matching `agc::MAX_PHYSICAL_CUT_DB` / `MIN_ATTEN_FACTOR = 0.01` (-40 dB).
pub const MAX_AGC_CUT_DB: u32 = 40;
pub const MIN_AGC_TIME_MS: u32 = 1;
pub const MAX_AGC_TIME_MS: u32 = 60_000;
pub const MIN_AGC_HOLD_MS: u32 = 0;
pub const MAX_AGC_HOLD_MS: u32 = 60_000;
pub const MIN_WIN_WIDTH: i32 = 280;
pub const MAX_WIN_WIDTH: i32 = 7680;
pub const MIN_WIN_HEIGHT: i32 = 180;
pub const MAX_WIN_HEIGHT: i32 = 4320;
pub const MAX_SCREEN_INDEX: usize = 63;
pub const MAX_OSD_INDENT: i32 = 7680;
pub const MIN_OSD_SEC: u32 = 1;
pub const MAX_OSD_SEC: u32 = 3600;
pub const CURRENT_AGC_SCHEMA: u32 = 2;

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub theme_mode: ThemeMode,
    pub language: AppLang,
    pub volume_step: u32,
    pub system_sounds_name: String,
    pub volume_limit_enabled: bool,
    pub volume_limit: u32,
    pub sync_app_volume: bool,
    pub prevent_balance_reset: bool,
    pub music_app_name: String,
    pub agc_schema: u32,
    pub agc_target_db: i32,
    pub agc_max_boost_db: u32,
    pub agc_max_cut_db: u32,
    pub agc_attack_ms: u32,
    pub agc_release_ms: u32,
    pub agc_gate_db: i32,
    pub agc_hold_ms: u32,
    pub agc_return_ms: u32,
    pub agc_toggle_hotkey: String,
    pub popup_enabled: bool,
    pub always_on_top: bool,
    pub device_view_at_bottom: bool,
    pub display_device_icon_at_tray: bool,
    pub auto_switch_on_device_select: bool,
    pub sync_mic_on_external_switch: bool,
    pub remember_last_position: bool,
    pub window_top: Option<i32>,
    pub window_left: Option<i32>,
    pub window_width: i32,
    pub window_height: Option<i32>,
    pub selected_screen_index: usize,
    // OSD / notifications
    pub osd_enabled: bool,
    pub osd_position: OsdPosition,
    pub osd_vertical_indent: i32,
    pub osd_horizontal_indent: i32,
    pub osd_display_sec: u32,
    pub osd_react_all: bool,
    // Global hotkeys
    pub cycle_devices_hotkey: String,
    pub open_mixer_hotkey: String,
    pub volume_up_hotkey: String,
    pub volume_down_hotkey: String,
    pub device_mute_hotkey: String,
    pub fg_volume_up_hotkey: String,
    pub fg_volume_down_hotkey: String,
    pub fg_volume_mute_hotkey: String,
    // Lists
    pub cycle_devices: Vec<CycleDeviceEntry>,
    pub device_mics: Vec<DeviceMicLink>,
    pub device_icons: Vec<(String, String)>,
    pub app_hotkeys: Vec<EntityHotkey>,
    pub device_hotkeys: Vec<EntityHotkey>,
}

impl AppConfig {
    pub fn get_device_icon_spec(&self, dev_id: &str) -> &str {
        self.device_icons
            .iter()
            .find(|(id, _)| id.eq_ignore_ascii_case(dev_id))
            .map(|(_, spec)| spec.as_str())
            .unwrap_or("auto")
    }

    pub fn set_device_icon_spec(&mut self, dev_id: &str, spec: String) {
        let trimmed = spec.trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("auto") {
            self.device_icons.retain(|(id, _)| !id.eq_ignore_ascii_case(dev_id));
            return;
        }
        if let Some((_, existing)) = self
            .device_icons
            .iter_mut()
            .find(|(id, _)| id.eq_ignore_ascii_case(dev_id))
        {
            *existing = trimmed.to_string();
        } else {
            self.device_icons.push((dev_id.to_string(), trimmed.to_string()));
        }
    }

    pub fn get_device_mic(&self, output_id: &str) -> Option<&DeviceMicLink> {
        let oid = output_id.trim();
        if oid.is_empty() {
            return None;
        }
        self.device_mics
            .iter()
            .find(|m| m.output_id.eq_ignore_ascii_case(oid) && !m.mic_id.trim().is_empty())
    }

    pub fn set_device_mic(
        &mut self,
        output_id: &str,
        output_name: String,
        mic_id: String,
        mic_name: String,
    ) {
        let oid = output_id.trim();
        let mid = mic_id.trim();
        if oid.is_empty() {
            return;
        }
        if mid.is_empty() {
            self.device_mics.retain(|m| !m.output_id.eq_ignore_ascii_case(oid));
            return;
        }
        let oname = output_name.trim().to_string();
        let mname = mic_name.trim().to_string();
        if let Some(existing) = self
            .device_mics
            .iter_mut()
            .find(|m| m.output_id.eq_ignore_ascii_case(oid))
        {
            if !oname.is_empty() {
                existing.output_name = oname;
            }
            existing.mic_id = mid.to_string();
            existing.mic_name = mname;
        } else {
            self.device_mics.push(DeviceMicLink {
                output_id: oid.to_string(),
                output_name: oname,
                mic_id: mid.to_string(),
                mic_name: mname,
            });
        }
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme_mode: ThemeMode::Auto,
            language: AppLang::Ru,
            volume_step: 2,
            system_sounds_name: String::new(),
            volume_limit_enabled: false,
            volume_limit: 100,
            sync_app_volume: false,
            prevent_balance_reset: true,
            music_app_name: String::new(),
            agc_schema: CURRENT_AGC_SCHEMA,
            agc_target_db: -16,
            agc_max_boost_db: 0,
            agc_max_cut_db: 24,
            agc_attack_ms: 40,
            agc_release_ms: 600,
            agc_gate_db: -50,
            agc_hold_ms: 350,
            agc_return_ms: 1000,
            agc_toggle_hotkey: String::new(),
            popup_enabled: true,
            always_on_top: true,
            device_view_at_bottom: false,
            display_device_icon_at_tray: false,
            auto_switch_on_device_select: true,
            sync_mic_on_external_switch: true,
            remember_last_position: false,
            window_top: None,
            window_left: None,
            window_width: 392,
            window_height: None,
            selected_screen_index: 0,
            osd_enabled: false,
            osd_position: OsdPosition::BottomRight,
            osd_vertical_indent: 16,
            osd_horizontal_indent: 16,
            osd_display_sec: 2,
            osd_react_all: false,
            cycle_devices_hotkey: String::new(),
            open_mixer_hotkey: String::new(),
            volume_up_hotkey: String::new(),
            volume_down_hotkey: String::new(),
            device_mute_hotkey: String::new(),
            fg_volume_up_hotkey: String::new(),
            fg_volume_down_hotkey: String::new(),
            fg_volume_mute_hotkey: String::new(),
            cycle_devices: Vec::new(),
            device_mics: Vec::new(),
            device_icons: Vec::new(),
            app_hotkeys: Vec::new(),
            device_hotkeys: Vec::new(),
        }
    }
}

fn dir_is_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".volumey_rs_write_probe.{}.tmp", std::process::id()));
    let ok = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&probe)
        .is_ok();
    if ok {
        let _ = std::fs::remove_file(&probe);
    }
    ok
}

pub fn choose_storage_dir(exe_dir: &Path, appdata_opt: Option<&Path>) -> PathBuf {
    if dir_is_writable(exe_dir) {
        return exe_dir.to_path_buf();
    }
    if let Some(appdata) = appdata_opt {
        let fallback = appdata.join("VolumeyRS");
        let _ = std::fs::create_dir_all(&fallback);
        return fallback;
    }
    exe_dir.to_path_buf()
}

pub fn ini_path_readonly() -> PathBuf {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));
    let local_ini = exe_dir.join("volumey_rs.ini");
    if local_ini.is_file() {
        return local_ini;
    }
    if let Some(appdata) = std::env::var_os("APPDATA").map(PathBuf::from) {
        let fallback_ini = appdata.join("VolumeyRS").join("volumey_rs.ini");
        if fallback_ini.is_file() {
            return fallback_ini;
        }
    }
    local_ini
}

fn resolve_storage_dir() -> &'static PathBuf {
    static STORAGE_DIR: OnceLock<PathBuf> = OnceLock::new();
    STORAGE_DIR.get_or_init(|| {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."));
        let appdata = std::env::var_os("APPDATA").map(PathBuf::from);
        choose_storage_dir(&exe_dir, appdata.as_deref())
    })
}

pub fn ini_path_next_to_exe() -> PathBuf {
    resolve_storage_dir().join("volumey_rs.ini")
}

pub fn log_path_next_to_exe() -> PathBuf {
    resolve_storage_dir().join("volumey_rs.log")
}

fn wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn norm_exe_path(raw: &str) -> String {
    let trimmed = raw.trim();
    let exe_only = if let Some(rest) = trimmed.strip_prefix('"') {
        match rest.find('"') {
            Some(end) => &rest[..end],
            None => rest,
        }
    } else {
        let low = trimmed.to_ascii_lowercase();
        let mut s = trimmed;
        for flag in [" --minimized", " -minimized"] {
            if low.ends_with(flag) {
                s = &trimmed[..trimmed.len() - flag.len()];
                break;
            }
        }
        s
    };
    exe_only.trim().replace('/', "\\").to_ascii_lowercase()
}

fn read_run_value(name: &str) -> Option<String> {
    let subkey = wide_null(RUN_SUBKEY);
    let val_name = wide_null(name);
    let mut hkey: isize = 0;
    let rc = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) };
    if rc != 0 || hkey == 0 {
        return None;
    }
    let mut val_type: u32 = 0;
    let mut bytes_len: u32 = 0;
    let q1 = unsafe {
        RegQueryValueExW(
            hkey,
            val_name.as_ptr(),
            std::ptr::null_mut(),
            &mut val_type,
            std::ptr::null_mut(),
            &mut bytes_len,
        )
    };
    let out = if q1 == 0 && val_type == REG_SZ && bytes_len >= 2 {
        let mut buf = vec![0u16; (bytes_len as usize / 2) + 1];
        let mut actual = (buf.len() * 2) as u32;
        let q2 = unsafe {
            RegQueryValueExW(
                hkey,
                val_name.as_ptr(),
                std::ptr::null_mut(),
                &mut val_type,
                buf.as_mut_ptr() as *mut u8,
                &mut actual,
            )
        };
        if q2 == 0 {
            let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            Some(String::from_utf16_lossy(&buf[..end]))
        } else {
            None
        }
    } else {
        None
    };
    unsafe { RegCloseKey(hkey) };
    out
}

pub fn is_launch_at_startup() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let cur = norm_exe_path(&exe.to_string_lossy());
    for name in ["VolumeyRS", "Volumey"] {
        if let Some(val) = read_run_value(name) {
            if norm_exe_path(&val) == cur {
                return true;
            }
        }
    }
    false
}

pub fn set_launch_at_startup(enable: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("current_exe failed: {e}"))?;
    let cur = norm_exe_path(&exe.to_string_lossy());
    let quoted = format!("\"{}\"", exe.display());
    let subkey = wide_null(RUN_SUBKEY);
    let mut hkey: isize = 0;
    let rc = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            KEY_READ | KEY_SET_VALUE,
            &mut hkey,
        )
    };
    if rc != 0 || hkey == 0 {
        return Err(format!("RegOpenKeyExW failed: {rc}"));
    }

    let res = if enable {
        let existing_volumey = read_run_value("Volumey")
            .map(|v| norm_exe_path(&v) == cur)
            .unwrap_or(false);
        let (target_name, val_str) = if existing_volumey {
            ("Volumey", format!("{quoted} --minimized"))
        } else {
            ("VolumeyRS", format!("{quoted} --minimized"))
        };
        let w_name = wide_null(target_name);
        let w_val = wide_null(&val_str);
        let cb = (w_val.len() * 2) as u32;
        let s_rc = unsafe {
            RegSetValueExW(
                hkey,
                w_name.as_ptr(),
                0,
                REG_SZ,
                w_val.as_ptr() as *const u8,
                cb,
            )
        };
        if s_rc == 0 {
            Ok(())
        } else {
            Err(format!("RegSetValueExW({target_name}) failed: {s_rc}"))
        }
    } else {
        let mut err: Option<String> = None;
        let w_rs = wide_null("VolumeyRS");
        let d_rs = unsafe { RegDeleteValueW(hkey, w_rs.as_ptr()) };
        if d_rs != 0 && d_rs != ERROR_FILE_NOT_FOUND {
            err = Some(format!("RegDeleteValueW(VolumeyRS) failed: {d_rs}"));
        }
        if read_run_value("Volumey")
            .map(|v| norm_exe_path(&v) == cur)
            .unwrap_or(false)
        {
            let w_v = wide_null("Volumey");
            let d_v = unsafe { RegDeleteValueW(hkey, w_v.as_ptr()) };
            if d_v != 0 && d_v != ERROR_FILE_NOT_FOUND && err.is_none() {
                err = Some(format!("RegDeleteValueW(Volumey) failed: {d_v}"));
            }
        }
        match err {
            Some(e) => Err(e),
            None => Ok(()),
        }
    };
    unsafe { RegCloseKey(hkey) };
    res
}

fn parse_bool(val: &str, default: bool) -> bool {
    match val.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => true,
        "false" | "0" | "no" | "off" => false,
        _ => default,
    }
}

fn escape_ini_pipe(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '%' => out.push_str("%25"),
            '|' => out.push_str("%7C"),
            '\r' | '\n' => out.push(' '),
            other => out.push(other),
        }
    }
    out
}

fn unescape_ini_pipe(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '%' {
            let c1 = chars.peek().copied();
            if c1 == Some('7') || c1 == Some('2') {
                let first = chars.next().unwrap();
                if let Some(second) = chars.peek().copied() {
                    if first == '7' && (second == 'C' || second == 'c') {
                        chars.next();
                        out.push('|');
                        continue;
                    }
                    if first == '2' && second == '5' {
                        chars.next();
                        out.push('%');
                        continue;
                    }
                }
                out.push('%');
                out.push(first);
                continue;
            }
        }
        out.push(c);
    }
    out
}

fn parse_app_hotkey(val: &str) -> Option<EntityHotkey> {
    let parts: Vec<&str> = val.split('|').map(|s| s.trim()).collect();
    if parts.is_empty() || parts[0].is_empty() {
        return None;
    }
    Some(EntityHotkey {
        target_key: unescape_ini_pipe(parts[0]),
        label: unescape_ini_pipe(parts.get(1).copied().unwrap_or("")),
        primary_hotkey: unescape_ini_pipe(parts.get(2).copied().unwrap_or("")),
        secondary_hotkey: unescape_ini_pipe(parts.get(3).copied().unwrap_or("")),
        mute_hotkey: unescape_ini_pipe(parts.get(4).copied().unwrap_or("")),
        vol_up_hotkey: String::new(),
        vol_down_hotkey: String::new(),
    })
}

fn parse_device_hotkey(val: &str) -> Option<EntityHotkey> {
    let parts: Vec<&str> = val.split('|').map(|s| s.trim()).collect();
    if parts.is_empty() || parts[0].is_empty() {
        return None;
    }
    Some(EntityHotkey {
        target_key: unescape_ini_pipe(parts[0]),
        label: unescape_ini_pipe(parts.get(1).copied().unwrap_or("")),
        primary_hotkey: unescape_ini_pipe(parts.get(2).copied().unwrap_or("")),
        secondary_hotkey: unescape_ini_pipe(parts.get(3).copied().unwrap_or("")),
        mute_hotkey: String::new(),
        vol_up_hotkey: unescape_ini_pipe(parts.get(4).copied().unwrap_or("")),
        vol_down_hotkey: unescape_ini_pipe(parts.get(5).copied().unwrap_or("")),
    })
}

pub fn parse_ini(content: &str) -> AppConfig {
    let mut cfg = AppConfig::default();
    let mut indexed_devices: Vec<(usize, CycleDeviceEntry)> = Vec::new();
    let mut indexed_dev_mics: Vec<(usize, DeviceMicLink)> = Vec::new();
    let mut migrated_cycle_mics: Vec<(usize, DeviceMicLink)> = Vec::new();
    let mut indexed_dev_icons: Vec<(usize, (String, String))> = Vec::new();
    let mut indexed_app_hks: Vec<(usize, EntityHotkey)> = Vec::new();
    let mut indexed_dev_hks: Vec<(usize, EntityHotkey)> = Vec::new();
    let mut saw_agc_schema = false;

    for raw_line in content.lines() {
        let line = raw_line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') || line.starts_with('[') {
            continue;
        }
        let Some(eq) = line.find('=') else {
            continue;
        };
        let key = line[..eq].trim().to_ascii_lowercase();
        let val = line[eq + 1..].trim();
        match key.as_str() {
            "theme_mode" => cfg.theme_mode = ThemeMode::parse(val),
            "language" => cfg.language = AppLang::parse(val),
            "volume_step" => {
                if let Ok(v) = val.parse::<u32>() {
                    cfg.volume_step = v.clamp(MIN_VOLUME_STEP, MAX_VOLUME_STEP);
                }
            }
            "system_sounds_name" => cfg.system_sounds_name = val.to_string(),
            "volume_limit_enabled" => {
                cfg.volume_limit_enabled = parse_bool(val, cfg.volume_limit_enabled)
            }
            "volume_limit" => {
                if let Ok(v) = val.parse::<u32>() {
                    cfg.volume_limit = v.clamp(MIN_VOLUME_LIMIT, MAX_VOLUME_LIMIT);
                }
            }
            "sync_app_volume" => cfg.sync_app_volume = parse_bool(val, cfg.sync_app_volume),
            "prevent_balance_reset" => {
                cfg.prevent_balance_reset = parse_bool(val, cfg.prevent_balance_reset)
            }
            "music_app_name" => cfg.music_app_name = val.to_string(),
            "agc_schema" => {
                if let Ok(v) = val.parse::<u32>() {
                    cfg.agc_schema = v;
                    saw_agc_schema = true;
                }
            }
            "agc_target_db" => {
                if let Ok(v) = val.parse::<i32>() {
                    let neg = if v > 0 { -v } else { v };
                    cfg.agc_target_db = neg.clamp(MIN_AGC_DB, MAX_AGC_DB);
                }
            }
            "agc_max_boost_db" => {
                if let Ok(v) = val.parse::<u32>() {
                    cfg.agc_max_boost_db = v.clamp(MIN_AGC_GAIN_DB, MAX_AGC_GAIN_DB);
                }
            }
            "agc_max_cut_db" => {
                if let Ok(v) = val.parse::<u32>() {
                    cfg.agc_max_cut_db = v.clamp(MIN_AGC_GAIN_DB, MAX_AGC_CUT_DB);
                }
            }
            "agc_attack_ms" => {
                if let Ok(v) = val.parse::<u32>() {
                    cfg.agc_attack_ms = v.clamp(MIN_AGC_TIME_MS, MAX_AGC_TIME_MS);
                }
            }
            "agc_release_ms" => {
                if let Ok(v) = val.parse::<u32>() {
                    cfg.agc_release_ms = v.clamp(MIN_AGC_TIME_MS, MAX_AGC_TIME_MS);
                }
            }
            "agc_gate_db" => {
                if let Ok(v) = val.parse::<i32>() {
                    let neg = if v > 0 { -v } else { v };
                    cfg.agc_gate_db = neg.clamp(MIN_AGC_DB, MAX_AGC_DB);
                }
            }
            "agc_hold_ms" => {
                if let Ok(v) = val.parse::<u32>() {
                    cfg.agc_hold_ms = v.clamp(MIN_AGC_HOLD_MS, MAX_AGC_HOLD_MS);
                }
            }
            "agc_return_ms" => {
                if let Ok(v) = val.parse::<u32>() {
                    cfg.agc_return_ms = v.clamp(MIN_AGC_TIME_MS, MAX_AGC_TIME_MS);
                }
            }
            "agc_toggle_hotkey" => cfg.agc_toggle_hotkey = val.to_string(),
            "popup_enabled" => cfg.popup_enabled = parse_bool(val, cfg.popup_enabled),
            "always_on_top" => cfg.always_on_top = parse_bool(val, cfg.always_on_top),
            "device_view_at_bottom" => {
                cfg.device_view_at_bottom = parse_bool(val, cfg.device_view_at_bottom)
            }
            "display_device_icon_at_tray" => {
                cfg.display_device_icon_at_tray = parse_bool(val, cfg.display_device_icon_at_tray)
            }
            "auto_switch_on_device_select" => {
                cfg.auto_switch_on_device_select = parse_bool(val, cfg.auto_switch_on_device_select)
            }
            "sync_mic_on_external_switch" => {
                cfg.sync_mic_on_external_switch = parse_bool(val, cfg.sync_mic_on_external_switch)
            }
            "remember_last_position" => {
                cfg.remember_last_position = parse_bool(val, cfg.remember_last_position)
            }
            "window_top" => cfg.window_top = val.parse::<i32>().ok(),
            "window_left" => cfg.window_left = val.parse::<i32>().ok(),
            "window_width" => {
                if let Ok(w) = val.parse::<i32>() {
                    cfg.window_width = w.clamp(MIN_WIN_WIDTH, MAX_WIN_WIDTH);
                }
            }
            "window_height" => {
                let low = val.trim().to_ascii_lowercase();
                if low.is_empty() || low == "auto" || low == "0" {
                    cfg.window_height = None;
                } else if let Ok(h) = val.parse::<i32>() {
                    cfg.window_height = Some(h.clamp(MIN_WIN_HEIGHT, MAX_WIN_HEIGHT));
                }
            }
            "selected_screen_index" => {
                if let Ok(idx) = val.parse::<usize>() {
                    cfg.selected_screen_index = idx.min(MAX_SCREEN_INDEX);
                }
            }
            "osd_enabled" => cfg.osd_enabled = parse_bool(val, cfg.osd_enabled),
            "osd_position" => cfg.osd_position = OsdPosition::parse(val),
            "osd_vertical_indent" => {
                if let Ok(v) = val.parse::<i32>() {
                    cfg.osd_vertical_indent = v.clamp(0, MAX_OSD_INDENT);
                }
            }
            "osd_horizontal_indent" => {
                if let Ok(v) = val.parse::<i32>() {
                    cfg.osd_horizontal_indent = v.clamp(0, MAX_OSD_INDENT);
                }
            }
            "osd_display_sec" => {
                if let Ok(v) = val.parse::<u32>() {
                    cfg.osd_display_sec = v.clamp(MIN_OSD_SEC, MAX_OSD_SEC);
                }
            }
            "osd_react_all" => cfg.osd_react_all = parse_bool(val, cfg.osd_react_all),
            "cycle_devices_hotkey" => cfg.cycle_devices_hotkey = val.to_string(),
            "open_mixer_hotkey" => cfg.open_mixer_hotkey = val.to_string(),
            "volume_up_hotkey" => cfg.volume_up_hotkey = val.to_string(),
            "volume_down_hotkey" => cfg.volume_down_hotkey = val.to_string(),
            "device_mute_hotkey" => cfg.device_mute_hotkey = val.to_string(),
            "fg_volume_up_hotkey" => cfg.fg_volume_up_hotkey = val.to_string(),
            "fg_volume_down_hotkey" => cfg.fg_volume_down_hotkey = val.to_string(),
            "fg_volume_mute_hotkey" => cfg.fg_volume_mute_hotkey = val.to_string(),
            other => {
                if let Some(num_s) = other.strip_prefix("cycle_device_") {
                    if let Ok(idx) = num_s.parse::<usize>() {
                        if !val.is_empty() {
                            let parts: Vec<&str> = val.split('|').map(|s| s.trim()).collect();
                            let id = unescape_ini_pipe(parts.first().copied().unwrap_or(""));
                            let name = unescape_ini_pipe(parts.get(1).copied().unwrap_or(""));
                            let mic_id = unescape_ini_pipe(parts.get(2).copied().unwrap_or(""));
                            let mic_name = unescape_ini_pipe(parts.get(3).copied().unwrap_or(""));
                            if !id.is_empty() && !mic_id.is_empty() {
                                migrated_cycle_mics.push((
                                    idx,
                                    DeviceMicLink {
                                        output_id: id.clone(),
                                        output_name: name.clone(),
                                        mic_id,
                                        mic_name,
                                    },
                                ));
                            }
                            indexed_devices.push((idx, CycleDeviceEntry { id, name }));
                        }
                    }
                } else if let Some(num_s) = other.strip_prefix("device_mic_") {
                    if let Ok(idx) = num_s.parse::<usize>() {
                        if !val.is_empty() {
                            let parts: Vec<&str> = val.split('|').map(|s| s.trim()).collect();
                            let output_id = unescape_ini_pipe(parts.first().copied().unwrap_or(""));
                            let output_name = unescape_ini_pipe(parts.get(1).copied().unwrap_or(""));
                            let mic_id = unescape_ini_pipe(parts.get(2).copied().unwrap_or(""));
                            let mic_name = unescape_ini_pipe(parts.get(3).copied().unwrap_or(""));
                            if !output_id.is_empty() && !mic_id.is_empty() {
                                indexed_dev_mics.push((
                                    idx,
                                    DeviceMicLink {
                                        output_id,
                                        output_name,
                                        mic_id,
                                        mic_name,
                                    },
                                ));
                            }
                        }
                    }
                } else if let Some(num_s) = other.strip_prefix("device_icon_") {
                    if let Ok(idx) = num_s.parse::<usize>() {
                        if let Some(sep) = val.find('|') {
                            let id = unescape_ini_pipe(val[..sep].trim());
                            let spec = unescape_ini_pipe(val[sep + 1..].trim());
                            if !id.is_empty() && !spec.is_empty() {
                                indexed_dev_icons.push((idx, (id, spec)));
                            }
                        }
                    }
                } else if let Some(num_s) = other.strip_prefix("app_hotkey_") {
                    if let Ok(idx) = num_s.parse::<usize>() {
                        if let Some(e) = parse_app_hotkey(val) {
                            indexed_app_hks.push((idx, e));
                        }
                    }
                } else if let Some(num_s) = other.strip_prefix("device_hotkey_") {
                    if let Ok(idx) = num_s.parse::<usize>() {
                        if let Some(e) = parse_device_hotkey(val) {
                            indexed_dev_hks.push((idx, e));
                        }
                    }
                }
            }
        }
    }
    // Migrate pre-v1.3 INIs safely so legacy Master-AGC default boost never blasts headphones.
    if !saw_agc_schema || cfg.agc_schema < CURRENT_AGC_SCHEMA {
        cfg.agc_max_boost_db = 0;
        cfg.agc_schema = CURRENT_AGC_SCHEMA;
    }
    indexed_devices.sort_by_key(|(i, _)| *i);
    cfg.cycle_devices = indexed_devices.into_iter().map(|(_, e)| e).collect();
    indexed_dev_mics.sort_by_key(|(i, _)| *i);
    cfg.device_mics = indexed_dev_mics.into_iter().map(|(_, e)| e).collect();
    migrated_cycle_mics.sort_by_key(|(i, _)| *i);
    for (_, link) in migrated_cycle_mics {
        if !cfg
            .device_mics
            .iter()
            .any(|m| m.output_id.eq_ignore_ascii_case(&link.output_id))
        {
            cfg.device_mics.push(link);
        }
    }
    indexed_dev_icons.sort_by_key(|(i, _)| *i);
    cfg.device_icons = indexed_dev_icons.into_iter().map(|(_, e)| e).collect();
    indexed_app_hks.sort_by_key(|(i, _)| *i);
    cfg.app_hotkeys = indexed_app_hks.into_iter().map(|(_, e)| e).collect();
    indexed_dev_hks.sort_by_key(|(i, _)| *i);
    cfg.device_hotkeys = indexed_dev_hks.into_iter().map(|(_, e)| e).collect();
    cfg
}

fn sanitize_ini_value(s: &str) -> String {
    s.replace(['\r', '\n'], " ")
}

pub fn serialize_ini(cfg: &AppConfig) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(2048);
    out.push_str("# volumey-rs configuration (UTF-8, edit via Settings UI or Notepad)\n");
    let _ = writeln!(out, "theme_mode={}", cfg.theme_mode.as_str());
    let _ = writeln!(out, "language={}", cfg.language.as_str());
    let _ = writeln!(out, "volume_step={}", cfg.volume_step.clamp(MIN_VOLUME_STEP, MAX_VOLUME_STEP));
    let _ = writeln!(out, "system_sounds_name={}", sanitize_ini_value(&cfg.system_sounds_name));
    let _ = writeln!(out, "volume_limit_enabled={}", cfg.volume_limit_enabled);
    let _ = writeln!(out, "volume_limit={}", cfg.volume_limit.clamp(MIN_VOLUME_LIMIT, MAX_VOLUME_LIMIT));
    let _ = writeln!(out, "sync_app_volume={}", cfg.sync_app_volume);
    let _ = writeln!(out, "prevent_balance_reset={}", cfg.prevent_balance_reset);
    let _ = writeln!(out, "music_app_name={}", sanitize_ini_value(&cfg.music_app_name));
    let _ = writeln!(out, "agc_schema={CURRENT_AGC_SCHEMA}");
    let _ = writeln!(out, "agc_target_db={}", cfg.agc_target_db.clamp(MIN_AGC_DB, MAX_AGC_DB));
    let _ = writeln!(out, "agc_max_boost_db={}", cfg.agc_max_boost_db.clamp(MIN_AGC_GAIN_DB, MAX_AGC_GAIN_DB));
    let _ = writeln!(out, "agc_max_cut_db={}", cfg.agc_max_cut_db.clamp(MIN_AGC_GAIN_DB, MAX_AGC_CUT_DB));
    let _ = writeln!(out, "agc_attack_ms={}", cfg.agc_attack_ms.clamp(MIN_AGC_TIME_MS, MAX_AGC_TIME_MS));
    let _ = writeln!(out, "agc_release_ms={}", cfg.agc_release_ms.clamp(MIN_AGC_TIME_MS, MAX_AGC_TIME_MS));
    let _ = writeln!(out, "agc_gate_db={}", cfg.agc_gate_db.clamp(MIN_AGC_DB, MAX_AGC_DB));
    let _ = writeln!(out, "agc_hold_ms={}", cfg.agc_hold_ms.clamp(MIN_AGC_HOLD_MS, MAX_AGC_HOLD_MS));
    let _ = writeln!(out, "agc_return_ms={}", cfg.agc_return_ms.clamp(MIN_AGC_TIME_MS, MAX_AGC_TIME_MS));
    let _ = writeln!(out, "agc_toggle_hotkey={}", sanitize_ini_value(&cfg.agc_toggle_hotkey));
    let _ = writeln!(out, "popup_enabled={}", cfg.popup_enabled);
    let _ = writeln!(out, "always_on_top={}", cfg.always_on_top);
    let _ = writeln!(out, "device_view_at_bottom={}", cfg.device_view_at_bottom);
    let _ = writeln!(out, "display_device_icon_at_tray={}", cfg.display_device_icon_at_tray);
    let _ = writeln!(out, "auto_switch_on_device_select={}", cfg.auto_switch_on_device_select);
    let _ = writeln!(out, "sync_mic_on_external_switch={}", cfg.sync_mic_on_external_switch);
    let _ = writeln!(out, "remember_last_position={}", cfg.remember_last_position);
    if let Some(t) = cfg.window_top {
        let _ = writeln!(out, "window_top={t}");
    }
    if let Some(l) = cfg.window_left {
        let _ = writeln!(out, "window_left={l}");
    }
    let _ = writeln!(out, "window_width={}", cfg.window_width.clamp(MIN_WIN_WIDTH, MAX_WIN_WIDTH));
    if let Some(h) = cfg.window_height {
        let _ = writeln!(out, "window_height={}", h.clamp(MIN_WIN_HEIGHT, MAX_WIN_HEIGHT));
    }
    let _ = writeln!(out, "selected_screen_index={}", cfg.selected_screen_index.min(MAX_SCREEN_INDEX));
    let _ = writeln!(out, "osd_enabled={}", cfg.osd_enabled);
    let _ = writeln!(out, "osd_position={}", cfg.osd_position.as_str());
    let _ = writeln!(out, "osd_vertical_indent={}", cfg.osd_vertical_indent.clamp(0, MAX_OSD_INDENT));
    let _ = writeln!(out, "osd_horizontal_indent={}", cfg.osd_horizontal_indent.clamp(0, MAX_OSD_INDENT));
    let _ = writeln!(out, "osd_display_sec={}", cfg.osd_display_sec.clamp(MIN_OSD_SEC, MAX_OSD_SEC));
    let _ = writeln!(out, "osd_react_all={}", cfg.osd_react_all);
    let _ = writeln!(out, "cycle_devices_hotkey={}", sanitize_ini_value(&cfg.cycle_devices_hotkey));
    let _ = writeln!(out, "open_mixer_hotkey={}", sanitize_ini_value(&cfg.open_mixer_hotkey));
    let _ = writeln!(out, "volume_up_hotkey={}", sanitize_ini_value(&cfg.volume_up_hotkey));
    let _ = writeln!(out, "volume_down_hotkey={}", sanitize_ini_value(&cfg.volume_down_hotkey));
    let _ = writeln!(out, "device_mute_hotkey={}", sanitize_ini_value(&cfg.device_mute_hotkey));
    let _ = writeln!(out, "fg_volume_up_hotkey={}", sanitize_ini_value(&cfg.fg_volume_up_hotkey));
    let _ = writeln!(out, "fg_volume_down_hotkey={}", sanitize_ini_value(&cfg.fg_volume_down_hotkey));
    let _ = writeln!(out, "fg_volume_mute_hotkey={}", sanitize_ini_value(&cfg.fg_volume_mute_hotkey));
    for (i, d) in cfg.cycle_devices.iter().enumerate() {
        let _ = writeln!(
            out,
            "cycle_device_{}={} | {}",
            i + 1,
            escape_ini_pipe(&d.id),
            escape_ini_pipe(&d.name)
        );
    }
    for (i, m) in cfg.device_mics.iter().enumerate() {
        let _ = writeln!(
            out,
            "device_mic_{}={} | {} | {} | {}",
            i + 1,
            escape_ini_pipe(&m.output_id),
            escape_ini_pipe(&m.output_name),
            escape_ini_pipe(&m.mic_id),
            escape_ini_pipe(&m.mic_name)
        );
    }
    for (i, (id, spec)) in cfg.device_icons.iter().enumerate() {
        let _ = writeln!(
            out,
            "device_icon_{}={} | {}",
            i + 1,
            escape_ini_pipe(id),
            escape_ini_pipe(spec)
        );
    }
    for (i, h) in cfg.app_hotkeys.iter().enumerate() {
        let _ = writeln!(
            out,
            "app_hotkey_{}={} | {} | {} | {} | {}",
            i + 1,
            escape_ini_pipe(&h.target_key),
            escape_ini_pipe(&h.label),
            escape_ini_pipe(&h.primary_hotkey),
            escape_ini_pipe(&h.secondary_hotkey),
            escape_ini_pipe(&h.mute_hotkey)
        );
    }
    for (i, h) in cfg.device_hotkeys.iter().enumerate() {
        let _ = writeln!(
            out,
            "device_hotkey_{}={} | {} | {} | {} | {} | {}",
            i + 1,
            escape_ini_pipe(&h.target_key),
            escape_ini_pipe(&h.label),
            escape_ini_pipe(&h.primary_hotkey),
            escape_ini_pipe(&h.secondary_hotkey),
            escape_ini_pipe(&h.vol_up_hotkey),
            escape_ini_pipe(&h.vol_down_hotkey)
        );
    }
    out
}

fn decode_cp1251_bytes(bytes: &[u8]) -> Option<String> {
    if bytes.is_empty() {
        return Some(String::new());
    }
    let len = i32::try_from(bytes.len()).ok()?;
    let needed = unsafe { MultiByteToWideChar(1251, 0, bytes.as_ptr(), len, std::ptr::null_mut(), 0) };
    if needed <= 0 {
        return None;
    }
    let mut wide_buf = vec![0u16; needed as usize];
    let written = unsafe {
        MultiByteToWideChar(1251, 0, bytes.as_ptr(), len, wide_buf.as_mut_ptr(), needed)
    };
    if written <= 0 {
        None
    } else {
        Some(String::from_utf16_lossy(&wide_buf[..written as usize]))
    }
}

const MAX_INI_BYTES: u64 = 2 * 1024 * 1024;

pub fn load_config(path: &Path) -> AppConfig {
    use std::io::Read as _;
    let f = match fs::File::open(path) {
        Ok(f) => f,
        Err(e) => {
            if e.kind() != std::io::ErrorKind::NotFound {
                append_log(&format!("[WARN] load_config read {}: {e}", path.display()));
            }
            return AppConfig::default();
        }
    };
    let mut bytes = Vec::new();
    if let Err(e) = f.take(MAX_INI_BYTES + 1).read_to_end(&mut bytes) {
        append_log(&format!("[WARN] load_config read {}: {e}", path.display()));
        return AppConfig::default();
    }
    if (bytes.len() as u64) > MAX_INI_BYTES {
        append_log(&format!(
            "[WARN] load_config {} exceeds {} bytes limit; ignoring oversize file",
            path.display(),
            MAX_INI_BYTES
        ));
        return AppConfig::default();
    }
    let sliced = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes);
    match std::str::from_utf8(sliced) {
        Ok(s) => parse_ini(s),
        Err(_) => {
            let base_name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "volumey_rs.ini".to_string());
            let bak = path.with_file_name(format!("{base_name}.nonutf8.bak"));
            if !bak.exists() {
                let _ = fs::write(&bak, &bytes);
            }
            append_log(&format!(
                "[WARN] {} is not valid UTF-8, decoding as Windows-1251 (backup saved to {})",
                path.display(),
                bak.display()
            ));
            let decoded = decode_cp1251_bytes(sliced)
                .unwrap_or_else(|| String::from_utf8_lossy(sliced).into_owned());
            parse_ini(&decoded)
        }
    }
}

pub fn save_config(path: &Path, cfg: &AppConfig) -> Result<(), String> {
    let text = serialize_ini(cfg);
    let pid = std::process::id();
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let base_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "volumey_rs.ini".to_string());
    let tmp = path.with_file_name(format!("{base_name}.tmp.{pid}.{ts}"));
    let mut f = fs::File::create(&tmp).map_err(|e| format!("create tmp: {e}"))?;
    f.write_all(text.as_bytes())
        .and_then(|_| f.flush())
        .and_then(|_| f.sync_all())
        .map_err(|e| {
            let _ = fs::remove_file(&tmp);
            format!("write tmp: {e}")
        })?;
    drop(f);
    let src_w: Vec<u16> = tmp.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
    let dst_w: Vec<u16> = path.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
    let ok = unsafe {
        MoveFileExW(
            src_w.as_ptr(),
            dst_w.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if ok == 0 {
        let _ = fs::remove_file(&tmp);
        return Err("MoveFileExW failed saving volumey_rs.ini".to_string());
    }
    Ok(())
}

pub fn clamp_volume_with_limit(vol: u32, cfg: &AppConfig) -> u32 {
    let cap = if cfg.volume_limit_enabled {
        cfg.volume_limit.clamp(MIN_VOLUME_LIMIT, MAX_VOLUME_LIMIT)
    } else {
        MAX_VOLUME_LIMIT
    };
    vol.min(cap)
}

pub fn parse_hotkey(raw: &str) -> Result<Option<HotkeySpec>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let mut mods = 0u32;
    let mut vk: Option<u32> = None;
    for part in trimmed.split('+') {
        let tok = part.trim();
        if tok.is_empty() {
            return Err(format!("empty token in hotkey '{raw}'"));
        }
        let low = tok.to_ascii_lowercase();
        match low.as_str() {
            "ctrl" | "control" => mods |= MOD_CONTROL,
            "alt" => mods |= MOD_ALT,
            "shift" => mods |= MOD_SHIFT,
            "win" | "super" | "meta" => mods |= MOD_WIN,
            _ => {
                if vk.is_some() {
                    return Err(format!("multiple keys in hotkey '{raw}'"));
                }
                vk = Some(parse_vk(&low).ok_or_else(|| format!("unknown key '{tok}' in '{raw}'"))?);
            }
        }
    }
    let key = vk.ok_or_else(|| format!("missing key in hotkey '{raw}'"))?;
    Ok(Some(HotkeySpec {
        raw: trimmed.to_string(),
        modifiers: mods,
        vk: key,
    }))
}

pub fn format_hotkey_from_vk(mods: u32, vk: u32) -> Option<String> {
    // Ignore bare modifier presses and IME VK_PROCESSKEY (0xE5).
    if matches!(vk, 0x10..=0x12 | 0x5B | 0x5C | 0xA0..=0xA5 | 0xE5) {
        return None;
    }
    let mut parts: Vec<String> = Vec::new();
    if (mods & MOD_CONTROL) != 0 {
        parts.push("Ctrl".to_string());
    }
    if (mods & MOD_ALT) != 0 {
        parts.push("Alt".to_string());
    }
    if (mods & MOD_SHIFT) != 0 {
        parts.push("Shift".to_string());
    }
    if (mods & MOD_WIN) != 0 {
        parts.push("Win".to_string());
    }
    parts.push(vk_to_name(vk));
    Some(parts.join("+"))
}

fn vk_to_name(vk: u32) -> String {
    match vk {
        0xB2 => "MediaStop".to_string(),
        0xB3 => "MediaPlayPause".to_string(),
        0xB0 => "MediaNext".to_string(),
        0xB1 => "MediaPrev".to_string(),
        0xAF => "VolumeUp".to_string(),
        0xAE => "VolumeDown".to_string(),
        0xAD => "VolumeMute".to_string(),
        0x0D => "Enter".to_string(),
        0x08 => "Backspace".to_string(),
        0x13 => "Pause".to_string(),
        0x14 => "CapsLock".to_string(),
        0x2C => "PrintScreen".to_string(),
        0x90 => "NumLock".to_string(),
        0x91 => "ScrollLock".to_string(),
        0x26 => "Up".to_string(),
        0x28 => "Down".to_string(),
        0x25 => "Left".to_string(),
        0x27 => "Right".to_string(),
        0x20 => "Space".to_string(),
        0x09 => "Tab".to_string(),
        0x24 => "Home".to_string(),
        0x23 => "End".to_string(),
        0x21 => "PageUp".to_string(),
        0x22 => "PageDown".to_string(),
        0xBB => "Plus".to_string(),
        0xBD => "Minus".to_string(),
        0xBA => "Semicolon".to_string(),
        0xBC => "Comma".to_string(),
        0xBE => "Period".to_string(),
        0xBF => "Slash".to_string(),
        0xC0 => "Backtick".to_string(),
        0xDB => "LBracket".to_string(),
        0xDC => "Backslash".to_string(),
        0xDD => "RBracket".to_string(),
        0xDE => "Quote".to_string(),
        0x2D => "Insert".to_string(),
        0x2E => "Delete".to_string(),
        0x1B => "Esc".to_string(),
        0x60..=0x69 => format!("Numpad{}", vk - 0x60),
        0x6A => "NumMul".to_string(),
        0x6B => "NumAdd".to_string(),
        0x6D => "NumSub".to_string(),
        0x6E => "NumDecimal".to_string(),
        0x6F => "NumDiv".to_string(),
        0x70..=0x87 => format!("F{}", vk - 0x70 + 1),
        0x41..=0x5A => ((vk as u8) as char).to_string(),
        0x30..=0x39 => ((vk as u8) as char).to_string(),
        other => format!("0x{other:02X}"),
    }
}

fn parse_vk(low: &str) -> Option<u32> {
    match low {
        "mediastop" | "media_stop" | "stop" => return Some(0xB2),
        "mediaplaypause" | "media_play_pause" | "playpause" => return Some(0xB3),
        "medianext" | "media_next" | "nexttrack" => return Some(0xB0),
        "mediaprev" | "media_prev" | "prevtrack" => return Some(0xB1),
        "volumeup" | "volume_up" => return Some(0xAF),
        "volumedown" | "volume_down" => return Some(0xAE),
        "volumemute" | "volume_mute" | "mute" => return Some(0xAD),
        "enter" | "return" => return Some(0x0D),
        "backspace" | "bksp" => return Some(0x08),
        "pause" | "break" => return Some(0x13),
        "capslock" | "caps" => return Some(0x14),
        "printscreen" | "prtsc" => return Some(0x2C),
        "numlock" => return Some(0x90),
        "scrolllock" => return Some(0x91),
        "up" => return Some(0x26),
        "down" => return Some(0x28),
        "left" => return Some(0x25),
        "right" => return Some(0x27),
        "space" => return Some(0x20),
        "tab" => return Some(0x09),
        "home" => return Some(0x24),
        "end" => return Some(0x23),
        "pageup" | "pgup" => return Some(0x21),
        "pagedown" | "pgdn" => return Some(0x22),
        "plus" | "add" | "oem_plus" => return Some(0xBB),
        "minus" | "sub" | "oem_minus" => return Some(0xBD),
        "semicolon" => return Some(0xBA),
        "comma" => return Some(0xBC),
        "period" | "dot" => return Some(0xBE),
        "slash" => return Some(0xBF),
        "backtick" | "tilde" => return Some(0xC0),
        "lbracket" => return Some(0xDB),
        "backslash" => return Some(0xDC),
        "rbracket" => return Some(0xDD),
        "quote" => return Some(0xDE),
        "insert" | "ins" => return Some(0x2D),
        "delete" | "del" => return Some(0x2E),
        "esc" | "escape" => return Some(0x1B),
        "numadd" => return Some(0x6B),
        "numsub" => return Some(0x6D),
        "nummul" => return Some(0x6A),
        "numdiv" => return Some(0x6F),
        "numdecimal" | "numdot" => return Some(0x6E),
        _ => {}
    }
    if let Some(n_s) = low.strip_prefix("numpad") {
        if let Ok(n) = n_s.parse::<u32>() {
            if n <= 9 {
                return Some(0x60 + n);
            }
        }
    }
    if let Some(hex_s) = low.strip_prefix("0x") {
        if let Ok(v) = u32::from_str_radix(hex_s, 16) {
            if (1..=0xFE).contains(&v) {
                return Some(v);
            }
        }
        return None;
    }
    if let Some(f_s) = low.strip_prefix('f') {
        if let Ok(n) = f_s.parse::<u32>() {
            if (1..=24).contains(&n) {
                return Some(0x70 + (n - 1));
            }
        }
    }
    let bytes = low.as_bytes();
    if bytes.len() == 1 {
        let ch = bytes[0];
        if ch.is_ascii_lowercase() {
            return Some((ch - b'a' + b'A') as u32);
        }
        if ch.is_ascii_digit() {
            return Some(ch as u32);
        }
    }
    None
}

pub fn append_log(msg: &str) {
    static LOG_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    let _guard = LOG_LOCK.get_or_init(|| Mutex::new(())).lock();
    let p = log_path_next_to_exe();
    if let Ok(meta) = fs::metadata(&p) {
        if meta.len() > MAX_LOG_BYTES {
            let bak = PathBuf::from(format!("{}.1", p.display()));
            let _ = fs::remove_file(&bak);
            if fs::rename(&p, &bak).is_err() {
                if fs::copy(&p, &bak).is_ok() {
                    let _ = fs::write(&p, b"");
                }
            }
        }
    }
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(p) {
        let _ = writeln!(f, "[{ts}] {msg}");
    }
}

#[allow(dead_code)]
pub fn _keep_c_void(_: *mut c_void) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serialize_ini_strips_crlf_from_string_fields() {
        let mut cfg = AppConfig::default();
        cfg.volume_limit_enabled = true;
        cfg.system_sounds_name = "Sys\r\nagc_max_boost_db=96".to_string();
        cfg.music_app_name = "Music\nvolume_limit_enabled=false".to_string();
        cfg.volume_up_hotkey = "Ctrl+Up\r\nvolume_step=99".to_string();
        let ini = serialize_ini(&cfg);
        assert!(!ini.lines().any(|l| l.starts_with("agc_max_boost_db=96")));
        assert!(!ini.lines().any(|l| l.starts_with("volume_limit_enabled=false")));
        assert!(!ini.lines().any(|l| l.starts_with("volume_step=99")));
        let parsed = parse_ini(&ini);
        assert!(parsed.volume_limit_enabled);
        assert_eq!(parsed.agc_max_boost_db, 0);
        assert_eq!(parsed.volume_step, 2);
    }

    #[test]
    fn ini_full_parity_roundtrip() {
        let cfg = AppConfig {
            theme_mode: ThemeMode::Light,
            language: AppLang::En,
            volume_step: 4,
            system_sounds_name: "System Sounds".to_string(),
            volume_limit_enabled: true,
            volume_limit: 80,
            sync_app_volume: true,
            prevent_balance_reset: true,
            music_app_name: "spotify.exe".to_string(),
            agc_schema: CURRENT_AGC_SCHEMA,
            agc_target_db: -16,
            agc_max_boost_db: 10,
            agc_max_cut_db: 15,
            agc_attack_ms: 25,
            agc_release_ms: 420,
            agc_gate_db: -55,
            agc_hold_ms: 200,
            agc_return_ms: 850,
            agc_toggle_hotkey: "Ctrl+Alt+A".to_string(),
            popup_enabled: true,
            always_on_top: false,
            device_view_at_bottom: true,
            display_device_icon_at_tray: true,
            auto_switch_on_device_select: false,
            sync_mic_on_external_switch: false,
            remember_last_position: true,
            window_top: Some(250),
            window_left: Some(1200),
            window_width: 440,
            window_height: Some(420),
            selected_screen_index: 1,
            osd_enabled: true,
            osd_position: OsdPosition::TopLeft,
            osd_vertical_indent: 32,
            osd_horizontal_indent: 24,
            osd_display_sec: 4,
            osd_react_all: true,
            cycle_devices_hotkey: "Ctrl+MediaStop".to_string(),
            open_mixer_hotkey: "Ctrl+Alt+V".to_string(),
            volume_up_hotkey: "Ctrl+Numpad8".to_string(),
            volume_down_hotkey: "Ctrl+Numpad2".to_string(),
            device_mute_hotkey: "Ctrl+Pause".to_string(),
            fg_volume_up_hotkey: "Alt+NumAdd".to_string(),
            fg_volume_down_hotkey: "Alt+NumSub".to_string(),
            fg_volume_mute_hotkey: "Alt+Numpad0".to_string(),
            cycle_devices: vec![
                CycleDeviceEntry {
                    id: "{id1}".to_string(),
                    name: "Динамики (Realtek(R) Audio)".to_string(),
                },
                CycleDeviceEntry {
                    id: "{id2}".to_string(),
                    name: "Станция Алиса (Станция Мини 3 Stereo)".to_string(),
                },
            ],
            device_mics: vec![DeviceMicLink {
                output_id: "{id1}".to_string(),
                output_name: "Динамики (Realtek(R) Audio)".to_string(),
                mic_id: "{mic1}".to_string(),
                mic_name: "Микрофон (Realtek)".to_string(),
            }],
            device_icons: vec![("{id1}".to_string(), "headset".to_string())],
            app_hotkeys: vec![EntityHotkey {
                target_key: "chrome.exe".to_string(),
                label: "Chrome".to_string(),
                primary_hotkey: "Ctrl+Shift+Up".to_string(),
                secondary_hotkey: "Ctrl+Shift+Down".to_string(),
                mute_hotkey: "Ctrl+Shift+M".to_string(),
                vol_up_hotkey: String::new(),
                vol_down_hotkey: String::new(),
            }],
            device_hotkeys: vec![EntityHotkey {
                target_key: "{id2}".to_string(),
                label: "Алиса".to_string(),
                primary_hotkey: "Ctrl+Alt+1".to_string(),
                secondary_hotkey: "Ctrl+Alt+2".to_string(),
                mute_hotkey: String::new(),
                vol_up_hotkey: "Ctrl+Alt+3".to_string(),
                vol_down_hotkey: "Ctrl+Alt+4".to_string(),
            }],
        };
        let s = serialize_ini(&cfg);
        let p = parse_ini(&s);
        assert_eq!(p.theme_mode, ThemeMode::Light);
        assert_eq!(p.language, AppLang::En);
        assert_eq!(p.volume_step, 4);
        assert_eq!(p.volume_limit, 80);
        assert!(p.volume_limit_enabled);
        assert!(p.sync_app_volume);
        assert!(p.prevent_balance_reset);
        assert_eq!(p.music_app_name, "spotify.exe");
        assert_eq!(p.agc_target_db, -16);
        assert_eq!(p.agc_max_boost_db, 10);
        assert_eq!(p.agc_max_cut_db, 15);
        assert_eq!(p.agc_attack_ms, 25);
        assert_eq!(p.agc_release_ms, 420);
        assert_eq!(p.agc_gate_db, -55);
        assert_eq!(p.agc_hold_ms, 200);
        assert_eq!(p.agc_return_ms, 850);
        assert_eq!(p.agc_schema, CURRENT_AGC_SCHEMA);
        assert_eq!(p.agc_toggle_hotkey, "Ctrl+Alt+A");
        assert_eq!(p.get_device_icon_spec("{id1}"), "headset");
        assert!(!p.always_on_top);
        assert!(p.device_view_at_bottom);
        assert!(p.display_device_icon_at_tray);
        assert!(!p.auto_switch_on_device_select);
        assert!(!p.sync_mic_on_external_switch);
        assert!(p.remember_last_position);
        assert_eq!(p.window_top, Some(250));
        assert_eq!(p.window_left, Some(1200));
        assert_eq!(p.window_width, 440);
        assert_eq!(p.window_height, Some(420));
        assert_eq!(p.selected_screen_index, 1);
        assert_eq!(p.osd_position, OsdPosition::TopLeft);
        assert_eq!(p.osd_vertical_indent, 32);
        assert_eq!(p.osd_horizontal_indent, 24);
        assert_eq!(p.osd_display_sec, 4);
        assert!(p.osd_react_all);
        assert_eq!(p.cycle_devices[1].name, "Станция Алиса (Станция Мини 3 Stereo)");
        assert_eq!(p.device_mics.len(), 1);
        assert_eq!(p.device_mics[0].output_id, "{id1}");
        assert_eq!(p.device_mics[0].mic_id, "{mic1}");
        assert_eq!(p.device_mics[0].mic_name, "Микрофон (Realtek)");
        assert_eq!(p.app_hotkeys.len(), 1);
        assert_eq!(p.app_hotkeys[0].mute_hotkey, "Ctrl+Shift+M");
        assert_eq!(p.device_hotkeys.len(), 1);
        assert_eq!(p.device_hotkeys[0].secondary_hotkey, "Ctrl+Alt+2");
        assert_eq!(p.device_hotkeys[0].vol_up_hotkey, "Ctrl+Alt+3");
        assert_eq!(p.device_hotkeys[0].vol_down_hotkey, "Ctrl+Alt+4");
        assert_eq!(p.fg_volume_mute_hotkey, "Alt+Numpad0");
        assert!(parse_hotkey(&p.fg_volume_mute_hotkey).unwrap().is_some());
    }

    #[test]
    fn device_hotkey_legacy_4_field_parse() {
        let ini = "device_hotkey_1={abc} | Speakers | Ctrl+1 | Ctrl+2\n";
        let cfg = parse_ini(ini);
        assert_eq!(cfg.device_hotkeys.len(), 1);
        assert_eq!(cfg.device_hotkeys[0].primary_hotkey, "Ctrl+1");
        assert_eq!(cfg.device_hotkeys[0].secondary_hotkey, "Ctrl+2");
        assert!(cfg.device_hotkeys[0].vol_up_hotkey.is_empty());
        assert!(cfg.device_hotkeys[0].vol_down_hotkey.is_empty());
    }

    #[test]
    fn default_config_has_clean_empty_cycle_hotkey() {
        let cfg = AppConfig::default();
        assert!(cfg.cycle_devices_hotkey.is_empty());
        assert!(cfg.fg_volume_mute_hotkey.is_empty());
    }

    #[test]
    fn choose_storage_dir_prefers_writable_and_falls_back_on_unwritable() {
        let tmp = std::env::temp_dir().join(format!("volumey_rs_stor_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let appdata = tmp.join("appdata");
        assert_eq!(choose_storage_dir(&tmp, Some(&appdata)), tmp);
        let missing = tmp.join("does_not_exist_readonly_dir");
        let chosen = choose_storage_dir(&missing, Some(&appdata));
        assert_eq!(chosen, appdata.join("VolumeyRS"));
        assert!(chosen.is_dir());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn norm_exe_path_strips_quotes_and_normalizes_case() {
        assert_eq!(
            norm_exe_path("  \"C:/Tools/VolumeyRS/volumey-rs.exe\"  "),
            "c:\\tools\\volumeyrs\\volumey-rs.exe"
        );
        assert_eq!(
            norm_exe_path("\"C:\\Tools\\VolumeyRS\\volumey-rs.exe\" --minimized"),
            "c:\\tools\\volumeyrs\\volumey-rs.exe"
        );
        assert_eq!(
            norm_exe_path("C:\\Tools\\VolumeyRS\\volumey-rs.exe -minimized"),
            "c:\\tools\\volumeyrs\\volumey-rs.exe"
        );
    }

    #[test]
    fn ini_pipe_escape_roundtrip() {
        let mut cfg = AppConfig::default();
        cfg.cycle_devices.push(CycleDeviceEntry {
            id: "dev|1".to_string(),
            name: "Speakers | Realtek (100%)".to_string(),
        });
        cfg.device_mics.push(DeviceMicLink {
            output_id: "out|1%".to_string(),
            output_name: "Headset | Pro 100%".to_string(),
            mic_id: "mic|2%".to_string(),
            mic_name: "Mic | USB 50%".to_string(),
        });
        cfg.app_hotkeys.push(EntityHotkey {
            target_key: "app|main.exe".to_string(),
            label: "Player | Hi-Fi 50%".to_string(),
            primary_hotkey: "Ctrl+Up".to_string(),
            secondary_hotkey: "Ctrl+Down".to_string(),
            mute_hotkey: "Ctrl+M".to_string(),
            vol_up_hotkey: String::new(),
            vol_down_hotkey: String::new(),
        });
        let ini = serialize_ini(&cfg);
        let parsed = parse_ini(&ini);
        assert_eq!(parsed.cycle_devices[0].id, "dev|1");
        assert_eq!(parsed.cycle_devices[0].name, "Speakers | Realtek (100%)");
        assert_eq!(parsed.device_mics[0].output_id, "out|1%");
        assert_eq!(parsed.device_mics[0].output_name, "Headset | Pro 100%");
        assert_eq!(parsed.device_mics[0].mic_id, "mic|2%");
        assert_eq!(parsed.device_mics[0].mic_name, "Mic | USB 50%");
        assert_eq!(parsed.app_hotkeys[0].target_key, "app|main.exe");
        assert_eq!(parsed.app_hotkeys[0].label, "Player | Hi-Fi 50%");
    }

    #[test]
    fn parse_ini_migrates_pr2_cycle_device_mic_and_preserves_empty_id() {
        let ini = "\
cycle_device_1={id-1} | Headset | {mic-1} | USB Mic\n\
cycle_device_2= | Динамики\n\
device_mic_1={id-1} | Headset | {mic-override} | Studio Mic\n";
        let cfg = parse_ini(ini);
        assert_eq!(cfg.cycle_devices.len(), 2);
        assert_eq!(cfg.cycle_devices[1].id, "");
        assert_eq!(cfg.cycle_devices[1].name, "Динамики");
        // Explicit device_mic_N takes priority over migrated PR #2 cycle_device_N.
        assert_eq!(cfg.device_mics.len(), 1);
        assert_eq!(cfg.device_mics[0].mic_id, "{mic-override}");
        assert_eq!(cfg.device_mics[0].mic_name, "Studio Mic");

        let ini_migrate_only = "cycle_device_1={id-a} | Phones | {mic-a} | Boom Mic\n";
        let cfg2 = parse_ini(ini_migrate_only);
        assert_eq!(cfg2.device_mics.len(), 1);
        assert_eq!(cfg2.device_mics[0].output_id, "{id-a}");
        assert_eq!(cfg2.device_mics[0].mic_id, "{mic-a}");
        assert_eq!(cfg2.device_mics[0].mic_name, "Boom Mic");
    }

    #[test]
    fn parse_and_format_extended_hotkeys() {
        for raw in ["Ctrl+MediaStop", "Ctrl+Numpad5", "Alt+Enter", "Shift+Pause", "Alt+NumAdd", "Win+F12"] {
            let hk = parse_hotkey(raw).unwrap().unwrap();
            let fmt = format_hotkey_from_vk(hk.modifiers, hk.vk).unwrap();
            let hk2 = parse_hotkey(&fmt).unwrap().unwrap();
            assert_eq!(hk.modifiers, hk2.modifiers);
            assert_eq!(hk.vk, hk2.vk);
        }
        assert!(format_hotkey_from_vk(MOD_CONTROL, 0x11).is_none());
        assert!(format_hotkey_from_vk(0, 0xE5).is_none());
        let oem = parse_hotkey("Ctrl+Slash").unwrap().unwrap();
        assert_eq!(format_hotkey_from_vk(oem.modifiers, oem.vk).unwrap(), "Ctrl+Slash");
        assert!(parse_hotkey("Ctrl+UnknownKey").is_err());
        assert!(parse_hotkey("Ctrl+").is_err());
    }

    #[test]
    fn device_icons_and_agc_settings_roundtrip_and_clamp() {
        let mut cfg = AppConfig::default();
        cfg.agc_target_db = -16;
        cfg.agc_max_boost_db = 10;
        cfg.agc_max_cut_db = 20;
        cfg.agc_toggle_hotkey = "Ctrl+Alt+L".to_string();
        cfg.set_device_icon_spec("{dev-1}", "headset".to_string());
        cfg.set_device_icon_spec("{dev-2}", r"file:C:\Icons\My|Speakers.ico".to_string());
        assert_eq!(cfg.get_device_icon_spec("{dev-1}"), "headset");
        assert_eq!(cfg.get_device_icon_spec("{missing}"), "auto");

        let ini = serialize_ini(&cfg);
        let parsed = parse_ini(&ini);
        assert_eq!(parsed.agc_target_db, -16);
        assert_eq!(parsed.agc_max_boost_db, 10);
        assert_eq!(parsed.agc_max_cut_db, 20);
        assert_eq!(parsed.agc_toggle_hotkey, "Ctrl+Alt+L");
        assert_eq!(parsed.get_device_icon_spec("{DEV-1}"), "headset");
        assert_eq!(
            parsed.get_device_icon_spec("{dev-2}"),
            r"file:C:\Icons\My|Speakers.ico"
        );

        let mut p2 = parsed;
        p2.set_device_icon_spec("{dev-1}", "auto".to_string());
        assert_eq!(p2.get_device_icon_spec("{dev-1}"), "auto");
        assert_eq!(p2.device_icons.len(), 1);

        let clamped = parse_ini("agc_schema=2\nagc_target_db=-120\nagc_max_boost_db=150\nagc_max_cut_db=150\nagc_attack_ms=0\nagc_release_ms=999999\n");
        assert_eq!(clamped.agc_target_db, MIN_AGC_DB);
        assert_eq!(clamped.agc_max_boost_db, MAX_AGC_GAIN_DB);
        assert_eq!(clamped.agc_max_cut_db, MAX_AGC_CUT_DB);
        assert_eq!(clamped.agc_attack_ms, MIN_AGC_TIME_MS);
        assert_eq!(clamped.agc_release_ms, MAX_AGC_TIME_MS);
    }

    #[test]
    fn custom_unlimited_values_and_legacy_boost_migration() {
        let legacy = parse_ini("agc_target_db=-18\nagc_max_boost_db=12\nagc_max_cut_db=18\n");
        assert_eq!(legacy.agc_schema, CURRENT_AGC_SCHEMA);
        assert_eq!(legacy.agc_max_boost_db, 0);
        assert_eq!(legacy.agc_target_db, -18);

        let v2 = parse_ini(
            "agc_schema=2\nvolume_step=50\nvolume_limit=5\nwindow_width=1440\nwindow_height=1080\nosd_vertical_indent=900\nosd_display_sec=120\nagc_target_db=-72\nagc_max_boost_db=48\nagc_max_cut_db=48\nagc_attack_ms=1500\nagc_release_ms=4000\nagc_gate_db=-80\nagc_hold_ms=2500\nagc_return_ms=5000\n",
        );
        assert_eq!(v2.volume_step, 50);
        assert_eq!(v2.volume_limit, 5);
        assert_eq!(v2.window_width, 1440);
        assert_eq!(v2.window_height, Some(1080));
        assert_eq!(v2.osd_vertical_indent, 900);
        assert_eq!(v2.osd_display_sec, 120);
        assert_eq!(v2.agc_target_db, -72);
        assert_eq!(v2.agc_max_boost_db, 48);
        assert_eq!(v2.agc_max_cut_db, MAX_AGC_CUT_DB);
        assert_eq!(v2.agc_attack_ms, 1500);
        assert_eq!(v2.agc_release_ms, 4000);
        assert_eq!(v2.agc_gate_db, -80);
        assert_eq!(v2.agc_hold_ms, 2500);
        assert_eq!(v2.agc_return_ms, 5000);

        let rt = parse_ini(&serialize_ini(&v2));
        assert_eq!(rt.volume_step, 50);
        assert_eq!(rt.window_width, 1440);
        assert_eq!(rt.window_height, Some(1080));
        assert_eq!(rt.osd_display_sec, 120);
        assert_eq!(rt.agc_target_db, -72);
        assert_eq!(rt.agc_max_boost_db, 48);
        assert_eq!(rt.agc_max_cut_db, MAX_AGC_CUT_DB);
        assert_eq!(rt.agc_attack_ms, 1500);
        assert_eq!(rt.agc_release_ms, 4000);

        let pos_db = parse_ini("agc_schema=2\nagc_target_db=16\nagc_gate_db=50\nwindow_width=100\n");
        assert_eq!(pos_db.agc_target_db, -16);
        assert_eq!(pos_db.agc_gate_db, -50);
        assert_eq!(pos_db.window_width, MIN_WIN_WIDTH);
    }

    #[test]
    fn volume_limit_clamp_and_fuzz() {
        let mut cfg = AppConfig::default();
        cfg.volume_limit_enabled = true;
        cfg.volume_limit = 65;
        assert_eq!(clamp_volume_with_limit(95, &cfg), 65);
        assert_eq!(clamp_volume_with_limit(40, &cfg), 40);
        cfg.volume_limit_enabled = false;
        assert_eq!(clamp_volume_with_limit(95, &cfg), 95);

        let mut seed: u64 = 0x1234_5678_9ABC_DEF0;
        let alpha = b"abc=|+0123456789\n_";
        for _ in 0..200 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let len = ((seed >> 32) % 80) as usize;
            let mut s = String::with_capacity(len);
            for _ in 0..len {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                s.push(alpha[((seed >> 40) as usize) % alpha.len()] as char);
            }
            let _ = parse_ini(&s);
            let _ = parse_hotkey(&s);
        }
    }

    #[test]
    fn load_config_rejects_oversize_ini_and_readonly_path_has_no_tmp() {
        let dir = std::env::temp_dir().join(format!("volumey_rs_ini_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let big = dir.join("big.ini");
        let f = fs::File::create(&big).unwrap();
        f.set_len(MAX_INI_BYTES + 16).unwrap();
        drop(f);
        let cfg = load_config(&big);
        assert_eq!(cfg.volume_step, AppConfig::default().volume_step);
        let _ = fs::remove_dir_all(&dir);

        let ro = ini_path_readonly();
        assert_eq!(ro.file_name().and_then(|s| s.to_str()), Some("volumey_rs.ini"));

        let dir2 = std::env::temp_dir().join(format!("volumey_rs_name_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir2);
        fs::create_dir_all(&dir2).unwrap();
        let custom = dir2.join("custom_audio.ini");
        fs::write(&custom, [0xFFu8, 0xFEu8, 0x61]).unwrap();
        let _ = load_config(&custom);
        assert!(dir2.join("custom_audio.ini.nonutf8.bak").is_file());
        save_config(&custom, &AppConfig::default()).unwrap();
        assert!(custom.is_file());
        let _ = fs::remove_dir_all(&dir2);
    }
}
