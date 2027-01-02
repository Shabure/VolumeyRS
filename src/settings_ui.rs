use crate::audio::{self, AudioDevice};
use crate::config::{
    format_hotkey_from_vk, AppConfig, AppLang, CycleDeviceEntry, DeviceMicLink, EntityHotkey,
    OsdPosition, ThemeMode, MAX_AGC_CUT_DB, MAX_AGC_DB, MAX_AGC_GAIN_DB, MAX_AGC_HOLD_MS,
    MAX_AGC_TIME_MS, MAX_OSD_INDENT, MAX_OSD_SEC, MAX_SCREEN_INDEX, MAX_VOLUME_LIMIT,
    MAX_VOLUME_STEP, MAX_WIN_WIDTH, MIN_AGC_DB, MIN_AGC_GAIN_DB, MIN_AGC_HOLD_MS,
    MIN_AGC_TIME_MS, MIN_OSD_SEC, MIN_VOLUME_LIMIT, MIN_VOLUME_STEP, MIN_WIN_WIDTH, MOD_ALT,
    MOD_CONTROL, MOD_SHIFT, MOD_WIN,
};
use crate::gdiplus::GpCanvas;
use crate::icons;
use crate::theme::{apply_dwm_frame, effective_is_dark, Palette};
use crate::ui::{
    adaptive_ms_scrub_rate, advance_scrub_accum, clipboard_read_text, clipboard_write_text,
    measure_text_width, scrub_threshold_px,
};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr;

const WM_DESTROY: u32 = 0x0002;
const WM_SIZE: u32 = 0x0005;
const WM_ACTIVATE: u32 = 0x0006;
const WM_PAINT: u32 = 0x000F;
const WM_CLOSE: u32 = 0x0010;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_SETTINGCHANGE: u32 = 0x001A;
const WM_SETCURSOR: u32 = 0x0020;
const WM_GETMINMAXINFO: u32 = 0x0024;
const WM_TIMER: u32 = 0x0113;
const TIMER_APP_HINT: usize = 1;
const TIMER_APPLY_FEEDBACK: usize = 2;
const WM_KEYDOWN: u32 = 0x0100;
const WM_SYSKEYDOWN: u32 = 0x0104;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_CHAR: u32 = 0x0102;
const WM_MOUSEWHEEL: u32 = 0x020A;
const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_CAPTURECHANGED: u32 = 0x0215;
const WM_DPICHANGED: u32 = 0x02E0;
const WM_APP: u32 = 0x8000;
const WM_SETTINGS_DEFERRED_REPAINT: u32 = WM_APP + 61;
const WM_SETTINGS_DEFERRED_THEME: u32 = WM_APP + 62;
const WM_SETTINGS_DEFERRED_DEACTIVATE: u32 = WM_APP + 63;
const HTCLIENT: u32 = 1;
const TME_LEAVE: u32 = 0x0000_0002;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_NOACTIVATE: u32 = 0x0010;
const LOGPIXELSX: i32 = 88;

const WS_OVERLAPPED: u32 = 0x0000_0000;
const WS_CAPTION: u32 = 0x00C0_0000;
const WS_SYSMENU: u32 = 0x0008_0000;
const WS_THICKFRAME: u32 = 0x0004_0000;
const WS_MINIMIZEBOX: u32 = 0x0002_0000;
const WS_MAXIMIZEBOX: u32 = 0x0001_0000;
const WS_VISIBLE: u32 = 0x1000_0000;
const SW_SHOW: i32 = 5;
const SW_RESTORE: i32 = 9;
const TRANSPARENT_BK: i32 = 1;
const DT_LEFT: u32 = 0x0000;
const DT_CENTER: u32 = 0x0001;
const DT_VCENTER: u32 = 0x0004;
const DT_SINGLELINE: u32 = 0x0020;
const DT_NOPREFIX: u32 = 0x0800;
const DT_END_ELLIPSIS: u32 = 0x8000;
const SRCCOPY: u32 = 0x00CC_0020;
const VK_CONTROL: i32 = 0x11;
const VK_MENU: i32 = 0x12;
const VK_SHIFT: i32 = 0x10;
const VK_LWIN: i32 = 0x5B;
const VK_RWIN: i32 = 0x5C;
const VK_ESCAPE: usize = 0x1B;
const VK_BACK: usize = 0x08;
const VK_RETURN: usize = 0x0D;
const VK_END: usize = 0x23;
const VK_HOME: usize = 0x24;
const VK_LEFT: usize = 0x25;
const VK_RIGHT: usize = 0x27;
const VK_DELETE: usize = 0x2E;
const VK_A: usize = 0x41;
const VK_C: usize = 0x43;
const VK_V: usize = 0x56;
const VK_X: usize = 0x58;
const IDC_ARROW: usize = 32512;
const IDC_IBEAM: usize = 32513;
const IDC_SIZEWE: usize = 32644;
const IDC_HAND: usize = 32649;
const MF_STRING: u32 = 0x0000;
const MF_GRAYED: u32 = 0x0001;
const MF_CHECKED: u32 = 0x0008;
const MF_SEPARATOR: u32 = 0x0800;
const DI_NORMAL: u32 = 0x0003;
const TPM_RETURNCMD: u32 = 0x0100;
const TPM_LEFTALIGN: u32 = 0x0000;
const TPM_TOPALIGN: u32 = 0x0000;
const WM_NULL: u32 = 0x0000;

#[repr(C)]
#[derive(Copy, Clone, Default)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
struct MinMaxInfo {
    pt_reserved: Point,
    pt_max_size: Point,
    pt_max_position: Point,
    pt_min_track_size: Point,
    pt_max_track_size: Point,
}

#[repr(C)]
struct WndClassExW {
    cb_size: u32,
    style: u32,
    lpfn_wnd_proc: Option<unsafe extern "system" fn(*mut c_void, u32, usize, isize) -> isize>,
    cb_cls_extra: i32,
    cb_wnd_extra: i32,
    h_instance: *mut c_void,
    h_icon: *mut c_void,
    h_cursor: *mut c_void,
    hbr_background: *mut c_void,
    lpsz_menu_name: *const u16,
    lpsz_class_name: *const u16,
    h_icon_sm: *mut c_void,
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct TrackMouseEvent {
    cb_size: u32,
    dw_flags: u32,
    hwnd_track: *mut c_void,
    dw_hover_time: u32,
}

#[repr(C)]
struct PaintStruct {
    hdc: *mut c_void,
    f_erase: i32,
    rc_paint: Rect,
    f_restore: i32,
    f_inc_update: i32,
    rgb_reserved: [u8; 32],
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    fn GetProcAddress(hmod: *mut c_void, name: *const u8) -> *mut c_void;
    fn GetTickCount64() -> u64;
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(wc: *const WndClassExW) -> u16;
    fn CreateWindowExW(
        ex_style: u32,
        cls: *const u16,
        name: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: *mut c_void,
        menu: *mut c_void,
        inst: *mut c_void,
        param: *mut c_void,
    ) -> *mut c_void;
    fn DefWindowProcW(hwnd: *mut c_void, msg: u32, w: usize, l: isize) -> isize;
    fn DestroyWindow(hwnd: *mut c_void) -> i32;
    fn PostMessageW(hwnd: *mut c_void, msg: u32, w: usize, l: isize) -> i32;
    fn SetWindowPos(hwnd: *mut c_void, after: *mut c_void, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
    fn GetDC(hwnd: *mut c_void) -> *mut c_void;
    fn ReleaseDC(hwnd: *mut c_void, hdc: *mut c_void) -> i32;
    fn ShowWindow(hwnd: *mut c_void, cmd: i32) -> i32;
    fn SetForegroundWindow(hwnd: *mut c_void) -> i32;
    fn GetForegroundWindow() -> *mut c_void;
    fn SetWindowTextW(hwnd: *mut c_void, text: *const u16) -> i32;
    fn SetCapture(hwnd: *mut c_void) -> *mut c_void;
    fn ReleaseCapture() -> i32;
    fn IsWindow(hwnd: *mut c_void) -> i32;
    fn GetClientRect(hwnd: *mut c_void, rect: *mut Rect) -> i32;
    fn InvalidateRect(hwnd: *mut c_void, rect: *const Rect, erase: i32) -> i32;
    fn UpdateWindow(hwnd: *mut c_void) -> i32;
    fn BeginPaint(hwnd: *mut c_void, ps: *mut PaintStruct) -> *mut c_void;
    fn EndPaint(hwnd: *mut c_void, ps: *const PaintStruct) -> i32;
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
        x: i32,
        y: i32,
        icon: *mut c_void,
        cx: i32,
        cy: i32,
        step: u32,
        brush: *mut c_void,
        flags: u32,
    ) -> i32;
    fn DestroyIcon(icon: *mut c_void) -> i32;
    fn DrawTextW(hdc: *mut c_void, text: *const u16, count: i32, rect: *mut Rect, fmt: u32) -> i32;
    fn LoadCursorW(inst: *mut c_void, name: usize) -> *mut c_void;
    fn SetCursor(hcursor: *mut c_void) -> *mut c_void;
    fn ScreenToClient(hwnd: *mut c_void, pt: *mut Point) -> i32;
    fn TrackMouseEvent(tme: *mut TrackMouseEvent) -> i32;
    fn GetKeyState(vk: i32) -> i16;
    fn GetDpiForWindow(hwnd: *mut c_void) -> u32;
    fn AdjustWindowRectEx(rect: *mut Rect, style: u32, menu: i32, ex_style: u32) -> i32;
    fn GetSystemMetrics(idx: i32) -> i32;
    fn CreatePopupMenu() -> *mut c_void;
    fn DestroyMenu(menu: *mut c_void) -> i32;
    fn AppendMenuW(menu: *mut c_void, flags: u32, id: usize, text: *const u16) -> i32;
    fn TrackPopupMenu(
        menu: *mut c_void,
        flags: u32,
        x: i32,
        y: i32,
        reserved: i32,
        hwnd: *mut c_void,
        rect: *const Rect,
    ) -> i32;
    fn GetCursorPos(pt: *mut Point) -> i32;
    fn SetTimer(hwnd: *mut c_void, id: usize, ms: u32, func: *mut c_void) -> usize;
    fn KillTimer(hwnd: *mut c_void, id: usize) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: *mut c_void) -> *mut c_void;
    fn DeleteDC(hdc: *mut c_void) -> i32;
    fn GetDeviceCaps(hdc: *mut c_void, idx: i32) -> i32;
    fn CreateCompatibleBitmap(hdc: *mut c_void, w: i32, h: i32) -> *mut c_void;
    fn SelectObject(hdc: *mut c_void, obj: *mut c_void) -> *mut c_void;
    fn DeleteObject(obj: *mut c_void) -> i32;
    fn BitBlt(dst: *mut c_void, x: i32, y: i32, w: i32, h: i32, src: *mut c_void, sx: i32, sy: i32, rop: u32) -> i32;
    fn SaveDC(hdc: *mut c_void) -> i32;
    fn RestoreDC(hdc: *mut c_void, saved: i32) -> i32;
    fn IntersectClipRect(hdc: *mut c_void, l: i32, t: i32, r: i32, b: i32) -> i32;
    fn SetBkMode(hdc: *mut c_void, mode: i32) -> i32;
    fn SetTextColor(hdc: *mut c_void, color: u32) -> u32;
    fn CreateFontW(
        h: i32,
        w: i32,
        esc: i32,
        ori: i32,
        wt: i32,
        it: u32,
        ul: u32,
        st: u32,
        cs: u32,
        op: u32,
        cp: u32,
        q: u32,
        p: u32,
        face: *const u16,
    ) -> *mut c_void;
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn in_rect(rc: Rect, x: i32, y: i32) -> bool {
    x >= rc.left && x < rc.right && y >= rc.top && y < rc.bottom
}

fn intersect_rect(a: Rect, b: Rect) -> Option<Rect> {
    let left = a.left.max(b.left);
    let top = a.top.max(b.top);
    let right = a.right.min(b.right);
    let bottom = a.bottom.min(b.bottom);
    if right > left && bottom > top {
        Some(Rect { left, top, right, bottom })
    } else {
        None
    }
}

fn byte_idx_at(text: &str, char_idx: usize) -> usize {
    text.char_indices().nth(char_idx).map(|(b, _)| b).unwrap_or(text.len())
}

fn adjust_window_rect_for_dpi(wr: &mut Rect, style: u32, ex_style: u32, dpi: u32) {
    unsafe {
        let user32 = GetModuleHandleW(wide("user32.dll").as_ptr());
        if !user32.is_null() {
            let p = GetProcAddress(user32, b"AdjustWindowRectExForDpi\0".as_ptr());
            if !p.is_null() {
                type FnAdj = unsafe extern "system" fn(*mut Rect, u32, i32, u32, u32) -> i32;
                let func: FnAdj = std::mem::transmute(p);
                if func(wr, style, 0, ex_style, dpi.max(96)) != 0 {
                    return;
                }
            }
        }
        AdjustWindowRectEx(wr, style, 0, ex_style);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SettingsTab {
    General = 0,
    Hotkeys = 1,
    Osd = 2,
    DevicesAndLimits = 3,
}

#[derive(Clone, PartialEq, Eq)]
enum HotkeySlot {
    CycleDevices,
    OpenMixer,
    VolumeUp,
    VolumeDown,
    DeviceMute,
    FgUp,
    FgDown,
    FgMute,
    AgcToggle,
    AppUp(usize),
    AppDown(usize),
    AppMute(usize),
    DevActivate(usize),
    DevMute(usize),
    DevUp(usize),
    DevDown(usize),
}

#[derive(Clone, PartialEq, Eq)]
enum TextField {
    SystemSoundsName,
    MusicAppName,
}

#[derive(Clone)]
enum HitAction {
    Tab(SettingsTab),
    Toggle(ToggleId),
    StepField(StepId, i32),
    EditStepper(StepId),
    CycleEnum(EnumId),
    CaptureHotkey(HotkeySlot),
    ClearHotkey(HotkeySlot),
    FocusText(TextField),
    ResetWindowHeightAuto,
    ToggleCycleDevice(usize),
    RemoveCycleDevice(usize),
    MoveCycleDevice(usize, i32),
    ScrollBar {
        track_top: i32,
        track_h: i32,
        thumb_h: i32,
    },
    PreviewOsd,
    ResetDefaults,
    AddRunningAppHotkey,
    RemoveAppHotkey(usize),
    AddDeviceHotkeyPicker,
    RemoveDeviceHotkey(usize),
    PickDeviceIcon(usize),
    PickDeviceMic {
        output_id: String,
        output_name: String,
    },
    SaveAndApply,
    Apply,
    Cancel,
}

#[derive(Clone, Copy)]
enum ToggleId {
    LaunchAtStartup,
    PopupEnabled,
    AlwaysOnTop,
    AutoSwitch,
    DeviceAtBottom,
    DeviceIconTray,
    RememberPos,
    OsdEnabled,
    OsdReactAll,
    VolumeLimitOn,
    SyncAppVolume,
    PreventBalance,
    SyncMicExternal,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum StepId {
    VolumeStep,
    WindowWidth,
    ScreenIndex,
    OsdVIndent,
    OsdHIndent,
    OsdSec,
    VolumeLimit,
    AgcTargetDb,
    AgcMaxBoostDb,
    AgcMaxCutDb,
    AgcAttackMs,
    AgcReleaseMs,
    AgcGateDb,
    AgcHoldMs,
    AgcReturnMs,
}

fn stepper_allows_minus(id: StepId) -> bool {
    matches!(id, StepId::AgcTargetDb | StepId::AgcGateDb)
}

fn stepper_raw_text(cfg: &AppConfig, id: StepId) -> String {
    match id {
        StepId::VolumeStep => cfg.volume_step.to_string(),
        StepId::WindowWidth => cfg.window_width.to_string(),
        StepId::ScreenIndex => cfg.selected_screen_index.to_string(),
        StepId::OsdVIndent => cfg.osd_vertical_indent.to_string(),
        StepId::OsdHIndent => cfg.osd_horizontal_indent.to_string(),
        StepId::OsdSec => cfg.osd_display_sec.to_string(),
        StepId::VolumeLimit => cfg.volume_limit.to_string(),
        StepId::AgcTargetDb => cfg.agc_target_db.to_string(),
        StepId::AgcMaxBoostDb => cfg.agc_max_boost_db.to_string(),
        StepId::AgcMaxCutDb => cfg.agc_max_cut_db.to_string(),
        StepId::AgcAttackMs => cfg.agc_attack_ms.to_string(),
        StepId::AgcReleaseMs => cfg.agc_release_ms.to_string(),
        StepId::AgcGateDb => cfg.agc_gate_db.to_string(),
        StepId::AgcHoldMs => cfg.agc_hold_ms.to_string(),
        StepId::AgcReturnMs => cfg.agc_return_ms.to_string(),
    }
}

pub(crate) fn reset_stepper_to_default(cfg: &mut AppConfig, id: StepId) -> bool {
    let def = AppConfig::default();
    match id {
        StepId::VolumeStep => {
            let ch = cfg.volume_step != def.volume_step;
            cfg.volume_step = def.volume_step;
            ch
        }
        StepId::WindowWidth => {
            let ch = cfg.window_width != def.window_width;
            cfg.window_width = def.window_width;
            ch
        }
        StepId::ScreenIndex => {
            let ch = cfg.selected_screen_index != def.selected_screen_index;
            cfg.selected_screen_index = def.selected_screen_index;
            ch
        }
        StepId::OsdVIndent => {
            let ch = cfg.osd_vertical_indent != def.osd_vertical_indent;
            cfg.osd_vertical_indent = def.osd_vertical_indent;
            ch
        }
        StepId::OsdHIndent => {
            let ch = cfg.osd_horizontal_indent != def.osd_horizontal_indent;
            cfg.osd_horizontal_indent = def.osd_horizontal_indent;
            ch
        }
        StepId::OsdSec => {
            let ch = cfg.osd_display_sec != def.osd_display_sec;
            cfg.osd_display_sec = def.osd_display_sec;
            ch
        }
        StepId::VolumeLimit => {
            let ch = cfg.volume_limit != def.volume_limit;
            cfg.volume_limit = def.volume_limit;
            ch
        }
        StepId::AgcTargetDb => {
            let ch = cfg.agc_target_db != def.agc_target_db;
            cfg.agc_target_db = def.agc_target_db;
            ch
        }
        StepId::AgcMaxBoostDb => {
            let ch = cfg.agc_max_boost_db != def.agc_max_boost_db;
            cfg.agc_max_boost_db = def.agc_max_boost_db;
            ch
        }
        StepId::AgcMaxCutDb => {
            let ch = cfg.agc_max_cut_db != def.agc_max_cut_db;
            cfg.agc_max_cut_db = def.agc_max_cut_db;
            ch
        }
        StepId::AgcAttackMs => {
            let ch = cfg.agc_attack_ms != def.agc_attack_ms;
            cfg.agc_attack_ms = def.agc_attack_ms;
            ch
        }
        StepId::AgcReleaseMs => {
            let ch = cfg.agc_release_ms != def.agc_release_ms;
            cfg.agc_release_ms = def.agc_release_ms;
            ch
        }
        StepId::AgcGateDb => {
            let ch = cfg.agc_gate_db != def.agc_gate_db;
            cfg.agc_gate_db = def.agc_gate_db;
            ch
        }
        StepId::AgcHoldMs => {
            let ch = cfg.agc_hold_ms != def.agc_hold_ms;
            cfg.agc_hold_ms = def.agc_hold_ms;
            ch
        }
        StepId::AgcReturnMs => {
            let ch = cfg.agc_return_ms != def.agc_return_ms;
            cfg.agc_return_ms = def.agc_return_ms;
            ch
        }
    }
}

pub(crate) fn commit_stepper_text(cfg: &mut AppConfig, id: StepId, raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        reset_stepper_to_default(cfg, id);
        return true;
    }
    if trimmed == "-" {
        return false;
    }
    let Ok(val) = trimmed.parse::<i64>() else {
        return false;
    };
    match id {
        StepId::VolumeStep => cfg.volume_step = val.clamp(MIN_VOLUME_STEP as i64, MAX_VOLUME_STEP as i64) as u32,
        StepId::WindowWidth => cfg.window_width = val.clamp(MIN_WIN_WIDTH as i64, MAX_WIN_WIDTH as i64) as i32,
        StepId::ScreenIndex => cfg.selected_screen_index = val.clamp(0, MAX_SCREEN_INDEX as i64) as usize,
        StepId::OsdVIndent => cfg.osd_vertical_indent = val.clamp(0, MAX_OSD_INDENT as i64) as i32,
        StepId::OsdHIndent => cfg.osd_horizontal_indent = val.clamp(0, MAX_OSD_INDENT as i64) as i32,
        StepId::OsdSec => cfg.osd_display_sec = val.clamp(MIN_OSD_SEC as i64, MAX_OSD_SEC as i64) as u32,
        StepId::VolumeLimit => cfg.volume_limit = val.clamp(MIN_VOLUME_LIMIT as i64, MAX_VOLUME_LIMIT as i64) as u32,
        StepId::AgcTargetDb => {
            let neg = if val > 0 { -val } else { val };
            cfg.agc_target_db = neg.clamp(MIN_AGC_DB as i64, MAX_AGC_DB as i64) as i32;
        }
        StepId::AgcMaxBoostDb => cfg.agc_max_boost_db = val.clamp(MIN_AGC_GAIN_DB as i64, MAX_AGC_GAIN_DB as i64) as u32,
        StepId::AgcMaxCutDb => cfg.agc_max_cut_db = val.clamp(MIN_AGC_GAIN_DB as i64, MAX_AGC_CUT_DB as i64) as u32,
        StepId::AgcAttackMs => cfg.agc_attack_ms = val.clamp(MIN_AGC_TIME_MS as i64, MAX_AGC_TIME_MS as i64) as u32,
        StepId::AgcReleaseMs => cfg.agc_release_ms = val.clamp(MIN_AGC_TIME_MS as i64, MAX_AGC_TIME_MS as i64) as u32,
        StepId::AgcGateDb => {
            let neg = if val > 0 { -val } else { val };
            cfg.agc_gate_db = neg.clamp(MIN_AGC_DB as i64, MAX_AGC_DB as i64) as i32;
        }
        StepId::AgcHoldMs => cfg.agc_hold_ms = val.clamp(MIN_AGC_HOLD_MS as i64, MAX_AGC_HOLD_MS as i64) as u32,
        StepId::AgcReturnMs => cfg.agc_return_ms = val.clamp(MIN_AGC_TIME_MS as i64, MAX_AGC_TIME_MS as i64) as u32,
    }
    true
}

fn step_scrub_rate(cfg: &AppConfig, id: StepId) -> f32 {
    match id {
        StepId::VolumeStep | StepId::VolumeLimit => 0.50,
        StepId::WindowWidth => 2.0,
        StepId::ScreenIndex => 0.08,
        StepId::OsdVIndent | StepId::OsdHIndent => 1.0,
        StepId::OsdSec => 0.15,
        StepId::AgcTargetDb | StepId::AgcGateDb => 0.25,
        StepId::AgcMaxBoostDb | StepId::AgcMaxCutDb => 0.20,
        StepId::AgcAttackMs => adaptive_ms_scrub_rate(cfg.agc_attack_ms),
        StepId::AgcReleaseMs => adaptive_ms_scrub_rate(cfg.agc_release_ms),
        StepId::AgcHoldMs => adaptive_ms_scrub_rate(cfg.agc_hold_ms),
        StepId::AgcReturnMs => adaptive_ms_scrub_rate(cfg.agc_return_ms),
    }
}

pub(crate) fn apply_step_scrub_delta(cfg: &mut AppConfig, id: StepId, step: i64) -> bool {
    if step == 0 {
        return false;
    }
    match id {
        StepId::VolumeStep => {
            let next = (cfg.volume_step as i64 + step).clamp(MIN_VOLUME_STEP as i64, MAX_VOLUME_STEP as i64) as u32;
            let ch = next != cfg.volume_step;
            cfg.volume_step = next;
            ch
        }
        StepId::WindowWidth => {
            let next = (cfg.window_width as i64 + step).clamp(MIN_WIN_WIDTH as i64, MAX_WIN_WIDTH as i64) as i32;
            let ch = next != cfg.window_width;
            cfg.window_width = next;
            ch
        }
        StepId::ScreenIndex => {
            let next = (cfg.selected_screen_index as i64 + step).clamp(0, MAX_SCREEN_INDEX as i64) as usize;
            let ch = next != cfg.selected_screen_index;
            cfg.selected_screen_index = next;
            ch
        }
        StepId::OsdVIndent => {
            let next = (cfg.osd_vertical_indent as i64 + step).clamp(0, MAX_OSD_INDENT as i64) as i32;
            let ch = next != cfg.osd_vertical_indent;
            cfg.osd_vertical_indent = next;
            ch
        }
        StepId::OsdHIndent => {
            let next = (cfg.osd_horizontal_indent as i64 + step).clamp(0, MAX_OSD_INDENT as i64) as i32;
            let ch = next != cfg.osd_horizontal_indent;
            cfg.osd_horizontal_indent = next;
            ch
        }
        StepId::OsdSec => {
            let next = (cfg.osd_display_sec as i64 + step).clamp(MIN_OSD_SEC as i64, MAX_OSD_SEC as i64) as u32;
            let ch = next != cfg.osd_display_sec;
            cfg.osd_display_sec = next;
            ch
        }
        StepId::VolumeLimit => {
            let next = (cfg.volume_limit as i64 + step).clamp(MIN_VOLUME_LIMIT as i64, MAX_VOLUME_LIMIT as i64) as u32;
            let ch = next != cfg.volume_limit;
            cfg.volume_limit = next;
            ch
        }
        StepId::AgcTargetDb => {
            let next = (cfg.agc_target_db as i64 + step).clamp(MIN_AGC_DB as i64, MAX_AGC_DB as i64) as i32;
            let ch = next != cfg.agc_target_db;
            cfg.agc_target_db = next;
            ch
        }
        StepId::AgcMaxBoostDb => {
            let next = (cfg.agc_max_boost_db as i64 + step).clamp(MIN_AGC_GAIN_DB as i64, MAX_AGC_GAIN_DB as i64) as u32;
            let ch = next != cfg.agc_max_boost_db;
            cfg.agc_max_boost_db = next;
            ch
        }
        StepId::AgcMaxCutDb => {
            let next = (cfg.agc_max_cut_db as i64 + step).clamp(MIN_AGC_GAIN_DB as i64, MAX_AGC_CUT_DB as i64) as u32;
            let ch = next != cfg.agc_max_cut_db;
            cfg.agc_max_cut_db = next;
            ch
        }
        StepId::AgcAttackMs => {
            let next = (cfg.agc_attack_ms as i64 + step).clamp(MIN_AGC_TIME_MS as i64, MAX_AGC_TIME_MS as i64) as u32;
            let ch = next != cfg.agc_attack_ms;
            cfg.agc_attack_ms = next;
            ch
        }
        StepId::AgcReleaseMs => {
            let next = (cfg.agc_release_ms as i64 + step).clamp(MIN_AGC_TIME_MS as i64, MAX_AGC_TIME_MS as i64) as u32;
            let ch = next != cfg.agc_release_ms;
            cfg.agc_release_ms = next;
            ch
        }
        StepId::AgcGateDb => {
            let next = (cfg.agc_gate_db as i64 + step).clamp(MIN_AGC_DB as i64, MAX_AGC_DB as i64) as i32;
            let ch = next != cfg.agc_gate_db;
            cfg.agc_gate_db = next;
            ch
        }
        StepId::AgcHoldMs => {
            let next = (cfg.agc_hold_ms as i64 + step).clamp(MIN_AGC_HOLD_MS as i64, MAX_AGC_HOLD_MS as i64) as u32;
            let ch = next != cfg.agc_hold_ms;
            cfg.agc_hold_ms = next;
            ch
        }
        StepId::AgcReturnMs => {
            let next = (cfg.agc_return_ms as i64 + step).clamp(MIN_AGC_TIME_MS as i64, MAX_AGC_TIME_MS as i64) as u32;
            let ch = next != cfg.agc_return_ms;
            cfg.agc_return_ms = next;
            ch
        }
    }
}

struct StepScrub {
    id: StepId,
    start_x: i32,
    last_x: i32,
    accum: f32,
    moved: bool,
}

#[derive(Clone, Copy)]
enum EnumId {
    ThemeMode,
    Language,
    OsdPosition,
}

struct Hit {
    rc: Rect,
    action: HitAction,
}

enum PostAction {
    CloseOnly,
    SaveAndClose(fn(AppConfig), AppConfig),
    SaveAndStay(fn(AppConfig), AppConfig),
    ApplyThemeFrame(bool),
    SetTitle(&'static str),
    ApplyThemeAndTitle(bool, &'static str),
    PreviewOsd(fn(AppConfig), AppConfig),
    LoadTabDevices(SettingsTab),
    PickAppToAdd,
    PickDeviceToAdd,
    PickDeviceIcon(usize),
    PickDeviceMic {
        output_id: String,
        output_name: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct DeviceProfileRow {
    output_id: String,
    output_name: String,
    active_dev_idx: Option<usize>,
}

fn build_device_profile_rows(
    devices: &[AudioDevice],
    device_mics: &[DeviceMicLink],
) -> Vec<DeviceProfileRow> {
    let mut rows: Vec<DeviceProfileRow> = Vec::with_capacity(devices.len() + device_mics.len());
    for (idx, d) in devices.iter().enumerate() {
        rows.push(DeviceProfileRow {
            output_id: d.id.clone(),
            output_name: d.name.clone(),
            active_dev_idx: Some(idx),
        });
    }
    for link in device_mics {
        let oid = link.output_id.trim();
        if oid.is_empty() {
            continue;
        }
        if rows.iter().any(|r| r.output_id.eq_ignore_ascii_case(oid)) {
            continue;
        }
        let name = if link.output_name.trim().is_empty() {
            oid.to_string()
        } else {
            link.output_name.clone()
        };
        rows.push(DeviceProfileRow {
            output_id: oid.to_string(),
            output_name: name,
            active_dev_idx: None,
        });
    }
    rows
}

pub fn scaled_settings_client_size(dpi: u32) -> (i32, i32) {
    let s = if dpi == 0 { 1.0 } else { (dpi as f32) / 96.0 };
    (((640.0 * s).round() as i32).max(480), ((560.0 * s).round() as i32).max(420))
}

struct SettingsGdiCache {
    dc: *mut c_void,
    bm: *mut c_void,
    old_bm: *mut c_void,
    w: i32,
    h: i32,
    dpi: u32,
    f_title: *mut c_void,
    f_body: *mut c_void,
    f_bold: *mut c_void,
    f_mdl2_sm: *mut c_void,
}

impl SettingsGdiCache {
    fn empty() -> Self {
        Self {
            dc: ptr::null_mut(),
            bm: ptr::null_mut(),
            old_bm: ptr::null_mut(),
            w: 0,
            h: 0,
            dpi: 0,
            f_title: ptr::null_mut(),
            f_body: ptr::null_mut(),
            f_bold: ptr::null_mut(),
            f_mdl2_sm: ptr::null_mut(),
        }
    }

    fn ensure_buf(&mut self, screen_dc: *mut c_void, w: i32, h: i32) -> *mut c_void {
        if self.w == w && self.h == h && !self.dc.is_null() && !self.bm.is_null() {
            return self.dc;
        }
        unsafe {
            if !self.dc.is_null() {
                if !self.old_bm.is_null() {
                    SelectObject(self.dc, self.old_bm);
                }
                if !self.bm.is_null() {
                    DeleteObject(self.bm);
                }
                DeleteDC(self.dc);
            }
            let dc = CreateCompatibleDC(screen_dc);
            let bm = CreateCompatibleBitmap(screen_dc, w, h);
            let old_bm = SelectObject(dc, bm);
            self.dc = dc;
            self.bm = bm;
            self.old_bm = old_bm;
            self.w = w;
            self.h = h;
            dc
        }
    }

    fn ensure_fonts(&mut self, dpi: u32, s: f32) {
        let eff = if dpi == 0 { 96 } else { dpi };
        if self.dpi == eff && !self.f_body.is_null() {
            return;
        }
        unsafe {
            for f in [&mut self.f_title, &mut self.f_body, &mut self.f_bold, &mut self.f_mdl2_sm] {
                if !f.is_null() {
                    DeleteObject(*f);
                    *f = ptr::null_mut();
                }
            }
            let sc = |v: i32| ((v as f32) * s).round() as i32;
            self.f_title = CreateFontW(-sc(18), 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 5, 0, wide("Segoe UI").as_ptr());
            self.f_body = CreateFontW(-sc(13), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide("Segoe UI").as_ptr());
            self.f_bold = CreateFontW(-sc(13), 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 5, 0, wide("Segoe UI").as_ptr());
            self.f_mdl2_sm = CreateFontW(-sc(12), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide("Segoe MDL2 Assets").as_ptr());
        }
        self.dpi = eff;
    }

    fn destroy(&mut self) {
        unsafe {
            for f in [&mut self.f_title, &mut self.f_body, &mut self.f_bold, &mut self.f_mdl2_sm] {
                if !f.is_null() {
                    DeleteObject(*f);
                    *f = ptr::null_mut();
                }
            }
            if !self.dc.is_null() {
                if !self.old_bm.is_null() {
                    SelectObject(self.dc, self.old_bm);
                }
                if !self.bm.is_null() {
                    DeleteObject(self.bm);
                }
                DeleteDC(self.dc);
            }
        }
        *self = Self::empty();
    }
}

struct CachedDevPreview {
    dev_id: String,
    spec: String,
    icon_path: String,
    size_px: i32,
    hicon: *mut c_void,
    last_used: u64,
}

const MAX_DEV_PREVIEW_CACHE: usize = 64;

struct SettingsState {
    hwnd: *mut c_void,
    draft: AppConfig,
    launch_at_startup: bool,
    initial_launch_at_startup: bool,
    devices: Vec<AudioDevice>,
    capture_devices: Vec<AudioDevice>,
    dev_icon_previews: Vec<CachedDevPreview>,
    cached_palette: Palette,
    last_dwm_dark: Option<bool>,
    cached_hotkey_counts: HashMap<(u32, u32), usize>,
    hotkey_counts_dirty: bool,
    gdi: SettingsGdiCache,
    tab: SettingsTab,
    hotkey_failures: Vec<String>,
    recording: Option<HotkeySlot>,
    focused_text: Option<TextField>,
    text_cursor: usize,
    text_sel_all: bool,
    editing_step: Option<(StepId, String, usize, bool)>,
    step_scrub: Option<StepScrub>,
    hits: Vec<Hit>,
    hover_idx: Option<usize>,
    pressed_idx: Option<usize>,
    recalc_hover: bool,
    tracking_mouse: bool,
    scroll_y: i32,
    max_scroll: i32,
    scroll_drag: Option<(i32, i32, i32)>, // (track_top, track_h, thumb_h)
    reset_confirm: bool,
    app_pick_hint_until: u64,
    apply_feedback_until: u64,
    startup_err: Option<String>,
    on_save: fn(AppConfig),
    on_close: fn(),
    on_preview_osd: fn(AppConfig),
}

thread_local! {
    static SETTINGS: RefCell<Option<Box<SettingsState>>> = const { RefCell::new(None) };
    static SETTINGS_CLASS_REG: Cell<bool> = const { Cell::new(false) };
    static SETTINGS_HWND: Cell<*mut c_void> = const { Cell::new(ptr::null_mut()) };
    static SETTINGS_DEFERRED_DESTROY: Cell<bool> = const { Cell::new(false) };
    static SETTINGS_PENDING_DPI_CLEAR: Cell<bool> = const { Cell::new(false) };
}

fn settings_is_borrowed() -> bool {
    SETTINGS.with(|c| c.try_borrow_mut().is_err())
}

fn settings_is_none() -> bool {
    SETTINGS.with(|c| c.try_borrow().map(|g| g.is_none()).unwrap_or(false))
}

unsafe fn drain_deferred_settings_destroy() {
    if !SETTINGS_DEFERRED_DESTROY.get() || settings_is_borrowed() {
        return;
    }
    let taken = SETTINGS.with(|c| c.try_borrow_mut().ok().and_then(|mut g| g.take()));
    SETTINGS_DEFERRED_DESTROY.set(false);
    SETTINGS_HWND.set(ptr::null_mut());
    if let Some(mut owned) = taken {
        owned.gdi.destroy();
        owned.clear_dev_icon_previews();
        (owned.on_close)();
    }
}

unsafe fn with_settings_mut<R>(f: impl FnOnce(&mut SettingsState) -> R) -> Option<R> {
    let res = SETTINGS.with(|c| c.try_borrow_mut().ok().and_then(|mut g| g.as_deref_mut().map(f)));
    drain_deferred_settings_destroy();
    res
}

unsafe fn with_settings_ref<R>(f: impl FnOnce(&SettingsState) -> R) -> Option<R> {
    let res = SETTINGS.with(|c| c.try_borrow().ok().and_then(|g| g.as_deref().map(f)));
    drain_deferred_settings_destroy();
    res
}

unsafe fn apply_theme_change_from_settings(hwnd: *mut c_void) {
    let Some((dark, last_dark, pal_changed)) = with_settings_mut(|st| {
        let dark = effective_is_dark(st.draft.theme_mode);
        let new_pal = Palette::for_mode(dark);
        let pal_changed = new_pal != st.cached_palette;
        st.cached_palette = new_pal;
        let prev = st.last_dwm_dark;
        if prev != Some(dark) {
            st.last_dwm_dark = Some(dark);
        }
        (dark, prev, pal_changed)
    }) else {
        return;
    };
    if last_dark != Some(dark) {
        apply_dwm_frame(hwnd, dark);
    }
    if last_dark != Some(dark) || pal_changed {
        InvalidateRect(hwnd, ptr::null(), 0);
    }
}

pub(crate) fn open_settings_on_tab(
    cfg: AppConfig,
    initial_tab: SettingsTab,
    hotkey_failures: Vec<String>,
    on_save: fn(AppConfig),
    on_close: fn(),
    on_preview_osd: fn(AppConfig),
) {
    unsafe {
        let cur_hwnd = SETTINGS_HWND.get();
        if !cur_hwnd.is_null() && IsWindow(cur_hwnd) != 0 {
            if settings_is_borrowed() {
                ShowWindow(cur_hwnd, SW_RESTORE);
                SetForegroundWindow(cur_hwnd);
                return;
            }
            // Load COM devices outside any SETTINGS borrow to avoid STA reentrant aliasing/UAF.
            let need_playback = initial_tab == SettingsTab::DevicesAndLimits || initial_tab == SettingsTab::Hotkeys;
            let need_capture = initial_tab == SettingsTab::DevicesAndLimits;
            let fresh_devs = if need_playback {
                Some(audio::list_playback_devices().unwrap_or_default())
            } else {
                None
            };
            let fresh_caps = if need_capture {
                Some(audio::list_capture_devices().unwrap_or_default())
            } else {
                None
            };
            let startup_on = crate::config::is_launch_at_startup();
            let existing = with_settings_mut(|st| {
                if IsWindow(st.hwnd) == 0 {
                    return None;
                }
                st.draft = cfg.clone();
                st.launch_at_startup = startup_on;
                st.initial_launch_at_startup = startup_on;
                st.tab = initial_tab;
                st.hotkey_failures = hotkey_failures.clone();
                st.scroll_y = 0;
                st.recording = None;
                st.editing_step = None;
                st.focused_text = None;
                st.text_sel_all = false;
                st.reset_confirm = false;
                st.apply_feedback_until = 0;
                st.startup_err = None;
                let dark_now = effective_is_dark(st.draft.theme_mode);
                st.cached_palette = Palette::for_mode(dark_now);
                st.hotkey_counts_dirty = true;
                if let Some(devs) = fresh_devs {
                    st.devices = devs;
                    if let Some(caps) = fresh_caps {
                        st.capture_devices = caps;
                    }
                    st.clear_dev_icon_previews();
                }
                let need_dwm = st.last_dwm_dark != Some(dark_now);
                if need_dwm {
                    st.last_dwm_dark = Some(dark_now);
                }
                let title = if st.draft.language == AppLang::En {
                    "volumey-rs Settings"
                } else {
                    "volumey-rs - Настройки"
                };
                Some((st.hwnd, dark_now, need_dwm, title))
            })
            .flatten();
            if let Some((hwnd, dark, need_dwm, title)) = existing {
                if need_dwm {
                    apply_dwm_frame(hwnd, dark);
                }
                SetWindowTextW(hwnd, wide(title).as_ptr());
                SetForegroundWindow(hwnd);
                InvalidateRect(hwnd, ptr::null(), 0);
                return;
            }
        }
        let dpi = {
            let dc = GetDC(ptr::null_mut());
            if dc.is_null() {
                96u32
            } else {
                let d = GetDeviceCaps(dc, LOGPIXELSX);
                ReleaseDC(ptr::null_mut(), dc);
                if d > 0 { d as u32 } else { 96u32 }
            }
        };
        let h_inst = GetModuleHandleW(ptr::null());
        let cls = wide("VolumeyRSSettingsClass");
        if !SETTINGS_CLASS_REG.get() {
            let sm_sz = ((16 * dpi) / 96).max(16) as i32;
            let h_icon_big = LoadImageW(h_inst, 1usize as *const u16, 1, 0, 0, 0x0040 | 0x8000);
            let h_icon_sm = LoadImageW(h_inst, 1usize as *const u16, 1, sm_sz, sm_sz, 0x8000);
            let wc = WndClassExW {
                cb_size: std::mem::size_of::<WndClassExW>() as u32,
                style: 0,
                lpfn_wnd_proc: Some(settings_wnd_proc),
                cb_cls_extra: 0,
                cb_wnd_extra: 0,
                h_instance: h_inst,
                h_icon: h_icon_big,
                h_cursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
                hbr_background: ptr::null_mut(),
                lpsz_menu_name: ptr::null(),
                lpsz_class_name: cls.as_ptr(),
                h_icon_sm,
            };
            RegisterClassExW(&wc);
            SETTINGS_CLASS_REG.set(true);
        }
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_VISIBLE;
        let (cw, ch) = scaled_settings_client_size(dpi);
        let mut wr = Rect { left: 0, top: 0, right: cw, bottom: ch };
        adjust_window_rect_for_dpi(&mut wr, style, 0, dpi);
        let win_w = wr.right - wr.left;
        let win_h = wr.bottom - wr.top;
        let sx = (GetSystemMetrics(0) - win_w) / 2;
        let sy = (GetSystemMetrics(1) - win_h) / 2;
        let title = if cfg.language == AppLang::En {
            "volumey-rs Settings"
        } else {
            "volumey-rs - Настройки"
        };
        let hwnd = CreateWindowExW(
            0,
            cls.as_ptr(),
            wide(title).as_ptr(),
            style,
            sx.max(20),
            sy.max(20),
            win_w,
            win_h,
            ptr::null_mut(),
            ptr::null_mut(),
            h_inst,
            ptr::null_mut(),
        );
        if hwnd.is_null() {
            return;
        }
        let dark = effective_is_dark(cfg.theme_mode);
        let cached_palette = Palette::for_mode(dark);
        apply_dwm_frame(hwnd, dark);
        let need_playback = initial_tab == SettingsTab::DevicesAndLimits || initial_tab == SettingsTab::Hotkeys;
        let need_capture = initial_tab == SettingsTab::DevicesAndLimits;
        let devices = if need_playback {
            audio::list_playback_devices().unwrap_or_default()
        } else {
            Vec::new()
        };
        let capture_devices = if need_capture {
            audio::list_capture_devices().unwrap_or_default()
        } else {
            Vec::new()
        };
        let startup_on = crate::config::is_launch_at_startup();
        let state = Box::new(SettingsState {
            hwnd,
            draft: cfg,
            launch_at_startup: startup_on,
            initial_launch_at_startup: startup_on,
            devices,
            capture_devices,
            dev_icon_previews: Vec::new(),
            cached_palette,
            last_dwm_dark: Some(dark),
            cached_hotkey_counts: HashMap::new(),
            hotkey_counts_dirty: true,
            gdi: SettingsGdiCache::empty(),
            tab: initial_tab,
            hotkey_failures,
            recording: None,
            focused_text: None,
            text_cursor: 0,
            text_sel_all: false,
            editing_step: None,
            step_scrub: None,
            hits: Vec::new(),
            hover_idx: None,
            pressed_idx: None,
            recalc_hover: false,
            tracking_mouse: false,
            scroll_y: 0,
            max_scroll: 0,
            scroll_drag: None,
            reset_confirm: false,
            app_pick_hint_until: 0,
            apply_feedback_until: 0,
            startup_err: None,
            on_save,
            on_close,
            on_preview_osd,
        });
        SETTINGS_DEFERRED_DESTROY.set(false);
        SETTINGS_PENDING_DPI_CLEAR.set(false);
        SETTINGS_HWND.set(hwnd);
        SETTINGS.with(|c| {
            if let Ok(mut g) = c.try_borrow_mut() {
                *g = Some(state);
            }
        });
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        InvalidateRect(hwnd, ptr::null(), 0);
    }
}

pub fn close_settings_if_open() {
    unsafe {
        let hwnd = SETTINGS_HWND.get();
        if !hwnd.is_null() && IsWindow(hwnd) != 0 {
            if settings_is_borrowed() {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            } else {
                DestroyWindow(hwnd);
            }
        }
    }
}

pub(crate) fn update_hotkey_failures_if_open(failures: Vec<String>) {
    unsafe {
        let hwnd_to_inval = with_settings_mut(|st| {
            if st.hotkey_failures != failures {
                st.hotkey_failures = failures;
                if IsWindow(st.hwnd) != 0 {
                    return Some(st.hwnd);
                }
            }
            None
        })
        .flatten();
        if let Some(hwnd) = hwnd_to_inval {
            InvalidateRect(hwnd, ptr::null(), 0);
        }
    }
}

fn bottom_bar_rects(w: i32, h: i32, s: f32, reset_confirm: bool) -> (Rect, Rect, Rect, Rect) {
    let sc = |v: i32| ((v as f32) * s).round() as i32;
    let reset_w = if reset_confirm { sc(150) } else { sc(110) };
    let top = h - sc(48);
    let bottom = h - sc(14);
    let reset_rc = Rect { left: sc(20), top, right: sc(20) + reset_w, bottom };
    let cancel_rc = Rect { left: w - sc(366), top, right: w - sc(258), bottom };
    let apply_rc = Rect { left: w - sc(248), top, right: w - sc(140), bottom };
    let save_rc = Rect { left: w - sc(130), top, right: w - sc(20), bottom };
    (reset_rc, cancel_rc, apply_rc, save_rc)
}

impl SettingsState {
    fn clear_dev_icon_previews(&mut self) {
        for c in self.dev_icon_previews.drain(..) {
            if !c.hicon.is_null() {
                unsafe { DestroyIcon(c.hicon) };
            }
        }
    }

    fn insert_dev_preview(
        &mut self,
        dev_id: String,
        spec: String,
        icon_path: String,
        size_px: i32,
        hicon: *mut c_void,
        now: u64,
    ) {
        if let Some(pos) = self.dev_icon_previews.iter().position(|c| {
            c.dev_id.eq_ignore_ascii_case(&dev_id)
                && c.spec == spec
                && c.icon_path == icon_path
                && c.size_px == size_px
        }) {
            self.dev_icon_previews[pos].last_used = now;
            if !hicon.is_null() && hicon != self.dev_icon_previews[pos].hicon {
                unsafe { DestroyIcon(hicon) };
            }
            return;
        }
        if self.dev_icon_previews.len() >= MAX_DEV_PREVIEW_CACHE {
            if let Some((min_idx, _)) = self
                .dev_icon_previews
                .iter()
                .enumerate()
                .min_by_key(|(_, c)| c.last_used)
            {
                let old = self.dev_icon_previews.swap_remove(min_idx);
                if !old.hicon.is_null() {
                    unsafe { DestroyIcon(old.hicon) };
                }
            }
        }
        self.dev_icon_previews.push(CachedDevPreview {
            dev_id,
            spec,
            icon_path,
            size_px,
            hicon,
            last_used: now,
        });
    }

    fn scale(&self) -> f32 {
        let dpi = unsafe { GetDpiForWindow(self.hwnd) };
        if dpi == 0 { 1.0 } else { (dpi as f32) / 96.0 }
    }

    fn get_slot_str(&self, slot: &HotkeySlot) -> &str {
        match slot {
            HotkeySlot::CycleDevices => &self.draft.cycle_devices_hotkey,
            HotkeySlot::OpenMixer => &self.draft.open_mixer_hotkey,
            HotkeySlot::VolumeUp => &self.draft.volume_up_hotkey,
            HotkeySlot::VolumeDown => &self.draft.volume_down_hotkey,
            HotkeySlot::DeviceMute => &self.draft.device_mute_hotkey,
            HotkeySlot::FgUp => &self.draft.fg_volume_up_hotkey,
            HotkeySlot::FgDown => &self.draft.fg_volume_down_hotkey,
            HotkeySlot::FgMute => &self.draft.fg_volume_mute_hotkey,
            HotkeySlot::AgcToggle => &self.draft.agc_toggle_hotkey,
            HotkeySlot::AppUp(i) => self.draft.app_hotkeys.get(*i).map(|h| h.primary_hotkey.as_str()).unwrap_or(""),
            HotkeySlot::AppDown(i) => self.draft.app_hotkeys.get(*i).map(|h| h.secondary_hotkey.as_str()).unwrap_or(""),
            HotkeySlot::AppMute(i) => self.draft.app_hotkeys.get(*i).map(|h| h.mute_hotkey.as_str()).unwrap_or(""),
            HotkeySlot::DevActivate(i) => self.draft.device_hotkeys.get(*i).map(|h| h.primary_hotkey.as_str()).unwrap_or(""),
            HotkeySlot::DevMute(i) => self.draft.device_hotkeys.get(*i).map(|h| h.secondary_hotkey.as_str()).unwrap_or(""),
            HotkeySlot::DevUp(i) => self.draft.device_hotkeys.get(*i).map(|h| h.vol_up_hotkey.as_str()).unwrap_or(""),
            HotkeySlot::DevDown(i) => self.draft.device_hotkeys.get(*i).map(|h| h.vol_down_hotkey.as_str()).unwrap_or(""),
        }
    }

    fn set_slot_str(&mut self, slot: HotkeySlot, val: String) {
        self.hotkey_counts_dirty = true;
        match slot {
            HotkeySlot::CycleDevices => self.draft.cycle_devices_hotkey = val,
            HotkeySlot::OpenMixer => self.draft.open_mixer_hotkey = val,
            HotkeySlot::VolumeUp => self.draft.volume_up_hotkey = val,
            HotkeySlot::VolumeDown => self.draft.volume_down_hotkey = val,
            HotkeySlot::DeviceMute => self.draft.device_mute_hotkey = val,
            HotkeySlot::FgUp => self.draft.fg_volume_up_hotkey = val,
            HotkeySlot::FgDown => self.draft.fg_volume_down_hotkey = val,
            HotkeySlot::FgMute => self.draft.fg_volume_mute_hotkey = val,
            HotkeySlot::AgcToggle => self.draft.agc_toggle_hotkey = val,
            HotkeySlot::AppUp(i) => {
                if let Some(h) = self.draft.app_hotkeys.get_mut(i) {
                    h.primary_hotkey = val;
                }
            }
            HotkeySlot::AppDown(i) => {
                if let Some(h) = self.draft.app_hotkeys.get_mut(i) {
                    h.secondary_hotkey = val;
                }
            }
            HotkeySlot::AppMute(i) => {
                if let Some(h) = self.draft.app_hotkeys.get_mut(i) {
                    h.mute_hotkey = val;
                }
            }
            HotkeySlot::DevActivate(i) => {
                if let Some(h) = self.draft.device_hotkeys.get_mut(i) {
                    h.primary_hotkey = val;
                }
            }
            HotkeySlot::DevMute(i) => {
                if let Some(h) = self.draft.device_hotkeys.get_mut(i) {
                    h.secondary_hotkey = val;
                }
            }
            HotkeySlot::DevUp(i) => {
                if let Some(h) = self.draft.device_hotkeys.get_mut(i) {
                    h.vol_up_hotkey = val;
                }
            }
            HotkeySlot::DevDown(i) => {
                if let Some(h) = self.draft.device_hotkeys.get_mut(i) {
                    h.vol_down_hotkey = val;
                }
            }
        }
    }

    fn commit_active_step(&mut self) {
        if let Some((sid, txt, _, _)) = self.editing_step.take() {
            let _ = commit_stepper_text(&mut self.draft, sid, &txt);
        }
    }

    fn handle_right_click(&mut self, x: i32, y: i32) -> (bool, Option<PostAction>) {
        let Some(hit) = self.hits.iter().find(|h| in_rect(h.rc, x, y)) else {
            if self.editing_step.is_some() {
                self.commit_active_step();
                return (true, None);
            }
            return (false, None);
        };
        let act = hit.action.clone();
        let same_step = matches!(&act, HitAction::EditStepper(sid) | HitAction::StepField(sid, _) if matches!(self.editing_step, Some((cur, _, _, _)) if cur == *sid));
        let mut repaint = false;
        if same_step {
            self.editing_step = None;
            repaint = true;
        } else if self.editing_step.is_some() {
            self.commit_active_step();
            repaint = true;
        }
        let def = AppConfig::default();
        let mut changed = false;
        let mut post = None;
        match act {
            HitAction::StepField(id, _) | HitAction::EditStepper(id) => {
                changed = reset_stepper_to_default(&mut self.draft, id);
            }
            HitAction::Toggle(id) => {
                match id {
                    ToggleId::LaunchAtStartup => {
                        changed = self.launch_at_startup;
                        self.launch_at_startup = false;
                    }
                    ToggleId::PopupEnabled => {
                        changed = self.draft.popup_enabled != def.popup_enabled;
                        self.draft.popup_enabled = def.popup_enabled;
                    }
                    ToggleId::AlwaysOnTop => {
                        changed = self.draft.always_on_top != def.always_on_top;
                        self.draft.always_on_top = def.always_on_top;
                    }
                    ToggleId::AutoSwitch => {
                        changed = self.draft.auto_switch_on_device_select != def.auto_switch_on_device_select;
                        self.draft.auto_switch_on_device_select = def.auto_switch_on_device_select;
                    }
                    ToggleId::DeviceAtBottom => {
                        changed = self.draft.device_view_at_bottom != def.device_view_at_bottom;
                        self.draft.device_view_at_bottom = def.device_view_at_bottom;
                    }
                    ToggleId::DeviceIconTray => {
                        changed = self.draft.display_device_icon_at_tray != def.display_device_icon_at_tray;
                        self.draft.display_device_icon_at_tray = def.display_device_icon_at_tray;
                    }
                    ToggleId::RememberPos => {
                        changed = self.draft.remember_last_position != def.remember_last_position;
                        self.draft.remember_last_position = def.remember_last_position;
                    }
                    ToggleId::OsdEnabled => {
                        changed = self.draft.osd_enabled != def.osd_enabled;
                        self.draft.osd_enabled = def.osd_enabled;
                    }
                    ToggleId::OsdReactAll => {
                        changed = self.draft.osd_react_all != def.osd_react_all;
                        self.draft.osd_react_all = def.osd_react_all;
                    }
                    ToggleId::VolumeLimitOn => {
                        changed = self.draft.volume_limit_enabled != def.volume_limit_enabled;
                        self.draft.volume_limit_enabled = def.volume_limit_enabled;
                    }
                    ToggleId::SyncAppVolume => {
                        changed = self.draft.sync_app_volume != def.sync_app_volume;
                        self.draft.sync_app_volume = def.sync_app_volume;
                    }
                    ToggleId::PreventBalance => {
                        changed = self.draft.prevent_balance_reset != def.prevent_balance_reset;
                        self.draft.prevent_balance_reset = def.prevent_balance_reset;
                    }
                    ToggleId::SyncMicExternal => {
                        changed = self.draft.sync_mic_on_external_switch != def.sync_mic_on_external_switch;
                        self.draft.sync_mic_on_external_switch = def.sync_mic_on_external_switch;
                    }
                }
            }
            HitAction::CycleEnum(id) => match id {
                EnumId::ThemeMode => {
                    if self.draft.theme_mode != def.theme_mode {
                        self.draft.theme_mode = def.theme_mode;
                        let dark_now = effective_is_dark(self.draft.theme_mode);
                        self.cached_palette = Palette::for_mode(dark_now);
                        changed = true;
                        post = Some(PostAction::ApplyThemeFrame(dark_now));
                    }
                }
                EnumId::Language => {
                    if self.draft.language != def.language {
                        self.draft.language = def.language;
                        let title = if self.draft.language == AppLang::En {
                            "volumey-rs Settings"
                        } else {
                            "volumey-rs - Настройки"
                        };
                        changed = true;
                        post = Some(PostAction::SetTitle(title));
                    }
                }
                EnumId::OsdPosition => {
                    if self.draft.osd_position != def.osd_position {
                        self.draft.osd_position = def.osd_position;
                        changed = true;
                    }
                }
            },
            HitAction::CaptureHotkey(slot) | HitAction::ClearHotkey(slot) => {
                if self.recording.as_ref() == Some(&slot) {
                    self.recording = None;
                    repaint = true;
                }
                if !self.get_slot_str(&slot).is_empty() {
                    self.set_slot_str(slot, String::new());
                    changed = true;
                }
            }
            HitAction::FocusText(field) => {
                if self.focused_text.as_ref() == Some(&field) {
                    self.focused_text = None;
                    self.text_sel_all = false;
                    repaint = true;
                }
                let target = match field {
                    TextField::SystemSoundsName => &mut self.draft.system_sounds_name,
                    TextField::MusicAppName => &mut self.draft.music_app_name,
                };
                if !target.is_empty() {
                    target.clear();
                    changed = true;
                }
            }
            HitAction::PickDeviceIcon(i) => {
                if let Some(dev) = self.devices.get(i) {
                    let dev_id = dev.id.clone();
                    if !self.draft.get_device_icon_spec(&dev_id).eq_ignore_ascii_case("auto") {
                        self.draft.set_device_icon_spec(&dev_id, "auto".to_string());
                        self.clear_dev_icon_previews();
                        changed = true;
                    }
                }
            }
            HitAction::PickDeviceMic { output_id, .. } => {
                if self.draft.get_device_mic(&output_id).is_some() {
                    self.draft.set_device_mic(&output_id, String::new(), String::new(), String::new());
                    changed = true;
                }
            }
            HitAction::ResetWindowHeightAuto => {
                if self.draft.window_height.is_some() {
                    self.draft.window_height = None;
                    changed = true;
                }
            }
            _ => {}
        }
        if changed {
            self.apply_feedback_until = 0;
            repaint = true;
        }
        (repaint, post)
    }

    fn ensure_hotkey_counts(&mut self) {
        if !self.hotkey_counts_dirty {
            return;
        }
        self.cached_hotkey_counts.clear();
        let add = |counts: &mut HashMap<(u32, u32), usize>, s: &str| {
            if let Ok(Some(hk)) = crate::config::parse_hotkey(s) {
                *counts.entry((hk.modifiers, hk.vk)).or_insert(0) += 1;
            }
        };
        add(&mut self.cached_hotkey_counts, &self.draft.cycle_devices_hotkey);
        add(&mut self.cached_hotkey_counts, &self.draft.open_mixer_hotkey);
        add(&mut self.cached_hotkey_counts, &self.draft.volume_up_hotkey);
        add(&mut self.cached_hotkey_counts, &self.draft.volume_down_hotkey);
        add(&mut self.cached_hotkey_counts, &self.draft.device_mute_hotkey);
        add(&mut self.cached_hotkey_counts, &self.draft.fg_volume_up_hotkey);
        add(&mut self.cached_hotkey_counts, &self.draft.fg_volume_down_hotkey);
        add(&mut self.cached_hotkey_counts, &self.draft.fg_volume_mute_hotkey);
        add(&mut self.cached_hotkey_counts, &self.draft.agc_toggle_hotkey);
        for h in &self.draft.app_hotkeys {
            add(&mut self.cached_hotkey_counts, &h.primary_hotkey);
            add(&mut self.cached_hotkey_counts, &h.secondary_hotkey);
            add(&mut self.cached_hotkey_counts, &h.mute_hotkey);
        }
        for h in &self.draft.device_hotkeys {
            add(&mut self.cached_hotkey_counts, &h.primary_hotkey);
            add(&mut self.cached_hotkey_counts, &h.secondary_hotkey);
            add(&mut self.cached_hotkey_counts, &h.vol_up_hotkey);
            add(&mut self.cached_hotkey_counts, &h.vol_down_hotkey);
        }
        self.hotkey_counts_dirty = false;
    }

    fn is_hotkey_dup(counts: &HashMap<(u32, u32), usize>, raw: &str) -> bool {
        if let Ok(Some(hk)) = crate::config::parse_hotkey(raw) {
            counts.get(&(hk.modifiers, hk.vk)).copied().unwrap_or(0) >= 2
        } else {
            false
        }
    }

    fn handle_action(&mut self, act: HitAction) -> Option<PostAction> {
        let same_step = matches!(&act, HitAction::EditStepper(sid) if matches!(self.editing_step, Some((cur, _, _, _)) if cur == *sid));
        if self.editing_step.is_some() && !same_step {
            self.commit_active_step();
        }
        if !matches!(act, HitAction::ResetDefaults) {
            self.reset_confirm = false;
        }
        if !matches!(act, HitAction::Apply | HitAction::Tab(_) | HitAction::ScrollBar { .. } | HitAction::PreviewOsd) {
            self.apply_feedback_until = 0;
        }
        match act {
            HitAction::Tab(t) => {
                self.tab = t;
                self.scroll_y = 0;
                self.recording = None;
                self.focused_text = None;
                self.text_sel_all = false;
                if t == SettingsTab::DevicesAndLimits || t == SettingsTab::Hotkeys {
                    return Some(PostAction::LoadTabDevices(t));
                }
            }
            HitAction::Toggle(id) => match id {
                ToggleId::LaunchAtStartup => self.launch_at_startup = !self.launch_at_startup,
                ToggleId::PopupEnabled => self.draft.popup_enabled = !self.draft.popup_enabled,
                ToggleId::AlwaysOnTop => self.draft.always_on_top = !self.draft.always_on_top,
                ToggleId::AutoSwitch => self.draft.auto_switch_on_device_select = !self.draft.auto_switch_on_device_select,
                ToggleId::DeviceAtBottom => self.draft.device_view_at_bottom = !self.draft.device_view_at_bottom,
                ToggleId::DeviceIconTray => self.draft.display_device_icon_at_tray = !self.draft.display_device_icon_at_tray,
                ToggleId::RememberPos => self.draft.remember_last_position = !self.draft.remember_last_position,
                ToggleId::OsdEnabled => self.draft.osd_enabled = !self.draft.osd_enabled,
                ToggleId::OsdReactAll => self.draft.osd_react_all = !self.draft.osd_react_all,
                ToggleId::VolumeLimitOn => self.draft.volume_limit_enabled = !self.draft.volume_limit_enabled,
                ToggleId::SyncAppVolume => self.draft.sync_app_volume = !self.draft.sync_app_volume,
                ToggleId::PreventBalance => self.draft.prevent_balance_reset = !self.draft.prevent_balance_reset,
                ToggleId::SyncMicExternal => {
                    self.draft.sync_mic_on_external_switch = !self.draft.sync_mic_on_external_switch
                }
            },
            HitAction::EditStepper(id) => {
                self.recording = None;
                self.focused_text = None;
                if same_step {
                    if let Some((_, ref txt, ref mut cur, ref mut sel_all)) = self.editing_step {
                        *sel_all = false;
                        *cur = txt.chars().count();
                    }
                } else {
                    let txt = stepper_raw_text(&self.draft, id);
                    let cur = txt.chars().count();
                    self.editing_step = Some((id, txt, cur, true));
                }
            }
            HitAction::StepField(id, delta) => match id {
                StepId::VolumeStep => self.draft.volume_step = (self.draft.volume_step as i32 + delta).clamp(MIN_VOLUME_STEP as i32, MAX_VOLUME_STEP as i32) as u32,
                StepId::WindowWidth => self.draft.window_width = (self.draft.window_width + delta * 16).clamp(MIN_WIN_WIDTH, MAX_WIN_WIDTH),
                StepId::ScreenIndex => self.draft.selected_screen_index = (self.draft.selected_screen_index as i32 + delta).clamp(0, MAX_SCREEN_INDEX as i32) as usize,
                StepId::OsdVIndent => self.draft.osd_vertical_indent = (self.draft.osd_vertical_indent + delta * 4).clamp(0, MAX_OSD_INDENT),
                StepId::OsdHIndent => self.draft.osd_horizontal_indent = (self.draft.osd_horizontal_indent + delta * 4).clamp(0, MAX_OSD_INDENT),
                StepId::OsdSec => self.draft.osd_display_sec = (self.draft.osd_display_sec as i32 + delta).clamp(MIN_OSD_SEC as i32, MAX_OSD_SEC as i32) as u32,
                StepId::VolumeLimit => self.draft.volume_limit = (self.draft.volume_limit as i32 + delta * 5).clamp(MIN_VOLUME_LIMIT as i32, MAX_VOLUME_LIMIT as i32) as u32,
                StepId::AgcTargetDb => self.draft.agc_target_db = (self.draft.agc_target_db + delta).clamp(MIN_AGC_DB, MAX_AGC_DB),
                StepId::AgcMaxBoostDb => self.draft.agc_max_boost_db = (self.draft.agc_max_boost_db as i32 + delta).clamp(MIN_AGC_GAIN_DB as i32, MAX_AGC_GAIN_DB as i32) as u32,
                StepId::AgcMaxCutDb => self.draft.agc_max_cut_db = (self.draft.agc_max_cut_db as i32 + delta).clamp(MIN_AGC_GAIN_DB as i32, MAX_AGC_CUT_DB as i32) as u32,
                StepId::AgcAttackMs => self.draft.agc_attack_ms = (self.draft.agc_attack_ms as i32 + delta * 10).clamp(MIN_AGC_TIME_MS as i32, MAX_AGC_TIME_MS as i32) as u32,
                StepId::AgcReleaseMs => self.draft.agc_release_ms = (self.draft.agc_release_ms as i32 + delta * 50).clamp(MIN_AGC_TIME_MS as i32, MAX_AGC_TIME_MS as i32) as u32,
                StepId::AgcGateDb => self.draft.agc_gate_db = (self.draft.agc_gate_db + delta * 2).clamp(MIN_AGC_DB, MAX_AGC_DB),
                StepId::AgcHoldMs => self.draft.agc_hold_ms = (self.draft.agc_hold_ms as i32 + delta * 50).clamp(MIN_AGC_HOLD_MS as i32, MAX_AGC_HOLD_MS as i32) as u32,
                StepId::AgcReturnMs => self.draft.agc_return_ms = (self.draft.agc_return_ms as i32 + delta * 100).clamp(MIN_AGC_TIME_MS as i32, MAX_AGC_TIME_MS as i32) as u32,
            },
            HitAction::CycleEnum(id) => match id {
                EnumId::ThemeMode => {
                    self.draft.theme_mode = match self.draft.theme_mode {
                        ThemeMode::Auto => ThemeMode::Light,
                        ThemeMode::Light => ThemeMode::Dark,
                        ThemeMode::Dark => ThemeMode::Auto,
                    };
                    let dark_now = effective_is_dark(self.draft.theme_mode);
                    self.cached_palette = Palette::for_mode(dark_now);
                    unsafe { InvalidateRect(self.hwnd, ptr::null(), 0) };
                    return Some(PostAction::ApplyThemeFrame(dark_now));
                }
                EnumId::Language => {
                    self.draft.language = match self.draft.language {
                        AppLang::Ru => AppLang::En,
                        AppLang::En => AppLang::Ru,
                    };
                    let title = if self.draft.language == AppLang::En {
                        "volumey-rs Settings"
                    } else {
                        "volumey-rs - Настройки"
                    };
                    unsafe { InvalidateRect(self.hwnd, ptr::null(), 0) };
                    return Some(PostAction::SetTitle(title));
                }
                EnumId::OsdPosition => {
                    self.draft.osd_position = match self.draft.osd_position {
                        OsdPosition::BottomRight => OsdPosition::BottomLeft,
                        OsdPosition::BottomLeft => OsdPosition::TopRight,
                        OsdPosition::TopRight => OsdPosition::TopLeft,
                        OsdPosition::TopLeft => OsdPosition::BottomRight,
                    };
                }
            },
            HitAction::CaptureHotkey(slot) => {
                self.focused_text = None;
                self.recording = Some(slot);
            }
            HitAction::ClearHotkey(slot) => {
                self.recording = None;
                self.set_slot_str(slot, String::new());
            }
            HitAction::FocusText(tf) => {
                self.recording = None;
                let cur_len = match tf {
                    TextField::SystemSoundsName => self.draft.system_sounds_name.chars().count(),
                    TextField::MusicAppName => self.draft.music_app_name.chars().count(),
                };
                self.focused_text = Some(tf);
                self.text_cursor = cur_len;
                self.text_sel_all = false;
            }
            HitAction::ResetWindowHeightAuto => {
                self.draft.window_height = None;
            }
            HitAction::ToggleCycleDevice(idx) => {
                if let Some(dev) = self.devices.get(idx) {
                    if let Some(pos) = self.draft.cycle_devices.iter().position(|e| e.id.eq_ignore_ascii_case(&dev.id)) {
                        self.draft.cycle_devices.remove(pos);
                    } else {
                        self.draft.cycle_devices.push(CycleDeviceEntry {
                            id: dev.id.clone(),
                            name: dev.name.clone(),
                        });
                    }
                }
            }
            HitAction::RemoveCycleDevice(pos) => {
                if pos < self.draft.cycle_devices.len() {
                    self.draft.cycle_devices.remove(pos);
                }
            }
            HitAction::MoveCycleDevice(pos, delta) => {
                let len = self.draft.cycle_devices.len() as i32;
                let dst = pos as i32 + delta;
                if pos < self.draft.cycle_devices.len() && dst >= 0 && dst < len {
                    self.draft.cycle_devices.swap(pos, dst as usize);
                }
            }
            HitAction::ScrollBar { .. } => {}
            HitAction::PreviewOsd => {
                let snap = self.draft.clone();
                return Some(PostAction::PreviewOsd(self.on_preview_osd, snap));
            }
            HitAction::ResetDefaults => {
                if !self.reset_confirm {
                    self.reset_confirm = true;
                } else {
                    self.reset_confirm = false;
                    self.draft = AppConfig::default();
                    let dark_now = effective_is_dark(self.draft.theme_mode);
                    self.cached_palette = Palette::for_mode(dark_now);
                    self.hotkey_counts_dirty = true;
                    self.clear_dev_icon_previews();
                    self.recording = None;
                    self.focused_text = None;
                    self.text_sel_all = false;
                    self.startup_err = None;
                    let title = if self.draft.language == AppLang::En {
                        "volumey-rs Settings"
                    } else {
                        "volumey-rs - Настройки"
                    };
                    unsafe { InvalidateRect(self.hwnd, ptr::null(), 0) };
                    return Some(PostAction::ApplyThemeAndTitle(dark_now, title));
                }
            }
            HitAction::AddRunningAppHotkey => {
                return Some(PostAction::PickAppToAdd);
            }
            HitAction::RemoveAppHotkey(i) => {
                if i < self.draft.app_hotkeys.len() {
                    self.draft.app_hotkeys.remove(i);
                    self.hotkey_counts_dirty = true;
                    self.recording = None;
                }
            }
            HitAction::AddDeviceHotkeyPicker => {
                return Some(PostAction::PickDeviceToAdd);
            }
            HitAction::RemoveDeviceHotkey(i) => {
                if i < self.draft.device_hotkeys.len() {
                    self.draft.device_hotkeys.remove(i);
                    self.hotkey_counts_dirty = true;
                    self.recording = None;
                }
            }
            HitAction::PickDeviceIcon(i) => {
                return Some(PostAction::PickDeviceIcon(i));
            }
            HitAction::PickDeviceMic {
                output_id,
                output_name,
            } => {
                return Some(PostAction::PickDeviceMic {
                    output_id,
                    output_name,
                });
            }
            HitAction::SaveAndApply | HitAction::Apply => {
                let close = matches!(act, HitAction::SaveAndApply);
                if self.launch_at_startup != self.initial_launch_at_startup {
                    if let Err(e) = crate::config::set_launch_at_startup(self.launch_at_startup) {
                        crate::config::append_log(&format!("[WARN] set_launch_at_startup: {e}"));
                        self.startup_err = Some(e);
                        self.apply_feedback_until = 0;
                        self.tab = SettingsTab::General;
                        self.scroll_y = 0;
                        self.recalc_hover = true;
                        unsafe { InvalidateRect(self.hwnd, ptr::null(), 0) };
                        return Some(PostAction::SaveAndStay(self.on_save, self.draft.clone()));
                    }
                    self.initial_launch_at_startup = self.launch_at_startup;
                    self.startup_err = None;
                }
                return if close {
                    Some(PostAction::SaveAndClose(self.on_save, self.draft.clone()))
                } else {
                    Some(PostAction::SaveAndStay(self.on_save, self.draft.clone()))
                };
            }
            HitAction::Cancel => {
                return Some(PostAction::CloseOnly);
            }
        }
        unsafe { InvalidateRect(self.hwnd, ptr::null(), 0) };
        None
    }

    fn draw_text(hdc: *mut c_void, text: &str, mut rc: Rect, col: u32, fmt: u32) {
        unsafe {
            SetTextColor(hdc, col);
            let w = wide(text);
            DrawTextW(hdc, w.as_ptr(), (w.len() as i32) - 1, &mut rc, fmt | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
        }
    }

    fn draw_mdl2(hdc: *mut c_void, font_mdl2: *mut c_void, prev_font: *mut c_void, glyph: u16, mut rc: Rect, col: u32) {
        unsafe {
            SelectObject(hdc, font_mdl2);
            SetTextColor(hdc, col);
            let buf = [glyph];
            DrawTextW(hdc, buf.as_ptr(), 1, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            SelectObject(hdc, prev_font);
        }
    }

    fn paint(&mut self) {
        let mut ps: PaintStruct = unsafe { std::mem::zeroed() };
        let screen_dc = unsafe { BeginPaint(self.hwnd, &mut ps) };
        let mut cr = Rect::default();
        unsafe { GetClientRect(self.hwnd, &mut cr) };
        let w = (cr.right - cr.left).max(1);
        let h = (cr.bottom - cr.top).max(1);

        let pal = self.cached_palette;
        let dpi = unsafe { GetDpiForWindow(self.hwnd) };
        let s = if dpi == 0 { 1.0 } else { (dpi as f32) / 96.0 };
        let sc = |v: i32| ((v as f32) * s).round() as i32;

        self.gdi.ensure_fonts(dpi, s);
        let mem_dc = self.gdi.ensure_buf(screen_dc, w, h);
        let f_title = self.gdi.f_title;
        let f_body = self.gdi.f_body;
        let f_bold = self.gdi.f_bold;
        let f_mdl2 = self.gdi.f_mdl2_sm;
        if self.tab == SettingsTab::Hotkeys {
            self.ensure_hotkey_counts();
        }
        let dup_counts = &self.cached_hotkey_counts;
        let now_tick = unsafe { GetTickCount64() };
        let show_app_hint = now_tick < self.app_pick_hint_until;
        let app_limit_hit = self.draft.app_hotkeys.len() >= crate::ui::MAX_APP_HOTKEYS;
        let show_apply_ok = now_tick < self.apply_feedback_until;
        let ico_sz = sc(18).max(16);
        let profile_rows = if self.tab == SettingsTab::DevicesAndLimits {
            let rows = build_device_profile_rows(&self.devices, &self.draft.device_mics);
            for prow in &rows {
                if let Some(idx) = prow.active_dev_idx {
                    let d = &self.devices[idx];
                    let spec = self.draft.get_device_icon_spec(&d.id);
                    if let Some(c) = self.dev_icon_previews.iter_mut().find(|c| {
                        c.dev_id.eq_ignore_ascii_case(&d.id)
                            && c.spec == spec
                            && c.icon_path == d.icon_path
                            && c.size_px == ico_sz
                    }) {
                        c.last_used = now_tick;
                    }
                }
            }
            rows
        } else {
            Vec::new()
        };

        unsafe {
            SetBkMode(mem_dc, TRANSPARENT_BK);
            let f_old = SelectObject(mem_dc, f_body);

            self.hits.clear();
            let gp = GpCanvas::from_hdc(mem_dc);
            if let Some(ref g) = gp {
                g.fill_rect(0.0, 0.0, w as f32, h as f32, pal.bg.argb(255));
            } else {
                crate::gdiplus::fill_rect_opaque(mem_dc, 0, 0, w, h, pal.bg.argb(255));
            }

            let is_en_local = self.draft.language == AppLang::En;
            let tr = |ru: &'static str, en: &'static str| if is_en_local { en } else { ru };
            // Header + Tabs
            SelectObject(mem_dc, f_title);
            Self::draw_text(
                mem_dc,
                tr("Настройки volumey-rs", "volumey-rs Settings"),
                Rect { left: sc(20), top: sc(14), right: w - sc(20), bottom: sc(42) },
                pal.text.colorref(),
                DT_LEFT,
            );
            SelectObject(mem_dc, f_bold);
            let tabs = [
                (SettingsTab::General, tr("Основные", "General")),
                (SettingsTab::Hotkeys, tr("Хоткеи", "Hotkeys")),
                (SettingsTab::Osd, tr("OSD", "OSD")),
                (SettingsTab::DevicesAndLimits, tr("Устройства и лимиты", "Devices & Limits")),
            ];
            let hover_idx = self.hover_idx;
            let pressed_idx = self.pressed_idx;
            let mut tx = sc(20);
            for (tab, label) in tabs {
                let tw = if tab == SettingsTab::DevicesAndLimits { sc(168) } else { sc(106) };
                let trc = Rect { left: tx, top: sc(50), right: tx + tw, bottom: sc(82) };
                let active = self.tab == tab;
                let t_idx = self.hits.len();
                let is_hov = hover_idx == Some(t_idx);
                let is_prs = pressed_idx == Some(t_idx);
                let bg = if active {
                    if is_hov { pal.accent_hover.argb(255) } else { pal.accent.argb(255) }
                } else if is_prs {
                    pal.header_btn_pressed.argb(255)
                } else if is_hov {
                    pal.header_btn_hover.argb(255)
                } else {
                    pal.header_btn_bg.argb(255)
                };
                let fg = if active { pal.text_on_accent.colorref() } else { pal.text.colorref() };
                if let Some(ref g) = gp {
                    g.fill_round_rect(trc.left as f32, trc.top as f32, tw as f32, sc(32) as f32, sc(6) as f32, bg);
                    if !active {
                        let bc = if is_prs {
                            pal.accent.argb(255)
                        } else if is_hov {
                            pal.border_hover.argb(255)
                        } else {
                            pal.border.argb(255)
                        };
                        g.stroke_round_rect(trc.left as f32, trc.top as f32, tw as f32, sc(32) as f32, sc(6) as f32, if is_hov || is_prs { 1.2 } else { 1.0 }, bc);
                    }
                }
                Self::draw_text(mem_dc, label, trc, fg, DT_CENTER);
                self.hits.push(Hit { rc: trc, action: HitAction::Tab(tab) });
                tx += tw + sc(8);
            }

            // Content card + pre-computed scroll range
            let card_rc = Rect { left: sc(20), top: sc(96), right: w - sc(20), bottom: h - sc(64) };
            let row_h = sc(34);
            let view_h = (card_rc.bottom - card_rc.top - sc(18)).max(row_h);
            let unchecked_devs = self
                .devices
                .iter()
                .filter(|d| !self.draft.cycle_devices.iter().any(|e| e.id.eq_ignore_ascii_case(&d.id)))
                .count();
            let content_h = match self.tab {
                SettingsTab::General => 14 * row_h + if self.startup_err.is_some() { row_h } else { 0 } + sc(14),
                SettingsTab::Hotkeys => {
                    let banner = if !self.hotkey_failures.is_empty() { row_h + sc(8) } else { 0 };
                    let hint = if show_app_hint { row_h } else { 0 };
                    let lim_warn = if app_limit_hit { row_h } else { 0 };
                    banner + 9 * row_h + sc(6) + row_h + (self.draft.app_hotkeys.len() as i32) * row_h + hint + lim_warn + sc(6) + row_h + (self.draft.device_hotkeys.len() as i32) * 2 * row_h + sc(14)
                }
                SettingsTab::Osd => 7 * row_h + sc(22),
                SettingsTab::DevicesAndLimits => {
                    let mic_row_h = sc(30);
                    let profile_block_h = if profile_rows.is_empty() {
                        row_h
                    } else {
                        (profile_rows.len() as i32) * (row_h + mic_row_h + sc(4))
                    };
                    13 * row_h
                        + sc(8)
                        + row_h
                        + (self.draft.cycle_devices.len() as i32) * row_h
                        + (unchecked_devs as i32) * row_h
                        + (if self.devices.is_empty() && self.draft.cycle_devices.is_empty() { row_h } else { 0 })
                        + sc(8)
                        + row_h
                        + sc(6)
                        + row_h
                        + profile_block_h
                        + sc(16)
                }
            };
            self.max_scroll = (content_h - view_h).max(0);
            self.scroll_y = self.scroll_y.clamp(0, self.max_scroll);

            if let Some(ref g) = gp {
                g.fill_round_rect(
                    card_rc.left as f32,
                    card_rc.top as f32,
                    (card_rc.right - card_rc.left) as f32,
                    (card_rc.bottom - card_rc.top) as f32,
                    sc(8) as f32,
                    pal.card.argb(255),
                );
                g.stroke_round_rect(
                    card_rc.left as f32,
                    card_rc.top as f32,
                    (card_rc.right - card_rc.left) as f32,
                    (card_rc.bottom - card_rc.top) as f32,
                    sc(8) as f32,
                    1.0,
                    pal.border.argb(255),
                );
            }

            SelectObject(mem_dc, f_body);
            let lx = card_rc.left + sc(16);
            let rx = card_rc.right - sc(16) - if self.max_scroll > 0 { sc(10) } else { 0 };
            let mut y = card_rc.top + sc(12) - self.scroll_y;
            let saved_clip = SaveDC(mem_dc);
            let clip_l = card_rc.left + 1;
            let clip_t = card_rc.top + 1;
            let clip_r = card_rc.right - 1;
            let clip_b = card_rc.bottom - 1;
            IntersectClipRect(mem_dc, clip_l, clip_t, clip_r, clip_b);
            if let Some(ref g) = gp {
                g.set_clip_rect(clip_l, clip_t, clip_r - clip_l, clip_b - clip_t);
            }

            let push_clipped = |hits: &mut Vec<Hit>, rc: Rect, action: HitAction| -> Option<usize> {
                intersect_rect(rc, card_rc).map(|cr_hit| {
                    let idx = hits.len();
                    hits.push(Hit { rc: cr_hit, action });
                    idx
                })
            };

            let row_vis = |yy: i32| yy + row_h > card_rc.top && yy < card_rc.bottom;

            let draw_toggle = |hits: &mut Vec<Hit>, y: i32, label: &str, val: bool, id: ToggleId| {
                if row_vis(y) {
                    let sw_w = sc(44);
                    let sw_h = sc(22);
                    let sx = rx - sw_w;
                    let sy = y + (row_h - sw_h) / 2;
                    let trc = Rect { left: lx - sc(6), top: y, right: rx + sc(2), bottom: y + row_h };
                    let h_idx = push_clipped(hits, trc, HitAction::Toggle(id));
                    let is_hov = h_idx.is_some() && hover_idx == h_idx;
                    let is_prs = h_idx.is_some() && pressed_idx == h_idx;
                    if (is_hov || is_prs) && gp.is_some() {
                        let g = gp.as_ref().unwrap();
                        let hbg = if is_prs { pal.header_btn_pressed.argb(255) } else { pal.card_hover.argb(255) };
                        let hbc = if is_prs { pal.accent.argb(255) } else { pal.border_hover.argb(255) };
                        g.fill_round_rect(trc.left as f32, (y + sc(2)) as f32, (trc.right - trc.left) as f32, (row_h - sc(4)) as f32, sc(6) as f32, hbg);
                        g.stroke_round_rect(trc.left as f32, (y + sc(2)) as f32, (trc.right - trc.left) as f32, (row_h - sc(4)) as f32, sc(6) as f32, 1.0, hbc);
                    }
                    Self::draw_text(mem_dc, label, Rect { left: lx, top: y, right: rx - sc(64), bottom: y + row_h }, pal.text.colorref(), DT_LEFT | DT_END_ELLIPSIS);
                    if let Some(ref g) = gp {
                        let bg = if val {
                            if is_hov { pal.accent_hover.argb(255) } else { pal.accent.argb(255) }
                        } else if is_hov {
                            pal.header_btn_hover.argb(255)
                        } else {
                            pal.track.argb(255)
                        };
                        g.fill_round_rect(sx as f32, sy as f32, sw_w as f32, sw_h as f32, (sw_h / 2) as f32, bg);
                        if !val && is_hov {
                            g.stroke_round_rect(sx as f32, sy as f32, sw_w as f32, sw_h as f32, (sw_h / 2) as f32, 1.1, pal.border_hover.argb(255));
                        }
                        let kcx = if val { (sx + sw_w - sc(11)) as f32 } else { (sx + sc(11)) as f32 };
                        let kcy = (sy + sw_h / 2) as f32;
                        g.fill_circle(kcx, kcy, if is_hov { sc(9) as f32 } else { sc(8) as f32 }, pal.thumb_ring.argb(255));
                    }
                }
            };

            let active_scrub_id = self.step_scrub.as_ref().filter(|ss| ss.moved).map(|ss| ss.id);
            let draw_stepper = |hits: &mut Vec<Hit>, y: i32, label: &str, val_str: &str, id: StepId, editing_step: Option<&(StepId, String, usize, bool)>| {
                if row_vis(y) {
                    Self::draw_text(mem_dc, label, Rect { left: lx, top: y, right: rx - sc(144), bottom: y + row_h }, pal.text.colorref(), DT_LEFT | DT_END_ELLIPSIS);
                    let b_minus = Rect { left: rx - sc(136), top: y + sc(4), right: rx - sc(108), bottom: y + row_h - sc(4) };
                    let b_val = Rect { left: rx - sc(104), top: y + sc(4), right: rx - sc(32), bottom: y + row_h - sc(4) };
                    let b_plus = Rect { left: rx - sc(28), top: y + sc(4), right: rx, bottom: y + row_h - sc(4) };
                    let m_idx = push_clipped(hits, b_minus, HitAction::StepField(id, -1));
                    let v_idx = push_clipped(hits, b_val, HitAction::EditStepper(id));
                    let p_idx = push_clipped(hits, b_plus, HitAction::StepField(id, 1));
                    let active_edit = editing_step.filter(|(eid, _, _, _)| *eid == id);
                    let v_scrub = active_scrub_id == Some(id);
                    let v_hov = v_idx.is_some() && hover_idx == v_idx;
                    if let Some(ref g) = gp {
                        for (rc_b, idx_b) in [(b_minus, m_idx), (b_plus, p_idx)] {
                            let hov = idx_b.is_some() && hover_idx == idx_b;
                            let prs = idx_b.is_some() && pressed_idx == idx_b;
                            let bg = if prs { pal.header_btn_pressed.argb(255) } else if hov { pal.header_btn_hover.argb(255) } else { pal.header_btn_bg.argb(255) };
                            let bc = if prs { pal.accent.argb(255) } else if hov { pal.border_hover.argb(255) } else { pal.border.argb(255) };
                            g.fill_round_rect(rc_b.left as f32, rc_b.top as f32, (rc_b.right - rc_b.left) as f32, (rc_b.bottom - rc_b.top) as f32, sc(5) as f32, bg);
                            g.stroke_round_rect(rc_b.left as f32, rc_b.top as f32, (rc_b.right - rc_b.left) as f32, (rc_b.bottom - rc_b.top) as f32, sc(5) as f32, if hov || prs { 1.2 } else { 1.0 }, bc);
                        }
                        if let Some((_, _, _, sel_all)) = active_edit {
                            g.fill_round_rect(b_val.left as f32, b_val.top as f32, (b_val.right - b_val.left) as f32, (b_val.bottom - b_val.top) as f32, sc(5) as f32, pal.bg.argb(255));
                            if *sel_all {
                                g.fill_round_rect((b_val.left + 2) as f32, (b_val.top + 2) as f32, (b_val.right - b_val.left - 4) as f32, (b_val.bottom - b_val.top - 4) as f32, sc(4) as f32, pal.accent_soft.argb(255));
                            }
                            g.stroke_round_rect(b_val.left as f32, b_val.top as f32, (b_val.right - b_val.left) as f32, (b_val.bottom - b_val.top) as f32, sc(5) as f32, 1.3, pal.accent.argb(255));
                        } else if v_scrub {
                            g.fill_round_rect(b_val.left as f32, b_val.top as f32, (b_val.right - b_val.left) as f32, (b_val.bottom - b_val.top) as f32, sc(5) as f32, pal.accent_soft.argb(255));
                            g.stroke_round_rect(b_val.left as f32, b_val.top as f32, (b_val.right - b_val.left) as f32, (b_val.bottom - b_val.top) as f32, sc(5) as f32, 1.3, pal.accent.argb(255));
                        } else if v_hov {
                            g.fill_round_rect(b_val.left as f32, b_val.top as f32, (b_val.right - b_val.left) as f32, (b_val.bottom - b_val.top) as f32, sc(5) as f32, pal.header_btn_hover.argb(220));
                            g.stroke_round_rect(b_val.left as f32, b_val.top as f32, (b_val.right - b_val.left) as f32, (b_val.bottom - b_val.top) as f32, sc(5) as f32, 1.1, pal.border_hover.argb(255));
                        } else {
                            g.fill_round_rect(b_val.left as f32, b_val.top as f32, (b_val.right - b_val.left) as f32, (b_val.bottom - b_val.top) as f32, sc(5) as f32, pal.header_btn_bg.argb(120));
                            g.stroke_round_rect(b_val.left as f32, b_val.top as f32, (b_val.right - b_val.left) as f32, (b_val.bottom - b_val.top) as f32, sc(5) as f32, 0.9, pal.border.argb(150));
                        }
                    }
                    Self::draw_text(mem_dc, "-", b_minus, pal.text.colorref(), DT_CENTER);
                    Self::draw_text(mem_dc, "+", b_plus, pal.text.colorref(), DT_CENTER);
                    let disp = active_edit.map(|(_, txt, _, _)| txt.as_str()).unwrap_or(val_str);
                    Self::draw_text(mem_dc, disp, b_val, pal.text.colorref(), DT_CENTER | DT_END_ELLIPSIS);
                    if let Some((_, txt, cur, false)) = active_edit {
                        if let Some(ref g) = gp {
                            let full_w = measure_text_width(mem_dc, txt);
                            let pref_w = measure_text_width(mem_dc, &txt[..byte_idx_at(txt, *cur)]);
                            let start_x = b_val.left + ((b_val.right - b_val.left - full_w).max(0) / 2);
                            let cx = (start_x + pref_w).clamp(b_val.left + 2, b_val.right - 2) as f32;
                            g.stroke_line(cx, (b_val.top + sc(5)) as f32, cx, (b_val.bottom - sc(5)) as f32, 1.2, pal.accent_text.argb(255));
                        }
                    }
                }
            };

            let draw_enum = |hits: &mut Vec<Hit>, y: i32, label: &str, val_str: &str, id: EnumId| {
                if row_vis(y) {
                    Self::draw_text(mem_dc, label, Rect { left: lx, top: y, right: rx - sc(160), bottom: y + row_h }, pal.text.colorref(), DT_LEFT | DT_END_ELLIPSIS);
                    let brc = Rect { left: rx - sc(150), top: y + sc(4), right: rx, bottom: y + row_h - sc(4) };
                    let h_idx = push_clipped(hits, brc, HitAction::CycleEnum(id));
                    let hov = h_idx.is_some() && hover_idx == h_idx;
                    let prs = h_idx.is_some() && pressed_idx == h_idx;
                    if let Some(ref g) = gp {
                        let bg = if prs { pal.header_btn_pressed.argb(255) } else if hov { pal.header_btn_hover.argb(255) } else { pal.header_btn_bg.argb(255) };
                        let bc = if prs { pal.accent.argb(255) } else if hov { pal.border_hover.argb(255) } else { pal.border.argb(255) };
                        g.fill_round_rect(brc.left as f32, brc.top as f32, (brc.right - brc.left) as f32, (brc.bottom - brc.top) as f32, sc(5) as f32, bg);
                        g.stroke_round_rect(brc.left as f32, brc.top as f32, (brc.right - brc.left) as f32, (brc.bottom - brc.top) as f32, sc(5) as f32, if hov || prs { 1.2 } else { 1.0 }, bc);
                    }
                    Self::draw_text(mem_dc, val_str, brc, pal.text.colorref(), DT_CENTER);
                }
            };

            let draw_text_input = |hits: &mut Vec<Hit>, y: i32, label: &str, val: &str, focused: bool, cur: usize, sel_all: bool, tf: TextField| {
                if row_vis(y) {
                    Self::draw_text(mem_dc, label, Rect { left: lx, top: y, right: rx - sc(200), bottom: y + row_h }, pal.text.colorref(), DT_LEFT | DT_END_ELLIPSIS);
                    let brc = Rect { left: rx - sc(190), top: y + sc(4), right: rx, bottom: y + row_h - sc(4) };
                    let h_idx = push_clipped(hits, brc, HitAction::FocusText(tf));
                    let hov = h_idx.is_some() && hover_idx == h_idx;
                    if let Some(ref g) = gp {
                        g.fill_round_rect(brc.left as f32, brc.top as f32, (brc.right - brc.left) as f32, (brc.bottom - brc.top) as f32, sc(5) as f32, pal.bg.argb(255));
                        if focused && sel_all && !val.is_empty() {
                            g.fill_round_rect((brc.left + 2) as f32, (brc.top + 2) as f32, (brc.right - brc.left - 4) as f32, (brc.bottom - brc.top - 4) as f32, sc(4) as f32, pal.accent_soft.argb(255));
                        }
                        let bcol = if focused { pal.accent.argb(255) } else if hov { pal.border_hover.argb(255) } else { pal.border.argb(255) };
                        g.stroke_round_rect(brc.left as f32, brc.top as f32, (brc.right - brc.left) as f32, (brc.bottom - brc.top) as f32, sc(5) as f32, if focused || hov { 1.3 } else { 1.1 }, bcol);
                    }
                    let disp = if val.is_empty() && !focused {
                        tr("(по умолчанию)", "(default)")
                    } else {
                        val
                    };
                    let tcol = if val.is_empty() && !focused { pal.text_dim.colorref() } else { pal.text.colorref() };
                    let inner_x = brc.left + sc(8);
                    let inner_r = brc.right - sc(6);
                    let avail_w = (inner_r - inner_x).max(sc(20));
                    if focused && !val.is_empty() {
                        let cur_clamped = cur.min(val.chars().count());
                        let mut start_ch = 0usize;
                        let cur_b = byte_idx_at(val, cur_clamped);
                        while start_ch < cur_clamped
                            && measure_text_width(mem_dc, &val[byte_idx_at(val, start_ch)..cur_b]) > avail_w - sc(2)
                        {
                            start_ch += 1;
                        }
                        let start_b = byte_idx_at(val, start_ch);
                        Self::draw_text(
                            mem_dc,
                            &val[start_b..],
                            Rect { left: inner_x, top: brc.top, right: inner_r, bottom: brc.bottom },
                            tcol,
                            DT_LEFT | DT_NOPREFIX,
                        );
                        if !sel_all {
                            if let Some(ref g) = gp {
                                let pref_w = measure_text_width(mem_dc, &val[start_b..cur_b]);
                                let cx = (inner_x + pref_w).clamp(inner_x, inner_r) as f32;
                                g.stroke_line(cx, (brc.top + sc(5)) as f32, cx, (brc.bottom - sc(5)) as f32, 1.2, pal.accent_text.argb(255));
                            }
                        }
                    } else {
                        Self::draw_text(
                            mem_dc,
                            disp,
                            Rect { left: inner_x, top: brc.top, right: inner_r, bottom: brc.bottom },
                            tcol,
                            DT_LEFT | DT_END_ELLIPSIS | DT_NOPREFIX,
                        );
                        if focused && !sel_all {
                            if let Some(ref g) = gp {
                                let cx = inner_x as f32;
                                g.stroke_line(cx, (brc.top + sc(5)) as f32, cx, (brc.bottom - sc(5)) as f32, 1.2, pal.accent_text.argb(255));
                            }
                        }
                    }
                }
            };

            match self.tab {
                SettingsTab::General => {
                    if let Some(ref err_txt) = self.startup_err {
                        if row_vis(y) {
                            if let Some(ref g) = gp {
                                g.fill_round_rect(lx as f32, (y + sc(2)) as f32, (rx - lx) as f32, (row_h - sc(4)) as f32, sc(5) as f32, pal.danger_bg.argb(255));
                            }
                            let msg = format!("{}: {err_txt}", tr("Ошибка автозапуска", "Startup error"));
                            Self::draw_text(mem_dc, &msg, Rect { left: lx + sc(8), top: y, right: rx - sc(8), bottom: y + row_h }, pal.danger.colorref(), DT_LEFT | DT_END_ELLIPSIS);
                        }
                        y += row_h;
                    }
                    let theme_label = match self.draft.theme_mode {
                        ThemeMode::Auto => tr("Авто (Windows)", "Auto (Windows)"),
                        ThemeMode::Light => tr("Светлая", "Light"),
                        ThemeMode::Dark => tr("Темная", "Dark"),
                    };
                    draw_enum(&mut self.hits, y, tr("Тема оформления", "Theme"), theme_label, EnumId::ThemeMode);
                    y += row_h;
                    draw_enum(&mut self.hits, y, tr("Язык интерфейса", "Language"), if is_en_local { "English" } else { "Русский" }, EnumId::Language);
                    y += row_h;
                    draw_stepper(&mut self.hits, y, tr("Шаг громкости (%)", "Volume step (%)"), &format!("{}%", self.draft.volume_step), StepId::VolumeStep, self.editing_step.as_ref());
                    y += row_h;
                    draw_toggle(&mut self.hits, y, tr("Запускать с Windows", "Launch at Windows startup"), self.launch_at_startup, ToggleId::LaunchAtStartup);
                    y += row_h;
                    draw_toggle(&mut self.hits, y, tr("Всплывающий микшер (Popup)", "Enable mixer popup"), self.draft.popup_enabled, ToggleId::PopupEnabled);
                    y += row_h;
                    draw_toggle(&mut self.hits, y, tr("Поверх всех окон", "Always on top"), self.draft.always_on_top, ToggleId::AlwaysOnTop);
                    y += row_h;
                    draw_toggle(&mut self.hits, y, tr("Автопереключение устройства по клику", "Auto-switch device on click"), self.draft.auto_switch_on_device_select, ToggleId::AutoSwitch);
                    y += row_h;
                    draw_toggle(&mut self.hits, y, tr("Блок устройств снизу", "Devices view at bottom"), self.draft.device_view_at_bottom, ToggleId::DeviceAtBottom);
                    y += row_h;
                    draw_toggle(&mut self.hits, y, tr("Иконка типа устройства в трее", "Display device icon in tray"), self.draft.display_device_icon_at_tray, ToggleId::DeviceIconTray);
                    y += row_h;
                    draw_toggle(&mut self.hits, y, tr("Запоминать позицию окна", "Remember window position"), self.draft.remember_last_position, ToggleId::RememberPos);
                    y += row_h;
                    draw_stepper(&mut self.hits, y, tr("Ширина окна (px)", "Window width (px)"), &format!("{}", self.draft.window_width), StepId::WindowWidth, self.editing_step.as_ref());
                    y += row_h;
                    if row_vis(y) {
                        let cur_h = match self.draft.window_height {
                            Some(vh) => format!("{vh} px"),
                            None => tr("Авто", "Auto").to_string(),
                        };
                        Self::draw_text(
                            mem_dc,
                            &format!("{}: {cur_h}", tr("Высота окна", "Window height")),
                            Rect { left: lx, top: y, right: rx - sc(130), bottom: y + row_h },
                            pal.text.colorref(),
                            DT_LEFT | DT_END_ELLIPSIS,
                        );
                        if self.draft.window_height.is_some() {
                            let brc = Rect { left: rx - sc(120), top: y + sc(4), right: rx, bottom: y + row_h - sc(4) };
                            let b_idx = push_clipped(&mut self.hits, brc, HitAction::ResetWindowHeightAuto);
                            let hov = b_idx.is_some() && hover_idx == b_idx;
                            if let Some(ref g) = gp {
                                g.fill_round_rect(brc.left as f32, brc.top as f32, (brc.right - brc.left) as f32, (brc.bottom - brc.top) as f32, sc(5) as f32, if hov { pal.header_btn_hover.argb(255) } else { pal.header_btn_bg.argb(255) });
                                g.stroke_round_rect(brc.left as f32, brc.top as f32, (brc.right - brc.left) as f32, (brc.bottom - brc.top) as f32, sc(5) as f32, 1.0, if hov { pal.border_hover.argb(255) } else { pal.border.argb(255) });
                            }
                            Self::draw_text(mem_dc, tr("Сброс в Авто", "Reset to Auto"), brc, pal.text.colorref(), DT_CENTER);
                        }
                    }
                    y += row_h;
                    draw_stepper(&mut self.hits, y, tr("Индекс монитора", "Screen index"), &format!("{}", self.draft.selected_screen_index), StepId::ScreenIndex, self.editing_step.as_ref());
                    y += row_h;
                    draw_text_input(&mut self.hits, y, tr("Имя системных звуков", "System sounds label"), &self.draft.system_sounds_name, self.focused_text == Some(TextField::SystemSoundsName), self.text_cursor, self.text_sel_all, TextField::SystemSoundsName);
                }
                SettingsTab::Hotkeys => {
                    if !self.hotkey_failures.is_empty() {
                        if row_vis(y) {
                            let brc = Rect { left: lx, top: y + sc(2), right: rx, bottom: y + row_h - sc(2) };
                            if let Some(ref g) = gp {
                                g.fill_round_rect(brc.left as f32, brc.top as f32, (brc.right - brc.left) as f32, (brc.bottom - brc.top) as f32, sc(5) as f32, pal.danger_bg.argb(255));
                            }
                            let msg = format!("{}: {}", tr("Конфликт регистрации", "Registration conflicts"), self.hotkey_failures.join(" | "));
                            Self::draw_text(mem_dc, &msg, Rect { left: brc.left + sc(8), top: brc.top, right: brc.right - sc(8), bottom: brc.bottom }, pal.danger.colorref(), DT_LEFT | DT_END_ELLIPSIS);
                        }
                        y += row_h + sc(8);
                    }
                    let rows = [
                        (HotkeySlot::CycleDevices, tr("Цикл устройств", "Cycle devices")),
                        (HotkeySlot::OpenMixer, tr("Открыть микшер", "Open mixer")),
                        (HotkeySlot::VolumeUp, tr("Громкость +", "Volume up")),
                        (HotkeySlot::VolumeDown, tr("Громкость -", "Volume down")),
                        (HotkeySlot::DeviceMute, tr("Mute устройства", "Device mute")),
                        (HotkeySlot::FgUp, tr("Активное окно +", "Foreground app +")),
                        (HotkeySlot::FgDown, tr("Активное окно -", "Foreground app -")),
                        (HotkeySlot::FgMute, tr("Mute активного окна", "Foreground app mute")),
                        (HotkeySlot::AgcToggle, tr("Выравнивание звука (дБ)", "Toggle Auto-Leveler (dB)")),
                    ];
                    for (slot, label) in rows {
                        if row_vis(y) {
                            Self::draw_text(mem_dc, label, Rect { left: lx, top: y, right: rx - sc(220), bottom: y + row_h }, pal.text.colorref(), DT_LEFT | DT_END_ELLIPSIS);
                            let active = self.recording.as_ref() == Some(&slot);
                            let raw_v = self.get_slot_str(&slot);
                            let is_dup = Self::is_hotkey_dup(&dup_counts, raw_v);
                            let cur = if active {
                                tr("Нажмите (Del=очистить)...", "Press keys (Del=clear)...").to_string()
                            } else if raw_v.is_empty() {
                                tr("(не задано)", "(none)").to_string()
                            } else {
                                raw_v.to_string()
                            };
                            let brc = Rect { left: rx - sc(210), top: y + sc(4), right: rx - sc(38), bottom: y + row_h - sc(4) };
                            let crc = Rect { left: rx - sc(32), top: y + sc(4), right: rx, bottom: y + row_h - sc(4) };
                            let b_idx = push_clipped(&mut self.hits, brc, HitAction::CaptureHotkey(slot.clone()));
                            let c_idx = push_clipped(&mut self.hits, crc, HitAction::ClearHotkey(slot));
                            let b_hov = b_idx.is_some() && hover_idx == b_idx;
                            let b_prs = b_idx.is_some() && pressed_idx == b_idx;
                            let c_hov = c_idx.is_some() && hover_idx == c_idx;
                            if let Some(ref g) = gp {
                                let bg = if active { pal.accent_soft.argb(255) } else if is_dup { pal.danger_bg.argb(255) } else if b_prs { pal.header_btn_pressed.argb(255) } else if b_hov { pal.header_btn_hover.argb(255) } else { pal.header_btn_bg.argb(255) };
                                let bc = if active || b_prs { pal.accent.argb(255) } else if is_dup { pal.danger.argb(255) } else if b_hov { pal.border_hover.argb(255) } else { pal.border.argb(255) };
                                g.fill_round_rect(brc.left as f32, brc.top as f32, (brc.right - brc.left) as f32, (brc.bottom - brc.top) as f32, sc(5) as f32, bg);
                                g.stroke_round_rect(brc.left as f32, brc.top as f32, (brc.right - brc.left) as f32, (brc.bottom - brc.top) as f32, sc(5) as f32, if active || is_dup || b_hov || b_prs { 1.3 } else { 1.0 }, bc);
                                g.fill_round_rect(crc.left as f32, crc.top as f32, (crc.right - crc.left) as f32, (crc.bottom - crc.top) as f32, sc(5) as f32, if c_hov { pal.danger_hover.argb(255) } else { pal.danger_bg.argb(255) });
                                if c_hov {
                                    g.stroke_round_rect(crc.left as f32, crc.top as f32, (crc.right - crc.left) as f32, (crc.bottom - crc.top) as f32, sc(5) as f32, 1.2, pal.danger.argb(255));
                                }
                            }
                            Self::draw_text(mem_dc, &cur, brc, if is_dup { pal.danger.colorref() } else { pal.text.colorref() }, DT_CENTER | DT_END_ELLIPSIS);
                            Self::draw_mdl2(mem_dc, f_mdl2, f_body, 0xE711, crc, pal.danger.colorref());
                        }
                        y += row_h;
                    }
                    // Per-app hotkeys (dynamic responsive slot widths - never overlap del_rc)
                    y += sc(6);
                    if row_vis(y) {
                        SelectObject(mem_dc, f_bold);
                        Self::draw_text(mem_dc, tr("Хоткеи для приложений", "Per-app hotkeys"), Rect { left: lx, top: y, right: rx - sc(130), bottom: y + row_h }, pal.text_dim.colorref(), DT_LEFT);
                        let add_rc = Rect { left: rx - sc(124), top: y + sc(4), right: rx, bottom: y + row_h - sc(4) };
                        let add_idx = push_clipped(&mut self.hits, add_rc, HitAction::AddRunningAppHotkey);
                        let add_hov = add_idx.is_some() && hover_idx == add_idx;
                        if let Some(ref g) = gp {
                            g.fill_round_rect(add_rc.left as f32, add_rc.top as f32, (add_rc.right - add_rc.left) as f32, (add_rc.bottom - add_rc.top) as f32, sc(5) as f32, if add_hov { pal.card_selected_hover.argb(255) } else { pal.accent_soft.argb(255) });
                            if add_hov {
                                g.stroke_round_rect(add_rc.left as f32, add_rc.top as f32, (add_rc.right - add_rc.left) as f32, (add_rc.bottom - add_rc.top) as f32, sc(5) as f32, 1.2, pal.accent.argb(255));
                            }
                        }
                        Self::draw_text(mem_dc, tr("+ Добавить", "+ Add app"), add_rc, pal.accent_text.colorref(), DT_CENTER);
                        SelectObject(mem_dc, f_body);
                    }
                    y += row_h;
                    if app_limit_hit {
                        if row_vis(y) {
                            Self::draw_text(
                                mem_dc,
                                tr(
                                    "Достигнут лимит: не более 130 хоткеев для приложений",
                                    "Limit reached: maximum 130 per-app hotkeys",
                                ),
                                Rect { left: lx, top: y, right: rx, bottom: y + row_h },
                                pal.warning_text.colorref(),
                                DT_LEFT | DT_END_ELLIPSIS,
                            );
                        }
                        y += row_h;
                    }
                    if show_app_hint {
                        if row_vis(y) {
                            Self::draw_text(
                                mem_dc,
                                tr("Нет запущенных приложений со звуком", "No running apps with audio sessions"),
                                Rect { left: lx, top: y, right: rx, bottom: y + row_h },
                                pal.warning_text.colorref(),
                                DT_LEFT | DT_END_ELLIPSIS,
                            );
                        }
                        y += row_h;
                    }
                    let app_count = self.draft.app_hotkeys.len();
                    let app_lbl_w = sc(116);
                    let del_w = sc(26);
                    let app_slots_left = lx + app_lbl_w + sc(8);
                    let app_slots_right = rx - del_w - sc(8);
                    let app_pair_w = ((app_slots_right - app_slots_left).max(180)) / 3;
                    let clr_w = sc(18);
                    let app_btn_w = (app_pair_w - clr_w - sc(6)).max(sc(42));
                    for i in 0..app_count {
                        if row_vis(y) {
                            let label = self.draft.app_hotkeys[i].label.clone();
                            Self::draw_text(mem_dc, &label, Rect { left: lx, top: y, right: lx + app_lbl_w, bottom: y + row_h }, pal.text.colorref(), DT_LEFT | DT_END_ELLIPSIS);
                            for (si, (slot, short_hint)) in [
                                (HotkeySlot::AppUp(i), "+"),
                                (HotkeySlot::AppDown(i), "-"),
                                (HotkeySlot::AppMute(i), "M"),
                            ]
                            .into_iter()
                            .enumerate()
                            {
                                let bx = app_slots_left + (si as i32) * app_pair_w;
                                let brc = Rect { left: bx, top: y + sc(5), right: bx + app_btn_w, bottom: y + row_h - sc(5) };
                                let crc = Rect { left: brc.right + sc(2), top: y + sc(5), right: brc.right + sc(2) + clr_w, bottom: y + row_h - sc(5) };
                                let active = self.recording.as_ref() == Some(&slot);
                                let v = self.get_slot_str(&slot);
                                let is_dup = Self::is_hotkey_dup(&dup_counts, v);
                                let disp = if active { "...".to_string() } else if v.is_empty() { short_hint.to_string() } else { v.to_string() };
                                let b_idx = push_clipped(&mut self.hits, brc, HitAction::CaptureHotkey(slot.clone()));
                                let c_idx = push_clipped(&mut self.hits, crc, HitAction::ClearHotkey(slot));
                                let b_hov = b_idx.is_some() && hover_idx == b_idx;
                                let c_hov = c_idx.is_some() && hover_idx == c_idx;
                                if let Some(ref g) = gp {
                                    let bg = if active { pal.accent_soft.argb(255) } else if is_dup { pal.danger_bg.argb(255) } else if b_hov { pal.header_btn_hover.argb(255) } else { pal.header_btn_bg.argb(255) };
                                    g.fill_round_rect(brc.left as f32, brc.top as f32, (brc.right - brc.left) as f32, (brc.bottom - brc.top) as f32, sc(5) as f32, bg);
                                    g.stroke_round_rect(brc.left as f32, brc.top as f32, (brc.right - brc.left) as f32, (brc.bottom - brc.top) as f32, sc(5) as f32, if active || is_dup || b_hov { 1.2 } else { 1.0 }, if active { pal.accent.argb(255) } else if is_dup { pal.danger.argb(255) } else if b_hov { pal.border_hover.argb(255) } else { pal.border.argb(255) });
                                    g.fill_round_rect(crc.left as f32, crc.top as f32, (crc.right - crc.left) as f32, (crc.bottom - crc.top) as f32, sc(5) as f32, if c_hov { pal.danger_hover.argb(255) } else { pal.danger_bg.argb(255) });
                                    if c_hov {
                                        g.stroke_round_rect(crc.left as f32, crc.top as f32, (crc.right - crc.left) as f32, (crc.bottom - crc.top) as f32, sc(5) as f32, 1.2, pal.danger.argb(255));
                                    }
                                }
                                Self::draw_text(mem_dc, &disp, brc, if is_dup { pal.danger.colorref() } else { pal.text.colorref() }, DT_CENTER | DT_END_ELLIPSIS);
                                Self::draw_mdl2(mem_dc, f_mdl2, f_body, 0xE711, crc, pal.danger.colorref());
                            }
                            let del_rc = Rect { left: rx - del_w, top: y + sc(5), right: rx, bottom: y + row_h - sc(5) };
                            let d_idx = push_clipped(&mut self.hits, del_rc, HitAction::RemoveAppHotkey(i));
                            let d_hov = d_idx.is_some() && hover_idx == d_idx;
                            if let Some(ref g) = gp {
                                g.fill_round_rect(del_rc.left as f32, del_rc.top as f32, del_w as f32, (del_rc.bottom - del_rc.top) as f32, sc(5) as f32, if d_hov { pal.danger_hover.argb(255) } else { pal.danger_bg.argb(255) });
                                if d_hov {
                                    g.stroke_round_rect(del_rc.left as f32, del_rc.top as f32, del_w as f32, (del_rc.bottom - del_rc.top) as f32, sc(5) as f32, 1.2, pal.danger.argb(255));
                                }
                            }
                            Self::draw_mdl2(mem_dc, f_mdl2, f_body, 0xE711, del_rc, pal.danger.colorref());
                        }
                        y += row_h;
                    }
                    // Per-device hotkeys (dynamic responsive slot widths)
                    y += sc(6);
                    if row_vis(y) {
                        SelectObject(mem_dc, f_bold);
                        Self::draw_text(mem_dc, tr("Хоткеи для устройств", "Per-device hotkeys"), Rect { left: lx, top: y, right: rx - sc(130), bottom: y + row_h }, pal.text_dim.colorref(), DT_LEFT);
                        if self.devices.iter().any(|d| {
                            !self.draft.device_hotkeys.iter().any(|h| h.target_key.eq_ignore_ascii_case(&d.id))
                        }) {
                            let add_rc = Rect { left: rx - sc(124), top: y + sc(4), right: rx, bottom: y + row_h - sc(4) };
                            let add_idx = push_clipped(&mut self.hits, add_rc, HitAction::AddDeviceHotkeyPicker);
                            let add_hov = add_idx.is_some() && hover_idx == add_idx;
                            if let Some(ref g) = gp {
                                g.fill_round_rect(add_rc.left as f32, add_rc.top as f32, (add_rc.right - add_rc.left) as f32, (add_rc.bottom - add_rc.top) as f32, sc(5) as f32, if add_hov { pal.card_selected_hover.argb(255) } else { pal.accent_soft.argb(255) });
                                if add_hov {
                                    g.stroke_round_rect(add_rc.left as f32, add_rc.top as f32, (add_rc.right - add_rc.left) as f32, (add_rc.bottom - add_rc.top) as f32, sc(5) as f32, 1.2, pal.accent.argb(255));
                                }
                            }
                            Self::draw_text(mem_dc, tr("+ Добавить", "+ Add dev"), add_rc, pal.accent_text.colorref(), DT_CENTER);
                        }
                        SelectObject(mem_dc, f_body);
                    }
                    y += row_h;
                    let dev_hk_count = self.draft.device_hotkeys.len();
                    let dev_lbl_w = sc(140);
                    let dev_slots_left = lx + dev_lbl_w + sc(8);
                    let dev_slots_right = rx - del_w - sc(8);
                    let dev_pair_w = ((dev_slots_right - dev_slots_left).max(160)) / 2;
                    let dev_btn_w = (dev_pair_w - clr_w - sc(8)).max(sc(60));
                    for i in 0..dev_hk_count {
                        if row_vis(y) {
                            let label = self.draft.device_hotkeys[i].label.clone();
                            Self::draw_text(mem_dc, &label, Rect { left: lx, top: y, right: lx + dev_lbl_w, bottom: y + row_h }, pal.text.colorref(), DT_LEFT | DT_END_ELLIPSIS);
                            for (si, (slot, hint)) in [
                                (HotkeySlot::DevActivate(i), tr("Выбрать", "Activate")),
                                (HotkeySlot::DevMute(i), "Mute"),
                            ]
                            .into_iter()
                            .enumerate()
                            {
                                let bx = dev_slots_left + (si as i32) * dev_pair_w;
                                let brc = Rect { left: bx, top: y + sc(5), right: bx + dev_btn_w, bottom: y + row_h - sc(5) };
                                let crc = Rect { left: brc.right + sc(2), top: y + sc(5), right: brc.right + sc(2) + clr_w, bottom: y + row_h - sc(5) };
                                let v = self.get_slot_str(&slot);
                                let is_dup = Self::is_hotkey_dup(&dup_counts, v);
                                let disp = if self.recording.as_ref() == Some(&slot) { "...".to_string() } else if v.is_empty() { hint.to_string() } else { v.to_string() };
                                let active = self.recording.as_ref() == Some(&slot);
                                let b_idx = push_clipped(&mut self.hits, brc, HitAction::CaptureHotkey(slot.clone()));
                                let c_idx = push_clipped(&mut self.hits, crc, HitAction::ClearHotkey(slot));
                                let b_hov = b_idx.is_some() && hover_idx == b_idx;
                                let c_hov = c_idx.is_some() && hover_idx == c_idx;
                                if let Some(ref g) = gp {
                                    let bg = if active { pal.accent_soft.argb(255) } else if is_dup { pal.danger_bg.argb(255) } else if b_hov { pal.header_btn_hover.argb(255) } else { pal.header_btn_bg.argb(255) };
                                    g.fill_round_rect(brc.left as f32, brc.top as f32, (brc.right - brc.left) as f32, (brc.bottom - brc.top) as f32, sc(5) as f32, bg);
                                    g.stroke_round_rect(brc.left as f32, brc.top as f32, (brc.right - brc.left) as f32, (brc.bottom - brc.top) as f32, sc(5) as f32, if active || is_dup || b_hov { 1.2 } else { 1.0 }, if active { pal.accent.argb(255) } else if is_dup { pal.danger.argb(255) } else if b_hov { pal.border_hover.argb(255) } else { pal.border.argb(255) });
                                    g.fill_round_rect(crc.left as f32, crc.top as f32, (crc.right - crc.left) as f32, (crc.bottom - crc.top) as f32, sc(5) as f32, if c_hov { pal.danger_hover.argb(255) } else { pal.danger_bg.argb(255) });
                                    if c_hov {
                                        g.stroke_round_rect(crc.left as f32, crc.top as f32, (crc.right - crc.left) as f32, (crc.bottom - crc.top) as f32, sc(5) as f32, 1.2, pal.danger.argb(255));
                                    }
                                }
                                Self::draw_text(mem_dc, &disp, brc, if is_dup { pal.danger.colorref() } else { pal.text.colorref() }, DT_CENTER | DT_END_ELLIPSIS);
                                Self::draw_mdl2(mem_dc, f_mdl2, f_body, 0xE711, crc, pal.danger.colorref());
                            }
                            let del_rc = Rect { left: rx - del_w, top: y + sc(5), right: rx, bottom: y + row_h - sc(5) };
                            let d_idx = push_clipped(&mut self.hits, del_rc, HitAction::RemoveDeviceHotkey(i));
                            let d_hov = d_idx.is_some() && hover_idx == d_idx;
                            if let Some(ref g) = gp {
                                g.fill_round_rect(del_rc.left as f32, del_rc.top as f32, del_w as f32, (del_rc.bottom - del_rc.top) as f32, sc(5) as f32, if d_hov { pal.danger_hover.argb(255) } else { pal.danger_bg.argb(255) });
                                if d_hov {
                                    g.stroke_round_rect(del_rc.left as f32, del_rc.top as f32, del_w as f32, (del_rc.bottom - del_rc.top) as f32, sc(5) as f32, 1.2, pal.danger.argb(255));
                                }
                            }
                            Self::draw_mdl2(mem_dc, f_mdl2, f_body, 0xE711, del_rc, pal.danger.colorref());
                        }
                        y += row_h;
                        if row_vis(y) {
                            Self::draw_text(mem_dc, tr("  Громкость +/-", "  Volume +/-"), Rect { left: lx, top: y, right: lx + dev_lbl_w, bottom: y + row_h }, pal.text_dim.colorref(), DT_LEFT | DT_END_ELLIPSIS);
                            for (si, (slot, hint)) in [
                                (HotkeySlot::DevUp(i), "+"),
                                (HotkeySlot::DevDown(i), "-"),
                            ]
                            .into_iter()
                            .enumerate()
                            {
                                let bx = dev_slots_left + (si as i32) * dev_pair_w;
                                let brc = Rect { left: bx, top: y + sc(5), right: bx + dev_btn_w, bottom: y + row_h - sc(5) };
                                let crc = Rect { left: brc.right + sc(2), top: y + sc(5), right: brc.right + sc(2) + clr_w, bottom: y + row_h - sc(5) };
                                let v = self.get_slot_str(&slot);
                                let is_dup = Self::is_hotkey_dup(&dup_counts, v);
                                let disp = if self.recording.as_ref() == Some(&slot) { "...".to_string() } else if v.is_empty() { hint.to_string() } else { v.to_string() };
                                let active = self.recording.as_ref() == Some(&slot);
                                let b_idx = push_clipped(&mut self.hits, brc, HitAction::CaptureHotkey(slot.clone()));
                                let c_idx = push_clipped(&mut self.hits, crc, HitAction::ClearHotkey(slot));
                                let b_hov = b_idx.is_some() && hover_idx == b_idx;
                                let c_hov = c_idx.is_some() && hover_idx == c_idx;
                                if let Some(ref g) = gp {
                                    let bg = if active { pal.accent_soft.argb(255) } else if is_dup { pal.danger_bg.argb(255) } else if b_hov { pal.header_btn_hover.argb(255) } else { pal.header_btn_bg.argb(255) };
                                    g.fill_round_rect(brc.left as f32, brc.top as f32, (brc.right - brc.left) as f32, (brc.bottom - brc.top) as f32, sc(5) as f32, bg);
                                    g.stroke_round_rect(brc.left as f32, brc.top as f32, (brc.right - brc.left) as f32, (brc.bottom - brc.top) as f32, sc(5) as f32, if active || is_dup || b_hov { 1.2 } else { 1.0 }, if active { pal.accent.argb(255) } else if is_dup { pal.danger.argb(255) } else if b_hov { pal.border_hover.argb(255) } else { pal.border.argb(255) });
                                    g.fill_round_rect(crc.left as f32, crc.top as f32, (crc.right - crc.left) as f32, (crc.bottom - crc.top) as f32, sc(5) as f32, if c_hov { pal.danger_hover.argb(255) } else { pal.danger_bg.argb(255) });
                                    if c_hov {
                                        g.stroke_round_rect(crc.left as f32, crc.top as f32, (crc.right - crc.left) as f32, (crc.bottom - crc.top) as f32, sc(5) as f32, 1.2, pal.danger.argb(255));
                                    }
                                }
                                Self::draw_text(mem_dc, &disp, brc, if is_dup { pal.danger.colorref() } else { pal.text.colorref() }, DT_CENTER | DT_END_ELLIPSIS);
                                Self::draw_mdl2(mem_dc, f_mdl2, f_body, 0xE711, crc, pal.danger.colorref());
                            }
                        }
                        y += row_h;
                    }
                }
                SettingsTab::Osd => {
                    draw_toggle(&mut self.hits, y, tr("Показывать уведомления OSD", "Enable OSD notifications"), self.draft.osd_enabled, ToggleId::OsdEnabled);
                    y += row_h;
                    let pos_lbl = match self.draft.osd_position {
                        OsdPosition::BottomRight => tr("Снизу справа", "Bottom Right"),
                        OsdPosition::BottomLeft => tr("Снизу слева", "Bottom Left"),
                        OsdPosition::TopRight => tr("Сверху справа", "Top Right"),
                        OsdPosition::TopLeft => tr("Сверху слева", "Top Left"),
                    };
                    draw_enum(&mut self.hits, y, tr("Позиция OSD", "OSD position"), pos_lbl, EnumId::OsdPosition);
                    y += row_h;
                    draw_stepper(&mut self.hits, y, tr("Отступ по вертикали (px)", "Vertical indent (px)"), &format!("{} px", self.draft.osd_vertical_indent), StepId::OsdVIndent, self.editing_step.as_ref());
                    y += row_h;
                    draw_stepper(&mut self.hits, y, tr("Отступ по горизонтали (px)", "Horizontal indent (px)"), &format!("{} px", self.draft.osd_horizontal_indent), StepId::OsdHIndent, self.editing_step.as_ref());
                    y += row_h;
                    let sec_fmt = if is_en_local { format!("{} s", self.draft.osd_display_sec) } else { format!("{} с", self.draft.osd_display_sec) };
                    draw_stepper(&mut self.hits, y, tr("Время показа (с)", "Display time (s)"), &sec_fmt, StepId::OsdSec, self.editing_step.as_ref());
                    y += row_h;
                    draw_toggle(&mut self.hits, y, tr("Реагировать на все изменения громкости", "React to all volume changes"), self.draft.osd_react_all, ToggleId::OsdReactAll);
                    y += row_h + sc(10);
                    if row_vis(y) {
                        let prc = Rect { left: lx, top: y + sc(2), right: lx + sc(210), bottom: y + row_h - sc(2) };
                        let p_idx = push_clipped(&mut self.hits, prc, HitAction::PreviewOsd);
                        let p_hov = p_idx.is_some() && hover_idx == p_idx;
                        let p_prs = p_idx.is_some() && pressed_idx == p_idx;
                        if let Some(ref g) = gp {
                            let bg = if p_prs { pal.header_btn_pressed.argb(255) } else if p_hov { pal.card_selected_hover.argb(255) } else { pal.accent_soft.argb(255) };
                            g.fill_round_rect(prc.left as f32, prc.top as f32, (prc.right - prc.left) as f32, (prc.bottom - prc.top) as f32, sc(6) as f32, bg);
                            g.stroke_round_rect(prc.left as f32, prc.top as f32, (prc.right - prc.left) as f32, (prc.bottom - prc.top) as f32, sc(6) as f32, if p_hov || p_prs { 1.3 } else { 1.0 }, pal.accent.argb(255));
                        }
                        SelectObject(mem_dc, f_bold);
                        Self::draw_text(mem_dc, tr("Показать пример OSD", "Preview OSD"), prc, pal.accent_text.colorref(), DT_CENTER);
                        SelectObject(mem_dc, f_body);
                    }
                }
                SettingsTab::DevicesAndLimits => {
                    let u_db = tr("дБ", "dB");
                    let u_ms = tr("мс", "ms");
                    draw_toggle(&mut self.hits, y, tr("Ограничение максимальной громкости", "Enable volume limit"), self.draft.volume_limit_enabled, ToggleId::VolumeLimitOn);
                    y += row_h;
                    draw_stepper(&mut self.hits, y, tr("Порог лимита (%)", "Volume limit (%)"), &format!("{}%", self.draft.volume_limit), StepId::VolumeLimit, self.editing_step.as_ref());
                    y += row_h;
                    draw_toggle(&mut self.hits, y, tr("Синхронизировать громкость приложений", "Sync app volumes"), self.draft.sync_app_volume, ToggleId::SyncAppVolume);
                    y += row_h;
                    draw_toggle(&mut self.hits, y, tr("Сохранять баланс каналов", "Prevent resetting volume balance"), self.draft.prevent_balance_reset, ToggleId::PreventBalance);
                    y += row_h;
                    draw_text_input(&mut self.hits, y, tr("Музыкальное приложение (exe)", "Music app name (exe)"), &self.draft.music_app_name, self.focused_text == Some(TextField::MusicAppName), self.text_cursor, self.text_sel_all, TextField::MusicAppName);
                    y += row_h;
                    draw_stepper(&mut self.hits, y, tr("Выравнивание: цель (дБ)", "Leveler: target (dB)"), &format!("{} {u_db}", self.draft.agc_target_db), StepId::AgcTargetDb, self.editing_step.as_ref());
                    y += row_h;
                    draw_stepper(&mut self.hits, y, tr("Выравнивание: атака (мс)", "Leveler: attack (ms)"), &format!("{} {u_ms}", self.draft.agc_attack_ms), StepId::AgcAttackMs, self.editing_step.as_ref());
                    y += row_h;
                    draw_stepper(&mut self.hits, y, tr("Выравнивание: релиз (мс)", "Leveler: release (ms)"), &format!("{} {u_ms}", self.draft.agc_release_ms), StepId::AgcReleaseMs, self.editing_step.as_ref());
                    y += row_h;
                    draw_stepper(&mut self.hits, y, tr("Макс. усиление (дБ, 0 = лимитер)", "Max boost (dB, 0 = limiter)"), &format!("+{} {u_db}", self.draft.agc_max_boost_db), StepId::AgcMaxBoostDb, self.editing_step.as_ref());
                    y += row_h;
                    draw_stepper(&mut self.hits, y, tr("Макс. ослабление (дБ, макс. 40)", "Max cut (dB, max 40)"), &format!("-{} {u_db}", self.draft.agc_max_cut_db), StepId::AgcMaxCutDb, self.editing_step.as_ref());
                    y += row_h;
                    draw_stepper(&mut self.hits, y, tr("Порог тишины / Gate (дБ)", "Noise gate (dB)"), &format!("{} {u_db}", self.draft.agc_gate_db), StepId::AgcGateDb, self.editing_step.as_ref());
                    y += row_h;
                    draw_stepper(&mut self.hits, y, tr("Удержание паузы (мс)", "Silence hold (ms)"), &format!("{} {u_ms}", self.draft.agc_hold_ms), StepId::AgcHoldMs, self.editing_step.as_ref());
                    y += row_h;
                    draw_stepper(&mut self.hits, y, tr("Плавный возврат (мс)", "Idle return (ms)"), &format!("{} {u_ms}", self.draft.agc_return_ms), StepId::AgcReturnMs, self.editing_step.as_ref());
                    y += row_h + sc(8);
                    if row_vis(y) {
                        SelectObject(mem_dc, f_bold);
                        Self::draw_text(mem_dc, tr("Устройства в цикле переключения:", "Devices in cycle list:"), Rect { left: lx, top: y, right: rx, bottom: y + row_h }, pal.text_dim.colorref(), DT_LEFT);
                        SelectObject(mem_dc, f_body);
                    }
                    y += row_h;
                    if self.devices.is_empty() && self.draft.cycle_devices.is_empty() {
                        if row_vis(y) {
                            Self::draw_text(mem_dc, tr("Нет активных устройств вывода", "No active playback devices"), Rect { left: lx, top: y, right: rx, bottom: y + row_h }, pal.text_dim.colorref(), DT_LEFT);
                        }
                        y += row_h;
                    }
                    let cycle_len = self.draft.cycle_devices.len();
                    for cpos in 0..cycle_len {
                        if row_vis(y) {
                            let entry_id = self.draft.cycle_devices[cpos].id.clone();
                            let dev_idx_opt = self.devices.iter().position(|d| d.id.eq_ignore_ascii_case(&entry_id));
                            let entry_name = dev_idx_opt
                                .map(|i| self.devices[i].name.clone())
                                .unwrap_or_else(|| format!("{} ({})", self.draft.cycle_devices[cpos].name, tr("отключено", "offline")));
                            let row_rc = Rect { left: lx, top: y, right: rx - sc(68), bottom: y + row_h };
                            let r_idx = if let Some(didx) = dev_idx_opt {
                                push_clipped(&mut self.hits, row_rc, HitAction::ToggleCycleDevice(didx))
                            } else {
                                push_clipped(&mut self.hits, row_rc, HitAction::RemoveCycleDevice(cpos))
                            };
                            let up_rc = Rect { left: rx - sc(60), top: y + sc(5), right: rx - sc(32), bottom: y + row_h - sc(5) };
                            let dn_rc = Rect { left: rx - sc(28), top: y + sc(5), right: rx, bottom: y + row_h - sc(5) };
                            let up_idx = if cpos > 0 {
                                push_clipped(&mut self.hits, up_rc, HitAction::MoveCycleDevice(cpos, -1))
                            } else {
                                None
                            };
                            let dn_idx = if cpos + 1 < cycle_len {
                                push_clipped(&mut self.hits, dn_rc, HitAction::MoveCycleDevice(cpos, 1))
                            } else {
                                None
                            };
                            let r_hov = r_idx.is_some() && hover_idx == r_idx;
                            let r_prs = r_idx.is_some() && pressed_idx == r_idx;
                            if (r_hov || r_prs) && gp.is_some() {
                                let g = gp.as_ref().unwrap();
                                g.fill_round_rect((lx - sc(6)) as f32, (y + sc(2)) as f32, (rx - lx + sc(12)) as f32, (row_h - sc(4)) as f32, sc(6) as f32, if r_prs { pal.header_btn_pressed.argb(255) } else { pal.card_hover.argb(255) });
                                g.stroke_round_rect((lx - sc(6)) as f32, (y + sc(2)) as f32, (rx - lx + sc(12)) as f32, (row_h - sc(4)) as f32, sc(6) as f32, 1.0, if r_prs { pal.accent.argb(255) } else { pal.border_hover.argb(255) });
                            }
                            let box_rc = Rect { left: lx, top: y + sc(7), right: lx + sc(18), bottom: y + sc(25) };
                            if let Some(ref g) = gp {
                                g.fill_round_rect(box_rc.left as f32, box_rc.top as f32, sc(18) as f32, sc(18) as f32, sc(4) as f32, if dev_idx_opt.is_some() { pal.accent.argb(255) } else { pal.danger_bg.argb(255) });
                                let u_hov = up_idx.is_some() && hover_idx == up_idx;
                                let d_hov = dn_idx.is_some() && hover_idx == dn_idx;
                                g.fill_round_rect(up_rc.left as f32, up_rc.top as f32, sc(28) as f32, (up_rc.bottom - up_rc.top) as f32, sc(5) as f32, if u_hov { pal.header_btn_hover.argb(255) } else { pal.header_btn_bg.argb(255) });
                                g.stroke_round_rect(up_rc.left as f32, up_rc.top as f32, sc(28) as f32, (up_rc.bottom - up_rc.top) as f32, sc(5) as f32, 1.0, if u_hov { pal.border_hover.argb(255) } else { pal.border.argb(255) });
                                g.fill_round_rect(dn_rc.left as f32, dn_rc.top as f32, sc(28) as f32, (dn_rc.bottom - dn_rc.top) as f32, sc(5) as f32, if d_hov { pal.header_btn_hover.argb(255) } else { pal.header_btn_bg.argb(255) });
                                g.stroke_round_rect(dn_rc.left as f32, dn_rc.top as f32, sc(28) as f32, (dn_rc.bottom - dn_rc.top) as f32, sc(5) as f32, 1.0, if d_hov { pal.border_hover.argb(255) } else { pal.border.argb(255) });
                            }
                            if dev_idx_opt.is_some() {
                                Self::draw_mdl2(mem_dc, f_mdl2, f_body, 0xE73E, box_rc, pal.text_on_accent.colorref());
                            } else {
                                Self::draw_mdl2(mem_dc, f_mdl2, f_body, 0xE711, box_rc, pal.danger.colorref());
                            }
                            Self::draw_mdl2(mem_dc, f_mdl2, f_body, 0xE70E, up_rc, if cpos > 0 { pal.text.colorref() } else { pal.text_dim.colorref() });
                            Self::draw_mdl2(mem_dc, f_mdl2, f_body, 0xE70D, dn_rc, if cpos + 1 < cycle_len { pal.text.colorref() } else { pal.text_dim.colorref() });
                            Self::draw_text(
                                mem_dc,
                                &format!("{}. {}", cpos + 1, entry_name),
                                Rect { left: lx + sc(28), top: y, right: rx - sc(68), bottom: y + row_h },
                                if dev_idx_opt.is_some() { pal.text.colorref() } else { pal.danger.colorref() },
                                DT_LEFT | DT_END_ELLIPSIS,
                            );
                        }
                        y += row_h;
                    }
                    for (idx, dev) in self.devices.iter().enumerate() {
                        if self.draft.cycle_devices.iter().any(|e| e.id.eq_ignore_ascii_case(&dev.id)) {
                            continue;
                        }
                        if row_vis(y) {
                            let row_rc = Rect { left: lx, top: y, right: rx, bottom: y + row_h };
                            let r_idx = push_clipped(&mut self.hits, row_rc, HitAction::ToggleCycleDevice(idx));
                            let r_hov = r_idx.is_some() && hover_idx == r_idx;
                            let r_prs = r_idx.is_some() && pressed_idx == r_idx;
                            if (r_hov || r_prs) && gp.is_some() {
                                let g = gp.as_ref().unwrap();
                                g.fill_round_rect((row_rc.left - sc(6)) as f32, (row_rc.top + sc(2)) as f32, (row_rc.right - row_rc.left + sc(12)) as f32, (row_h - sc(4)) as f32, sc(6) as f32, if r_prs { pal.header_btn_pressed.argb(255) } else { pal.card_hover.argb(255) });
                                g.stroke_round_rect((row_rc.left - sc(6)) as f32, (row_rc.top + sc(2)) as f32, (row_rc.right - row_rc.left + sc(12)) as f32, (row_h - sc(4)) as f32, sc(6) as f32, 1.0, if r_prs { pal.accent.argb(255) } else { pal.border_hover.argb(255) });
                            }
                            let box_rc = Rect { left: lx, top: y + sc(7), right: lx + sc(18), bottom: y + sc(25) };
                            if let Some(ref g) = gp {
                                let bg = if r_hov { pal.header_btn_hover.argb(255) } else { pal.header_btn_bg.argb(255) };
                                g.fill_round_rect(box_rc.left as f32, box_rc.top as f32, sc(18) as f32, sc(18) as f32, sc(4) as f32, bg);
                                g.stroke_round_rect(box_rc.left as f32, box_rc.top as f32, sc(18) as f32, sc(18) as f32, sc(4) as f32, 1.1, if r_hov { pal.border_hover.argb(255) } else { pal.border.argb(255) });
                            }
                            Self::draw_text(mem_dc, &dev.name, Rect { left: lx + sc(28), top: y, right: rx, bottom: y + row_h }, pal.text.colorref(), DT_LEFT | DT_END_ELLIPSIS);
                        }
                        y += row_h;
                    }
                    // Auto-sync mic toggle + unified per-device profiles (icon & linked mic)
                    y += sc(8);
                    draw_toggle(
                        &mut self.hits,
                        y,
                        tr(
                            "Автопереключение микрофона при смене вывода (Windows/BT)",
                            "Auto-sync microphone on external switch (Windows/BT)",
                        ),
                        self.draft.sync_mic_on_external_switch,
                        ToggleId::SyncMicExternal,
                    );
                    y += row_h + sc(6);
                    if row_vis(y) {
                        SelectObject(mem_dc, f_bold);
                        Self::draw_text(
                            mem_dc,
                            tr("Профили устройств (иконка и микрофон):", "Device profiles (icon & microphone):"),
                            Rect { left: lx, top: y, right: rx, bottom: y + row_h },
                            pal.text_dim.colorref(),
                            DT_LEFT,
                        );
                        SelectObject(mem_dc, f_body);
                    }
                    y += row_h;
                    let mic_row_h = sc(30);
                    if profile_rows.is_empty() {
                        if row_vis(y) {
                            Self::draw_text(mem_dc, tr("Нет активных устройств", "No active devices"), Rect { left: lx, top: y, right: rx, bottom: y + row_h }, pal.text_dim.colorref(), DT_LEFT);
                        }
                    } else {
                        for prow in &profile_rows {
                            if row_vis(y) {
                                if let Some(idx) = prow.active_dev_idx {
                                    let (dev_id, dev_name, dev_ip) = {
                                        let d = &self.devices[idx];
                                        (d.id.clone(), d.name.clone(), d.icon_path.clone())
                                    };
                                    let spec = self.draft.get_device_icon_spec(&dev_id);
                                    let hicon = self
                                        .dev_icon_previews
                                        .iter()
                                        .find(|c| {
                                            c.dev_id.eq_ignore_ascii_case(&dev_id)
                                                && c.spec == spec
                                                && c.icon_path == dev_ip
                                                && c.size_px == ico_sz
                                        })
                                        .map(|c| c.hicon)
                                        .unwrap_or(ptr::null_mut());
                                    if !hicon.is_null() {
                                        DrawIconEx(
                                            mem_dc,
                                            lx,
                                            y + (row_h - ico_sz) / 2,
                                            hicon,
                                            ico_sz,
                                            ico_sz,
                                            0,
                                            ptr::null_mut(),
                                            DI_NORMAL,
                                        );
                                    }
                                    Self::draw_text(
                                        mem_dc,
                                        &dev_name,
                                        Rect { left: lx + sc(26), top: y, right: rx - sc(150), bottom: y + row_h },
                                        pal.text.colorref(),
                                        DT_LEFT | DT_END_ELLIPSIS,
                                    );
                                    let brc = Rect { left: rx - sc(144), top: y + sc(4), right: rx, bottom: y + row_h - sc(4) };
                                    let b_idx = push_clipped(&mut self.hits, brc, HitAction::PickDeviceIcon(idx));
                                    let b_hov = b_idx.is_some() && hover_idx == b_idx;
                                    let b_prs = b_idx.is_some() && pressed_idx == b_idx;
                                    if let Some(ref g) = gp {
                                        let bg = if b_prs {
                                            pal.header_btn_pressed.argb(255)
                                        } else if b_hov {
                                            pal.header_btn_hover.argb(255)
                                        } else {
                                            pal.header_btn_bg.argb(255)
                                        };
                                        let bc = if b_prs {
                                            pal.accent.argb(255)
                                        } else if b_hov {
                                            pal.border_hover.argb(255)
                                        } else {
                                            pal.border.argb(255)
                                        };
                                        g.fill_round_rect(brc.left as f32, brc.top as f32, (brc.right - brc.left) as f32, (brc.bottom - brc.top) as f32, sc(5) as f32, bg);
                                        g.stroke_round_rect(brc.left as f32, brc.top as f32, (brc.right - brc.left) as f32, (brc.bottom - brc.top) as f32, sc(5) as f32, if b_hov || b_prs { 1.2 } else { 1.0 }, bc);
                                    }
                                    let label = icons::icon_preset_label(&spec, is_en_local);
                                    Self::draw_text(
                                        mem_dc,
                                        &label,
                                        Rect { left: brc.left + sc(6), top: brc.top, right: brc.right - sc(6), bottom: brc.bottom },
                                        pal.text.colorref(),
                                        DT_CENTER | DT_END_ELLIPSIS,
                                    );
                                } else {
                                    let icon_rc = Rect { left: lx, top: y, right: lx + sc(20), bottom: y + row_h };
                                    Self::draw_mdl2(mem_dc, f_mdl2, f_body, 0xE711, icon_rc, pal.danger.colorref());
                                    let off_label = format!("{} ({})", prow.output_name, tr("отключено", "offline"));
                                    Self::draw_text(
                                        mem_dc,
                                        &off_label,
                                        Rect { left: lx + sc(26), top: y, right: rx, bottom: y + row_h },
                                        pal.danger.colorref(),
                                        DT_LEFT | DT_END_ELLIPSIS,
                                    );
                                }
                            }
                            y += row_h;
                            if row_vis(y) {
                                let linked = self.draft.get_device_mic(&prow.output_id);
                                let (mic_label, mic_state) = match linked {
                                    None => (
                                        tr("Микрофон: Не переключать", "Microphone: Don't switch").to_string(),
                                        0u8,
                                    ),
                                    Some(link) => {
                                        if let Some(cap) = self.capture_devices.iter().find(|c| c.id.eq_ignore_ascii_case(&link.mic_id)) {
                                            (format!("{}: {}", tr("Микрофон", "Microphone"), cap.name), 1u8)
                                        } else {
                                            let fb = if link.mic_name.trim().is_empty() {
                                                link.mic_id.as_str()
                                            } else {
                                                link.mic_name.as_str()
                                            };
                                            (format!("{}: {} ({})", tr("Микрофон", "Microphone"), fb, tr("отключен", "offline")), 2u8)
                                        }
                                    }
                                };
                                let mic_rc = Rect { left: lx + sc(26), top: y + sc(2), right: rx, bottom: y + mic_row_h - sc(4) };
                                let m_idx = push_clipped(
                                    &mut self.hits,
                                    mic_rc,
                                    HitAction::PickDeviceMic {
                                        output_id: prow.output_id.clone(),
                                        output_name: prow.output_name.clone(),
                                    },
                                );
                                let m_hov = m_idx.is_some() && hover_idx == m_idx;
                                let m_prs = m_idx.is_some() && pressed_idx == m_idx;
                                if let Some(ref g) = gp {
                                    let bg = if m_prs {
                                        pal.header_btn_pressed.argb(255)
                                    } else if m_hov {
                                        pal.header_btn_hover.argb(255)
                                    } else {
                                        pal.header_btn_bg.argb(255)
                                    };
                                    let bc = if m_prs {
                                        pal.accent.argb(255)
                                    } else if mic_state == 2 {
                                        pal.danger.argb(255)
                                    } else if m_hov {
                                        pal.border_hover.argb(255)
                                    } else if mic_state == 1 {
                                        pal.accent.argb(140)
                                    } else {
                                        pal.border.argb(255)
                                    };
                                    g.fill_round_rect(mic_rc.left as f32, mic_rc.top as f32, (mic_rc.right - mic_rc.left) as f32, (mic_rc.bottom - mic_rc.top) as f32, sc(5) as f32, bg);
                                    g.stroke_round_rect(mic_rc.left as f32, mic_rc.top as f32, (mic_rc.right - mic_rc.left) as f32, (mic_rc.bottom - mic_rc.top) as f32, sc(5) as f32, if m_hov || m_prs { 1.2 } else { 1.0 }, bc);
                                }
                                let (glyph_col, txt_col) = match mic_state {
                                    1 => (pal.accent_text.colorref(), pal.text.colorref()),
                                    2 => (pal.danger.colorref(), pal.danger.colorref()),
                                    _ => {
                                        let c = if m_hov || m_prs { pal.text.colorref() } else { pal.text_dim.colorref() };
                                        (c, c)
                                    }
                                };
                                let mic_ico_rc = Rect { left: mic_rc.left + sc(6), top: mic_rc.top, right: mic_rc.left + sc(26), bottom: mic_rc.bottom };
                                let chev_rc = Rect { left: mic_rc.right - sc(24), top: mic_rc.top, right: mic_rc.right - sc(4), bottom: mic_rc.bottom };
                                let txt_rc = Rect { left: mic_rc.left + sc(28), top: mic_rc.top, right: mic_rc.right - sc(26), bottom: mic_rc.bottom };
                                Self::draw_mdl2(mem_dc, f_mdl2, f_body, 0xE720, mic_ico_rc, glyph_col);
                                Self::draw_mdl2(mem_dc, f_mdl2, f_body, 0xE70D, chev_rc, pal.text_dim.colorref());
                                Self::draw_text(mem_dc, &mic_label, txt_rc, txt_col, DT_LEFT | DT_END_ELLIPSIS);
                            }
                            y += mic_row_h + sc(4);
                        }
                    }
                }
            }

            RestoreDC(mem_dc, saved_clip);
            if let Some(ref g) = gp {
                g.reset_clip();
            }

            // Interactive Fluent scrollbar
            if self.max_scroll > 0 {
                let track_top = card_rc.top + sc(6);
                let track_h = (card_rc.bottom - card_rc.top - sc(12)).max(24);
                let frac = (view_h as f32) / (content_h.max(1) as f32);
                let thumb_h = ((track_h as f32) * frac).max(sc(28) as f32).round() as i32;
                let thumb_y = track_top as f32 + ((self.scroll_y as f32) / (self.max_scroll as f32)) * ((track_h - thumb_h).max(0) as f32);
                let sb_rc = Rect { left: card_rc.right - sc(12), top: track_top, right: card_rc.right - sc(2), bottom: track_top + track_h };
                let sb_idx = self.hits.len();
                self.hits.push(Hit { rc: sb_rc, action: HitAction::ScrollBar { track_top, track_h, thumb_h } });
                let sb_hov = hover_idx == Some(sb_idx) || self.scroll_drag.is_some();
                if let Some(ref g) = gp {
                    let bar_w = if sb_hov { sc(7) } else { sc(5) };
                    let bar_x = (card_rc.right - sc(4) - bar_w) as f32;
                    g.fill_round_rect(bar_x, thumb_y, bar_w as f32, thumb_h as f32, (bar_w as f32) * 0.5, pal.scrollbar.argb(if sb_hov { 255 } else { 200 }));
                }
            }

            // Bottom Reset (2-click confirm) / Cancel / Apply / Save bar
            SelectObject(mem_dc, f_bold);
            let (reset_rc, cancel_rc, apply_rc, save_rc) = bottom_bar_rects(w, h, s, self.reset_confirm);
            let reset_w = reset_rc.right - reset_rc.left;
            let reset_idx = self.hits.len();
            self.hits.push(Hit { rc: reset_rc, action: HitAction::ResetDefaults });
            let cancel_idx = self.hits.len();
            self.hits.push(Hit { rc: cancel_rc, action: HitAction::Cancel });
            let apply_idx = self.hits.len();
            self.hits.push(Hit { rc: apply_rc, action: HitAction::Apply });
            let save_idx = self.hits.len();
            self.hits.push(Hit { rc: save_rc, action: HitAction::SaveAndApply });
            if let Some(ref g) = gp {
                let r_hov = hover_idx == Some(reset_idx);
                let r_prs = pressed_idx == Some(reset_idx);
                let rbg = if self.reset_confirm || r_prs || r_hov { pal.danger_hover.argb(255) } else { pal.danger_bg.argb(255) };
                g.fill_round_rect(reset_rc.left as f32, reset_rc.top as f32, reset_w as f32, sc(34) as f32, sc(6) as f32, rbg);
                if self.reset_confirm || r_hov || r_prs {
                    g.stroke_round_rect(reset_rc.left as f32, reset_rc.top as f32, reset_w as f32, sc(34) as f32, sc(6) as f32, 1.3, pal.danger.argb(255));
                }
                let c_hov = hover_idx == Some(cancel_idx);
                let c_prs = pressed_idx == Some(cancel_idx);
                let cbg = if c_prs { pal.header_btn_pressed.argb(255) } else if c_hov { pal.header_btn_hover.argb(255) } else { pal.header_btn_bg.argb(255) };
                g.fill_round_rect(cancel_rc.left as f32, cancel_rc.top as f32, sc(108) as f32, sc(34) as f32, sc(6) as f32, cbg);
                g.stroke_round_rect(cancel_rc.left as f32, cancel_rc.top as f32, sc(108) as f32, sc(34) as f32, sc(6) as f32, if c_hov || c_prs { 1.2 } else { 1.0 }, if c_prs { pal.accent.argb(255) } else if c_hov { pal.border_hover.argb(255) } else { pal.border.argb(255) });
                let a_hov = hover_idx == Some(apply_idx);
                let a_prs = pressed_idx == Some(apply_idx);
                let abg = if a_prs {
                    pal.header_btn_pressed.argb(255)
                } else if show_apply_ok {
                    pal.accent_soft.argb(255)
                } else if a_hov {
                    pal.header_btn_hover.argb(255)
                } else {
                    pal.header_btn_bg.argb(255)
                };
                let a_bw = if a_hov || a_prs || show_apply_ok { 1.2 } else { 1.0 };
                let a_bc = if a_prs || show_apply_ok {
                    pal.accent.argb(255)
                } else if a_hov {
                    pal.border_hover.argb(255)
                } else {
                    pal.border.argb(255)
                };
                g.fill_round_rect(apply_rc.left as f32, apply_rc.top as f32, sc(108) as f32, sc(34) as f32, sc(6) as f32, abg);
                g.stroke_round_rect(apply_rc.left as f32, apply_rc.top as f32, sc(108) as f32, sc(34) as f32, sc(6) as f32, a_bw, a_bc);
                let s_hov = hover_idx == Some(save_idx);
                let s_prs = pressed_idx == Some(save_idx);
                let sbg = if s_prs { pal.accent_pressed.argb(255) } else if s_hov { pal.accent_hover.argb(255) } else { pal.accent.argb(255) };
                g.fill_round_rect(save_rc.left as f32, save_rc.top as f32, sc(110) as f32, sc(34) as f32, sc(6) as f32, sbg);
            }
            Self::draw_text(
                mem_dc,
                if self.reset_confirm { tr("Точно сбросить?", "Confirm reset?") } else { tr("Сбросить", "Reset") },
                reset_rc,
                pal.danger.colorref(),
                DT_CENTER,
            );
            Self::draw_text(mem_dc, tr("Отмена", "Cancel"), cancel_rc, pal.text.colorref(), DT_CENTER);
            Self::draw_text(
                mem_dc,
                if show_apply_ok { tr("Применено", "Applied") } else { tr("Применить", "Apply") },
                apply_rc,
                if show_apply_ok { pal.accent_text.colorref() } else { pal.text.colorref() },
                DT_CENTER,
            );
            Self::draw_text(mem_dc, tr("Сохранить", "Save"), save_rc, pal.text_on_accent.colorref(), DT_CENTER);

            drop(gp);
            SelectObject(mem_dc, f_old);
            BitBlt(screen_dc, 0, 0, w, h, mem_dc, 0, 0, SRCCOPY);
            EndPaint(self.hwnd, &ps);
        }
        if self.recalc_hover {
            self.recalc_hover = false;
            let mut pt = Point::default();
            unsafe {
                GetCursorPos(&mut pt);
                ScreenToClient(self.hwnd, &mut pt);
            }
            let nh = self.hits.iter().position(|hit| in_rect(hit.rc, pt.x, pt.y));
            if nh != self.hover_idx {
                self.hover_idx = nh;
                unsafe { InvalidateRect(self.hwnd, ptr::null(), 0) };
            }
        }
    }
}

unsafe fn warm_settings_dev_icons_outside_borrow(hwnd: *mut c_void) {
    let dpi = GetDpiForWindow(hwnd);
    let s = if dpi == 0 { 1.0 } else { (dpi as f32) / 96.0 };
    let ico_sz = (((18.0 * s).round()) as i32).max(16);
    let Some(missing) = with_settings_ref(|st| {
        if st.tab != SettingsTab::DevicesAndLimits {
            return Vec::new();
        }
        st.devices
            .iter()
            .filter_map(|d| {
                let spec = st.draft.get_device_icon_spec(&d.id);
                let cached = st.dev_icon_previews.iter().any(|c| {
                    c.dev_id.eq_ignore_ascii_case(&d.id)
                        && c.spec == spec
                        && c.icon_path == d.icon_path
                        && c.size_px == ico_sz
                });
                if cached {
                    None
                } else {
                    Some((d.id.clone(), spec.to_string(), d.icon_path.clone(), d.form_factor))
                }
            })
            .collect::<Vec<_>>()
    }) else {
        return;
    };
    if missing.is_empty() {
        return;
    }
    let now = GetTickCount64();
    // Extract DLL/file icons outside any SETTINGS borrow to avoid STA reentrant aliasing UB.
    let mut loaded = Vec::with_capacity(missing.len());
    for (dev_id, spec, icon_path, ff) in missing {
        let h = icons::load_device_hicon(&spec, &icon_path, ff, ico_sz);
        loaded.push((dev_id, spec, icon_path, h));
    }
    if with_settings_mut(|st| {
        for (dev_id, spec, icon_path, h) in loaded.drain(..) {
            st.insert_dev_preview(dev_id, spec, icon_path, ico_sz, h, now);
        }
    })
    .is_none()
    {
        for (_, _, _, h) in loaded {
            if !h.is_null() {
                DestroyIcon(h);
            }
        }
    }
}

unsafe extern "system" fn settings_wnd_proc(hwnd: *mut c_void, msg: u32, w: usize, l: isize) -> isize {
    if msg == WM_ERASEBKGND {
        return 1;
    }
    if msg == WM_CLOSE {
        if settings_is_borrowed() {
            PostMessageW(hwnd, WM_CLOSE, 0, 0);
        } else {
            DestroyWindow(hwnd);
        }
        return 0;
    }
    if msg == WM_DESTROY {
        KillTimer(hwnd, TIMER_APP_HINT);
        KillTimer(hwnd, TIMER_APPLY_FEEDBACK);
        SETTINGS_HWND.set(ptr::null_mut());
        let taken = SETTINGS.with(|c| c.try_borrow_mut().ok().and_then(|mut g| g.take()));
        if let Some(mut owned) = taken {
            SETTINGS_DEFERRED_DESTROY.set(false);
            owned.gdi.destroy();
            owned.clear_dev_icon_previews();
            (owned.on_close)();
        } else if settings_is_borrowed() {
            SETTINGS_DEFERRED_DESTROY.set(true);
        }
        return 0;
    }
    if msg == WM_DPICHANGED {
        if with_settings_mut(|st| st.clear_dev_icon_previews()).is_none() {
            SETTINGS_PENDING_DPI_CLEAR.set(true);
            PostMessageW(hwnd, WM_SETTINGS_DEFERRED_REPAINT, 0, 0);
        }
        if l != 0 {
            let nr = &*(l as *const Rect);
            SetWindowPos(
                hwnd,
                ptr::null_mut(),
                nr.left,
                nr.top,
                (nr.right - nr.left).max(400),
                (nr.bottom - nr.top).max(320),
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            InvalidateRect(hwnd, ptr::null(), 0);
        }
        return 0;
    }
    if settings_is_none() {
        return DefWindowProcW(hwnd, msg, w, l);
    }
    if settings_is_borrowed() {
        match msg {
            WM_PAINT => {
                let mut ps: PaintStruct = std::mem::zeroed();
                BeginPaint(hwnd, &mut ps);
                EndPaint(hwnd, &ps);
                PostMessageW(hwnd, WM_SETTINGS_DEFERRED_REPAINT, 0, 0);
                return 0;
            }
            WM_SETTINGCHANGE => {
                if crate::ui::is_theme_setting_change(l) {
                    PostMessageW(hwnd, WM_SETTINGS_DEFERRED_THEME, 0, 0);
                }
                return 0;
            }
            WM_ACTIVATE => {
                if (w & 0xFFFF) == 0 {
                    PostMessageW(hwnd, WM_SETTINGS_DEFERRED_DEACTIVATE, 0, 0);
                }
                return 0;
            }
            WM_CAPTURECHANGED => {
                PostMessageW(hwnd, WM_CAPTURECHANGED, 0, 0);
                return 0;
            }
            WM_LBUTTONUP => {
                PostMessageW(hwnd, WM_LBUTTONUP, w, l);
                return 0;
            }
            WM_RBUTTONUP => {
                PostMessageW(hwnd, WM_RBUTTONUP, w, l);
                return 0;
            }
            WM_TIMER => {
                if w == TIMER_APP_HINT || w == TIMER_APPLY_FEEDBACK {
                    SetTimer(hwnd, w, 50, ptr::null_mut());
                }
                return 0;
            }
            WM_SIZE => {
                PostMessageW(hwnd, WM_SETTINGS_DEFERRED_REPAINT, 0, 0);
                return 0;
            }
            _ => return DefWindowProcW(hwnd, msg, w, l),
        }
    }
    match msg {
        WM_SETTINGS_DEFERRED_REPAINT => {
            if SETTINGS_PENDING_DPI_CLEAR.replace(false) {
                let _ = with_settings_mut(|st| st.clear_dev_icon_previews());
            }
            InvalidateRect(hwnd, ptr::null(), 0);
            0
        }
        WM_SETTINGS_DEFERRED_THEME => {
            apply_theme_change_from_settings(hwnd);
            0
        }
        WM_SETTINGS_DEFERRED_DEACTIVATE => {
            if GetForegroundWindow() != hwnd {
                with_settings_mut(|st| {
                    st.recording = None;
                    st.focused_text = None;
                    st.text_sel_all = false;
                    st.reset_confirm = false;
                    st.step_scrub = None;
                    if st.editing_step.is_some() {
                        st.commit_active_step();
                    }
                });
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            0
        }
        WM_SETTINGCHANGE => {
            if !crate::ui::is_theme_setting_change(l) {
                return 0;
            }
            apply_theme_change_from_settings(hwnd);
            0
        }
        WM_TIMER => {
            if w == TIMER_APP_HINT {
                KillTimer(hwnd, TIMER_APP_HINT);
                InvalidateRect(hwnd, ptr::null(), 0);
            } else if w == TIMER_APPLY_FEEDBACK {
                KillTimer(hwnd, TIMER_APPLY_FEEDBACK);
                let _ = with_settings_mut(|st| st.apply_feedback_until = 0);
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            0
        }
        WM_ACTIVATE => {
            if (w & 0xFFFF) == 0 {
                with_settings_mut(|st| {
                    st.recording = None;
                    st.focused_text = None;
                    st.text_sel_all = false;
                    st.reset_confirm = false;
                    st.step_scrub = None;
                    if st.editing_step.is_some() {
                        st.commit_active_step();
                    }
                });
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            0
        }
        WM_CAPTURECHANGED => {
            with_settings_mut(|st| {
                st.scroll_drag = None;
                st.step_scrub = None;
                st.pressed_idx = None;
            });
            InvalidateRect(hwnd, ptr::null(), 0);
            0
        }
        WM_SIZE => {
            InvalidateRect(hwnd, ptr::null(), 0);
            0
        }
        WM_GETMINMAXINFO => {
            if l != 0 {
                let mmi = &mut *(l as *mut MinMaxInfo);
                let dpi = GetDpiForWindow(hwnd);
                let s = if dpi == 0 { 1.0 } else { (dpi as f32) / 96.0 };
                mmi.pt_min_track_size = Point {
                    x: (640.0 * s).round() as i32,
                    y: (440.0 * s).round() as i32,
                };
            }
            0
        }
        WM_PAINT => {
            warm_settings_dev_icons_outside_borrow(hwnd);
            let _ = with_settings_mut(|st| st.paint());
            0
        }
        WM_SETCURSOR => {
            if (l as u32 & 0xFFFF) == HTCLIENT {
                let mut pt = Point::default();
                GetCursorPos(&mut pt);
                ScreenToClient(hwnd, &mut pt);
                let cid_opt = with_settings_ref(|st| {
                    if st.step_scrub.is_some() {
                        IDC_SIZEWE
                    } else if let Some(hit) = st.hits.iter().find(|h| in_rect(h.rc, pt.x, pt.y)) {
                        match hit.action {
                            HitAction::FocusText(_) => IDC_IBEAM,
                            HitAction::EditStepper(id) => {
                                if st.editing_step.as_ref().is_some_and(|(eid, _, _, _)| *eid == id) {
                                    IDC_IBEAM
                                } else {
                                    IDC_SIZEWE
                                }
                            }
                            _ => IDC_HAND,
                        }
                    } else {
                        IDC_ARROW
                    }
                });
                if let Some(cid) = cid_opt {
                    let hc = LoadCursorW(ptr::null_mut(), cid);
                    if !hc.is_null() {
                        SetCursor(hc);
                    }
                    return 1;
                }
            }
            DefWindowProcW(hwnd, msg, w, l)
        }
        WM_MOUSEMOVE => {
            let need_inval = with_settings_mut(|st| {
                if !st.tracking_mouse {
                    let mut tme = TrackMouseEvent {
                        cb_size: std::mem::size_of::<TrackMouseEvent>() as u32,
                        dw_flags: TME_LEAVE,
                        hwnd_track: hwnd,
                        dw_hover_time: 0,
                    };
                    if TrackMouseEvent(&mut tme) != 0 {
                        st.tracking_mouse = true;
                    }
                }
                let x = (l as u32 & 0xFFFF) as i16 as i32;
                let y = ((l as u32 >> 16) & 0xFFFF) as i16 as i32;
                if let Some((track_top, track_h, thumb_h)) = st.scroll_drag {
                    let usable = (track_h - thumb_h).max(1) as f32;
                    let frac = (((y - track_top) as f32) - (thumb_h as f32) * 0.5).clamp(0.0, usable) / usable;
                    let ns = (frac * (st.max_scroll as f32)).round() as i32;
                    if ns != st.scroll_y {
                        st.scroll_y = ns.clamp(0, st.max_scroll);
                        return true;
                    }
                    return false;
                }
                if st.step_scrub.is_some() {
                    let mut pt = Point::default();
                    GetCursorPos(&mut pt);
                    let s = st.scale();
                    let fine = GetKeyState(VK_SHIFT) < 0;
                    let fast = GetKeyState(VK_CONTROL) < 0;
                    let mut changed = false;
                    if let Some(ref mut sc) = st.step_scrub {
                        if !sc.moved {
                            if (pt.x - sc.start_x).abs() >= scrub_threshold_px(s) {
                                sc.moved = true;
                                sc.last_x = pt.x;
                                sc.accum = 0.0;
                                changed = true;
                            }
                        } else {
                            let dx = pt.x - sc.last_x;
                            sc.last_x = pt.x;
                            let rate = step_scrub_rate(&st.draft, sc.id);
                            let step = advance_scrub_accum(&mut sc.accum, dx, s, rate, fine, fast);
                            if step != 0 {
                                if apply_step_scrub_delta(&mut st.draft, sc.id, step) {
                                    changed = true;
                                } else {
                                    sc.accum = 0.0;
                                }
                            }
                        }
                    }
                    if changed {
                        st.apply_feedback_until = 0;
                        return true;
                    }
                    return false;
                }
                let nh = st.hits.iter().position(|hit| in_rect(hit.rc, x, y));
                if nh != st.hover_idx {
                    st.hover_idx = nh;
                    return true;
                }
                false
            })
            .unwrap_or(false);
            if need_inval {
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            0
        }
        WM_MOUSELEAVE => {
            let need_inval = with_settings_mut(|st| {
                st.tracking_mouse = false;
                if st.hover_idx.is_some() || st.pressed_idx.is_some() {
                    st.hover_idx = None;
                    st.pressed_idx = None;
                    true
                } else {
                    false
                }
            })
            .unwrap_or(false);
            if need_inval {
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            0
        }
        WM_LBUTTONDOWN => {
            let need_capture = with_settings_mut(|st| {
                let mut capture = false;
                let x = (l as u32 & 0xFFFF) as i16 as i32;
                let y = ((l as u32 >> 16) & 0xFFFF) as i16 as i32;
                let hit_pos = st.hits.iter().position(|hit| in_rect(hit.rc, x, y));
                st.pressed_idx = hit_pos;
                if let Some(pos) = hit_pos {
                    let act = st.hits[pos].action.clone();
                    match act {
                        HitAction::ScrollBar { track_top, track_h, thumb_h } => {
                            st.scroll_drag = Some((track_top, track_h, thumb_h));
                            let usable = (track_h - thumb_h).max(1) as f32;
                            let frac = (((y - track_top) as f32) - (thumb_h as f32) * 0.5).clamp(0.0, usable) / usable;
                            st.scroll_y = ((frac * (st.max_scroll as f32)).round() as i32).clamp(0, st.max_scroll);
                            capture = true;
                        }
                        HitAction::EditStepper(id) => {
                            let same_edit = st.editing_step.as_ref().is_some_and(|(eid, _, _, _)| *eid == id);
                            if same_edit {
                                let _ = st.handle_action(act);
                            } else {
                                if st.editing_step.is_some() {
                                    st.commit_active_step();
                                }
                                st.focused_text = None;
                                st.text_sel_all = false;
                                st.recording = None;
                                st.reset_confirm = false;
                                let mut pt = Point::default();
                                GetCursorPos(&mut pt);
                                st.step_scrub = Some(StepScrub {
                                    id,
                                    start_x: pt.x,
                                    last_x: pt.x,
                                    accum: 0.0,
                                    moved: false,
                                });
                                capture = true;
                            }
                        }
                        HitAction::FocusText(_) => {
                            let _ = st.handle_action(act);
                        }
                        _ => {}
                    }
                    InvalidateRect(hwnd, ptr::null(), 0);
                } else {
                    if st.editing_step.is_some() {
                        st.commit_active_step();
                    }
                    st.recording = None;
                    st.focused_text = None;
                    st.reset_confirm = false;
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
                capture
            })
            .unwrap_or(false);
            if need_capture {
                SetCapture(hwnd);
            }
            0
        }
        WM_LBUTTONUP => {
            let Some((need_release, post_act)) = with_settings_mut(|st| {
                let x = (l as u32 & 0xFFFF) as i16 as i32;
                let y = ((l as u32 >> 16) & 0xFFFF) as i16 as i32;
                let was_scrolling = st.scroll_drag.take().is_some();
                let scrub_opt = st.step_scrub.take();
                let pressed_pos = st.pressed_idx.take();
                let mut pa = None;
                let mut was_scrubbing = false;
                if let Some(sc) = scrub_opt {
                    was_scrubbing = true;
                    if !sc.moved {
                        let _ = st.handle_action(HitAction::EditStepper(sc.id));
                    }
                    InvalidateRect(hwnd, ptr::null(), 0);
                } else if !was_scrolling {
                    if let Some(pos) = pressed_pos {
                        if let Some(hit) = st.hits.get(pos) {
                            if in_rect(hit.rc, x, y) {
                                let act = hit.action.clone();
                                if !matches!(act, HitAction::ScrollBar { .. } | HitAction::EditStepper(_) | HitAction::FocusText(_)) {
                                    pa = st.handle_action(act);
                                }
                            }
                        }
                    }
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
                (was_scrolling || was_scrubbing, pa)
            }) else {
                return 0;
            };
            if need_release {
                ReleaseCapture();
            }
            if let Some(pa) = post_act {
                match pa {
                    PostAction::CloseOnly => {
                        PostMessageW(hwnd, WM_CLOSE, 0, 0);
                    }
                    PostAction::SaveAndClose(cb, cfg) => {
                        cb(cfg);
                        PostMessageW(hwnd, WM_CLOSE, 0, 0);
                    }
                    PostAction::SaveAndStay(cb, cfg) => {
                        cb(cfg);
                        if IsWindow(hwnd) != 0 {
                            let set_timer = with_settings_mut(|st| {
                                if st.startup_err.is_none() {
                                    st.apply_feedback_until = GetTickCount64().saturating_add(1600);
                                    true
                                } else {
                                    false
                                }
                            })
                            .unwrap_or(false);
                            if set_timer {
                                SetTimer(hwnd, TIMER_APPLY_FEEDBACK, 1650, ptr::null_mut());
                                InvalidateRect(hwnd, ptr::null(), 0);
                            }
                        }
                    }
                    PostAction::ApplyThemeFrame(dark) => {
                        let need = with_settings_mut(|st| {
                            if st.last_dwm_dark != Some(dark) {
                                st.last_dwm_dark = Some(dark);
                                true
                            } else {
                                false
                            }
                        })
                        .unwrap_or(false);
                        if need {
                            apply_dwm_frame(hwnd, dark);
                        }
                    }
                    PostAction::SetTitle(title) => {
                        SetWindowTextW(hwnd, wide(title).as_ptr());
                    }
                    PostAction::ApplyThemeAndTitle(dark, title) => {
                        let need = with_settings_mut(|st| {
                            if st.last_dwm_dark != Some(dark) {
                                st.last_dwm_dark = Some(dark);
                                true
                            } else {
                                false
                            }
                        })
                        .unwrap_or(false);
                        if need {
                            apply_dwm_frame(hwnd, dark);
                        }
                        SetWindowTextW(hwnd, wide(title).as_ptr());
                    }
                    PostAction::PreviewOsd(cb, snap) => {
                        cb(snap);
                    }
                    PostAction::LoadTabDevices(t) => {
                        // Load COM devices outside any SETTINGS borrow to avoid STA reentrant aliasing/UAF.
                        let devs = audio::list_playback_devices().unwrap_or_default();
                        let caps = if t == SettingsTab::DevicesAndLimits {
                            Some(audio::list_capture_devices().unwrap_or_default())
                        } else {
                            None
                        };
                        let updated = with_settings_mut(|st| {
                            if st.tab == t {
                                st.devices = devs;
                                if let Some(c) = caps {
                                    st.capture_devices = c;
                                }
                                st.clear_dev_icon_previews();
                                true
                            } else {
                                false
                            }
                        })
                        .unwrap_or(false);
                        if updated && IsWindow(hwnd) != 0 {
                            InvalidateRect(hwnd, ptr::null(), 0);
                        }
                    }
                    PostAction::PickAppToAdd => {
                        let Some((limit_hit, draft_snap, existing_keys)) = with_settings_ref(|st| {
                            let keys: Vec<String> = st
                                .draft
                                .app_hotkeys
                                .iter()
                                .map(|h| audio::unicode_key(&h.target_key))
                                .collect();
                            (
                                st.draft.app_hotkeys.len() >= crate::ui::MAX_APP_HOTKEYS,
                                st.draft.clone(),
                                keys,
                            )
                        }) else {
                            return 0;
                        };
                        if limit_hit {
                            InvalidateRect(hwnd, ptr::null(), 0);
                            return 0;
                        }
                        // Call out-of-proc COM list_sessions with NO active SETTINGS borrow.
                        let candidates: Vec<(String, String)> = audio::list_sessions(None, &draft_snap)
                            .unwrap_or_default()
                            .into_iter()
                            .filter(|s| {
                                let sk = audio::unicode_key(&s.key);
                                !s.is_system_sounds && !existing_keys.iter().any(|k| *k == sk)
                            })
                            .map(|s| (s.key, s.display_name))
                            .collect();
                        if candidates.is_empty() {
                            if IsWindow(hwnd) != 0 {
                                if with_settings_mut(|st| {
                                    st.app_pick_hint_until = GetTickCount64().saturating_add(4000);
                                })
                                .is_some()
                                {
                                    SetTimer(hwnd, TIMER_APP_HINT, 4050, ptr::null_mut());
                                    InvalidateRect(hwnd, ptr::null(), 0);
                                }
                            }
                        } else {
                            let menu = CreatePopupMenu();
                            if !menu.is_null() {
                                for (i, (_, label)) in candidates.iter().enumerate() {
                                    let esc = crate::ui::escape_menu_amp(label);
                                    AppendMenuW(menu, MF_STRING, 100 + i, wide(&esc).as_ptr());
                                }
                                let mut pt = Point::default();
                                GetCursorPos(&mut pt);
                                SetForegroundWindow(hwnd);
                                let cmd = TrackPopupMenu(menu, TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD, pt.x, pt.y, 0, hwnd, ptr::null()) as usize;
                                PostMessageW(hwnd, WM_NULL, 0, 0);
                                DestroyMenu(menu);
                                if IsWindow(hwnd) != 0 {
                                    with_settings_mut(|st| {
                                        st.pressed_idx = None;
                                        if cmd >= 100 && st.draft.app_hotkeys.len() < crate::ui::MAX_APP_HOTKEYS {
                                            if let Some((key, label)) = candidates.get(cmd - 100) {
                                                let key_norm = audio::unicode_key(key);
                                                if !st.draft.app_hotkeys.iter().any(|h| audio::unicode_key(&h.target_key) == key_norm) {
                                                    st.draft.app_hotkeys.push(EntityHotkey {
                                                        target_key: key.clone(),
                                                        label: label.clone(),
                                                        primary_hotkey: String::new(),
                                                        secondary_hotkey: String::new(),
                                                        mute_hotkey: String::new(),
                                                        vol_up_hotkey: String::new(),
                                                        vol_down_hotkey: String::new(),
                                                    });
                                                    st.hotkey_counts_dirty = true;
                                                }
                                            }
                                        }
                                    });
                                    InvalidateRect(hwnd, ptr::null(), 0);
                                }
                            }
                        }
                    }
                    PostAction::PickDeviceToAdd => {
                        let candidates: Vec<(String, String)> = with_settings_ref(|st| {
                            st.devices
                                .iter()
                                .filter(|d| !st.draft.device_hotkeys.iter().any(|h| h.target_key.eq_ignore_ascii_case(&d.id)))
                                .map(|d| (d.id.clone(), d.name.clone()))
                                .collect()
                        })
                        .unwrap_or_default();
                        if !candidates.is_empty() {
                            let menu = CreatePopupMenu();
                            if !menu.is_null() {
                                for (i, (_, label)) in candidates.iter().enumerate() {
                                    let esc = crate::ui::escape_menu_amp(label);
                                    AppendMenuW(menu, MF_STRING, 200 + i, wide(&esc).as_ptr());
                                }
                                let mut pt = Point::default();
                                GetCursorPos(&mut pt);
                                SetForegroundWindow(hwnd);
                                let cmd = TrackPopupMenu(menu, TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD, pt.x, pt.y, 0, hwnd, ptr::null()) as usize;
                                PostMessageW(hwnd, WM_NULL, 0, 0);
                                DestroyMenu(menu);
                                if IsWindow(hwnd) != 0 {
                                    with_settings_mut(|st| {
                                        st.pressed_idx = None;
                                        if cmd >= 200 {
                                            if let Some((id, label)) = candidates.get(cmd - 200) {
                                                if !st.draft.device_hotkeys.iter().any(|h| h.target_key.eq_ignore_ascii_case(id)) {
                                                    st.draft.device_hotkeys.push(EntityHotkey {
                                                        target_key: id.clone(),
                                                        label: label.clone(),
                                                        primary_hotkey: String::new(),
                                                        secondary_hotkey: String::new(),
                                                        mute_hotkey: String::new(),
                                                        vol_up_hotkey: String::new(),
                                                        vol_down_hotkey: String::new(),
                                                    });
                                                    st.hotkey_counts_dirty = true;
                                                }
                                            }
                                        }
                                    });
                                    InvalidateRect(hwnd, ptr::null(), 0);
                                }
                            }
                        }
                    }
                    PostAction::PickDeviceMic { output_id, output_name } => {
                        // Refresh live capture devices on open so newly plugged USB/BT mics appear immediately.
                        let fresh_caps = audio::list_capture_devices().unwrap_or_default();
                        let Some((cur_mic_id, cur_mic_name, is_en)) = with_settings_mut(|st| {
                            st.capture_devices = fresh_caps.clone();
                            let linked = st.draft.get_device_mic(&output_id);
                            (
                                linked.map(|m| m.mic_id.clone()).unwrap_or_default(),
                                linked.map(|m| m.mic_name.clone()).unwrap_or_default(),
                                st.draft.language == AppLang::En,
                            )
                        }) else {
                            return 0;
                        };
                        let menu = CreatePopupMenu();
                        if !menu.is_null() {
                            let none_flags = MF_STRING | if cur_mic_id.is_empty() { MF_CHECKED } else { 0 };
                            AppendMenuW(
                                menu,
                                none_flags,
                                400,
                                wide(if is_en { "Don't switch" } else { "Не переключать" }).as_ptr(),
                            );
                            AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
                            let mut found_cur = cur_mic_id.is_empty();
                            for (i, cap) in fresh_caps.iter().enumerate() {
                                let active = !cur_mic_id.is_empty() && cap.id.eq_ignore_ascii_case(&cur_mic_id);
                                if active {
                                    found_cur = true;
                                }
                                let disp = if cap.is_default {
                                    if is_en {
                                        format!("{} (current)", cap.name)
                                    } else {
                                        format!("{} (текущий)", cap.name)
                                    }
                                } else {
                                    cap.name.clone()
                                };
                                let flags = MF_STRING | if active { MF_CHECKED } else { 0 };
                                let esc = crate::ui::escape_menu_amp(&disp);
                                AppendMenuW(menu, flags, 401 + i, wide(&esc).as_ptr());
                            }
                            if !found_cur {
                                let base = if cur_mic_name.trim().is_empty() {
                                    cur_mic_id.as_str()
                                } else {
                                    cur_mic_name.as_str()
                                };
                                let label = if is_en {
                                    format!("{base} (offline)")
                                } else {
                                    format!("{base} (отключен)")
                                };
                                let esc = crate::ui::escape_menu_amp(&label);
                                AppendMenuW(menu, MF_STRING | MF_CHECKED | MF_GRAYED, 0, wide(&esc).as_ptr());
                            }
                            if fresh_caps.is_empty() {
                                AppendMenuW(
                                    menu,
                                    MF_STRING | MF_GRAYED,
                                    0,
                                    wide(if is_en { "No active microphones" } else { "Нет активных микрофонов" }).as_ptr(),
                                );
                            }
                            let mut pt = Point::default();
                            GetCursorPos(&mut pt);
                            SetForegroundWindow(hwnd);
                            let cmd = TrackPopupMenu(menu, TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD, pt.x, pt.y, 0, hwnd, ptr::null()) as usize;
                            PostMessageW(hwnd, WM_NULL, 0, 0);
                            DestroyMenu(menu);
                            if IsWindow(hwnd) != 0 {
                                with_settings_mut(|st| {
                                    st.pressed_idx = None;
                                    if cmd == 400 {
                                        st.draft.set_device_mic(&output_id, output_name, String::new(), String::new());
                                    } else if cmd >= 401 {
                                        if let Some(cap) = fresh_caps.get(cmd - 401) {
                                            st.draft.set_device_mic(
                                                &output_id,
                                                output_name,
                                                cap.id.clone(),
                                                cap.name.clone(),
                                            );
                                        }
                                    }
                                });
                                InvalidateRect(hwnd, ptr::null(), 0);
                            }
                        }
                    }
                    PostAction::PickDeviceIcon(dev_idx) => {
                        let info_opt = with_settings_ref(|st| {
                            st.devices.get(dev_idx).map(|d| {
                                (
                                    d.id.clone(),
                                    st.draft.get_device_icon_spec(&d.id).to_string(),
                                    st.draft.language == AppLang::En,
                                )
                            })
                        })
                        .flatten();
                        if let Some((dev_id, cur_spec, is_en)) = info_opt {
                            let menu = CreatePopupMenu();
                            if !menu.is_null() {
                                for (i, &(pid, ru, en)) in icons::ICON_PRESETS.iter().enumerate() {
                                    let active = cur_spec.eq_ignore_ascii_case(pid);
                                    let flags = MF_STRING | if active { MF_CHECKED } else { 0 };
                                    AppendMenuW(menu, flags, 300 + i, wide(if is_en { en } else { ru }).as_ptr());
                                }
                                AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
                                let file_active = cur_spec.to_ascii_lowercase().starts_with("file:");
                                AppendMenuW(
                                    menu,
                                    MF_STRING | if file_active { MF_CHECKED } else { 0 },
                                    350,
                                    wide(if is_en { "Choose file (.ico)..." } else { "Выбрать файл (.ico)..." }).as_ptr(),
                                );
                                let mut pt = Point::default();
                                GetCursorPos(&mut pt);
                                SetForegroundWindow(hwnd);
                                let cmd = TrackPopupMenu(menu, TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD, pt.x, pt.y, 0, hwnd, ptr::null()) as usize;
                                PostMessageW(hwnd, WM_NULL, 0, 0);
                                DestroyMenu(menu);
                                if IsWindow(hwnd) != 0 {
                                    with_settings_mut(|st| st.pressed_idx = None);
                                    if cmd >= 300 && cmd < 300 + icons::ICON_PRESETS.len() {
                                        let preset_id = icons::ICON_PRESETS[cmd - 300].0;
                                        with_settings_mut(|st| {
                                            st.draft.set_device_icon_spec(&dev_id, preset_id.to_string());
                                            st.clear_dev_icon_previews();
                                        });
                                        InvalidateRect(hwnd, ptr::null(), 0);
                                    } else if cmd == 350 {
                                        // Call modal file dialog with NO active SETTINGS borrow to avoid reentrant UB/UAF.
                                        let chosen_opt = icons::pick_ico_file_dialog(hwnd, is_en);
                                        if IsWindow(hwnd) != 0 {
                                            if let Some(chosen) = chosen_opt {
                                                with_settings_mut(|st| {
                                                    st.draft.set_device_icon_spec(&dev_id, format!("file:{chosen}"));
                                                    st.clear_dev_icon_previews();
                                                });
                                            }
                                            InvalidateRect(hwnd, ptr::null(), 0);
                                        }
                                    } else {
                                        InvalidateRect(hwnd, ptr::null(), 0);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            0
        }
        WM_RBUTTONUP => {
            let x = (l as u32 & 0xFFFF) as i16 as i32;
            let y = ((l as u32 >> 16) & 0xFFFF) as i16 as i32;
            if let Some((repaint, post_act)) = with_settings_mut(|st| st.handle_right_click(x, y)) {
                if let Some(pa) = post_act {
                    match pa {
                        PostAction::ApplyThemeFrame(dark) => {
                            let need = with_settings_mut(|st| {
                                if st.last_dwm_dark != Some(dark) {
                                    st.last_dwm_dark = Some(dark);
                                    true
                                } else {
                                    false
                                }
                            })
                            .unwrap_or(false);
                            if need {
                                apply_dwm_frame(hwnd, dark);
                            }
                        }
                        PostAction::SetTitle(title) => {
                            SetWindowTextW(hwnd, wide(title).as_ptr());
                        }
                        _ => {}
                    }
                }
                if repaint {
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
            }
            0
        }
        WM_MOUSEWHEEL => {
            let scrolled = with_settings_mut(|st| {
                if st.editing_step.is_some() {
                    st.commit_active_step();
                }
                let delta = ((w >> 16) & 0xFFFF) as i16 as i32;
                let s = st.scale();
                let notches = (delta.abs() / 120).max(1);
                let step = ((44.0 * s).round() as i32) * notches;
                let dir = if delta > 0 { -step } else { step };
                let prev = st.scroll_y;
                st.scroll_y = (st.scroll_y + dir).clamp(0, st.max_scroll);
                let changed = st.scroll_y != prev;
                if changed {
                    st.recalc_hover = true;
                }
                changed
            })
            .unwrap_or(false);
            InvalidateRect(hwnd, ptr::null(), 0);
            if scrolled {
                UpdateWindow(hwnd);
            }
            0
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            if msg == WM_SYSKEYDOWN && with_settings_ref(|st| st.recording.is_none()).unwrap_or(true) {
                return DefWindowProcW(hwnd, msg, w, l);
            }
            let should_close = with_settings_mut(|st| {
                let ctrl = GetKeyState(VK_CONTROL) < 0;
                if let Some(slot) = st.recording.clone() {
                    let mut mods = 0u32;
                    if ctrl { mods |= MOD_CONTROL; }
                    if GetKeyState(VK_MENU) < 0 { mods |= MOD_ALT; }
                    if GetKeyState(VK_SHIFT) < 0 { mods |= MOD_SHIFT; }
                    if GetKeyState(VK_LWIN) < 0 || GetKeyState(VK_RWIN) < 0 { mods |= MOD_WIN; }
                    if w == VK_ESCAPE {
                        st.recording = None;
                    } else if (w == VK_DELETE || w == VK_BACK) && mods == 0 {
                        st.set_slot_str(slot, String::new());
                        st.recording = None;
                    } else if let Some(hk) = format_hotkey_from_vk(mods, w as u32) {
                        st.set_slot_str(slot, hk);
                        st.recording = None;
                    }
                    InvalidateRect(hwnd, ptr::null(), 0);
                    false
                } else if let Some((sid, ref mut txt, ref mut cur, ref mut sel_all)) = st.editing_step {
                    let allow_minus = stepper_allows_minus(sid);
                    if w == VK_ESCAPE {
                        st.editing_step = None;
                    } else if w == VK_RETURN {
                        st.commit_active_step();
                    } else if w == VK_A && ctrl {
                        *sel_all = true;
                    } else if w == VK_X && ctrl {
                        if *sel_all {
                            let snap = txt.clone();
                            clipboard_write_text(hwnd, &snap);
                            txt.clear();
                            *cur = 0;
                            *sel_all = false;
                        }
                    } else if w == VK_C && ctrl {
                        let snap = txt.clone();
                        clipboard_write_text(hwnd, &snap);
                    } else if w == VK_V && ctrl {
                        if let Some(clip) = clipboard_read_text(hwnd) {
                            let has_valid = clip.chars().any(|ch| ch.is_ascii_digit() || (allow_minus && ch == '-'));
                            if *sel_all && has_valid {
                                txt.clear();
                                *cur = 0;
                                *sel_all = false;
                            }
                            for ch in clip.chars() {
                                if ch.is_ascii_digit() || (allow_minus && ch == '-') {
                                    if ch == '-' {
                                        if !txt.starts_with('-') && *cur == 0 {
                                            txt.insert(0, '-');
                                            *cur = 1;
                                        }
                                    } else if txt.chars().count() < 8 {
                                        let b = byte_idx_at(txt, *cur);
                                        txt.insert(b, ch);
                                        *cur += 1;
                                    }
                                }
                            }
                        }
                    } else if w == VK_BACK {
                        if *sel_all {
                            txt.clear();
                            *cur = 0;
                            *sel_all = false;
                        } else if *cur > 0 {
                            let b0 = byte_idx_at(txt, *cur - 1);
                            let b1 = byte_idx_at(txt, *cur);
                            txt.replace_range(b0..b1, "");
                            *cur -= 1;
                        }
                    } else if w == VK_DELETE {
                        if *sel_all {
                            txt.clear();
                            *cur = 0;
                            *sel_all = false;
                        } else if *cur < txt.chars().count() {
                            let b0 = byte_idx_at(txt, *cur);
                            let b1 = byte_idx_at(txt, *cur + 1);
                            txt.replace_range(b0..b1, "");
                        }
                    } else if w == VK_LEFT {
                        if *sel_all { *cur = 0; *sel_all = false; } else { *cur = cur.saturating_sub(1); }
                    } else if w == VK_RIGHT {
                        if *sel_all { *cur = txt.chars().count(); *sel_all = false; } else { *cur = (*cur + 1).min(txt.chars().count()); }
                    } else if w == VK_HOME {
                        *cur = 0;
                        *sel_all = false;
                    } else if w == VK_END {
                        *cur = txt.chars().count();
                        *sel_all = false;
                    }
                    InvalidateRect(hwnd, ptr::null(), 0);
                    false
                } else if let Some(tf) = st.focused_text.clone() {
                    if w == VK_ESCAPE || w == VK_RETURN {
                        st.focused_text = None;
                    } else {
                        let sel_all = st.text_sel_all;
                        let target = match tf {
                            TextField::SystemSoundsName => &mut st.draft.system_sounds_name,
                            TextField::MusicAppName => &mut st.draft.music_app_name,
                        };
                        let len = target.chars().count();
                        let cur = st.text_cursor.min(len);
                        if w == VK_A && ctrl {
                            st.text_sel_all = true;
                        } else if w == VK_LEFT {
                            if sel_all {
                                st.text_cursor = 0;
                                st.text_sel_all = false;
                            } else {
                                st.text_cursor = cur.saturating_sub(1);
                            }
                        } else if w == VK_RIGHT {
                            if sel_all {
                                st.text_cursor = len;
                                st.text_sel_all = false;
                            } else {
                                st.text_cursor = (cur + 1).min(len);
                            }
                        } else if w == VK_HOME {
                            st.text_cursor = 0;
                            st.text_sel_all = false;
                        } else if w == VK_END {
                            st.text_cursor = len;
                            st.text_sel_all = false;
                        } else if w == VK_DELETE {
                            if sel_all {
                                target.clear();
                                st.text_cursor = 0;
                                st.text_sel_all = false;
                            } else if cur < len {
                                let b0 = byte_idx_at(target, cur);
                                let b1 = byte_idx_at(target, cur + 1);
                                target.replace_range(b0..b1, "");
                            }
                        } else if w == VK_X && ctrl {
                            if sel_all {
                                let snap = target.clone();
                                clipboard_write_text(hwnd, &snap);
                                target.clear();
                                st.text_cursor = 0;
                                st.text_sel_all = false;
                            }
                        } else if w == VK_C && ctrl {
                            let snap = target.clone();
                            clipboard_write_text(hwnd, &snap);
                        } else if w == VK_V && ctrl {
                            if let Some(clip) = clipboard_read_text(hwnd) {
                                let has_valid = clip.chars().any(|ch| ch >= ' ' && ch != '\x7F');
                                let mut c = cur;
                                if sel_all && has_valid {
                                    target.clear();
                                    c = 0;
                                    st.text_sel_all = false;
                                }
                                for ch in clip.chars() {
                                    if ch >= ' ' && ch != '\x7F' && target.chars().count() < 260 {
                                        let b = byte_idx_at(target, c);
                                        target.insert(b, ch);
                                        c += 1;
                                    }
                                }
                                st.text_cursor = c;
                            }
                        }
                    }
                    InvalidateRect(hwnd, ptr::null(), 0);
                    false
                } else {
                    w == VK_ESCAPE
                }
            })
            .unwrap_or(false);
            if should_close {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            }
            0
        }
        WM_CHAR => {
            with_settings_mut(|st| {
                if let Some((sid, ref mut txt, ref mut cur, ref mut sel_all)) = st.editing_step {
                    let allow_minus = stepper_allows_minus(sid);
                    if let Some(ch) = char::from_u32(w as u32) {
                        if ch.is_ascii_digit() || (allow_minus && ch == '-') {
                            if *sel_all {
                                txt.clear();
                                *cur = 0;
                                *sel_all = false;
                            }
                            if ch == '-' {
                                if !txt.starts_with('-') && *cur == 0 {
                                    txt.insert(0, '-');
                                    *cur = 1;
                                }
                            } else if txt.chars().count() < 8 {
                                let b = byte_idx_at(txt, *cur);
                                txt.insert(b, ch);
                                *cur += 1;
                            }
                            InvalidateRect(hwnd, ptr::null(), 0);
                        }
                    }
                    return;
                }
                if let Some(tf) = st.focused_text.clone() {
                    let sel_all = st.text_sel_all;
                    let target = match tf {
                        TextField::SystemSoundsName => &mut st.draft.system_sounds_name,
                        TextField::MusicAppName => &mut st.draft.music_app_name,
                    };
                    let mut cur = st.text_cursor.min(target.chars().count());
                    if w == VK_BACK {
                        if sel_all {
                            target.clear();
                            st.text_cursor = 0;
                            st.text_sel_all = false;
                        } else if cur > 0 {
                            let b0 = byte_idx_at(target, cur - 1);
                            let b1 = byte_idx_at(target, cur);
                            target.replace_range(b0..b1, "");
                            st.text_cursor = cur - 1;
                        }
                    } else if w >= 0x20 && w != 0x7F {
                        if let Some(ch) = char::from_u32(w as u32) {
                            if sel_all {
                                target.clear();
                                cur = 0;
                                st.text_sel_all = false;
                            }
                            if target.chars().count() < 260 {
                                let b = byte_idx_at(target, cur);
                                target.insert(b, ch);
                                st.text_cursor = cur + 1;
                            }
                        }
                    }
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
            });
            0
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_client_size_scales_with_dpi() {
        assert_eq!(scaled_settings_client_size(0), (640, 560));
        assert_eq!(scaled_settings_client_size(96), (640, 560));
        assert_eq!(scaled_settings_client_size(120), (800, 700));
        assert_eq!(scaled_settings_client_size(144), (960, 840));
        assert_eq!(scaled_settings_client_size(192), (1280, 1120));
    }

    #[test]
    fn commit_stepper_text_allows_custom_ranges_and_rejects_garbage() {
        let mut cfg = AppConfig::default();
        assert!(commit_stepper_text(&mut cfg, StepId::VolumeStep, "45"));
        assert_eq!(cfg.volume_step, 45);
        assert!(commit_stepper_text(&mut cfg, StepId::WindowWidth, "1600"));
        assert_eq!(cfg.window_width, 1600);
        assert!(commit_stepper_text(&mut cfg, StepId::OsdSec, "300"));
        assert_eq!(cfg.osd_display_sec, 300);
        assert!(commit_stepper_text(&mut cfg, StepId::VolumeLimit, "5"));
        assert_eq!(cfg.volume_limit, 5);
        assert!(commit_stepper_text(&mut cfg, StepId::AgcTargetDb, "32"));
        assert_eq!(cfg.agc_target_db, -32);
        assert!(commit_stepper_text(&mut cfg, StepId::AgcTargetDb, "-72"));
        assert_eq!(cfg.agc_target_db, -72);
        assert!(commit_stepper_text(&mut cfg, StepId::AgcAttackMs, "1200"));
        assert_eq!(cfg.agc_attack_ms, 1200);
        assert!(commit_stepper_text(&mut cfg, StepId::AgcReleaseMs, "5500"));
        assert_eq!(cfg.agc_release_ms, 5500);
        assert!(commit_stepper_text(&mut cfg, StepId::AgcMaxBoostDb, "48"));
        assert_eq!(cfg.agc_max_boost_db, 48);
        assert!(commit_stepper_text(&mut cfg, StepId::AgcMaxCutDb, "48"));
        assert_eq!(cfg.agc_max_cut_db, MAX_AGC_CUT_DB);
        assert!(commit_stepper_text(&mut cfg, StepId::AgcGateDb, "64"));
        assert_eq!(cfg.agc_gate_db, -64);
        assert!(commit_stepper_text(&mut cfg, StepId::AgcHoldMs, "900"));
        assert_eq!(cfg.agc_hold_ms, 900);
        assert!(commit_stepper_text(&mut cfg, StepId::AgcReturnMs, "3000"));
        assert_eq!(cfg.agc_return_ms, 3000);
        // Empty input resets that parameter back to AppConfig::default().
        let def = AppConfig::default();
        assert!(commit_stepper_text(&mut cfg, StepId::AgcTargetDb, ""));
        assert_eq!(cfg.agc_target_db, def.agc_target_db);
        assert!(commit_stepper_text(&mut cfg, StepId::AgcReturnMs, "   "));
        assert_eq!(cfg.agc_return_ms, def.agc_return_ms);
        assert!(!commit_stepper_text(&mut cfg, StepId::AgcTargetDb, "-"));
        assert!(!commit_stepper_text(&mut cfg, StepId::VolumeStep, "abc"));
        assert_eq!(cfg.volume_step, 45);
    }

    #[test]
    fn reset_stepper_to_default_restores_all_fields() {
        let def = AppConfig::default();
        let mut cfg = AppConfig::default();
        cfg.volume_step = 15;
        cfg.window_width = 720;
        cfg.selected_screen_index = 2;
        cfg.osd_vertical_indent = 80;
        cfg.osd_horizontal_indent = 64;
        cfg.osd_display_sec = 9;
        cfg.volume_limit = 55;
        cfg.agc_target_db = -30;
        cfg.agc_max_boost_db = 12;
        cfg.agc_max_cut_db = 10;
        cfg.agc_attack_ms = 120;
        cfg.agc_release_ms = 1200;
        cfg.agc_gate_db = -70;
        cfg.agc_hold_ms = 800;
        cfg.agc_return_ms = 2500;

        for id in [
            StepId::VolumeStep,
            StepId::WindowWidth,
            StepId::ScreenIndex,
            StepId::OsdVIndent,
            StepId::OsdHIndent,
            StepId::OsdSec,
            StepId::VolumeLimit,
            StepId::AgcTargetDb,
            StepId::AgcMaxBoostDb,
            StepId::AgcMaxCutDb,
            StepId::AgcAttackMs,
            StepId::AgcReleaseMs,
            StepId::AgcGateDb,
            StepId::AgcHoldMs,
            StepId::AgcReturnMs,
        ] {
            assert!(reset_stepper_to_default(&mut cfg, id));
            assert!(!reset_stepper_to_default(&mut cfg, id));
        }

        assert_eq!(cfg.volume_step, def.volume_step);
        assert_eq!(cfg.window_width, def.window_width);
        assert_eq!(cfg.selected_screen_index, def.selected_screen_index);
        assert_eq!(cfg.osd_vertical_indent, def.osd_vertical_indent);
        assert_eq!(cfg.osd_horizontal_indent, def.osd_horizontal_indent);
        assert_eq!(cfg.osd_display_sec, def.osd_display_sec);
        assert_eq!(cfg.volume_limit, def.volume_limit);
        assert_eq!(cfg.agc_target_db, def.agc_target_db);
        assert_eq!(cfg.agc_max_boost_db, def.agc_max_boost_db);
        assert_eq!(cfg.agc_max_cut_db, def.agc_max_cut_db);
        assert_eq!(cfg.agc_attack_ms, def.agc_attack_ms);
        assert_eq!(cfg.agc_release_ms, def.agc_release_ms);
        assert_eq!(cfg.agc_gate_db, def.agc_gate_db);
        assert_eq!(cfg.agc_hold_ms, def.agc_hold_ms);
        assert_eq!(cfg.agc_return_ms, def.agc_return_ms);
    }

    #[test]
    fn apply_step_scrub_delta_respects_bounds_and_updates_values() {
        let mut cfg = AppConfig::default();
        assert!(apply_step_scrub_delta(&mut cfg, StepId::AgcMaxCutDb, 100));
        assert_eq!(cfg.agc_max_cut_db, MAX_AGC_CUT_DB);
        assert!(!apply_step_scrub_delta(&mut cfg, StepId::AgcMaxCutDb, 5));

        assert!(apply_step_scrub_delta(&mut cfg, StepId::AgcTargetDb, 50));
        assert_eq!(cfg.agc_target_db, 0);
        assert!(!apply_step_scrub_delta(&mut cfg, StepId::AgcTargetDb, 1));

        assert!(apply_step_scrub_delta(&mut cfg, StepId::AgcAttackMs, -1000));
        assert_eq!(cfg.agc_attack_ms, MIN_AGC_TIME_MS);
        assert!(apply_step_scrub_delta(&mut cfg, StepId::AgcAttackMs, 25));
        assert_eq!(cfg.agc_attack_ms, 26);

        assert!(!apply_step_scrub_delta(&mut cfg, StepId::AgcReleaseMs, 0));
    }

    #[test]
    fn settings_bottom_bar_buttons_do_not_overlap_at_min_width() {
        for dpi in [96u32, 120, 144, 192] {
            let s = (dpi as f32) / 96.0;
            let (w, h) = scaled_settings_client_size(dpi);
            for reset_confirm in [false, true] {
                let (reset_rc, cancel_rc, apply_rc, save_rc) = bottom_bar_rects(w, h, s, reset_confirm);
                assert!(reset_rc.left > 0, "dpi={dpi} reset_confirm={reset_confirm}");
                assert!(reset_rc.right + 50 < cancel_rc.left, "dpi={dpi} reset_confirm={reset_confirm}");
                assert!(cancel_rc.right < apply_rc.left, "dpi={dpi} reset_confirm={reset_confirm}");
                assert!(apply_rc.right < save_rc.left, "dpi={dpi} reset_confirm={reset_confirm}");
                assert!(save_rc.right < w, "dpi={dpi} reset_confirm={reset_confirm}");
                let min_btn_w = (100.0 * s) as i32;
                for rc in [reset_rc, cancel_rc, apply_rc, save_rc] {
                    assert!(rc.right - rc.left >= min_btn_w, "dpi={dpi} rc width too small");
                }
            }
        }
    }

    #[test]
    fn build_device_profile_rows_orders_active_then_orphan_links_without_dups() {
        let active = vec![AudioDevice {
            id: "{out-1}".to_string(),
            name: "Headset Live".to_string(),
            volume: 50,
            muted: false,
            is_default: true,
            glyph: 0,
            icon_path: String::new(),
            form_factor: 0,
        }];
        let links = vec![
            DeviceMicLink {
                output_id: "{OUT-1}".to_string(),
                output_name: "Headset Old Name".to_string(),
                mic_id: "{mic-1}".to_string(),
                mic_name: "Mic 1".to_string(),
            },
            DeviceMicLink {
                output_id: "{out-off}".to_string(),
                output_name: "Dock Speakers".to_string(),
                mic_id: "{mic-2}".to_string(),
                mic_name: "Mic 2".to_string(),
            },
            DeviceMicLink {
                output_id: "{OUT-OFF}".to_string(),
                output_name: "Duplicate Dock".to_string(),
                mic_id: "{mic-3}".to_string(),
                mic_name: "Mic 3".to_string(),
            },
        ];
        let rows = build_device_profile_rows(&active, &links);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].output_id, "{out-1}");
        assert_eq!(rows[0].output_name, "Headset Live");
        assert_eq!(rows[0].active_dev_idx, Some(0));
        assert_eq!(rows[1].output_id, "{out-off}");
        assert_eq!(rows[1].output_name, "Dock Speakers");
        assert_eq!(rows[1].active_dev_idx, None);
    }

    #[test]
    fn settings_refcell_reentrancy_and_deferred_destroy_do_not_panic() {
        static CLOSED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        fn dummy_save(_: AppConfig) {}
        fn dummy_close() {
            CLOSED.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        CLOSED.store(false, std::sync::atomic::Ordering::SeqCst);
        SETTINGS_DEFERRED_DESTROY.set(false);
        SETTINGS_HWND.set(ptr::null_mut());
        SETTINGS.with(|c| {
            *c.borrow_mut() = Some(Box::new(SettingsState {
                hwnd: ptr::null_mut(),
                draft: AppConfig::default(),
                launch_at_startup: false,
                initial_launch_at_startup: false,
                devices: Vec::new(),
                capture_devices: Vec::new(),
                dev_icon_previews: Vec::new(),
                cached_palette: Palette::for_mode(false),
                last_dwm_dark: None,
                cached_hotkey_counts: HashMap::new(),
                hotkey_counts_dirty: true,
                gdi: SettingsGdiCache::empty(),
                tab: SettingsTab::General,
                hotkey_failures: Vec::new(),
                recording: None,
                focused_text: None,
                text_cursor: 0,
                text_sel_all: false,
                editing_step: None,
                step_scrub: None,
                hits: Vec::new(),
                hover_idx: None,
                pressed_idx: None,
                recalc_hover: false,
                tracking_mouse: false,
                scroll_y: 0,
                max_scroll: 0,
                scroll_drag: None,
                reset_confirm: false,
                app_pick_hint_until: 0,
                apply_feedback_until: 0,
                startup_err: None,
                on_save: dummy_save,
                on_close: dummy_close,
                on_preview_osd: dummy_save,
            }));
        });
        unsafe {
            let outer = with_settings_mut(|_| {
                assert!(settings_is_borrowed());
                assert!(with_settings_mut(|_| 1u32).is_none());
                assert!(with_settings_ref(|_| 1u32).is_none());
                SETTINGS_DEFERRED_DESTROY.set(true);
                drain_deferred_settings_destroy();
                assert!(!CLOSED.load(std::sync::atomic::Ordering::SeqCst));
                42u32
            });
            assert_eq!(outer, Some(42));
            assert!(CLOSED.load(std::sync::atomic::Ordering::SeqCst));
            assert!(settings_is_none());
            assert!(!SETTINGS_DEFERRED_DESTROY.get());
        }
    }
}
