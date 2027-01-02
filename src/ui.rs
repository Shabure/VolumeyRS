use crate::agc::{format_agc_status, AgcParams, AgcPreset, AgcState};
use crate::audio::{
    self, AgcHandle, AudioDevice, AudioSession, AudioWatcher, DragCache, LoopbackMeter,
    SessionLeveler, AUDIO_EV_DEFAULT, AUDIO_EV_DEVICES, AUDIO_EV_SESSIONS,
};
use crate::config::{
    ini_path_next_to_exe, load_config, parse_hotkey, save_config, AppConfig, AppLang, OsdPosition,
    MAX_AGC_DB, MAX_AGC_GAIN_DB, MAX_AGC_TIME_MS, MAX_OSD_SEC, MAX_WIN_HEIGHT, MAX_WIN_WIDTH,
    MIN_AGC_DB, MIN_AGC_GAIN_DB, MIN_AGC_TIME_MS, MIN_OSD_SEC, MIN_WIN_HEIGHT, MIN_WIN_WIDTH,
    MOD_NOREPEAT,
};
use crate::gdiplus::GpCanvas;
use crate::icons;
use crate::settings_ui;
use crate::theme::{apply_dwm_frame, effective_is_dark, is_light_taskbar, Palette};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::fs::File;
use std::io::Write;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, OnceLock};

const WM_NULL: u32 = 0x0000;
const WM_DESTROY: u32 = 0x0002;
const WM_ACTIVATE: u32 = 0x0006;
const WM_PAINT: u32 = 0x000F;
const WM_CLOSE: u32 = 0x0010;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_SETTINGCHANGE: u32 = 0x001A;
const WM_SETCURSOR: u32 = 0x0020;
const WM_TIMER: u32 = 0x0113;
const WM_COMMAND: u32 = 0x0111;
const WM_KEYDOWN: u32 = 0x0100;
const WM_CHAR: u32 = 0x0102;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_MBUTTONUP: u32 = 0x0208;
const WM_MOUSEWHEEL: u32 = 0x020A;
const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_CONTEXTMENU: u32 = 0x007B;
const WM_CAPTURECHANGED: u32 = 0x0215;
const WM_DPICHANGED: u32 = 0x02E0;
const WM_HOTKEY: u32 = 0x0312;
const WM_APP: u32 = 0x8000;
const WM_TRAY: u32 = WM_APP + 1;
const WM_SHOW_MIXER: u32 = WM_APP + 2;
const WM_AUDIO_EVENT: u32 = WM_APP + 3;
const WM_AUDIO_VOL_CHANGED: u32 = WM_APP + 4;
const WM_APP_DEFERRED_REPAINT: u32 = WM_APP + 11;
const WM_APP_DEFERRED_THEME: u32 = WM_APP + 12;
const WM_APP_DEFERRED_DPI: u32 = WM_APP + 13;
const WM_APP_DEFERRED_DEACTIVATE: u32 = WM_APP + 14;
const WM_APP_DEFERRED_OSD_CLEAR: u32 = WM_APP + 15;
const WM_APP_DEFERRED_SETTINGS_SAVED: u32 = WM_APP + 16;
const WM_APP_DEFERRED_PREVIEW_OSD: u32 = WM_APP + 17;
const MONITOR_DEFAULTTONEAREST: u32 = 2;
const HTCLIENT: u32 = 1;
const TME_LEAVE: u32 = 0x0000_0002;
const SM_CXSMICON: i32 = 49;
const SM_CYSMICON: i32 = 50;

const NIM_ADD: u32 = 0;
const NIM_MODIFY: u32 = 1;
const NIM_DELETE: u32 = 2;
const NIF_MESSAGE: u32 = 0x01;
const NIF_ICON: u32 = 0x02;
const NIF_TIP: u32 = 0x04;

const WS_POPUP: u32 = 0x8000_0000;
const WS_EX_TOPMOST: u32 = 0x0000_0008;
const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
const SW_HIDE: i32 = 0;
const SW_SHOW: i32 = 5;
const SWP_NOSIZE: u32 = 0x0001;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_NOACTIVATE: u32 = 0x0010;
const SWP_SHOWWINDOW: u32 = 0x0040;
const HWND_TOPMOST: isize = -1;
const HWND_NOTOPMOST: isize = -2;
const SPI_GETWORKAREA: u32 = 0x0030;
const TPM_RIGHTALIGN: u32 = 0x0008;
const TPM_BOTTOMALIGN: u32 = 0x0020;
const TPM_RETURNCMD: u32 = 0x0100;
const MF_STRING: u32 = 0x0000;
const MF_SEPARATOR: u32 = 0x0800;
const MF_CHECKED: u32 = 0x0008;
const TRANSPARENT_BK: i32 = 1;
const DT_LEFT: u32 = 0x0000;
const DT_RIGHT: u32 = 0x0002;
const DT_SINGLELINE: u32 = 0x0020;
const DT_VCENTER: u32 = 0x0004;
const DT_END_ELLIPSIS: u32 = 0x8000;
const DT_CENTER: u32 = 0x0001;
const DT_NOPREFIX: u32 = 0x0000_0800;
const BI_RGB: u32 = 0;
const DIB_RGB_COLORS: u32 = 0;
const SRCCOPY: u32 = 0x00CC_0020;
const SHGFI_ICON: u32 = 0x0000_0100;
const SHGFI_SMALLICON: u32 = 0x0000_0001;
const DI_NORMAL: u32 = 0x0003;
const VK_BACK: usize = 0x08;
const VK_RETURN: usize = 0x0D;
const VK_SHIFT: i32 = 0x10;
const VK_CONTROL: i32 = 0x11;
const VK_ESCAPE: usize = 0x1B;
const VK_END: usize = 0x23;
const VK_HOME: usize = 0x24;
const VK_LEFT: usize = 0x25;
const VK_RIGHT: usize = 0x27;
const VK_DELETE: usize = 0x2E;
const VK_A: usize = 0x41;
const VK_C: usize = 0x43;
const VK_V: usize = 0x56;
const VK_X: usize = 0x58;
const CF_UNICODETEXT: u32 = 13;
const GMEM_MOVEABLE: u32 = 0x0002;
pub(crate) const MAX_APP_HOTKEYS: usize = 130; // 100 + 130*3 = 490 < HK_DEV_BASE (500)
const IDC_ARROW: usize = 32512;
const IDC_IBEAM: usize = 32513;
const IDC_SIZENWSE: usize = 32642;
const IDC_SIZENESW: usize = 32643;
const IDC_SIZEWE: usize = 32644;
const IDC_SIZENS: usize = 32645;
const IDC_SIZEALL: usize = 32646;
const IDC_HAND: usize = 32649;
const RESIZE_LEFT: u8 = 1;
const RESIZE_RIGHT: u8 = 2;
const RESIZE_TOP: u8 = 4;
const RESIZE_BOTTOM: u8 = 8;
const MAX_ICON_CACHE: usize = 64;

const HK_CYCLE_DEVICES: i32 = 1;
const HK_OPEN_MIXER: i32 = 2;
const HK_VOL_UP: i32 = 3;
const HK_VOL_DOWN: i32 = 4;
const HK_MUTE: i32 = 5;
const HK_FG_UP: i32 = 6;
const HK_FG_DOWN: i32 = 7;
const HK_FG_MUTE: i32 = 8;
const HK_AGC_TOGGLE: i32 = 9;
const HK_APP_BASE: i32 = 100; // stride 3: up, down, mute
const HK_DEV_BASE: i32 = 500; // stride 4: activate, mute, vol_up, vol_down

const CMD_OPEN_MIXER: usize = 1001;
const CMD_CYCLE_DEV: usize = 1002;
const CMD_MUTE: usize = 1003;
const CMD_SETTINGS: usize = 1004;
const CMD_EDIT_INI: usize = 1005;
const CMD_RELOAD_INI: usize = 1006;
const CMD_EXIT: usize = 1007;
const CMD_WIN_SOUND_SETTINGS: usize = 1008;
const CMD_SOUND_CPL: usize = 1009;
const CMD_TOGGLE_AGC: usize = 1010;
const CMD_TOGGLE_TRAY_DEV_ICON: usize = 1011;
const CMD_HOTKEY_CONFLICTS: usize = 1012;
const CMD_DEV_BASE: usize = 2000;

const TIMER_OSD_HIDE: usize = 10;
const TIMER_SMOKE_EXIT: usize = 11;
const TIMER_AUDIO_COALESCE: usize = 12;
const TIMER_AGC: usize = 13;
const TIMER_POPUP_SYNC: usize = 14;
const TIMER_DEBOUNCE_SAVE: usize = 15;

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
struct Msg {
    hwnd: *mut c_void,
    message: u32,
    w_param: usize,
    l_param: isize,
    time: u32,
    pt: Point,
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct Rect {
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

#[repr(C)]
struct NotifyIconDataW {
    cb_size: u32,
    h_wnd: *mut c_void,
    u_id: u32,
    u_flags: u32,
    u_callback_message: u32,
    h_icon: *mut c_void,
    sz_tip: [u16; 128],
    dw_state: u32,
    dw_state_mask: u32,
    sz_info: [u16; 256],
    u_timeout_or_version: u32,
    sz_info_title: [u16; 64],
    dw_info_flags: u32,
}

impl NotifyIconDataW {
    fn new(
        h_wnd: *mut c_void,
        u_id: u32,
        u_flags: u32,
        u_callback_message: u32,
        h_icon: *mut c_void,
        sz_tip: [u16; 128],
    ) -> Self {
        let mut nid: Self = unsafe { std::mem::zeroed() };
        nid.cb_size = std::mem::size_of::<Self>() as u32;
        nid.h_wnd = h_wnd;
        nid.u_id = u_id;
        nid.u_flags = u_flags;
        nid.u_callback_message = u_callback_message;
        nid.h_icon = h_icon;
        nid.sz_tip = sz_tip;
        nid
    }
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
struct ShFileInfoW {
    h_icon: *mut c_void,
    i_icon: i32,
    dw_attributes: u32,
    sz_display_name: [u16; 260],
    sz_type_name: [u16; 80],
}

#[repr(C)]
struct MonitorInfo {
    cb_size: u32,
    rc_monitor: Rect,
    rc_work: Rect,
    dw_flags: u32,
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
struct Size {
    cx: i32,
    cy: i32,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    fn LoadLibraryW(name: *const u16) -> *mut c_void;
    fn GetProcAddress(hmod: *mut c_void, name: *const u8) -> *mut c_void;
    fn GetTickCount64() -> u64;
    fn GlobalAlloc(flags: u32, bytes: usize) -> *mut c_void;
    fn GlobalFree(hmem: *mut c_void) -> *mut c_void;
    fn GlobalLock(hmem: *mut c_void) -> *mut c_void;
    fn GlobalUnlock(hmem: *mut c_void) -> i32;
    fn GlobalSize(hmem: *mut c_void) -> usize;
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(wc: *const WndClassExW) -> u16;
    fn CreateWindowExW(
        ex_style: u32,
        class_name: *const u16,
        window_name: *const u16,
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
    fn ShowWindow(hwnd: *mut c_void, cmd: i32) -> i32;
    fn IsWindowVisible(hwnd: *mut c_void) -> i32;
    fn SetForegroundWindow(hwnd: *mut c_void) -> i32;
    fn GetForegroundWindow() -> *mut c_void;
    fn SetWindowPos(hwnd: *mut c_void, after: *mut c_void, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
    fn GetWindowRect(hwnd: *mut c_void, rect: *mut Rect) -> i32;
    fn ScreenToClient(hwnd: *mut c_void, pt: *mut Point) -> i32;
    fn InvalidateRect(hwnd: *mut c_void, rect: *const Rect, erase: i32) -> i32;
    fn UpdateWindow(hwnd: *mut c_void) -> i32;
    fn BeginPaint(hwnd: *mut c_void, ps: *mut PaintStruct) -> *mut c_void;
    fn EndPaint(hwnd: *mut c_void, ps: *const PaintStruct) -> i32;
    fn GetClientRect(hwnd: *mut c_void, rect: *mut Rect) -> i32;
    fn GetMessageW(msg: *mut Msg, hwnd: *mut c_void, min: u32, max: u32) -> i32;
    fn TranslateMessage(msg: *const Msg) -> i32;
    fn DispatchMessageW(msg: *const Msg) -> isize;
    fn PostQuitMessage(code: i32);
    fn PostMessageW(hwnd: *mut c_void, msg: u32, w: usize, l: isize) -> i32;
    fn RegisterWindowMessageW(s: *const u16) -> u32;
    fn LoadCursorW(inst: *mut c_void, name: usize) -> *mut c_void;
    fn SetCursor(hcursor: *mut c_void) -> *mut c_void;
    fn GetKeyState(vk: i32) -> i16;
    fn TrackMouseEvent(tme: *mut TrackMouseEvent) -> i32;
    fn GetSystemMetrics(idx: i32) -> i32;
    fn CreateIconFromResourceEx(
        presbits: *const u8,
        dw_res_size: u32,
        f_icon: i32,
        dw_ver: u32,
        cx_desired: i32,
        cy_desired: i32,
        flags: u32,
    ) -> *mut c_void;
    fn CreateIconIndirect(info: *const IconInfo) -> *mut c_void;
    fn DestroyIcon(icon: *mut c_void) -> i32;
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
    fn SystemParametersInfoW(action: u32, param: u32, pv: *mut c_void, winini: u32) -> i32;
    fn DrawTextW(hdc: *mut c_void, text: *const u16, count: i32, rect: *mut Rect, fmt: u32) -> i32;
    fn SetCapture(hwnd: *mut c_void) -> *mut c_void;
    fn ReleaseCapture() -> i32;
    fn RegisterHotKey(hwnd: *mut c_void, id: i32, mods: u32, vk: u32) -> i32;
    fn UnregisterHotKey(hwnd: *mut c_void, id: i32) -> i32;
    fn SetTimer(hwnd: *mut c_void, id: usize, ms: u32, func: *mut c_void) -> usize;
    fn KillTimer(hwnd: *mut c_void, id: usize) -> i32;
    fn GetDpiForWindow(hwnd: *mut c_void) -> u32;
    fn EnumDisplayMonitors(
        hdc: *mut c_void,
        lprc_clip: *const Rect,
        lpfn_enum: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut Rect, isize) -> i32,
        dw_data: isize,
    ) -> i32;
    fn GetMonitorInfoW(h_mon: *mut c_void, lpmi: *mut MonitorInfo) -> i32;
    fn MonitorFromPoint(pt: Point, flags: u32) -> *mut c_void;
    fn OpenClipboard(hwnd: *mut c_void) -> i32;
    fn CloseClipboard() -> i32;
    fn EmptyClipboard() -> i32;
    fn GetClipboardData(fmt: u32) -> *mut c_void;
    fn SetClipboardData(fmt: u32, hmem: *mut c_void) -> *mut c_void;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: *mut c_void) -> *mut c_void;
    fn DeleteDC(hdc: *mut c_void) -> i32;
    fn CreateCompatibleBitmap(hdc: *mut c_void, w: i32, h: i32) -> *mut c_void;
    fn CreateDIBSection(
        hdc: *mut c_void,
        bmi: *const BitmapInfo,
        usage: u32,
        bits: *mut *mut c_void,
        section: *mut c_void,
        offset: u32,
    ) -> *mut c_void;
    fn CreateBitmap(w: i32, h: i32, planes: u32, bpp: u32, bits: *const c_void) -> *mut c_void;
    fn SelectObject(hdc: *mut c_void, obj: *mut c_void) -> *mut c_void;
    fn DeleteObject(obj: *mut c_void) -> i32;
    fn BitBlt(dst: *mut c_void, x: i32, y: i32, w: i32, h: i32, src: *mut c_void, sx: i32, sy: i32, rop: u32) -> i32;
    fn SaveDC(hdc: *mut c_void) -> i32;
    fn RestoreDC(hdc: *mut c_void, saved: i32) -> i32;
    fn IntersectClipRect(hdc: *mut c_void, l: i32, t: i32, r: i32, b: i32) -> i32;
    fn SetBkMode(hdc: *mut c_void, mode: i32) -> i32;
    fn SetTextColor(hdc: *mut c_void, color: u32) -> u32;
    fn CreateFontW(
        height: i32,
        width: i32,
        esc: i32,
        orient: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strike: u32,
        charset: u32,
        out_prec: u32,
        clip_prec: u32,
        quality: u32,
        pitch: u32,
        face: *const u16,
    ) -> *mut c_void;
    fn GetTextExtentPoint32W(hdc: *mut c_void, text: *const u16, len: i32, sz: *mut Size) -> i32;
    fn GdiFlush() -> i32;
}

#[link(name = "shell32")]
extern "system" {
    fn Shell_NotifyIconW(msg: u32, data: *const NotifyIconDataW) -> i32;
    fn SHGetFileInfoW(path: *const u16, attrs: u32, sfi: *mut ShFileInfoW, cb: u32, flags: u32) -> usize;
    fn ShellExecuteW(
        hwnd: *mut c_void,
        op: *const u16,
        file: *const u16,
        params: *const u16,
        dir: *const u16,
        show: i32,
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

pub(crate) fn measure_text_width(hdc: *mut c_void, text: &str) -> i32 {
    if text.is_empty() {
        return 0;
    }
    let w = wide(text);
    let mut sz = Size::default();
    unsafe {
        if GetTextExtentPoint32W(hdc, w.as_ptr(), (w.len() as i32) - 1, &mut sz) != 0 {
            sz.cx.max(0)
        } else {
            0
        }
    }
}

pub(crate) fn clipboard_read_text(hwnd: *mut c_void) -> Option<String> {
    unsafe {
        if OpenClipboard(hwnd) == 0 {
            return None;
        }
        let h = GetClipboardData(CF_UNICODETEXT);
        let out = if !h.is_null() {
            let p = GlobalLock(h) as *const u16;
            if !p.is_null() {
                let max_u16 = (GlobalSize(h) / 2).min(512);
                let mut len = 0usize;
                while len < max_u16 && *p.add(len) != 0 {
                    len += 1;
                }
                let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, len));
                GlobalUnlock(h);
                Some(s)
            } else {
                None
            }
        } else {
            None
        };
        CloseClipboard();
        out
    }
}

pub(crate) fn clipboard_write_text(hwnd: *mut c_void, text: &str) {
    let w = wide(text);
    let bytes = w.len() * 2;
    unsafe {
        let h = GlobalAlloc(GMEM_MOVEABLE, bytes);
        if h.is_null() {
            return;
        }
        let p = GlobalLock(h) as *mut u16;
        if p.is_null() {
            GlobalFree(h);
            return;
        }
        ptr::copy_nonoverlapping(w.as_ptr(), p, w.len());
        GlobalUnlock(h);
        if OpenClipboard(hwnd) == 0 {
            GlobalFree(h);
            return;
        }
        EmptyClipboard();
        if SetClipboardData(CF_UNICODETEXT, h).is_null() {
            GlobalFree(h);
        }
        CloseClipboard();
    }
}

fn set_dpi_aware() {
    unsafe {
        let user32 = GetModuleHandleW(wide("user32.dll").as_ptr());
        if !user32.is_null() {
            let p = GetProcAddress(user32, b"SetProcessDpiAwarenessContext\0".as_ptr());
            if !p.is_null() {
                type FnSetDpi = unsafe extern "system" fn(isize) -> i32;
                let func: FnSetDpi = std::mem::transmute(p);
                let _ = func(-4isize);
            }
        }
    }
}

struct MonitorPick {
    target_idx: usize,
    cur_idx: usize,
    first: Option<(Rect, *mut c_void)>,
    found: Option<(Rect, *mut c_void)>,
}

unsafe extern "system" fn monitor_enum_proc(
    h_mon: *mut c_void,
    _hdc: *mut c_void,
    _rc: *mut Rect,
    data: isize,
) -> i32 {
    let pick = &mut *(data as *mut MonitorPick);
    let mut mi = MonitorInfo {
        cb_size: std::mem::size_of::<MonitorInfo>() as u32,
        rc_monitor: Rect::default(),
        rc_work: Rect::default(),
        dw_flags: 0,
    };
    if GetMonitorInfoW(h_mon, &mut mi) != 0 {
        let pair = (mi.rc_work, h_mon);
        if pick.first.is_none() {
            pick.first = Some(pair);
        }
        if pick.cur_idx == pick.target_idx {
            pick.found = Some(pair);
            return 0;
        }
        pick.cur_idx += 1;
    }
    1
}

fn monitor_work_area_and_handle(screen_index: usize) -> (Rect, *mut c_void) {
    let mut pick = MonitorPick {
        target_idx: screen_index,
        cur_idx: 0,
        first: None,
        found: None,
    };
    unsafe {
        EnumDisplayMonitors(
            ptr::null_mut(),
            ptr::null(),
            monitor_enum_proc,
            &mut pick as *mut MonitorPick as isize,
        );
    }
    if let Some(pair) = pick.found.or(pick.first) {
        return pair;
    }
    let mut wa = Rect::default();
    unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut wa as *mut _ as *mut c_void, 0) };
    (wa, ptr::null_mut())
}

fn monitor_work_area(screen_index: usize) -> Rect {
    monitor_work_area_and_handle(screen_index).0
}

fn monitor_work_area_and_handle_for_point(pt: Point) -> Option<(Rect, *mut c_void)> {
    unsafe {
        let h_mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        if h_mon.is_null() {
            return None;
        }
        let mut mi = MonitorInfo {
            cb_size: std::mem::size_of::<MonitorInfo>() as u32,
            rc_monitor: Rect::default(),
            rc_work: Rect::default(),
            dw_flags: 0,
        };
        if GetMonitorInfoW(h_mon, &mut mi) != 0 {
            Some((mi.rc_work, h_mon))
        } else {
            None
        }
    }
}

fn monitor_work_area_for_cursor() -> Option<(Rect, Point)> {
    monitor_work_area_and_handle_for_cursor().map(|(wa, _, pt)| (wa, pt))
}

fn monitor_work_area_and_handle_for_cursor() -> Option<(Rect, *mut c_void, Point)> {
    unsafe {
        let mut pt = Point::default();
        if GetCursorPos(&mut pt) == 0 {
            return None;
        }
        monitor_work_area_and_handle_for_point(pt).map(|(wa, hm)| (wa, hm, pt))
    }
}

fn monitor_dpi_scale(h_mon: *mut c_void, fallback_hwnd: *mut c_void) -> f32 {
    if !h_mon.is_null() {
        type FnGetDpiForMonitor =
            unsafe extern "system" fn(*mut c_void, u32, *mut u32, *mut u32) -> i32;
        static FN_PTR: OnceLock<Option<usize>> = OnceLock::new();
        let ptr_opt = FN_PTR.get_or_init(|| unsafe {
            let h = LoadLibraryW(wide("shcore.dll").as_ptr());
            if h.is_null() {
                return None;
            }
            let p = GetProcAddress(h, b"GetDpiForMonitor\0".as_ptr());
            if p.is_null() {
                None
            } else {
                Some(p as usize)
            }
        });
        if let Some(addr) = ptr_opt {
            let mut dx = 0u32;
            let mut dy = 0u32;
            let hr = unsafe {
                let f: FnGetDpiForMonitor = std::mem::transmute(*addr);
                f(h_mon, 0, &mut dx, &mut dy)
            };
            if hr >= 0 && dx > 0 {
                return (dx as f32) / 96.0;
            }
        }
    }
    let dpi = if fallback_hwnd.is_null() {
        96
    } else {
        unsafe { GetDpiForWindow(fallback_hwnd) }
    };
    if dpi == 0 { 1.0 } else { (dpi as f32) / 96.0 }
}

pub fn compute_popup_pos(wa: Rect, w: i32, h: i32, anchor: Option<Point>) -> (i32, i32) {
    let margin = 12;
    let (raw_x, raw_y) = if let Some(pt) = anchor {
        let mid_x = (wa.left + wa.right) / 2;
        let mid_y = (wa.top + wa.bottom) / 2;
        let rx = if pt.x < mid_x {
            wa.left + margin
        } else {
            wa.right - w - margin
        };
        let ry = if pt.y < mid_y {
            wa.top + margin
        } else {
            wa.bottom - h - margin
        };
        (rx, ry)
    } else {
        (wa.right - w - margin, wa.bottom - h - margin)
    };
    let max_x = (wa.right - w).max(wa.left);
    let max_y = (wa.bottom - h).max(wa.top);
    (raw_x.clamp(wa.left, max_x), raw_y.clamp(wa.top, max_y))
}

pub fn compute_osd_rect(wa: Rect, w: i32, h: i32, pos: OsdPosition, v_ind: i32, h_ind: i32) -> (i32, i32) {
    let (raw_x, raw_y) = match pos {
        OsdPosition::TopLeft => (wa.left + h_ind, wa.top + v_ind),
        OsdPosition::TopRight => (wa.right - w - h_ind, wa.top + v_ind),
        OsdPosition::BottomLeft => (wa.left + h_ind, wa.bottom - h - v_ind),
        OsdPosition::BottomRight => (wa.right - w - h_ind, wa.bottom - h - v_ind),
    };
    let max_x = (wa.right - w).max(wa.left);
    let max_y = (wa.bottom - h).max(wa.top);
    (raw_x.clamp(wa.left, max_x), raw_y.clamp(wa.top, max_y))
}

const VOLUME_GLYPHS: [u16; 5] = [
    0xE74F, // Mute
    0xE992, // Volume0
    0xE993, // Volume1
    0xE994, // Volume2
    0xE995, // Volume3
];

// Original crisp Volumey tray icons extracted from Volumey.dll (read-only).
// traydark = black glyphs (for LIGHT taskbar); traylight = white glyphs (for DARK taskbar).
const ICO_DARK_MUTE: &[u8] = include_bytes!("../assets/icons/traydark/mute.ico");
const ICO_DARK_LOW: &[u8] = include_bytes!("../assets/icons/traydark/low.ico");
const ICO_DARK_MID: &[u8] = include_bytes!("../assets/icons/traydark/mid.ico");
const ICO_DARK_HIGH: &[u8] = include_bytes!("../assets/icons/traydark/high.ico");
const ICO_DARK_NODEV: &[u8] = include_bytes!("../assets/icons/traydark/no-device.ico");

const ICO_LIGHT_MUTE: &[u8] = include_bytes!("../assets/icons/traylight/mute.ico");
const ICO_LIGHT_LOW: &[u8] = include_bytes!("../assets/icons/traylight/low.ico");
const ICO_LIGHT_MID: &[u8] = include_bytes!("../assets/icons/traylight/mid.ico");
const ICO_LIGHT_HIGH: &[u8] = include_bytes!("../assets/icons/traylight/high.ico");
const ICO_LIGHT_NODEV: &[u8] = include_bytes!("../assets/icons/traylight/no-device.ico");

fn extract_ico_frame(ico: &[u8]) -> Option<&[u8]> {
    if ico.len() < 22 {
        return None;
    }
    let count = u16::from_le_bytes([ico[4], ico[5]]);
    if count < 1 {
        return None;
    }
    let size = u32::from_le_bytes([ico[14], ico[15], ico[16], ico[17]]) as usize;
    let offset = u32::from_le_bytes([ico[18], ico[19], ico[20], ico[21]]) as usize;
    if size == 0 || offset.checked_add(size)? > ico.len() {
        return None;
    }
    Some(&ico[offset..offset + size])
}

fn load_embedded_tray_icon(ico: &[u8]) -> *mut c_void {
    let Some(frame) = extract_ico_frame(ico) else {
        return ptr::null_mut();
    };
    unsafe {
        let cx = GetSystemMetrics(SM_CXSMICON).max(16);
        let cy = GetSystemMetrics(SM_CYSMICON).max(16);
        CreateIconFromResourceEx(
            frame.as_ptr(),
            frame.len() as u32,
            1,
            0x0003_0000,
            cx,
            cy,
            0,
        )
    }
}

pub fn icon_index_for_volume(muted: bool, vol_0_100: u32) -> usize {
    if muted {
        0
    } else if vol_0_100 == 0 {
        1
    } else if vol_0_100 <= 33 {
        2
    } else if vol_0_100 <= 66 {
        3
    } else {
        4
    }
}

fn make_mdl2_glyph_icon(glyph: u16, light_taskbar: bool) -> *mut c_void {
    let size = unsafe { GetSystemMetrics(SM_CXSMICON).max(16) };
    let font_h = -((size as f32 * 0.85).round() as i32).max(12);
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
        let hbm_color = CreateDIBSection(ptr::null_mut(), &bmi, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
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
        let font = CreateFontW(
            font_h,
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            1,
            0,
            0,
            4,
            0,
            wide("Segoe MDL2 Assets").as_ptr(),
        );
        let old_font = SelectObject(dc, font);
        SetBkMode(dc, TRANSPARENT_BK);
        SetTextColor(dc, 0x00FF_FFFF);
        let mut rc = Rect { left: 0, top: 0, right: size, bottom: size };
        let glyph_buf = [glyph];
        DrawTextW(dc, glyph_buf.as_ptr(), 1, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        let _ = GdiFlush();

        for pixel in px.iter_mut() {
            let alpha = *pixel & 0xFF;
            if light_taskbar {
                *pixel = alpha << 24;
            } else {
                *pixel = (alpha << 24) | (alpha << 16) | (alpha << 8) | alpha;
            }
        }

        SelectObject(dc, old_font);
        SelectObject(dc, old_bm);
        DeleteObject(font);
        DeleteDC(dc);

        let mask_bytes = vec![0u8; icons::monochrome_mask_byte_len(size)];
        let hbm_mask = CreateBitmap(size, size, 1, 1, mask_bytes.as_ptr() as *const c_void);
        if hbm_mask.is_null() {
            DeleteObject(hbm_color);
            return ptr::null_mut();
        }
        let info = IconInfo { f_icon: 1, x_hotspot: 0, y_hotspot: 0, hbm_mask, hbm_color };
        let icon = CreateIconIndirect(&info);
        DeleteObject(hbm_color);
        DeleteObject(hbm_mask);
        icon
    }
}

fn build_volume_icons(light_taskbar: bool) -> [*mut c_void; 6] {
    let embedded: [&[u8]; 6] = if light_taskbar {
        [ICO_DARK_MUTE, ICO_DARK_LOW, ICO_DARK_LOW, ICO_DARK_MID, ICO_DARK_HIGH, ICO_DARK_NODEV]
    } else {
        [ICO_LIGHT_MUTE, ICO_LIGHT_LOW, ICO_LIGHT_LOW, ICO_LIGHT_MID, ICO_LIGHT_HIGH, ICO_LIGHT_NODEV]
    };
    let mut out = [ptr::null_mut(); 6];
    for (i, ico) in embedded.iter().enumerate() {
        let mut h = load_embedded_tray_icon(ico);
        if h.is_null() {
            let g = if i < 5 { VOLUME_GLYPHS[i] } else { 0xE74F };
            h = make_mdl2_glyph_icon(g, light_taskbar);
        }
        out[i] = h;
    }
    out
}

fn destroy_volume_icons(icons: &mut [*mut c_void; 6]) {
    for h in icons.iter_mut() {
        if !h.is_null() {
            unsafe { DestroyIcon(*h) };
            *h = ptr::null_mut();
        }
    }
}

#[derive(Clone)]
enum DragTarget {
    Master,
    Session(String),
    AgcTarget,
    Scrub {
        target: EditTarget,
        start_x: i32,
        last_x: i32,
        accum: f32,
        moved: bool,
    },
    SessionScroll {
        track_top: i32,
        track_h: i32,
        thumb_h: i32,
        max_scroll: i32,
    },
    WindowMove(i32, i32), // cursor offset inside window
    WindowResize {
        edge: u8,
        start_cursor: Point,
        start_rect: Rect,
    },
}

const AGC_SLIDER_MIN_DB: f32 = -48.0;
const AGC_SLIDER_MAX_DB: f32 = 0.0;

fn is_agc_compact(win_w_px: i32, s: f32) -> bool {
    let pad = (14.0 * s).round() as i32;
    (win_w_px - 2 * pad) < ((330.0 * s).round() as i32)
}

pub fn db_to_meter_frac(db: f32) -> f32 {
    ((db - AGC_SLIDER_MIN_DB) / (AGC_SLIDER_MAX_DB - AGC_SLIDER_MIN_DB)).clamp(0.0, 1.0)
}

pub fn meter_frac_to_target_db(frac: f32) -> i32 {
    (AGC_SLIDER_MIN_DB + frac.clamp(0.0, 1.0) * (AGC_SLIDER_MAX_DB - AGC_SLIDER_MIN_DB)).round() as i32
}

pub fn detect_resize_edge(x: i32, y: i32, w: i32, h: i32, border: i32) -> u8 {
    if w <= 0 || h <= 0 || border <= 0 {
        return 0;
    }
    let corner = border * 2;
    let mut edge = 0u8;
    let near_l = x >= 0 && x < border;
    let near_r = x >= w - border && x < w;
    let near_t = y >= 0 && y < border;
    let near_b = y >= h - border && y < h;
    if near_l { edge |= RESIZE_LEFT; }
    if near_r { edge |= RESIZE_RIGHT; }
    if near_t { edge |= RESIZE_TOP; }
    if near_b { edge |= RESIZE_BOTTOM; }
    // Slightly wider grab zones in all 4 corners for effortless diagonal resize.
    if x >= w - corner && x < w && y >= h - corner && y < h {
        edge = RESIZE_RIGHT | RESIZE_BOTTOM;
    } else if x >= 0 && x < corner && y >= h - corner && y < h {
        edge = RESIZE_LEFT | RESIZE_BOTTOM;
    } else if x >= w - corner && x < w && y >= 0 && y < corner {
        edge = RESIZE_RIGHT | RESIZE_TOP;
    } else if x >= 0 && x < corner && y >= 0 && y < corner {
        edge = RESIZE_LEFT | RESIZE_TOP;
    }
    edge
}

pub fn compute_resized_rect(
    start: Rect,
    edge: u8,
    dx: i32,
    dy: i32,
    min_w: i32,
    max_w: i32,
    min_h: i32,
    max_h: i32,
) -> Rect {
    let lo_w = min_w.min(max_w);
    let hi_w = max_w.max(min_w);
    let lo_h = min_h.min(max_h);
    let hi_h = max_h.max(min_h);
    let mut left = start.left;
    let mut right = start.right;
    let mut top = start.top;
    let mut bottom = start.bottom;
    if edge & RESIZE_RIGHT != 0 {
        let w = (start.right - start.left + dx).clamp(lo_w, hi_w);
        right = left + w;
    } else if edge & RESIZE_LEFT != 0 {
        let w = (start.right - start.left - dx).clamp(lo_w, hi_w);
        left = right - w;
    }
    if edge & RESIZE_BOTTOM != 0 {
        let h = (start.bottom - start.top + dy).clamp(lo_h, hi_h);
        bottom = top + h;
    } else if edge & RESIZE_TOP != 0 {
        let h = (start.bottom - start.top - dy).clamp(lo_h, hi_h);
        top = bottom - h;
    }
    Rect { left, top, right, bottom }
}

#[derive(Clone, PartialEq, Eq)]
enum EditTarget {
    MasterVol,
    SessionVol(String),
    AgcTargetDb,
    AgcAttackMs,
    AgcReleaseMs,
    AgcMaxBoostDb,
}

#[derive(Clone)]
struct PopupEdit {
    target: EditTarget,
    text: String,
    cursor: usize,
    select_all: bool,
}

impl PopupEdit {
    fn char_len(&self) -> usize {
        self.text.chars().count()
    }

    fn byte_index_at(text: &str, char_idx: usize) -> usize {
        text.char_indices().nth(char_idx).map(|(b, _)| b).unwrap_or(text.len())
    }

    fn insert_str(&mut self, s: &str, allow_minus: bool) {
        let has_valid = s.chars().any(|ch| ch.is_ascii_digit() || (allow_minus && ch == '-'));
        if self.select_all && has_valid {
            self.text.clear();
            self.cursor = 0;
            self.select_all = false;
        }
        for ch in s.chars() {
            if ch.is_ascii_digit() || (allow_minus && ch == '-') {
                if ch == '-' {
                    if !self.text.starts_with('-') && self.cursor == 0 {
                        self.text.insert(0, '-');
                        self.cursor = 1;
                    }
                } else if self.char_len() < 7 {
                    let b = Self::byte_index_at(&self.text, self.cursor);
                    self.text.insert(b, ch);
                    self.cursor += 1;
                }
            }
        }
    }

    fn backspace(&mut self) {
        if self.select_all {
            self.text.clear();
            self.cursor = 0;
            self.select_all = false;
        } else if self.cursor > 0 {
            let b0 = Self::byte_index_at(&self.text, self.cursor - 1);
            let b1 = Self::byte_index_at(&self.text, self.cursor);
            self.text.replace_range(b0..b1, "");
            self.cursor -= 1;
        }
    }

    fn delete_fwd(&mut self) {
        if self.select_all {
            self.text.clear();
            self.cursor = 0;
            self.select_all = false;
        } else if self.cursor < self.char_len() {
            let b0 = Self::byte_index_at(&self.text, self.cursor);
            let b1 = Self::byte_index_at(&self.text, self.cursor + 1);
            self.text.replace_range(b0..b1, "");
        }
    }
}

fn reset_popup_cfg_field(cfg: &mut AppConfig, target: &EditTarget) -> bool {
    let def = AppConfig::default();
    match target {
        EditTarget::AgcTargetDb => {
            let ch = cfg.agc_target_db != def.agc_target_db;
            cfg.agc_target_db = def.agc_target_db;
            ch
        }
        EditTarget::AgcAttackMs => {
            let ch = cfg.agc_attack_ms != def.agc_attack_ms;
            cfg.agc_attack_ms = def.agc_attack_ms;
            ch
        }
        EditTarget::AgcReleaseMs => {
            let ch = cfg.agc_release_ms != def.agc_release_ms;
            cfg.agc_release_ms = def.agc_release_ms;
            ch
        }
        EditTarget::AgcMaxBoostDb => {
            let ch = cfg.agc_max_boost_db != def.agc_max_boost_db;
            cfg.agc_max_boost_db = def.agc_max_boost_db;
            ch
        }
        EditTarget::MasterVol | EditTarget::SessionVol(_) => false,
    }
}

fn reset_agc_preset_to_default(cfg: &mut AppConfig) -> bool {
    let def = AppConfig::default();
    let ch = cfg.agc_attack_ms != def.agc_attack_ms
        || cfg.agc_release_ms != def.agc_release_ms
        || cfg.agc_hold_ms != def.agc_hold_ms
        || cfg.agc_return_ms != def.agc_return_ms;
    cfg.agc_attack_ms = def.agc_attack_ms;
    cfg.agc_release_ms = def.agc_release_ms;
    cfg.agc_hold_ms = def.agc_hold_ms;
    cfg.agc_return_ms = def.agc_return_ms;
    ch
}

pub fn parse_signed_nonpos_db(raw: &str) -> Option<i32> {
    let t = raw.trim();
    if t.is_empty() || t == "-" {
        return None;
    }
    let v = t.parse::<i32>().ok()?;
    let neg = if v > 0 { -v } else { v };
    Some(neg.clamp(MIN_AGC_DB, MAX_AGC_DB))
}

pub fn parse_bounded_u32(raw: &str, lo: u32, hi: u32) -> Option<u32> {
    let t = raw.trim();
    if t.is_empty() {
        return None;
    }
    let v = t.parse::<i64>().ok()?;
    Some(v.clamp(lo as i64, hi as i64) as u32)
}

#[derive(Clone)]
enum HitKind {
    HeaderAgc,
    HotkeyWarning,
    OpenSoundCpl,
    OpenDevicesTab,
    AgcPreset(usize),
    AgcTargetSlider,
    AgcTargetInput,
    AgcAttackInput,
    AgcReleaseInput,
    AgcBoostInput,
    HeaderSettings,
    DevicePill(String),
    MasterMute,
    MasterVolInput,
    MasterSlider,
    SessionMute(String),
    SessionVolInput(String),
    SessionSlider(String),
    SessionScroll {
        track_top: i32,
        track_h: i32,
        thumb_h: i32,
        max_scroll: i32,
    },
    HeaderDrag,
}

#[derive(Clone, Copy)]
struct AgcDisplay {
    active: bool,
    on_selected_dev: bool,
    muted: bool,
    applied_factor: f32,
    using_loopback: bool,
    win_loudness_eq: bool,
    gain_db: f32,
    peak_db: f32,
    gate_db: f32,
    target_db: f32,
    attack_ms: u32,
    release_ms: u32,
    max_boost_db: u32,
    preset: Option<AgcPreset>,
}

struct FontCache {
    dpi: u32,
    f_title: *mut c_void,
    f_body: *mut c_void,
    f_small: *mut c_void,
    f_mdl2: *mut c_void,
    f_mdl2_sm: *mut c_void,
    osd_font: *mut c_void,
    osd_font_px: i32,
}

impl FontCache {
    fn empty() -> Self {
        Self {
            dpi: 0,
            f_title: ptr::null_mut(),
            f_body: ptr::null_mut(),
            f_small: ptr::null_mut(),
            f_mdl2: ptr::null_mut(),
            f_mdl2_sm: ptr::null_mut(),
            osd_font: ptr::null_mut(),
            osd_font_px: 0,
        }
    }

    fn ensure(&mut self, dpi: u32, s: f32) {
        let eff_dpi = if dpi == 0 { 96 } else { dpi };
        if self.dpi == eff_dpi && !self.f_body.is_null() {
            return;
        }
        let saved_osd = self.osd_font;
        let saved_osd_px = self.osd_font_px;
        self.osd_font = ptr::null_mut();
        self.osd_font_px = 0;
        self.destroy();
        self.osd_font = saved_osd;
        self.osd_font_px = saved_osd_px;
        let sc = |v: i32| ((v as f32) * s).round() as i32;
        unsafe {
            self.f_title = CreateFontW(-sc(14), 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 5, 0, wide("Segoe UI").as_ptr());
            self.f_body = CreateFontW(-sc(13), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide("Segoe UI").as_ptr());
            self.f_small = CreateFontW(-sc(11), 0, 0, 0, 500, 0, 0, 0, 1, 0, 0, 5, 0, wide("Segoe UI").as_ptr());
            self.f_mdl2 = CreateFontW(-sc(16), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide("Segoe MDL2 Assets").as_ptr());
            self.f_mdl2_sm = CreateFontW(-sc(11), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide("Segoe MDL2 Assets").as_ptr());
        }
        self.dpi = eff_dpi;
    }

    fn ensure_osd_font(&mut self, px_h: i32) -> *mut c_void {
        let h = px_h.max(8);
        if !self.osd_font.is_null() && self.osd_font_px == h {
            return self.osd_font;
        }
        unsafe {
            if !self.osd_font.is_null() {
                DeleteObject(self.osd_font);
            }
            self.osd_font = CreateFontW(-h, 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 5, 0, wide("Segoe UI").as_ptr());
        }
        self.osd_font_px = h;
        self.osd_font
    }

    fn destroy(&mut self) {
        unsafe {
            for f in [
                &mut self.f_title,
                &mut self.f_body,
                &mut self.f_small,
                &mut self.f_mdl2,
                &mut self.f_mdl2_sm,
                &mut self.osd_font,
            ] {
                if !f.is_null() {
                    DeleteObject(*f);
                    *f = ptr::null_mut();
                }
            }
        }
        self.dpi = 0;
        self.osd_font_px = 0;
    }
}

struct BackBuffer {
    w: i32,
    h: i32,
    dc: *mut c_void,
    bm: *mut c_void,
    old_bm: *mut c_void,
}

impl BackBuffer {
    fn empty() -> Self {
        Self {
            w: 0,
            h: 0,
            dc: ptr::null_mut(),
            bm: ptr::null_mut(),
            old_bm: ptr::null_mut(),
        }
    }

    fn ensure(&mut self, screen_dc: *mut c_void, w: i32, h: i32) -> *mut c_void {
        if self.w == w && self.h == h && !self.dc.is_null() && !self.bm.is_null() {
            return self.dc;
        }
        self.destroy();
        unsafe {
            let dc = CreateCompatibleDC(screen_dc);
            let bm = CreateCompatibleBitmap(screen_dc, w, h);
            let old_bm = SelectObject(dc, bm);
            self.w = w;
            self.h = h;
            self.dc = dc;
            self.bm = bm;
            self.old_bm = old_bm;
            dc
        }
    }

    fn destroy(&mut self) {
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
        }
        self.w = 0;
        self.h = 0;
        self.dc = ptr::null_mut();
        self.bm = ptr::null_mut();
        self.old_bm = ptr::null_mut();
    }
}

struct HitRect {
    rc: Rect,
    kind: HitKind,
}

enum MenuShellAction {
    EditIni(String),
    WinSoundSettings,
    SoundCpl,
}

unsafe fn run_shell_action(act: MenuShellAction) {
    match act {
        MenuShellAction::EditIni(path_arg) => {
            ShellExecuteW(
                ptr::null_mut(),
                wide("open").as_ptr(),
                wide("notepad.exe").as_ptr(),
                wide(&path_arg).as_ptr(),
                ptr::null(),
                SW_SHOW,
            );
        }
        MenuShellAction::WinSoundSettings => {
            ShellExecuteW(
                ptr::null_mut(),
                wide("open").as_ptr(),
                wide("ms-settings:sound").as_ptr(),
                ptr::null(),
                ptr::null(),
                SW_SHOW,
            );
        }
        MenuShellAction::SoundCpl => {
            ShellExecuteW(
                ptr::null_mut(),
                wide("open").as_ptr(),
                wide("control.exe").as_ptr(),
                wide("mmsys.cpl,,0").as_ptr(),
                ptr::null(),
                SW_SHOW,
            );
        }
    }
}

struct PendingTrayIcon {
    hwnd: *mut c_void,
    force_add: bool,
    fallback_idx: usize,
    want_dev_key: Option<(String, String, String, u32, bool, i32)>,
    load_dev_key: Option<(String, String, String, u32, bool, i32)>,
    tip: [u16; 128],
}

#[derive(Default)]
struct PendingWin32Ops {
    dwm_popup: Option<(*mut c_void, bool)>,
    dwm_osd: Option<(*mut c_void, bool)>,
    popup_pos: Option<(*mut c_void, isize, i32, i32, i32, i32, u32)>,
    osd_show: Option<(*mut c_void, i32, i32, i32, i32, u32, bool)>,
    tray_update: Option<PendingTrayIcon>,
}

struct CachedDevIcon {
    dev_id: String,
    spec: String,
    icon_path: String,
    size_px: i32,
    hicon: *mut c_void,
    last_used: u64,
}

struct AppState {
    cfg: AppConfig,
    tray_hwnd: *mut c_void,
    popup_hwnd: *mut c_void,
    osd_hwnd: *mut c_void,
    icons: [*mut c_void; 6],
    popup_dev_icons: Vec<CachedDevIcon>,
    tray_dev_icon: Option<((String, String, String, u32, bool, i32), *mut c_void)>,
    light_taskbar: bool,
    dark_popup: bool,
    last_dwm_dark_popup: Option<bool>,
    last_dwm_dark_osd: Option<bool>,
    cached_palette: Palette,
    fonts: FontCache,
    back_buf: BackBuffer,
    last_icon_key: (String, String, String, u32, bool, bool, bool, u16),
    last_tray_tip: String,
    last_tray_ipc_tick: u64,
    devices: Vec<AudioDevice>,
    sessions: Vec<AudioSession>,
    selected_dev_id: Option<String>,
    last_synced_output_id: Option<String>,
    last_self_switch_tick: u64,
    last_self_switch_id: Option<String>,
    default_vol: u32,
    default_muted: bool,
    master_vol: u32,
    master_muted: bool,
    agc_muted: bool,
    agc_state: AgcState,
    agc_handle: Option<AgcHandle>,
    agc_factor_bits: Arc<AtomicU32>,
    loopback_meter: Option<LoopbackMeter>,
    session_leveler: Option<SessionLeveler>,
    agc_sess_refresh_tick: u32,
    agc_reattach_attempts: u32,
    agc_next_reattach_tick: u64,
    agc_stable_since_tick: u64,
    last_agc_repaint_tick: u64,
    last_agc_tick_ms: u64,
    active_edit: Option<PopupEdit>,
    pending_audio_events: Arc<AtomicU32>,
    audio_watcher: Option<AudioWatcher>,
    hits: Vec<HitRect>,
    hover_idx: Option<usize>,
    pressed_idx: Option<usize>,
    recalc_hover: bool,
    tracking_mouse: bool,
    drag: Option<(DragTarget, Rect)>,
    drag_cache: DragCache,
    scroll_y: i32,
    max_scroll: i32,
    sessions_clip_rc: Rect,
    app_icons: HashMap<String, (*mut c_void, u64)>,
    osd_text: String,
    osd_preview_dark: Option<bool>,
    hotkey_failures: Vec<String>,
    last_deactivate_tick: u64,
    dirty_save: bool,
    pending_win32: PendingWin32Ops,
}

pub(crate) fn should_write_unlearned_est_scalar(est_sc: f32, cur_sc: f32) -> bool {
    (est_sc - cur_sc).abs() >= 0.002
}

pub(crate) fn agc_reattach_backoff_ms(attempt_idx: u32) -> Option<u64> {
    const TABLE: [u64; 5] = [500, 1000, 2000, 5000, 5000];
    if attempt_idx >= TABLE.len() as u32 {
        None
    } else {
        Some(TABLE[attempt_idx as usize])
    }
}

pub(crate) fn atten_factor_needs_sync(
    desired: f32,
    applied: f32,
    leveler_applied: f32,
    has_handles: bool,
) -> bool {
    let nf = desired.clamp(crate::agc::MIN_ATTEN_FACTOR, 1.0);
    let cur = applied.clamp(crate::agc::MIN_ATTEN_FACTOR, 1.0);
    if !has_handles && cur < 0.9999 {
        return true;
    }
    if (leveler_applied - cur).abs() >= 0.0005 {
        return true;
    }
    if nf >= 0.9999 && cur < 0.9999 {
        return true;
    }
    let tol = (cur.min(nf) * 0.02).clamp(0.0002, 0.005);
    (nf - cur).abs() >= tol
}

pub(crate) fn format_switch_osd(
    dev_name: &str,
    mic_res: &audio::MicSyncResult,
    lang: AppLang,
) -> String {
    match mic_res {
        audio::MicSyncResult::Switched(mic) => format!("{dev_name} + {mic}"),
        audio::MicSyncResult::OfflineOrFailed { .. } => {
            if lang == AppLang::En {
                format!("{dev_name} (mic offline)")
            } else {
                format!("{dev_name} (мик. отключен)")
            }
        }
        audio::MicSyncResult::NotLinked | audio::MicSyncResult::AlreadyDefault(_) => {
            dev_name.to_string()
        }
    }
}

pub fn format_tray_tooltip(dev_name: &str, vol: u32, muted: bool, lang: AppLang) -> String {
    if muted {
        if lang == AppLang::En {
            format!("{dev_name}: Muted")
        } else {
            format!("{dev_name}: Без звука")
        }
    } else {
        format!("{dev_name}: {vol}%")
    }
}

pub(crate) fn adaptive_ms_scrub_rate(cur_ms: u32) -> f32 {
    if cur_ms < 100 {
        0.5
    } else if cur_ms < 500 {
        2.0
    } else if cur_ms < 2000 {
        5.0
    } else {
        20.0
    }
}

pub(crate) fn advance_scrub_accum(
    accum: &mut f32,
    dx_px: i32,
    dpi_scale: f32,
    base_rate_per_px: f32,
    fine: bool,
    fast: bool,
) -> i64 {
    let s = dpi_scale.max(0.5);
    let mult = if fine {
        0.25
    } else if fast {
        4.0
    } else {
        1.0
    };
    *accum += (dx_px as f32 / s) * base_rate_per_px * mult;
    let step = accum.trunc() as i64;
    *accum -= step as f32;
    step
}

pub(crate) fn scrub_threshold_px(dpi_scale: f32) -> i32 {
    ((4.0 * dpi_scale.max(0.5)).round() as i32).max(4)
}

fn eq_dev_id(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

pub(crate) fn eq_opt_dev_id(a: Option<&str>, b: Option<&str>) -> bool {
    match (a, b) {
        (Some(x), Some(y)) => eq_dev_id(x, y),
        (None, None) => true,
        _ => false,
    }
}

pub(crate) fn escape_menu_amp(s: &str) -> std::borrow::Cow<'_, str> {
    if s.contains('&') {
        std::borrow::Cow::Owned(s.replace('&', "&&"))
    } else {
        std::borrow::Cow::Borrowed(s)
    }
}

fn fmt_mute_state(muted: bool, lang: AppLang) -> &'static str {
    match (lang, muted) {
        (AppLang::En, true) => "Muted",
        (AppLang::En, false) => "Unmuted",
        (AppLang::Ru, true) => "Без звука",
        (AppLang::Ru, false) => "Звук вкл",
    }
}

pub(crate) unsafe fn is_theme_setting_change(lparam: isize) -> bool {
    if lparam == 0 {
        return true;
    }
    let ptr = lparam as *const u16;
    let mut len = 0usize;
    while len < 64 && *ptr.add(len) != 0 {
        len += 1;
    }
    let s = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));
    s.eq_ignore_ascii_case("ImmersiveColorSet") || s.eq_ignore_ascii_case("WindowsThemeElement")
}

pub(crate) fn compute_resync_baseline(
    base_db: f32,
    base_scalar: f32,
    last_applied_scalar: f32,
    last_applied_boost_db: f32,
    boost_applied: bool,
    db: f32,
    scalar: f32,
    min_db: f32,
    max_db: f32,
) -> (f32, f32, f32, f32, bool) {
    if boost_applied {
        let delta_sc = scalar - last_applied_scalar;
        if delta_sc.abs() > 0.005 {
            let next_sc = (base_scalar + delta_sc).clamp(0.0, 1.0);
            if scalar <= 0.005 || scalar >= 0.995 || next_sc <= 0.005 || next_sc >= 0.995 {
                (db, scalar, scalar, 0.0, false)
            } else {
                (
                    (db - last_applied_boost_db).clamp(min_db, max_db),
                    next_sc,
                    scalar,
                    last_applied_boost_db,
                    true,
                )
            }
        } else {
            (base_db, base_scalar, last_applied_scalar, last_applied_boost_db, true)
        }
    } else {
        (db, scalar, scalar, 0.0, false)
    }
}

unsafe fn flush_pending_win32_from_state() {
    let Some((ops, last_pop, last_osd)) = with_state_mut(|st| {
        (
            std::mem::take(&mut st.pending_win32),
            st.last_dwm_dark_popup,
            st.last_dwm_dark_osd,
        )
    }) else {
        return;
    };
    let mut next_osd = last_osd;
    if let Some((hwnd, dark)) = ops.dwm_popup {
        if !hwnd.is_null() {
            if last_pop != Some(dark) {
                let _ = with_state_mut(|st| st.last_dwm_dark_popup = Some(dark));
                apply_dwm_frame(hwnd, dark);
            }
            InvalidateRect(hwnd, ptr::null(), 0);
        }
    }
    if let Some((hwnd, dark)) = ops.dwm_osd {
        if !hwnd.is_null() {
            if next_osd != Some(dark) {
                next_osd = Some(dark);
                let _ = with_state_mut(|st| st.last_dwm_dark_osd = Some(dark));
                apply_dwm_frame(hwnd, dark);
            }
            InvalidateRect(hwnd, ptr::null(), 0);
        }
    }
    if let Some((hwnd, z, x, y, w, h, flags)) = ops.popup_pos {
        if !hwnd.is_null() {
            SetWindowPos(hwnd, z as *mut c_void, x, y, w, h, flags);
            InvalidateRect(hwnd, ptr::null(), 0);
        }
    }
    if let Some((hwnd, x, y, w, h, ms, dark)) = ops.osd_show {
        if !hwnd.is_null() {
            if next_osd != Some(dark) {
                let _ = with_state_mut(|st| st.last_dwm_dark_osd = Some(dark));
                apply_dwm_frame(hwnd, dark);
            }
            SetWindowPos(hwnd, HWND_TOPMOST as *mut c_void, x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            InvalidateRect(hwnd, ptr::null(), 0);
            KillTimer(hwnd, TIMER_OSD_HIDE);
            SetTimer(hwnd, TIMER_OSD_HIDE, ms, ptr::null_mut());
        }
    }
    if let Some(t) = ops.tray_update {
        if !t.hwnd.is_null() && !SMOKE_MODE.load(Ordering::Acquire) {
            if let Some(key) = t.load_dev_key {
                let (ref _dev_id, ref spec, ref icon_path, ff, muted, sm_sz) = key;
                // Extract shell icon and render mute badge completely outside STATE borrow.
                let base = icons::load_device_hicon(spec, icon_path, ff, sm_sz);
                if !base.is_null() {
                    let final_h = if muted {
                        let ov = icons::make_muted_overlay_icon(base, sm_sz);
                        DestroyIcon(base);
                        ov
                    } else {
                        base
                    };
                    if !final_h.is_null() {
                        if let Some(old_opt) = with_state_mut(|st| st.tray_dev_icon.replace((key, final_h))) {
                            if let Some((_, old_h)) = old_opt {
                                if !old_h.is_null() {
                                    DestroyIcon(old_h);
                                }
                            }
                        } else {
                            DestroyIcon(final_h);
                        }
                    }
                }
            }
            // Re-resolve live HICON from STATE after all reentrant Win32 calls to avoid freed handles.
            if let Some(icon) = with_state_ref(|st| {
                let dev_icon = t.want_dev_key.as_ref().and_then(|wk| {
                    st.tray_dev_icon
                        .as_ref()
                        .filter(|(ck, h)| ck == wk && !h.is_null())
                        .map(|(_, h)| *h)
                });
                dev_icon.unwrap_or(st.icons[t.fallback_idx.min(5)])
            }) {
                let nid = NotifyIconDataW::new(
                    t.hwnd,
                    1,
                    NIF_MESSAGE | NIF_ICON | NIF_TIP,
                    WM_TRAY,
                    icon,
                    t.tip,
                );
                Shell_NotifyIconW(if t.force_add { NIM_ADD } else { NIM_MODIFY }, &nid);
                let _ = with_state_mut(|st| st.last_tray_ipc_tick = GetTickCount64());
            }
        }
    }
}

fn format_agc_btn_label(_active: bool, _gain_db: f32, is_en: bool) -> &'static str {
    if is_en { "Leveler" } else { "Выровнять" }
}

pub(crate) fn compute_popup_min_logical_height(
    dev_count: usize,
    agc_active: bool,
    compact_agc: bool,
    devices_bottom: bool,
) -> i32 {
    let dev_rows = ((dev_count + 1) / 2).clamp(1, 5) as i32;
    let agc_h = if agc_active {
        if compact_agc { 122 } else { 96 }
    } else {
        0
    };
    let base = if devices_bottom { 190 } else { 186 };
    (base + dev_rows * 40 + agc_h).max(MIN_WIN_HEIGHT)
}

thread_local! {
    static STATE: RefCell<Option<Box<AppState>>> = const { RefCell::new(None) };
    static STATE_TRAY_HWND: Cell<*mut c_void> = const { Cell::new(ptr::null_mut()) };
    static STATE_TASKBAR_MSG: Cell<u32> = const { Cell::new(0) };
    static STATE_SUPPRESS_DPI: Cell<bool> = const { Cell::new(false) };
    static STATE_DEFERRED_POPUP_DPI: Cell<Option<Rect>> = const { Cell::new(None) };
    static STATE_DEFERRED_SAVE_CFG: RefCell<Option<AppConfig>> = const { RefCell::new(None) };
    static STATE_DEFERRED_PREVIEW_CFG: RefCell<Option<AppConfig>> = const { RefCell::new(None) };
}

fn state_is_borrowed() -> bool {
    STATE.with(|c| c.try_borrow_mut().is_err())
}

fn state_is_none() -> bool {
    STATE.with(|c| c.try_borrow().map(|g| g.is_none()).unwrap_or(false))
}

fn with_state_mut<R>(f: impl FnOnce(&mut AppState) -> R) -> Option<R> {
    STATE.with(|c| c.try_borrow_mut().ok().and_then(|mut g| g.as_deref_mut().map(f)))
}

fn with_state_ref<R>(f: impl FnOnce(&AppState) -> R) -> Option<R> {
    STATE.with(|c| c.try_borrow().ok().and_then(|g| g.as_deref().map(f)))
}

unsafe fn apply_theme_change_from_state() {
    let applied = with_state_mut(|st| {
        let new_lt = is_light_taskbar();
        let new_dark = effective_is_dark(st.cfg.theme_mode);
        if new_lt != st.light_taskbar {
            st.light_taskbar = new_lt;
            st.last_icon_key = (String::new(), String::new(), String::new(), 0, false, false, !new_lt, 0);
            st.last_tray_tip.clear();
            destroy_volume_icons(&mut st.icons);
            st.icons = build_volume_icons(new_lt);
            st.clear_dev_icon_cache();
            st.update_tray_icon(false);
        }
        let new_pal = Palette::for_mode(new_dark);
        let pal_changed = new_pal != st.cached_palette;
        st.cached_palette = new_pal;
        if new_dark != st.dark_popup {
            st.dark_popup = new_dark;
            if !st.popup_hwnd.is_null() {
                st.pending_win32.dwm_popup = Some((st.popup_hwnd, new_dark));
            }
            if !st.osd_hwnd.is_null() {
                st.pending_win32.dwm_osd = Some((st.osd_hwnd, new_dark));
            }
        } else if pal_changed {
            if !st.popup_hwnd.is_null() {
                InvalidateRect(st.popup_hwnd, ptr::null(), 0);
            }
            if !st.osd_hwnd.is_null() {
                InvalidateRect(st.osd_hwnd, ptr::null(), 0);
            }
        }
    });
    if applied.is_some() {
        flush_pending_win32_from_state();
    }
}

static SMOKE_MODE: AtomicBool = AtomicBool::new(false);

fn draw_glyph(hdc: *mut c_void, font_mdl2: *mut c_void, prev_font: *mut c_void, glyph: u16, mut rc: Rect, col: u32) {
    unsafe {
        SelectObject(hdc, font_mdl2);
        SetTextColor(hdc, col);
        let buf = [glyph];
        DrawTextW(hdc, buf.as_ptr(), 1, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        SelectObject(hdc, prev_font);
    }
}

fn draw_text_line(hdc: *mut c_void, text: &str, mut rc: Rect, col: u32, fmt: u32) {
    unsafe {
        SetTextColor(hdc, col);
        let w = wide(text);
        DrawTextW(hdc, w.as_ptr(), (w.len() as i32) - 1, &mut rc, fmt | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
    }
}

fn draw_inline_value_chip(
    hdc: *mut c_void,
    gp: Option<&GpCanvas>,
    rc: Rect,
    text: &str,
    focused: bool,
    scrubbing: bool,
    select_all: bool,
    cursor: usize,
    hovered: bool,
    pal: &Palette,
    s: f32,
    align: u32,
) {
    let sc = |v: i32| ((v as f32) * s).round() as f32;
    if let Some(g) = gp {
        if focused {
            g.fill_round_rect(rc.left as f32, rc.top as f32, (rc.right - rc.left) as f32, (rc.bottom - rc.top) as f32, sc(4), pal.bg.argb(255));
            if select_all {
                g.fill_round_rect(rc.left as f32 + 2.0, rc.top as f32 + 2.0, ((rc.right - rc.left) - 4).max(2) as f32, ((rc.bottom - rc.top) - 4).max(2) as f32, sc(3), pal.accent_soft.argb(255));
            }
            g.stroke_round_rect(rc.left as f32 + 0.5, rc.top as f32 + 0.5, (rc.right - rc.left - 1) as f32, (rc.bottom - rc.top - 1) as f32, sc(4), 1.3, pal.accent.argb(255));
        } else if scrubbing {
            g.fill_round_rect(rc.left as f32, rc.top as f32, (rc.right - rc.left) as f32, (rc.bottom - rc.top) as f32, sc(4), pal.accent_soft.argb(255));
            g.stroke_round_rect(rc.left as f32 + 0.5, rc.top as f32 + 0.5, (rc.right - rc.left - 1) as f32, (rc.bottom - rc.top - 1) as f32, sc(4), 1.3, pal.accent.argb(255));
        } else if hovered {
            g.fill_round_rect(rc.left as f32, rc.top as f32, (rc.right - rc.left) as f32, (rc.bottom - rc.top) as f32, sc(4), pal.header_btn_hover.argb(220));
            g.stroke_round_rect(rc.left as f32 + 0.5, rc.top as f32 + 0.5, (rc.right - rc.left - 1) as f32, (rc.bottom - rc.top - 1) as f32, sc(4), 1.0, pal.border_hover.argb(255));
        } else {
            g.fill_round_rect(rc.left as f32, rc.top as f32, (rc.right - rc.left) as f32, (rc.bottom - rc.top) as f32, sc(4), pal.header_btn_bg.argb(145));
            g.stroke_round_rect(rc.left as f32 + 0.5, rc.top as f32 + 0.5, (rc.right - rc.left - 1) as f32, (rc.bottom - rc.top - 1) as f32, sc(4), 0.9, pal.border.argb(165));
        }
    }
    let text_col = if focused || scrubbing || hovered {
        pal.text.colorref()
    } else {
        pal.text_dim.colorref()
    };
    let pad_x = (3.0 * s).round() as i32;
    let inner_rc = Rect {
        left: rc.left + pad_x,
        top: rc.top,
        right: rc.right - pad_x,
        bottom: rc.bottom,
    };
    draw_text_line(hdc, text, inner_rc, text_col, align | DT_END_ELLIPSIS);
    if focused && !select_all {
        if let Some(g) = gp {
            let full_w = measure_text_width(hdc, text);
            let pref_end = PopupEdit::byte_index_at(text, cursor);
            let pref_w = measure_text_width(hdc, &text[..pref_end]);
            let box_w = (inner_rc.right - inner_rc.left).max(1);
            let start_x = if align == DT_CENTER {
                inner_rc.left + ((box_w - full_w).max(0) / 2)
            } else if align == DT_RIGHT {
                inner_rc.right - full_w
            } else {
                inner_rc.left
            };
            let cx = (start_x + pref_w).clamp(inner_rc.left, inner_rc.right - 1) as f32;
            let pad_y = (4.0 * s).round();
            g.stroke_line(cx, rc.top as f32 + pad_y, cx, rc.bottom as f32 - pad_y, 1.2, pal.accent_text.argb(255));
        }
    }
}

fn draw_fluent_slider(
    gp: Option<&GpCanvas>,
    track_rc: Rect,
    vol: u32,
    muted: bool,
    hovered: bool,
    live_factor: Option<f32>,
    pal: &Palette,
    s: f32,
) {
    let sc = |v: i32| ((v as f32) * s).round() as f32;
    let cy = ((track_rc.top + track_rc.bottom) as f32) * 0.5;
    let x0 = track_rc.left as f32;
    let total_w = (track_rc.right - track_rc.left).max(1) as f32;
    let th = sc(4);
    let ty = cy - th * 0.5;
    let pct = (vol.min(100) as f32) / 100.0;
    let fill_w = (total_w * pct).max(0.0);
    let fill_col = if muted { pal.danger.argb(220) } else { pal.slider_accent.argb(255) };

    if let Some(g) = gp {
        g.fill_round_rect(x0, ty, total_w, th, th * 0.5, pal.track.argb(255));
        if fill_w > 0.5 {
            g.fill_round_rect(x0, ty, fill_w, th, th * 0.5, fill_col);
        }
        if let Some(f) = live_factor {
            if !muted && f < 0.98 {
                let eff_w = (fill_w * f.clamp(0.0, 1.0)).max(0.0);
                // Show live ducked level overlaid in amber so user always sees both base and effective volume.
                g.fill_round_rect(x0 + eff_w, ty, (fill_w - eff_w).max(0.0), th, th * 0.5, pal.warning_bar.argb(215));
            }
        }
        let thumb_cx = x0 + fill_w;
        let outer_r = if hovered { 9.5 * s } else { 8.0 * s };
        let inner_r = if hovered { 5.5 * s } else { 4.0 * s };
        g.fill_circle(thumb_cx, cy, outer_r, pal.thumb_ring.argb(255));
        let ring_col = if hovered {
            if muted { pal.danger.argb(220) } else { pal.slider_accent.argb(220) }
        } else {
            pal.border_hover.argb(255)
        };
        g.stroke_circle(thumb_cx, cy, outer_r, if hovered { 1.4 } else { 1.0 }, ring_col);
        g.fill_circle(thumb_cx, cy, inner_r, fill_col);
    }
}

fn render_popup_surface(
    hdc: *mut c_void,
    w: i32,
    h: i32,
    s: f32,
    cfg: &AppConfig,
    pal: &Palette,
    devices: &[AudioDevice],
    selected_dev_id: Option<&str>,
    master_vol: u32,
    master_muted: bool,
    sessions: &[AudioSession],
    scroll_y: i32,
    hover_idx: Option<usize>,
    pressed_idx: Option<usize>,
    hotkey_failures: &[String],
    agc: &AgcDisplay,
    active_edit: Option<&PopupEdit>,
    active_scrub: Option<&EditTarget>,
    fonts: &FontCache,
    hits: &mut Vec<HitRect>,
    icon_lookup: &mut dyn FnMut(&str) -> *mut c_void,
    dev_icon_lookup: &mut dyn FnMut(&AudioDevice) -> *mut c_void,
) -> (i32, Rect) {
    let sc = |v: i32| ((v as f32) * s).round() as i32;
    let is_en = cfg.language == AppLang::En;
    let t = |ru: &'static str, en: &'static str| if is_en { en } else { ru };
    hits.clear();

    unsafe {
        SetBkMode(hdc, TRANSPARENT_BK);
        let f_title = fonts.f_title;
        let f_body = fonts.f_body;
        let f_small = fonts.f_small;
        let f_mdl2 = fonts.f_mdl2;
        let f_mdl2_sm = fonts.f_mdl2_sm;
        let f_old = SelectObject(hdc, f_body);

        let gp = GpCanvas::from_hdc(hdc);
        if let Some(ref g) = gp {
            g.fill_rect(0.0, 0.0, w as f32, h as f32, pal.bg.argb(255));
            let bc = pal.border.argb(255);
            let wf = (w - 1).max(0) as f32 + 0.5;
            let hf = (h - 1).max(0) as f32 + 0.5;
            g.stroke_line(0.5, 0.5, wf, 0.5, 1.0, bc);
            g.stroke_line(wf, 0.5, wf, hf, 1.0, bc);
            g.stroke_line(wf, hf, 0.5, hf, 1.0, bc);
            g.stroke_line(0.5, hf, 0.5, 0.5, 1.0, bc);
        } else {
            crate::gdiplus::fill_rect_opaque(hdc, 0, 0, w, h, pal.bg.argb(255));
        }

        let pad = sc(14);
        let inner_w = w - pad * 2;
        let mut y = sc(10);

        // Header bar (draggable + Leveler toggle + Settings gear + optional clickable hotkey warning badge)
        let hdr_h = sc(30);
        let agc_w = sc(94);
        let agc_rc = Rect { left: w - pad - sc(38) - agc_w, top: y + sc(1), right: w - pad - sc(38), bottom: y + hdr_h - sc(1) };
        let title_right = if hotkey_failures.is_empty() { agc_rc.left - sc(8) } else { agc_rc.left - sc(38) };
        SelectObject(hdc, f_title);
        draw_text_line(
            hdc,
            t("Микшер громкости", "Volume Mixer"),
            Rect { left: pad, top: y, right: title_right, bottom: y + hdr_h },
            pal.text.colorref(),
            DT_LEFT | DT_END_ELLIPSIS,
        );
        let mut drag_right = agc_rc.left - sc(4);
        if !hotkey_failures.is_empty() {
            let wrc = Rect { left: agc_rc.left - sc(34), top: y + sc(1), right: agc_rc.left - sc(6), bottom: y + hdr_h - sc(1) };
            let w_idx = hits.len();
            hits.push(HitRect { rc: wrc, kind: HitKind::HotkeyWarning });
            let w_hov = hover_idx == Some(w_idx);
            let w_prs = pressed_idx == Some(w_idx);
            if let Some(ref g) = gp {
                let bg = if w_prs || w_hov { pal.danger_hover.argb(255) } else { pal.danger_bg.argb(255) };
                g.fill_round_rect(wrc.left as f32, wrc.top as f32, (wrc.right - wrc.left) as f32, (wrc.bottom - wrc.top) as f32, sc(6) as f32, bg);
                if w_hov || w_prs {
                    g.stroke_round_rect(wrc.left as f32, wrc.top as f32, (wrc.right - wrc.left) as f32, (wrc.bottom - wrc.top) as f32, sc(6) as f32, 1.2, pal.danger.argb(255));
                }
            }
            draw_glyph(hdc, f_mdl2_sm, f_title, 0xE7BA, wrc, pal.danger.colorref());
            drag_right = wrc.left - sc(4);
        }
        let agc_idx = hits.len();
        hits.push(HitRect { rc: agc_rc, kind: HitKind::HeaderAgc });
        let a_hov = hover_idx == Some(agc_idx);
        let a_prs = pressed_idx == Some(agc_idx);
        if let Some(ref g) = gp {
            let abg = if agc.active {
                if a_prs { pal.accent_pressed.argb(255) } else if a_hov { pal.accent_hover.argb(255) } else { pal.accent.argb(255) }
            } else if a_prs {
                pal.header_btn_pressed.argb(255)
            } else if a_hov {
                pal.header_btn_hover.argb(255)
            } else {
                pal.header_btn_bg.argb(255)
            };
            let abc = if agc.active || a_prs {
                pal.accent.argb(255)
            } else if a_hov {
                pal.border_hover.argb(255)
            } else {
                pal.border.argb(255)
            };
            g.fill_round_rect(agc_rc.left as f32, agc_rc.top as f32, agc_w as f32, (agc_rc.bottom - agc_rc.top) as f32, sc(6) as f32, abg);
            g.stroke_round_rect(agc_rc.left as f32, agc_rc.top as f32, agc_w as f32, (agc_rc.bottom - agc_rc.top) as f32, sc(6) as f32, if agc.active || a_prs || a_hov { 1.3 } else { 1.0 }, abc);
        }
        SelectObject(hdc, f_small);
        let agc_lbl = format_agc_btn_label(agc.active, agc.gain_db, is_en);
        draw_text_line(
            hdc,
            agc_lbl,
            agc_rc,
            if agc.active { pal.text_on_accent.colorref() } else if a_hov { pal.text.colorref() } else { pal.text_dim.colorref() },
            DT_CENTER | DT_END_ELLIPSIS,
        );
        SelectObject(hdc, f_body);
        let gear_rc = Rect { left: w - pad - sc(32), top: y + sc(1), right: w - pad, bottom: y + hdr_h - sc(1) };
        let gear_idx = hits.len();
        hits.push(HitRect { rc: gear_rc, kind: HitKind::HeaderSettings });
        let g_hov = hover_idx == Some(gear_idx);
        let g_prs = pressed_idx == Some(gear_idx);
        if let Some(ref g) = gp {
            let gbg = if g_prs {
                pal.header_btn_pressed.argb(255)
            } else if g_hov {
                pal.header_btn_hover.argb(255)
            } else {
                pal.header_btn_bg.argb(255)
            };
            let gbc = if g_prs {
                pal.accent.argb(255)
            } else if g_hov {
                pal.border_hover.argb(255)
            } else {
                pal.border.argb(255)
            };
            g.fill_round_rect(gear_rc.left as f32, gear_rc.top as f32, sc(32) as f32, (gear_rc.bottom - gear_rc.top) as f32, sc(6) as f32, gbg);
            g.stroke_round_rect(gear_rc.left as f32, gear_rc.top as f32, sc(32) as f32, (gear_rc.bottom - gear_rc.top) as f32, sc(6) as f32, if g_prs { 1.4 } else if g_hov { 1.3 } else { 1.0 }, gbc);
        }
        draw_glyph(hdc, f_mdl2, f_body, 0xE713, gear_rc, pal.text.colorref());
        if drag_right > pad + sc(16) {
            hits.push(HitRect {
                rc: Rect { left: pad, top: y, right: drag_right, bottom: y + hdr_h },
                kind: HitKind::HeaderDrag,
            });
        }
        y += hdr_h + sc(8);

        let mut draw_devices = |hits: &mut Vec<HitRect>, y_start: i32| -> i32 {
            let mut cy = y_start;
            let pill_h = sc(34);
            if devices.is_empty() {
                let empty_rc = Rect { left: pad, top: cy, right: w - pad, bottom: cy + pill_h };
                if let Some(ref g) = gp {
                    g.fill_round_rect(empty_rc.left as f32, empty_rc.top as f32, inner_w as f32, pill_h as f32, sc(7) as f32, pal.card.argb(255));
                    g.stroke_round_rect(empty_rc.left as f32 + 0.5, empty_rc.top as f32 + 0.5, (inner_w - 1) as f32, (pill_h - 1) as f32, sc(7) as f32, 1.0, pal.border.argb(255));
                }
                SelectObject(hdc, f_small);
                draw_text_line(
                    hdc,
                    t("Нет устройств вывода", "No playback devices"),
                    empty_rc,
                    pal.text_dim.colorref(),
                    DT_CENTER | DT_END_ELLIPSIS,
                );
                SelectObject(hdc, f_body);
                return cy + pill_h + sc(10);
            }
            let visible_rows = ((devices.len() + 1) / 2).clamp(1, 5) as i32;
            let max_show = (visible_rows * 2) as usize;
            let overflow = devices.len() > max_show;
            let draw_count = if overflow { max_show - 1 } else { devices.len() };
            let gap = sc(8);
            let col_w = (inner_w - gap) / 2;
            for (i, dev) in devices.iter().take(draw_count).enumerate() {
                let col = (i % 2) as i32;
                let row = (i / 2) as i32;
                let x = pad + col * (col_w + gap);
                let dy = cy + row * (pill_h + sc(6));
                let rc = Rect { left: x, top: dy, right: x + col_w, bottom: dy + pill_h };
                let active = eq_opt_dev_id(selected_dev_id, Some(dev.id.as_str())) || (selected_dev_id.is_none() && dev.is_default);
                let h_idx = hits.len();
                hits.push(HitRect { rc, kind: HitKind::DevicePill(dev.id.clone()) });
                let is_hov = hover_idx == Some(h_idx);
                let is_prs = pressed_idx == Some(h_idx);
                if let Some(ref g) = gp {
                    let bg = if is_prs {
                        pal.header_btn_pressed.argb(255)
                    } else if active {
                        if is_hov { pal.card_selected_hover.argb(255) } else { pal.card_selected.argb(255) }
                    } else if is_hov {
                        pal.card_hover.argb(255)
                    } else {
                        pal.card.argb(255)
                    };
                    let bcol = if is_prs || active {
                        pal.accent.argb(255)
                    } else if is_hov {
                        pal.border_hover.argb(255)
                    } else {
                        pal.border.argb(255)
                    };
                    let bw = if is_prs { 1.4 } else if active || is_hov { 1.3 } else { 1.0 };
                    g.fill_round_rect(rc.left as f32, rc.top as f32, col_w as f32, pill_h as f32, sc(7) as f32, bg);
                    g.stroke_round_rect(rc.left as f32 + 0.5, rc.top as f32 + 0.5, (col_w - 1) as f32, (pill_h - 1) as f32, sc(7) as f32, bw, bcol);
                }
                let dev_ico = dev_icon_lookup(dev);
                if !dev_ico.is_null() {
                    let isz = sc(18);
                    DrawIconEx(
                        hdc,
                        rc.left + sc(7),
                        rc.top + (pill_h - isz) / 2,
                        dev_ico,
                        isz,
                        isz,
                        0,
                        ptr::null_mut(),
                        DI_NORMAL,
                    );
                } else {
                    let icon_rc = Rect { left: rc.left + sc(6), top: rc.top, right: rc.left + sc(28), bottom: rc.bottom };
                    draw_glyph(hdc, f_mdl2, f_body, dev.glyph, icon_rc, if active { pal.accent_text.colorref() } else if is_hov { pal.text.colorref() } else { pal.text_dim.colorref() });
                }
                SelectObject(hdc, f_small);
                draw_text_line(
                    hdc,
                    &dev.name,
                    Rect { left: rc.left + sc(30), top: rc.top, right: rc.right - sc(8), bottom: rc.bottom },
                    if active || is_hov { pal.text.colorref() } else { pal.text_dim.colorref() },
                    DT_LEFT | DT_END_ELLIPSIS,
                );
                SelectObject(hdc, f_body);
            }
            if overflow {
                let extra = devices.len() - draw_count;
                let idx = max_show - 1;
                let col = (idx % 2) as i32;
                let row = (idx / 2) as i32;
                let x = pad + col * (col_w + gap);
                let dy = cy + row * (pill_h + sc(6));
                let rc = Rect { left: x, top: dy, right: x + col_w, bottom: dy + pill_h };
                let h_idx = hits.len();
                hits.push(HitRect { rc, kind: HitKind::OpenDevicesTab });
                let is_hov = hover_idx == Some(h_idx);
                if let Some(ref g) = gp {
                    g.fill_round_rect(rc.left as f32, rc.top as f32, col_w as f32, pill_h as f32, sc(7) as f32, if is_hov { pal.card_hover.argb(255) } else { pal.header_btn_bg.argb(255) });
                    g.stroke_round_rect(rc.left as f32 + 0.5, rc.top as f32 + 0.5, (col_w - 1) as f32, (pill_h - 1) as f32, sc(7) as f32, 1.0, if is_hov { pal.border_hover.argb(255) } else { pal.border.argb(255) });
                }
                SelectObject(hdc, f_small);
                let more_lbl = if is_en { format!("+{extra} more...") } else { format!("Еще +{extra}...") };
                draw_text_line(hdc, &more_lbl, rc, pal.accent_text.colorref(), DT_CENTER | DT_END_ELLIPSIS);
                SelectObject(hdc, f_body);
            }
            cy += visible_rows * (pill_h + sc(6)) + sc(4);
            cy
        };

        let draw_master = |hits: &mut Vec<HitRect>, y_start: i32| -> i32 {
            let mh = sc(62);
            let mrc = Rect { left: pad, top: y_start, right: w - pad, bottom: y_start + mh };
            let mute_rc = Rect { left: mrc.left + sc(8), top: mrc.top + sc(16), right: mrc.left + sc(38), bottom: mrc.top + sc(46) };
            let m_idx = hits.len();
            hits.push(HitRect { rc: mute_rc, kind: HitKind::MasterMute });
            let slider_rc = Rect { left: mrc.left + sc(50), top: mrc.top + sc(30), right: mrc.right - sc(16), bottom: mrc.top + sc(52) };
            let s_idx = hits.len();
            hits.push(HitRect { rc: slider_rc, kind: HitKind::MasterSlider });
            let m_hov = hover_idx == Some(m_idx);
            let m_prs = pressed_idx == Some(m_idx);
            let s_hov = hover_idx == Some(s_idx) || pressed_idx == Some(s_idx);
            let master_active = m_hov || m_prs || s_hov;
            if let Some(ref g) = gp {
                g.fill_round_rect(mrc.left as f32, mrc.top as f32, inner_w as f32, mh as f32, sc(8) as f32, pal.card.argb(255));
                g.stroke_round_rect(mrc.left as f32 + 0.5, mrc.top as f32 + 0.5, (inner_w - 1) as f32, (mh - 1) as f32, sc(8) as f32, if master_active { 1.1 } else { 1.0 }, if master_active { pal.border_hover.argb(255) } else { pal.border.argb(255) });
            }
            let dev_label = devices
                .iter()
                .find(|d| eq_opt_dev_id(Some(d.id.as_str()), selected_dev_id))
                .map(|d| d.name.as_str())
                .unwrap_or_else(|| t("Общая громкость", "Master Volume"));
            SelectObject(hdc, f_title);
            draw_text_line(
                hdc,
                dev_label,
                Rect { left: mrc.left + sc(50), top: mrc.top + sc(7), right: mrc.right - sc(64), bottom: mrc.top + sc(27) },
                pal.text.colorref(),
                DT_LEFT | DT_END_ELLIPSIS,
            );
            let m_edit = active_edit.filter(|e| e.target == EditTarget::MasterVol);
            let m_scrub = active_scrub == Some(&EditTarget::MasterVol);
            let pct_rc = Rect { left: mrc.right - sc(60), top: mrc.top + sc(6), right: mrc.right - sc(10), bottom: mrc.top + sc(27) };
            let mv_idx = hits.len();
            hits.push(HitRect { rc: pct_rc, kind: HitKind::MasterVolInput });
            let mv_hov = hover_idx == Some(mv_idx);
            let pct_txt = if let Some(ed) = m_edit {
                ed.text.clone()
            } else if master_muted {
                t("Выкл", "Mute").to_string()
            } else {
                format!("{master_vol}%")
            };
            SelectObject(hdc, f_small);
            if m_edit.is_some() || m_scrub || mv_hov {
                draw_inline_value_chip(
                    hdc,
                    gp.as_ref(),
                    pct_rc,
                    &pct_txt,
                    m_edit.is_some(),
                    m_scrub,
                    m_edit.map(|e| e.select_all).unwrap_or(false),
                    m_edit.map(|e| e.cursor).unwrap_or(0),
                    mv_hov,
                    pal,
                    s,
                    DT_CENTER,
                );
            } else {
                draw_text_line(
                    hdc,
                    &pct_txt,
                    pct_rc,
                    if master_muted { pal.danger.colorref() } else if master_active { pal.text.colorref() } else { pal.text_dim.colorref() },
                    DT_RIGHT,
                );
            }
            SelectObject(hdc, f_body);
            if let Some(ref g) = gp {
                let mbg = if m_prs {
                    if master_muted { pal.danger_bg.argb(255) } else { pal.header_btn_pressed.argb(255) }
                } else if master_muted {
                    if m_hov { pal.danger_hover.argb(255) } else { pal.danger_bg.argb(255) }
                } else if m_hov {
                    pal.header_btn_hover.argb(255)
                } else {
                    pal.header_btn_bg.argb(255)
                };
                let mbc = if m_prs {
                    if master_muted { pal.danger.argb(255) } else { pal.accent.argb(255) }
                } else if m_hov {
                    if master_muted { pal.danger.argb(255) } else { pal.border_hover.argb(255) }
                } else {
                    pal.border.argb(255)
                };
                g.fill_round_rect(mute_rc.left as f32, mute_rc.top as f32, sc(30) as f32, sc(30) as f32, sc(6) as f32, mbg);
                g.stroke_round_rect(mute_rc.left as f32, mute_rc.top as f32, sc(30) as f32, sc(30) as f32, sc(6) as f32, if m_prs { 1.4 } else if m_hov { 1.3 } else { 1.0 }, mbc);
            }
            let glyph = VOLUME_GLYPHS[icon_index_for_volume(master_muted, master_vol)];
            draw_glyph(hdc, f_mdl2, f_body, glyph, mute_rc, if master_muted { pal.danger.colorref() } else { pal.text.colorref() });

            draw_fluent_slider(gp.as_ref(), slider_rc, master_vol, master_muted, s_hov, None, pal, s);
            y_start + mh + sc(10)
        };

        if !cfg.device_view_at_bottom {
            y = draw_devices(hits, y);
        }
        y = draw_master(hits, y);

        if agc.active {
            let compact = is_agc_compact(w, s);
            let ah = if compact { sc(114) } else { sc(88) };
            let arc = Rect { left: pad, top: y, right: w - pad, bottom: y + ah };
            if let Some(ref g) = gp {
                g.fill_round_rect(arc.left as f32, arc.top as f32, inner_w as f32, ah as f32, sc(8) as f32, pal.accent_soft.argb(255));
                g.stroke_round_rect(arc.left as f32 + 0.5, arc.top as f32 + 0.5, (inner_w - 1) as f32, (ah - 1) as f32, sc(8) as f32, 1.0, pal.accent.argb(140));
            }
            // Row 1: Human status (+ LUFS / clickable Win FX warning) + clickable target chip
            let status_txt = format_agc_status(agc.muted, agc.peak_db, agc.gate_db, agc.gain_db, is_en);
            let mode_tag = if agc.win_loudness_eq {
                if is_en { "Win FX!" } else { "Эффект Win!" }
            } else if agc.using_loopback {
                "LUFS"
            } else {
                "Peak"
            };
            let left_hdr = if agc.win_loudness_eq {
                if compact {
                    mode_tag.to_string()
                } else {
                    format!("{status_txt} ({mode_tag})")
                }
            } else if compact {
                status_txt.clone()
            } else {
                format!("{status_txt} ({mode_tag})")
            };
            let t_w = if compact { sc(92) } else { sc(108) }.min((inner_w / 2) - sc(6));
            let target_rc = Rect { left: arc.right - sc(10) - t_w, top: arc.top + sc(5), right: arc.right - sc(10), bottom: arc.top + sc(25) };
            let t_idx = hits.len();
            hits.push(HitRect { rc: target_rc, kind: HitKind::AgcTargetInput });
            let t_edit = active_edit.filter(|e| e.target == EditTarget::AgcTargetDb);
            let t_hov = hover_idx == Some(t_idx);
            SelectObject(hdc, f_small);
            let hdr_rc = Rect { left: arc.left + sc(10), top: arc.top + sc(5), right: target_rc.left - sc(6), bottom: arc.top + sc(25) };
            if agc.win_loudness_eq {
                let w_idx = hits.len();
                hits.push(HitRect { rc: hdr_rc, kind: HitKind::OpenSoundCpl });
                let w_hov = hover_idx == Some(w_idx);
                let w_prs = pressed_idx == Some(w_idx);
                if let Some(ref g) = gp {
                    if w_hov || w_prs {
                        let bg = if w_prs { pal.header_btn_pressed.argb(230) } else { pal.header_btn_hover.argb(220) };
                        g.fill_round_rect((hdr_rc.left - sc(3)) as f32, hdr_rc.top as f32, ((hdr_rc.right - hdr_rc.left) + sc(6)) as f32, (hdr_rc.bottom - hdr_rc.top) as f32, sc(4) as f32, bg);
                        g.stroke_round_rect((hdr_rc.left - sc(3)) as f32, hdr_rc.top as f32, ((hdr_rc.right - hdr_rc.left) + sc(6)) as f32, (hdr_rc.bottom - hdr_rc.top) as f32, sc(4) as f32, 1.0, pal.warning_bar.argb(220));
                    }
                    let txt_w = measure_text_width(hdc, &left_hdr).min((hdr_rc.right - hdr_rc.left).max(1));
                    let ul_y = (hdr_rc.bottom - sc(2)) as f32;
                    g.stroke_line(hdr_rc.left as f32, ul_y, (hdr_rc.left + txt_w) as f32, ul_y, if w_hov { 1.2 } else { 0.9 }, pal.warning_text.argb(if w_hov { 255 } else { 180 }));
                }
            }
            draw_text_line(
                hdc,
                &left_hdr,
                hdr_rc,
                if agc.win_loudness_eq { pal.warning_text.colorref() } else { pal.text.colorref() },
                DT_LEFT | DT_END_ELLIPSIS,
            );
            let target_txt = if let Some(ed) = t_edit {
                ed.text.clone()
            } else if is_en {
                format!("Target: {} dB", agc.target_db.round() as i32)
            } else {
                format!("Цель: {} дБ", agc.target_db.round() as i32)
            };
            let t_scrub = active_scrub == Some(&EditTarget::AgcTargetDb);
            draw_inline_value_chip(
                hdc,
                gp.as_ref(),
                target_rc,
                &target_txt,
                t_edit.is_some(),
                t_scrub,
                t_edit.map(|e| e.select_all).unwrap_or(false),
                t_edit.map(|e| e.cursor).unwrap_or(0),
                t_hov,
                pal,
                s,
                DT_CENTER,
            );

            // Row 2: Speed presets (Fast / Mid / Smooth) + threshold slider (wraps cleanly below presets when compact)
            let preset_labels = if is_en {
                ["Fast", "Mid", "Smooth"]
            } else {
                ["Быстро", "Средне", "Плавно"]
            };
            let p_gap = sc(5);
            let p_w = if compact {
                ((inner_w - sc(20) - 2 * p_gap) / 3).max(sc(46))
            } else {
                sc(54)
            };
            let p_h = sc(22);
            let p_y = arc.top + sc(30);
            for (i, lbl) in preset_labels.iter().enumerate() {
                let px = arc.left + sc(10) + (i as i32) * (p_w + p_gap);
                let pw_use = if compact && i == 2 { (arc.right - sc(10) - px).max(sc(42)) } else { p_w };
                let prc = Rect { left: px, top: p_y, right: px + pw_use, bottom: p_y + p_h };
                let p_idx = hits.len();
                hits.push(HitRect { rc: prc, kind: HitKind::AgcPreset(i) });
                let active_p = agc.preset == AgcPreset::from_index(i);
                let p_hov = hover_idx == Some(p_idx);
                let p_prs = pressed_idx == Some(p_idx);
                if let Some(ref g) = gp {
                    let bg = if active_p {
                        if p_hov { pal.accent_hover.argb(255) } else { pal.accent.argb(255) }
                    } else if p_prs {
                        pal.header_btn_pressed.argb(255)
                    } else if p_hov {
                        pal.header_btn_hover.argb(255)
                    } else {
                        pal.header_btn_bg.argb(255)
                    };
                    let bc = if active_p || p_prs {
                        pal.accent.argb(255)
                    } else if p_hov {
                        pal.border_hover.argb(255)
                    } else {
                        pal.border.argb(255)
                    };
                    g.fill_round_rect(prc.left as f32, prc.top as f32, pw_use as f32, p_h as f32, sc(5) as f32, bg);
                    g.stroke_round_rect(prc.left as f32 + 0.5, prc.top as f32 + 0.5, (pw_use - 1) as f32, (p_h - 1) as f32, sc(5) as f32, 1.0, bc);
                }
                draw_text_line(
                    hdc,
                    lbl,
                    prc,
                    if active_p { pal.text_on_accent.colorref() } else if p_hov { pal.text.colorref() } else { pal.text_dim.colorref() },
                    DT_CENTER | DT_END_ELLIPSIS,
                );
            }

            let meter_rc = if compact {
                Rect {
                    left: arc.left + sc(12),
                    top: p_y + p_h + sc(4),
                    right: arc.right - sc(12),
                    bottom: p_y + p_h + sc(26),
                }
            } else {
                Rect {
                    left: arc.left + sc(10) + 3 * p_w + 2 * p_gap + sc(10),
                    top: p_y,
                    right: arc.right - sc(12),
                    bottom: p_y + p_h,
                }
            };
            let out_of_range_low = agc.target_db < AGC_SLIDER_MIN_DB;
            let meter_left_pad = if out_of_range_low { sc(10) } else { 0 };
            let meter_hit_rc = Rect {
                left: meter_rc.left + meter_left_pad,
                top: meter_rc.top,
                right: meter_rc.right,
                bottom: meter_rc.bottom,
            };
            let m_idx = hits.len();
            hits.push(HitRect { rc: meter_hit_rc, kind: HitKind::AgcTargetSlider });
            let m_hov = hover_idx == Some(m_idx) || pressed_idx == Some(m_idx);
            if out_of_range_low {
                draw_text_line(
                    hdc,
                    "<",
                    Rect { left: meter_rc.left, top: meter_rc.top, right: meter_rc.left + sc(10), bottom: meter_rc.bottom },
                    pal.warning_text.colorref(),
                    DT_CENTER,
                );
            }
            let meter_x = (meter_rc.left + meter_left_pad) as f32;
            let meter_w = (meter_rc.right - meter_rc.left - meter_left_pad).max(24) as f32;
            let meter_h = sc(6) as f32;
            let meter_cy = ((meter_rc.top + meter_rc.bottom) as f32) * 0.5;
            let meter_y = meter_cy - meter_h * 0.5;
            if let Some(ref g) = gp {
                g.fill_round_rect(meter_x, meter_y, meter_w, meter_h, meter_h * 0.5, pal.track.argb(255));
                let peak_norm = if agc.muted {
                    0.0
                } else {
                    db_to_meter_frac(agc.peak_db)
                };
                let fill_w = meter_w * peak_norm;
                if fill_w > 1.0 {
                    let mcol = if agc.peak_db > agc.target_db + 1.0 {
                        pal.warning_bar.argb(255)
                    } else {
                        pal.slider_accent.argb(255)
                    };
                    g.fill_round_rect(meter_x, meter_y, fill_w, meter_h, meter_h * 0.5, mcol);
                }
                // Draw upper/lower tick notches AFTER fill bar so -36/-24/-12 remain visible at all levels.
                for tick_db in [-36.0f32, -24.0, -12.0] {
                    let tx = meter_x + meter_w * db_to_meter_frac(tick_db);
                    g.stroke_line(tx, meter_y - 3.0 * s, tx, meter_y - 0.5 * s, 1.0, pal.border_hover.argb(220));
                    g.stroke_line(tx, meter_y + meter_h + 0.5 * s, tx, meter_y + meter_h + 3.0 * s, 1.0, pal.border_hover.argb(220));
                }
                let hx = meter_x + meter_w * db_to_meter_frac(agc.target_db);
                let outer_r = if m_hov { 8.0 * s } else { 6.5 * s };
                let inner_r = if m_hov { 4.2 * s } else { 3.2 * s };
                g.fill_circle(hx, meter_cy, outer_r, pal.thumb_ring.argb(255));
                g.stroke_circle(
                    hx,
                    meter_cy,
                    outer_r,
                    if m_hov { 1.4 } else { 1.0 },
                    if m_hov { pal.slider_accent.argb(230) } else { pal.border_hover.argb(255) },
                );
                g.fill_circle(hx, meter_cy, inner_r, pal.slider_accent.argb(255));
            }

            // Row 3 (or 4 when compact): 3 clickable inline dynamics chips (Attack, Release, Boost)
            let c_gap = sc(6);
            let c_avail = inner_w - sc(20) - 2 * c_gap;
            let c_w = (c_avail / 3).max(sc(54));
            let c_y = if compact { arc.top + sc(84) } else { arc.top + sc(58) };
            let c_h = sc(22);
            let chips = [
                (
                    HitKind::AgcAttackInput,
                    EditTarget::AgcAttackMs,
                    if is_en {
                        if compact { format!("A:{}", agc.attack_ms) } else { format!("Atk: {} ms", agc.attack_ms) }
                    } else if compact {
                        format!("А:{}", agc.attack_ms)
                    } else {
                        format!("Атака: {} мс", agc.attack_ms)
                    },
                    false,
                ),
                (
                    HitKind::AgcReleaseInput,
                    EditTarget::AgcReleaseMs,
                    if is_en {
                        if compact { format!("R:{}", agc.release_ms) } else { format!("Rel: {} ms", agc.release_ms) }
                    } else if compact {
                        format!("Р:{}", agc.release_ms)
                    } else {
                        format!("Релиз: {} мс", agc.release_ms)
                    },
                    false,
                ),
                (
                    HitKind::AgcBoostInput,
                    EditTarget::AgcMaxBoostDb,
                    if is_en {
                        if compact { format!("B:{}", agc.max_boost_db) } else { format!("Boost: {} dB", agc.max_boost_db) }
                    } else if compact {
                        format!("Б:{}", agc.max_boost_db)
                    } else {
                        format!("Буст: {} дБ", agc.max_boost_db)
                    },
                    agc.max_boost_db > 0,
                ),
            ];
            for (i, (kind, et, default_txt, warn_boost)) in chips.into_iter().enumerate() {
                let cx = arc.left + sc(10) + (i as i32) * (c_w + c_gap);
                let cw_use = if i == 2 { (arc.right - sc(10) - cx).max(sc(48)) } else { c_w };
                let crc = Rect { left: cx, top: c_y, right: cx + cw_use, bottom: c_y + c_h };
                let c_idx = hits.len();
                hits.push(HitRect { rc: crc, kind });
                let ed = active_edit.filter(|e| e.target == et);
                let c_scrub = active_scrub == Some(&et);
                let c_hov = hover_idx == Some(c_idx);
                let txt = ed.map(|e| e.text.clone()).unwrap_or(default_txt);
                if warn_boost && ed.is_none() {
                    if let Some(ref g) = gp {
                        let bg = if c_scrub {
                            pal.accent_soft.argb(255)
                        } else if c_hov {
                            pal.header_btn_hover.argb(235)
                        } else {
                            pal.header_btn_bg.argb(190)
                        };
                        let bc = if c_scrub { pal.accent.argb(255) } else { pal.warning_bar.argb(210) };
                        g.fill_round_rect(crc.left as f32, crc.top as f32, cw_use as f32, c_h as f32, (4.0 * s).round(), bg);
                        g.stroke_round_rect(crc.left as f32 + 0.5, crc.top as f32 + 0.5, (cw_use - 1) as f32, (c_h - 1) as f32, (4.0 * s).round(), if c_scrub { 1.3 } else { 1.1 }, bc);
                    }
                    let pad_x = (3.0 * s).round() as i32;
                    draw_text_line(
                        hdc,
                        &txt,
                        Rect { left: crc.left + pad_x, top: crc.top, right: crc.right - pad_x, bottom: crc.bottom },
                        pal.warning_text.colorref(),
                        DT_CENTER | DT_END_ELLIPSIS,
                    );
                } else {
                    draw_inline_value_chip(
                        hdc,
                        gp.as_ref(),
                        crc,
                        &txt,
                        ed.is_some(),
                        c_scrub,
                        ed.map(|e| e.select_all).unwrap_or(false),
                        ed.map(|e| e.cursor).unwrap_or(0),
                        c_hov,
                        pal,
                        s,
                        DT_CENTER,
                    );
                }
            }
            SelectObject(hdc, f_body);
            y += ah + sc(8);
        }

        let bottom_reserve = if cfg.device_view_at_bottom {
            let visible_rows = ((devices.len() + 1) / 2).clamp(1, 5) as i32;
            visible_rows * sc(40) + sc(22)
        } else {
            sc(14)
        };

        let clip_rc = Rect {
            left: pad,
            top: y,
            right: w - pad,
            bottom: (h - bottom_reserve).max(y + sc(48)),
        };
        let row_h = sc(48);
        let row_gap = sc(6);
        let total_sess_h = if sessions.is_empty() {
            0
        } else {
            (sessions.len() as i32) * row_h + ((sessions.len() as i32) - 1) * row_gap
        };
        let view_h = clip_rc.bottom - clip_rc.top;
        let max_scroll = (total_sess_h - view_h).max(0);
        let clamped_scroll = scroll_y.clamp(0, max_scroll);

        // Expand GDI and GDI+ clip rect slightly so right/bottom card strokes are never shaved off by exclusive clip bounds.
        let saved = SaveDC(hdc);
        let cx = (clip_rc.left - sc(2)).max(1);
        let cy = (clip_rc.top - sc(1)).max(1);
        let cx2 = (clip_rc.right + sc(2)).min(w - 1);
        let cy2 = (clip_rc.bottom + sc(2)).min(h - 1);
        IntersectClipRect(hdc, cx, cy, cx2, cy2);
        if let Some(ref g) = gp {
            g.set_clip_rect(cx, cy, cx2 - cx, cy2 - cy);
        }

        let mut sy = clip_rc.top - clamped_scroll;
        if sessions.is_empty() {
            SelectObject(hdc, f_small);
            draw_text_line(
                hdc,
                t("Нет активных приложений", "No active audio sessions"),
                clip_rc,
                pal.text_dim.colorref(),
                DT_CENTER | DT_END_ELLIPSIS,
            );
            SelectObject(hdc, f_body);
        }
        for sess in sessions {
            let src = Rect { left: clip_rc.left, top: sy, right: clip_rc.right - if max_scroll > 0 { sc(10) } else { 0 }, bottom: sy + row_h };
            if src.bottom > clip_rc.top && src.top < clip_rc.bottom {
                let mute_rc = Rect { left: src.left + sc(8), top: src.top + sc(9), right: src.left + sc(38), bottom: src.top + sc(39) };
                let m_idx = intersect_rect(mute_rc, clip_rc).map(|clipped| {
                    let idx = hits.len();
                    hits.push(HitRect { rc: clipped, kind: HitKind::SessionMute(sess.key.clone()) });
                    idx
                });
                let slider_rc = Rect { left: src.left + sc(50), top: src.top + sc(23), right: src.right - sc(16), bottom: src.top + sc(42) };
                let s_idx = intersect_rect(slider_rc, clip_rc).map(|clipped| {
                    let idx = hits.len();
                    hits.push(HitRect { rc: clipped, kind: HitKind::SessionSlider(sess.key.clone()) });
                    idx
                });
                let m_hov = m_idx.is_some() && hover_idx == m_idx;
                let m_prs = m_idx.is_some() && pressed_idx == m_idx;
                let s_hov = s_idx.is_some() && (hover_idx == s_idx || pressed_idx == s_idx);
                let row_active = m_hov || m_prs || s_hov;

                if let Some(ref g) = gp {
                    g.fill_round_rect(src.left as f32, src.top as f32, (src.right - src.left) as f32, row_h as f32, sc(8) as f32, pal.card.argb(255));
                    g.stroke_round_rect(src.left as f32 + 0.5, src.top as f32 + 0.5, (src.right - src.left - 1) as f32, (row_h - 1) as f32, sc(8) as f32, if row_active { 1.1 } else { 1.0 }, if row_active { pal.border_hover.argb(255) } else { pal.border.argb(255) });
                }

                // Always draw rounded tactile plate behind both app icons (e.g. Firefox) and MDL2 glyphs.
                if let Some(ref g) = gp {
                    let tile_bg = if m_prs {
                        if sess.muted { pal.danger_bg.argb(255) } else { pal.header_btn_pressed.argb(255) }
                    } else if sess.muted {
                        if m_hov { pal.danger_hover.argb(255) } else { pal.danger_bg.argb(255) }
                    } else if m_hov {
                        pal.header_btn_hover.argb(255)
                    } else {
                        pal.header_btn_bg.argb(255)
                    };
                    let tile_bc = if m_prs {
                        if sess.muted { pal.danger.argb(255) } else { pal.accent.argb(255) }
                    } else if m_hov {
                        if sess.muted { pal.danger.argb(255) } else { pal.border_hover.argb(255) }
                    } else {
                        pal.border.argb(255)
                    };
                    g.fill_round_rect(mute_rc.left as f32, mute_rc.top as f32, sc(30) as f32, sc(30) as f32, sc(6) as f32, tile_bg);
                    g.stroke_round_rect(mute_rc.left as f32, mute_rc.top as f32, sc(30) as f32, sc(30) as f32, sc(6) as f32, if m_prs { 1.4 } else if m_hov { 1.3 } else { 1.0 }, tile_bc);
                }

                let hicon = icon_lookup(&sess.exe_path);
                if !hicon.is_null() {
                    DrawIconEx(hdc, mute_rc.left + sc(6), mute_rc.top + sc(6), hicon, sc(18), sc(18), 0, ptr::null_mut(), DI_NORMAL);
                    if sess.muted {
                        if let Some(ref g) = gp {
                            g.fill_circle((mute_rc.right - sc(4)) as f32, (mute_rc.bottom - sc(4)) as f32, sc(7) as f32, pal.danger.argb(255));
                        }
                        let brc = Rect { left: mute_rc.right - sc(11), top: mute_rc.bottom - sc(11), right: mute_rc.right + sc(3), bottom: mute_rc.bottom + sc(3) };
                        draw_glyph(hdc, f_mdl2_sm, f_body, 0xE74F, brc, pal.danger_on_fill.colorref());
                    }
                } else {
                    let g_code = if sess.is_system_sounds || sess.muted {
                        VOLUME_GLYPHS[icon_index_for_volume(sess.muted, sess.volume)]
                    } else {
                        0xE8D6
                    };
                    draw_glyph(hdc, f_mdl2, f_body, g_code, mute_rc, if sess.muted { pal.danger.colorref() } else { pal.text.colorref() });
                }

                // Stable activity dot (name stays aligned at src.left + sc(50) matching Master and sliders).
                if sess.active && !sess.muted {
                    if let Some(ref g) = gp {
                        g.fill_circle((src.left + sc(44)) as f32, (src.top + sc(14)) as f32, 2.5 * s, pal.accent.argb(255));
                    }
                }

                SelectObject(hdc, f_body);
                draw_text_line(
                    hdc,
                    &sess.display_name,
                    Rect { left: src.left + sc(50), top: src.top + sc(4), right: src.right - sc(64), bottom: src.top + sc(23) },
                    pal.text.colorref(),
                    DT_LEFT | DT_END_ELLIPSIS,
                );
                let s_edit = active_edit.filter(|e| matches!(&e.target, EditTarget::SessionVol(k) if k == &sess.key));
                let s_scrub = matches!(active_scrub, Some(EditTarget::SessionVol(k)) if k == &sess.key);
                let spct_rc = Rect { left: src.right - sc(58), top: src.top + sc(3), right: src.right - sc(10), bottom: src.top + sc(22) };
                let sv_idx = intersect_rect(spct_rc, clip_rc).map(|clipped| {
                    let idx = hits.len();
                    hits.push(HitRect { rc: clipped, kind: HitKind::SessionVolInput(sess.key.clone()) });
                    idx
                });
                let sv_hov = sv_idx.is_some() && hover_idx == sv_idx;
                let pct = if let Some(ed) = s_edit {
                    ed.text.clone()
                } else if sess.muted {
                    t("Выкл", "Mute").to_string()
                } else {
                    format!("{}%", sess.volume)
                };
                SelectObject(hdc, f_small);
                if s_edit.is_some() || s_scrub || sv_hov {
                    draw_inline_value_chip(
                        hdc,
                        gp.as_ref(),
                        spct_rc,
                        &pct,
                        s_edit.is_some(),
                        s_scrub,
                        s_edit.map(|e| e.select_all).unwrap_or(false),
                        s_edit.map(|e| e.cursor).unwrap_or(0),
                        sv_hov,
                        pal,
                        s,
                        DT_CENTER,
                    );
                } else {
                    draw_text_line(
                        hdc,
                        &pct,
                        spct_rc,
                        if sess.muted { pal.danger.colorref() } else if row_active { pal.text.colorref() } else { pal.text_dim.colorref() },
                        DT_RIGHT,
                    );
                }
                SelectObject(hdc, f_body);

                let live_fac = if agc.active && agc.on_selected_dev && sess.active {
                    Some(agc.applied_factor)
                } else {
                    None
                };
                draw_fluent_slider(
                    gp.as_ref(),
                    slider_rc,
                    sess.volume,
                    sess.muted,
                    s_hov,
                    live_fac,
                    pal,
                    s,
                );
            }
            sy += row_h + row_gap;
        }
        RestoreDC(hdc, saved);
        if let Some(ref g) = gp {
            g.reset_clip();
        }

        if max_scroll > 0 {
            let track_rc = Rect {
                left: clip_rc.right - sc(8),
                top: clip_rc.top,
                right: clip_rc.right,
                bottom: clip_rc.bottom,
            };
            let frac = (view_h as f32) / (total_sess_h as f32);
            let thumb_h = ((view_h as f32) * frac).max(sc(20) as f32).round() as i32;
            let thumb_y = clip_rc.top as f32 + ((clamped_scroll as f32) / (max_scroll as f32)) * ((view_h - thumb_h).max(0) as f32);
            let sb_idx = hits.len();
            hits.push(HitRect {
                rc: track_rc,
                kind: HitKind::SessionScroll {
                    track_top: clip_rc.top,
                    track_h: view_h,
                    thumb_h,
                    max_scroll,
                },
            });
            let sb_hov = hover_idx == Some(sb_idx) || pressed_idx == Some(sb_idx);
            if let Some(ref g) = gp {
                let bar_w = if sb_hov { sc(6) } else { sc(4) };
                let bar_x = (clip_rc.right - bar_w) as f32;
                g.fill_round_rect(bar_x, thumb_y, bar_w as f32, thumb_h as f32, (bar_w as f32) * 0.5, pal.scrollbar.argb(if sb_hov { 255 } else { 200 }));
            }
        }

        if cfg.device_view_at_bottom {
            let _ = draw_devices(hits, clip_rc.bottom + sc(10));
        }

        // Subtle bottom-right resize grip cue.
        if let Some(ref g) = gp {
            let gcol = pal.text_dim.argb(120);
            let sw = 1.2 * s;
            g.stroke_line((w - sc(13)) as f32, (h - sc(4)) as f32, (w - sc(4)) as f32, (h - sc(13)) as f32, sw, gcol);
            g.stroke_line((w - sc(8)) as f32, (h - sc(4)) as f32, (w - sc(4)) as f32, (h - sc(8)) as f32, sw, gcol);
        }

        drop(gp);
        SelectObject(hdc, f_old);
        (max_scroll, clip_rc)
    }
}

/// Renders realistic Light or Dark Fluent popup preview directly to a 32-bit BMP file for visual QA.
pub fn render_preview_bmp(path: &str, dark: bool) -> Result<(), String> {
    let w = 400i32;
    let h = 48 + (1 * 40 + 4) + 72 + 96 + (3 * 54 - 6) + 22;
    let bmi = BitmapInfo {
        bmi_header: BitmapInfoHeader {
            bi_size: std::mem::size_of::<BitmapInfoHeader>() as u32,
            bi_width: w,
            bi_height: -h,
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
    let mut cfg = AppConfig::default();
    cfg.window_width = w;
    let pal = Palette::for_mode(dark);
    let devices = vec![
        AudioDevice {
            id: "dev1".to_string(),
            name: "Динамики (Realtek(R) Audio)".to_string(),
            is_default: true,
            volume: 68,
            muted: false,
            glyph: 0xE7F5,
            icon_path: String::new(),
            form_factor: 1,
        },
        AudioDevice {
            id: "dev2".to_string(),
            name: "Станция Алиса (Stereo)".to_string(),
            is_default: false,
            volume: 42,
            muted: false,
            glyph: 0xE702,
            icon_path: String::new(),
            form_factor: 1,
        },
    ];
    let sessions = vec![
        AudioSession {
            key: "firefox".to_string(),
            display_name: "Firefox".to_string(),
            exe_path: String::new(),
            is_system_sounds: false,
            is_music: false,
            active: true,
            volume: 100,
            muted: false,
        },
        AudioSession {
            key: "discord".to_string(),
            display_name: "Discord".to_string(),
            exe_path: String::new(),
            is_system_sounds: false,
            is_music: false,
            active: true,
            volume: 35,
            muted: true,
        },
        AudioSession {
            key: "sys".to_string(),
            display_name: "Системные звуки".to_string(),
            exe_path: String::new(),
            is_system_sounds: true,
            is_music: false,
            active: false,
            volume: 1,
            muted: false,
        },
    ];
    unsafe {
        let mut bits: *mut c_void = ptr::null_mut();
        let dc = CreateCompatibleDC(ptr::null_mut());
        let bm = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
        if bm.is_null() || bits.is_null() {
            DeleteDC(dc);
            return Err("CreateDIBSection failed".to_string());
        }
        let old = SelectObject(dc, bm);
        let ico_spk = icons::load_device_hicon("speakers", "", 1, 18);
        let mut null_icon = |_p: &str| ptr::null_mut();
        let mut dev_icon = |d: &AudioDevice| {
            // Render Bluetooth MDL2 glyph (0xE702) for wireless speaker preview.
            if d.id == "dev1" { ico_spk } else { ptr::null_mut() }
        };
        let mut fc = FontCache::empty();
        fc.ensure(96, 1.0);
        let agc_disp = AgcDisplay {
            active: true,
            on_selected_dev: true,
            muted: false,
            applied_factor: 0.52,
            using_loopback: true,
            win_loudness_eq: false,
            gain_db: -6.0,
            peak_db: -10.5,
            gate_db: -50.0,
            target_db: -16.0,
            attack_ms: 40,
            release_ms: 600,
            max_boost_db: 0,
            preset: Some(AgcPreset::Medium),
        };
        // Resolve the exact hit index for "Системные звуки" row instead of hardcoding a stale index.
        let mut probe_hits = Vec::new();
        let _ = render_popup_surface(
            dc, w, h, 1.0, &cfg, &pal, &devices, Some("dev1"), 68, false, &sessions, 0, None, None, &[], &agc_disp, None, None, &fc, &mut probe_hits, &mut null_icon, &mut dev_icon,
        );
        let sys_hover = probe_hits
            .iter()
            .position(|hr| matches!(&hr.kind, HitKind::SessionMute(k) if k == "sys"));
        let _ = render_popup_surface(
            dc, w, h, 1.0, &cfg, &pal, &devices, Some("dev1"), 68, false, &sessions, 0, sys_hover, None, &[], &agc_disp, None, None, &fc, &mut probe_hits, &mut null_icon, &mut dev_icon,
        );
        fc.destroy();
        if !ico_spk.is_null() { DestroyIcon(ico_spk); }
        let _ = GdiFlush();

        let pixel_bytes = (w * h * 4) as usize;
        let raw = std::slice::from_raw_parts(bits as *const u8, pixel_bytes);
        let file_size = 54 + pixel_bytes;
        let mut bmp = Vec::with_capacity(file_size);
        bmp.extend_from_slice(b"BM");
        bmp.extend_from_slice(&(file_size as u32).to_le_bytes());
        bmp.extend_from_slice(&0u32.to_le_bytes());
        bmp.extend_from_slice(&54u32.to_le_bytes());
        bmp.extend_from_slice(&40u32.to_le_bytes());
        bmp.extend_from_slice(&w.to_le_bytes());
        bmp.extend_from_slice(&(-h).to_le_bytes());
        bmp.extend_from_slice(&1u16.to_le_bytes());
        bmp.extend_from_slice(&32u16.to_le_bytes());
        bmp.extend_from_slice(&0u32.to_le_bytes());
        bmp.extend_from_slice(&(pixel_bytes as u32).to_le_bytes());
        bmp.extend_from_slice(&0u32.to_le_bytes());
        bmp.extend_from_slice(&0u32.to_le_bytes());
        bmp.extend_from_slice(&0u32.to_le_bytes());
        bmp.extend_from_slice(&0u32.to_le_bytes());
        bmp.extend_from_slice(raw);

        SelectObject(dc, old);
        DeleteObject(bm);
        DeleteDC(dc);

        let mut f = File::create(path).map_err(|e| format!("create bmp: {e}"))?;
        f.write_all(&bmp).map_err(|e| format!("write bmp: {e}"))?;
    }
    Ok(())
}

impl AppState {
    fn clear_dev_icon_cache(&mut self) {
        for c in self.popup_dev_icons.drain(..) {
            if !c.hicon.is_null() {
                unsafe { DestroyIcon(c.hicon) };
            }
        }
        if let Some((_, h)) = self.tray_dev_icon.take() {
            if !h.is_null() {
                unsafe { DestroyIcon(h) };
            }
        }
    }

    fn insert_popup_dev_icon(&mut self, dev_id: String, spec: String, icon_path: String, size_px: i32, hicon: *mut c_void, now: u64) {
        if let Some(pos) = self.popup_dev_icons.iter().position(|c| {
            eq_dev_id(&c.dev_id, &dev_id) && c.spec == spec && c.icon_path == icon_path && c.size_px == size_px
        }) {
            self.popup_dev_icons[pos].last_used = now;
            if !hicon.is_null() && hicon != self.popup_dev_icons[pos].hicon {
                unsafe { DestroyIcon(hicon) };
            }
            return;
        }
        if self.popup_dev_icons.len() >= MAX_ICON_CACHE {
            if let Some((min_idx, _)) = self
                .popup_dev_icons
                .iter()
                .enumerate()
                .min_by_key(|(_, c)| c.last_used)
            {
                let old = self.popup_dev_icons.swap_remove(min_idx);
                if !old.hicon.is_null() {
                    unsafe { DestroyIcon(old.hicon) };
                }
            }
        }
        self.popup_dev_icons.push(CachedDevIcon {
            dev_id,
            spec,
            icon_path,
            size_px,
            hicon,
            last_used: now,
        });
    }

    fn insert_app_icon(&mut self, exe_path: String, icon: *mut c_void, now: u64) {
        if let Some(&(existing, ts)) = self.app_icons.get(&exe_path) {
            if !existing.is_null() || now.saturating_sub(ts) < 10_000 {
                if !icon.is_null() && icon != existing {
                    unsafe { DestroyIcon(icon) };
                }
                if let Some(entry) = self.app_icons.get_mut(&exe_path) {
                    entry.1 = now;
                }
                return;
            }
            if !existing.is_null() {
                unsafe { DestroyIcon(existing) };
            }
        }
        if self.app_icons.len() >= MAX_ICON_CACHE {
            if let Some(victim_k) = self
                .app_icons
                .iter()
                .min_by_key(|(_, &(_, ts))| ts)
                .map(|(k, _)| k.clone())
            {
                if let Some((old_h, _)) = self.app_icons.remove(&victim_k) {
                    if !old_h.is_null() {
                        unsafe { DestroyIcon(old_h) };
                    }
                }
            }
        }
        self.app_icons.insert(exe_path, (icon, now));
    }

    fn apply_session_display_vols(&mut self) {
        if let Some(ref mut lvl) = self.session_leveler {
            if eq_opt_dev_id(self.selected_dev_id.as_deref(), Some(lvl.device_id.as_str())) {
                lvl.sync_live_user_vols();
                for s in &mut self.sessions {
                    if let Some(v) = lvl.user_volume_pct(&s.key) {
                        s.volume = v;
                    }
                }
            }
        }
    }

    fn sync_session_atten_factor(&mut self, desired_factor: f32) {
        let nf = desired_factor.clamp(crate::agc::MIN_ATTEN_FACTOR, 1.0);
        let eff_f = if let Some(ref mut lvl) = self.session_leveler {
            let needs_apply = atten_factor_needs_sync(
                nf,
                self.agc_state.applied_atten_factor,
                lvl.applied_factor(),
                lvl.has_handles(),
            );
            if needs_apply {
                if !lvl.has_handles() && nf < 0.995 && self.agc_sess_refresh_tick % 10 == 0 {
                    let _ = lvl.refresh_sessions(&self.cfg);
                }
                lvl.apply_factor(nf, self.cfg.prevent_balance_reset)
            } else {
                self.agc_state.applied_atten_factor
            }
        } else {
            1.0
        };
        if (eff_f - self.agc_state.applied_atten_factor).abs() >= 0.0001 {
            self.agc_state.applied_atten_factor = eff_f;
            self.agc_factor_bits.store(eff_f.to_bits(), Ordering::Release);
        }
        let sync_tol = (nf.min(eff_f) * 0.02).clamp(0.0002, 0.005);
        if self.agc_state.gain_db < 0.0 && (eff_f - nf).abs() > sync_tol {
            self.agc_state.gain_db = (20.0 * eff_f.clamp(crate::agc::MIN_ATTEN_FACTOR, 1.0).log10()).min(0.0);
        }
    }

    fn restore_master_from_boost(&mut self) {
        let ok = if let Some(ref h) = self.agc_handle {
            if self.cfg.volume_limit_enabled {
                let ceiling = (self.cfg.volume_limit.clamp(0, 100) as f32) / 100.0;
                if self.agc_state.base_scalar >= ceiling - 0.001 {
                    let target_sc = self.agc_state.base_scalar.min(ceiling);
                    let r = h.set_vol_scalar(target_sc);
                    if r.is_ok() {
                        self.agc_state.last_applied_scalar = target_sc;
                    }
                    r.is_ok()
                } else {
                    let r = h.set_vol_db(self.agc_state.base_db);
                    if r.is_ok() {
                        self.agc_state.last_applied_scalar = self.agc_state.base_scalar;
                    }
                    r.is_ok()
                }
            } else {
                let r = h.set_vol_db(self.agc_state.base_db);
                if r.is_ok() {
                    self.agc_state.last_applied_scalar = self.agc_state.base_scalar;
                }
                r.is_ok()
            }
        } else {
            true
        };
        if ok {
            self.agc_state.boost_applied = false;
            self.agc_state.last_applied_boost_db = 0.0;
        } else {
            crate::config::append_log("[WARN] restore_master_from_boost failed, keeping boost_applied");
        }
    }

    fn enable_agc(&mut self) {
        let params = AgcParams::from_config(&self.cfg);
        match AgcHandle::open_default() {
            Ok(h) => match h.get_vol_db_scalar_mute() {
                Ok((base_db, base_scalar, muted)) => {
                    let dev_id = h.device_id.clone();
                    let win_eq = audio::detect_windows_loudness_eq(&dev_id);
                    self.agc_factor_bits.store(1.0f32.to_bits(), Ordering::Release);
                    let loopback = LoopbackMeter::start(dev_id.clone(), Arc::clone(&self.agc_factor_bits));
                    crate::config::append_log(&format!(
                        "[AGC] loopback LUFS starting dev={dev_id} win_loudness_eq={win_eq} boost_db={}",
                        self.cfg.agc_max_boost_db
                    ));
                    let lvl = match SessionLeveler::open(&dev_id, &self.cfg) {
                        Ok(s) => Some(s),
                        Err(e) => {
                            crate::config::append_log(&format!("[WARN] SessionLeveler open failed 0x{e:08X}"));
                            None
                        }
                    };
                    if let Some(ref mut watcher) = self.audio_watcher {
                        watcher.rebind_sessions(Some(&dev_id));
                    }
                    self.agc_state.start(dev_id, base_db, base_scalar, params.target_db);
                    self.agc_state.using_loopback = true;
                    self.agc_state.win_loudness_eq_active = win_eq;
                    self.agc_muted = muted;
                    self.loopback_meter = Some(loopback);
                    self.session_leveler = lvl;
                    self.agc_handle = Some(h);
                    self.agc_sess_refresh_tick = 0;
                    self.last_agc_repaint_tick = 0;
                    self.last_agc_tick_ms = unsafe { GetTickCount64() };
                    unsafe { SetTimer(self.tray_hwnd, TIMER_AGC, 25, ptr::null_mut()) };
                    let txt = if self.cfg.language == AppLang::En {
                        if win_eq {
                            "Leveler: ON (Win FX active!)"
                        } else {
                            "Leveler: ON"
                        }
                    } else if win_eq {
                        "Выравнивание: ВКЛ (вкл. эффект Win!)"
                    } else {
                        "Выравнивание: ВКЛ"
                    };
                    self.show_osd(txt);
                }
                Err(e) => {
                    crate::config::append_log(&format!("[ERROR] AGC get_vol failed: 0x{e:08X}"));
                    let msg = if self.cfg.language == AppLang::En {
                        "Leveler error: cannot read volume"
                    } else {
                        "Ошибка выравнивания: нет доступа к громкости"
                    };
                    self.show_osd_force(msg);
                }
            },
            Err(e) => {
                crate::config::append_log(&format!("[ERROR] AGC open_default failed: 0x{e:08X}"));
                let msg = if self.cfg.language == AppLang::En {
                    "Leveler error: no audio device"
                } else {
                    "Ошибка выравнивания: устройство недоступно"
                };
                self.show_osd_force(msg);
            }
        }
    }

    fn disable_agc(&mut self, restore: bool, join_loopback: bool) {
        unsafe { KillTimer(self.tray_hwnd, TIMER_AGC) };
        if let Some(mut lm) = self.loopback_meter.take() {
            if join_loopback {
                lm.stop_and_join();
            } else {
                lm.stop_nonblocking();
            }
        }
        self.agc_factor_bits.store(1.0f32.to_bits(), Ordering::Release);
        if let Some(mut lvl) = self.session_leveler.take() {
            if restore {
                lvl.restore_all(self.cfg.prevent_balance_reset);
            }
        }
        if restore && self.agc_state.active && self.agc_state.boost_applied {
            if let Some(h) = self.agc_handle.take() {
                let external_master_edit = h
                    .get_vol_db_scalar_mute()
                    .map(|(_, cur_sc, _)| (cur_sc - self.agc_state.last_applied_scalar).abs() > 0.015)
                    .unwrap_or(false);
                if !external_master_edit {
                    if self.cfg.volume_limit_enabled {
                        let ceiling = (self.cfg.volume_limit.clamp(0, 100) as f32) / 100.0;
                        if self.agc_state.base_scalar > ceiling {
                            let _ = h.set_vol_scalar(ceiling);
                        } else {
                            let _ = h.set_vol_db(self.agc_state.base_db);
                        }
                    } else {
                        let _ = h.set_vol_db(self.agc_state.base_db);
                    }
                    let restored_vol = if self.cfg.volume_limit_enabled {
                        ((self.agc_state.base_scalar * 100.0).round() as u32).min(self.cfg.volume_limit.clamp(0, 100))
                    } else {
                        (self.agc_state.base_scalar * 100.0).round() as u32
                    };
                    let def_id = self.devices.iter().find(|d| d.is_default).map(|d| d.id.as_str());
                    if eq_opt_dev_id(def_id, Some(self.agc_state.device_id.as_str())) {
                        self.default_vol = restored_vol;
                    }
                    if eq_opt_dev_id(self.selected_dev_id.as_deref(), Some(self.agc_state.device_id.as_str())) {
                        self.master_vol = restored_vol;
                    }
                    self.update_tray_icon(false);
                }
            }
        } else {
            self.agc_handle = None;
        }
        self.agc_muted = false;
        self.last_agc_tick_ms = 0;
        self.agc_state.stop();
        if !self.popup_hwnd.is_null() && unsafe { IsWindowVisible(self.popup_hwnd) == 0 } {
            if let Some(ref mut watcher) = self.audio_watcher {
                watcher.unbind_sessions();
            }
        }
    }

    fn resize_popup_for_content(&mut self) {
        if self.popup_hwnd.is_null() || unsafe { IsWindowVisible(self.popup_hwnd) == 0 } {
            return;
        }
        let mut wr = Rect::default();
        unsafe { GetWindowRect(self.popup_hwnd, &mut wr) };
        let cur_w = wr.right - wr.left;
        let cur_h = wr.bottom - wr.top;
        let center = Point {
            x: (wr.left + wr.right) / 2,
            y: (wr.top + wr.bottom) / 2,
        };
        let (wa, h_mon) = monitor_work_area_and_handle_for_point(center)
            .unwrap_or_else(|| monitor_work_area_and_handle(self.cfg.selected_screen_index));
        let (nw, nh) = self.popup_layout_dims_for_monitor(wa, h_mon);
        let (target_w, target_h) = if self.cfg.window_height.is_some() {
            if cur_h >= nh {
                return;
            }
            (cur_w.max(nw), nh)
        } else {
            (nw, nh)
        };
        if cur_w == target_w && cur_h == target_h {
            return;
        }
        let mid_y = center.y;
        let wa_mid_y = (wa.top + wa.bottom) / 2;
        let ny = if mid_y >= wa_mid_y {
            (wr.bottom - target_h).max(wa.top)
        } else {
            wr.top.min((wa.bottom - target_h).max(wa.top))
        };
        let nx = wr.left.clamp(wa.left, (wa.right - target_w).max(wa.left));
        let z = if self.cfg.always_on_top { HWND_TOPMOST } else { HWND_NOTOPMOST };
        self.pending_win32.popup_pos = Some((self.popup_hwnd, z, nx, ny, target_w, target_h, SWP_NOACTIVATE));
    }

    fn selected_is_default_device(&self) -> bool {
        let def_id = self.devices.iter().find(|d| d.is_default).map(|d| d.id.as_str());
        match (self.selected_dev_id.as_deref(), def_id) {
            (None, _) | (_, None) => true,
            (Some(sel), Some(def)) => sel.eq_ignore_ascii_case(def),
        }
    }

    fn toggle_agc(&mut self) {
        if self.agc_state.active {
            self.agc_reattach_attempts = 0;
            self.agc_next_reattach_tick = 0;
            self.agc_stable_since_tick = 0;
            self.disable_agc(true, false);
            let txt = if self.cfg.language == AppLang::En {
                "Leveler: OFF"
            } else {
                "Выравнивание: ВЫКЛ"
            };
            self.show_osd(txt);
        } else {
            self.agc_reattach_attempts = 0;
            self.agc_next_reattach_tick = 0;
            self.agc_stable_since_tick = 0;
            self.enable_agc();
        }
        self.resize_popup_for_content();
        if !self.popup_hwnd.is_null() && unsafe { IsWindowVisible(self.popup_hwnd) != 0 } {
            unsafe { InvalidateRect(self.popup_hwnd, ptr::null(), 0) };
        }
    }

    fn reattach_agc_if_active(&mut self, from_invalidation: bool) {
        if !self.agc_state.active {
            return;
        }
        let cur_def = self.devices.iter().find(|d| d.is_default).map(|d| d.id.as_str());
        let invalidated = self
            .loopback_meter
            .as_ref()
            .map(|m| m.is_invalidated())
            .unwrap_or(false);
        if eq_opt_dev_id(cur_def, Some(self.agc_state.device_id.as_str())) && !invalidated {
            return;
        }
        let now = unsafe { GetTickCount64() };
        if from_invalidation {
            if now < self.agc_next_reattach_tick {
                return;
            }
            let Some(backoff_ms) = agc_reattach_backoff_ms(self.agc_reattach_attempts) else {
                crate::config::append_log("[ERROR] AGC loopback reattach limit reached; disabling");
                self.agc_reattach_attempts = 0;
                self.agc_next_reattach_tick = 0;
                self.agc_stable_since_tick = 0;
                self.disable_agc(true, false);
                let msg = if self.cfg.language == AppLang::En {
                    "Leveler disabled: device unstable"
                } else {
                    "Выравнивание отключено: сбой устройства"
                };
                self.show_osd_force(msg);
                return;
            };
            self.agc_reattach_attempts = self.agc_reattach_attempts.saturating_add(1);
            self.agc_next_reattach_tick = now.saturating_add(backoff_ms);
            self.agc_stable_since_tick = 0;
            crate::config::append_log(&format!(
                "[WARN] AGC loopback invalidated; reattach attempt {} (next backoff {} ms)",
                self.agc_reattach_attempts, backoff_ms
            ));
        } else {
            self.agc_reattach_attempts = 0;
            self.agc_next_reattach_tick = 0;
            self.agc_stable_since_tick = 0;
        }
        self.disable_agc(true, false);
        self.enable_agc();
    }

    fn apply_user_master_vol(&mut self, dev_id_opt: Option<&str>, vol: u32) {
        let clamped = crate::config::clamp_volume_with_limit(vol, &self.cfg);
        let matches_sel = eq_opt_dev_id(dev_id_opt, self.selected_dev_id.as_deref());
        if matches_sel {
            if self.drag_cache.set_master_vol(clamped).is_err() {
                let _ = audio::set_master_volume(dev_id_opt, clamped, &self.cfg);
            }
        } else {
            let _ = audio::set_master_volume(dev_id_opt, clamped, &self.cfg);
        }
        let def_id = self.devices.iter().find(|d| d.is_default).map(|d| d.id.as_str());
        let resolved_id = dev_id_opt.or(def_id);
        if eq_opt_dev_id(resolved_id, self.selected_dev_id.as_deref()) {
            self.master_vol = clamped;
        }
        if eq_opt_dev_id(resolved_id, def_id) {
            self.default_vol = clamped;
        }
        if self.agc_state.active && eq_opt_dev_id(resolved_id, Some(self.agc_state.device_id.as_str())) {
            let new_sc = (clamped as f32) / 100.0;
            self.agc_state.base_scalar = new_sc;
            self.agc_state.last_applied_scalar = new_sc;
            self.agc_state.boost_applied = false;
            self.agc_state.last_applied_boost_db = 0.0;
            if let Some(ref h) = self.agc_handle {
                if let Ok((db, _, _)) = h.get_vol_db_scalar_mute() {
                    self.agc_state.base_db = db;
                }
            }
        }
        self.update_tray_icon(false);
    }

    fn resync_agc_baseline(&mut self) {
        if !self.agc_state.active {
            return;
        }
        if let Some(ref h) = self.agc_handle {
            if let Ok((db, scalar, muted)) = h.get_vol_db_scalar_mute() {
                self.agc_muted = muted;
                let (b_db, b_sc, last_sc, last_boost, b_app) = compute_resync_baseline(
                    self.agc_state.base_db,
                    self.agc_state.base_scalar,
                    self.agc_state.last_applied_scalar,
                    self.agc_state.last_applied_boost_db,
                    self.agc_state.boost_applied,
                    db,
                    scalar,
                    h.min_db,
                    h.max_db,
                );
                self.agc_state.base_db = b_db;
                self.agc_state.base_scalar = b_sc;
                self.agc_state.last_applied_scalar = last_sc;
                self.agc_state.last_applied_boost_db = last_boost;
                self.agc_state.boost_applied = b_app;
            }
        }
    }

    fn tick_agc(&mut self) {
        if !self.agc_state.active {
            return;
        }
        let mut fallback_needed = false;
        if let Some(ref lm) = self.loopback_meter {
            if lm.is_invalidated() {
                self.reattach_agc_if_active(true);
                return;
            }
            if lm.is_failed() {
                fallback_needed = true;
            } else {
                let running = lm.is_running();
                self.agc_state.using_loopback = running;
                if running && self.agc_reattach_attempts > 0 {
                    let now_ok = unsafe { GetTickCount64() };
                    if self.agc_stable_since_tick == 0 {
                        self.agc_stable_since_tick = now_ok;
                    } else if now_ok.saturating_sub(self.agc_stable_since_tick) >= 2000 {
                        self.agc_reattach_attempts = 0;
                        self.agc_next_reattach_tick = 0;
                        self.agc_stable_since_tick = 0;
                    }
                }
            }
        }
        if fallback_needed {
            crate::config::append_log("[WARN] loopback failed, falling back to endpoint meter");
            if let Some(mut lm) = self.loopback_meter.take() {
                lm.stop_nonblocking();
            }
            self.agc_state.using_loopback = false;
        }
        self.agc_sess_refresh_tick = self.agc_sess_refresh_tick.wrapping_add(1);
        if self.agc_sess_refresh_tick % 120 == 0 {
            if let Some(ref mut lvl) = self.session_leveler {
                let _ = lvl.refresh_sessions(&self.cfg);
            } else if !self.agc_state.device_id.is_empty() {
                if let Ok(s) = SessionLeveler::open(&self.agc_state.device_id, &self.cfg) {
                    crate::config::append_log("[AGC] SessionLeveler recovered on retry");
                    self.session_leveler = Some(s);
                }
            }
        }
        let params = AgcParams::from_config(&self.cfg);
        let poll_mute = self.audio_watcher.is_none() || self.agc_sess_refresh_tick % 40 == 0;
        let cached_muted = self.agc_muted;
        let (min_db, max_db, cur_muted, measured_rms, measured_peak) = {
            let Some(ref h) = self.agc_handle else {
                self.disable_agc(false, false);
                return;
            };
            let muted = if poll_mute {
                let Ok((_, _, m)) = h.get_vol_db_scalar_mute() else {
                    return;
                };
                m
            } else {
                cached_muted
            };
            let (rms, pk) = if let Some(ref lm) = self.loopback_meter {
                if lm.is_running() {
                    lm.read_rms_peak()
                } else {
                    (0.0, 0.0)
                }
            } else {
                let p = h.get_peak().unwrap_or(0.0);
                (p, p)
            };
            (h.min_db, h.max_db, muted, rms, pk)
        };
        let now_tick = unsafe { GetTickCount64() };
        let dt_ms = if self.last_agc_tick_ms == 0 {
            25.0
        } else {
            (now_tick.saturating_sub(self.last_agc_tick_ms) as f32).clamp(5.0, 250.0)
        };
        self.last_agc_tick_ms = now_tick;
        self.agc_muted = cur_muted;
        if cur_muted {
            // Smoothly decay peak, envelope and gain toward idle state while muted.
            self.agc_state.silence_ms += dt_ms;
            self.agc_state.last_peak_db += (-96.0 - self.agc_state.last_peak_db) * 0.12;
            if self.agc_state.last_peak_db < -95.5 {
                self.agc_state.last_peak_db = -96.0;
            }
            self.agc_state.env_db += (params.target_db - self.agc_state.env_db) * 0.12;
            if (self.agc_state.env_db - params.target_db).abs() < 0.1 {
                self.agc_state.env_db = params.target_db;
            }
            self.agc_state.gain_db *= 0.90;
            if self.agc_state.gain_db.abs() < 0.05 {
                self.agc_state.gain_db = 0.0;
            }
            let new_factor = AgcState::gain_db_to_atten_factor(self.agc_state.gain_db.min(0.0));
            self.sync_session_atten_factor(new_factor);
            if self.agc_state.gain_db <= 0.05 && self.agc_state.boost_applied {
                self.restore_master_from_boost();
            }
            if unsafe { IsWindowVisible(self.popup_hwnd) != 0 } {
                if now_tick.saturating_sub(self.last_agc_repaint_tick) >= 100 {
                    self.last_agc_repaint_tick = now_tick;
                    unsafe { InvalidateRect(self.popup_hwnd, ptr::null(), 0) };
                }
            }
            return;
        }
        // LoopbackMeter already compensates samples to pre-attenuation amplitude before K-weighting.
        let eff_factor = if self.agc_state.using_loopback {
            1.0
        } else {
            self.agc_state.applied_atten_factor
        };
        let (raw_lufs_db, raw_peak_db) =
            AgcState::reconstruct_raw_db(measured_rms, measured_peak, eff_factor);
        let ceiling = (self.cfg.volume_limit.clamp(0, 100) as f32) / 100.0;
        let max_allowed_db = if self.cfg.volume_limit_enabled {
            if self.agc_state.base_scalar >= ceiling - 0.001 {
                self.agc_state.base_db
            } else {
                let learned = self
                    .agc_state
                    .ceiling_db_learned
                    .filter(|&(lim, _)| lim == self.cfg.volume_limit)
                    .map(|(_, cdb)| cdb);
                learned.unwrap_or_else(|| {
                    AgcState::estimate_ceiling_db(
                        self.agc_state.base_db,
                        self.agc_state.base_scalar,
                        max_db,
                        ceiling,
                    )
                })
            }
        } else {
            max_db
        };
        let max_reachable_boost_db = if params.max_boost_db > 0.0 && self.agc_state.base_scalar > 0.001 {
            (max_allowed_db - self.agc_state.base_db).max(0.0)
        } else {
            0.0
        };
        let max_reachable_cut_db = if self.session_leveler.is_some() {
            crate::agc::MAX_PHYSICAL_CUT_DB
        } else {
            0.0
        };
        let gain_db = self.agc_state.step_lufs_bounded(
            raw_lufs_db,
            raw_peak_db,
            dt_ms,
            &params,
            max_reachable_boost_db,
            max_reachable_cut_db,
        );

        // Apply downward ducking strictly via per-session volumes (Master stays untouched!).
        let atten_db = gain_db.min(0.0);
        let new_factor = AgcState::gain_db_to_atten_factor(atten_db);
        self.sync_session_atten_factor(new_factor);

        // Master volume is touched ONLY when user explicitly opted in (max_boost_db > 0).
        let boost_db = if params.max_boost_db > 0.0 {
            gain_db.max(0.0)
        } else {
            0.0
        };
        let dragging_master = matches!(self.drag, Some((DragTarget::Master, _)))
            && eq_opt_dev_id(self.selected_dev_id.as_deref(), Some(self.agc_state.device_id.as_str()));
        if !dragging_master {
            if boost_db <= 0.05 {
                if self.agc_state.boost_applied {
                    self.restore_master_from_boost();
                }
            } else if self.agc_state.base_scalar > 0.001 {
                if self.cfg.volume_limit_enabled
                    && self.agc_state.base_scalar
                        >= (self.cfg.volume_limit.clamp(0, 100) as f32) / 100.0 - 0.001
                {
                    if self.agc_state.boost_applied {
                        self.restore_master_from_boost();
                    }
                } else if let Some(ref h) = self.agc_handle {
                    let ceiling = (self.cfg.volume_limit.clamp(0, 100) as f32) / 100.0;
                    {
                        let target_db = AgcState::compute_target_db(
                            self.agc_state.base_db,
                            boost_db,
                            min_db,
                            max_allowed_db,
                        );
                        if let Ok((cur_db, cur_sc, _)) = h.get_vol_db_scalar_mute() {
                            if (target_db - cur_db).abs() >= 0.1 {
                                let has_learned = self
                                    .agc_state
                                    .ceiling_db_learned
                                    .is_some_and(|(lim, _)| lim == self.cfg.volume_limit);
                                let write_ok = if self.cfg.volume_limit_enabled && !has_learned {
                                    // Avoid transient above-limit overshoot before real endpoint ceiling dB is learned.
                                    let est_sc = (self.agc_state.base_scalar
                                        * 10f32.powf((target_db - self.agc_state.base_db) / 34.0))
                                    .clamp(0.0, ceiling);
                                    if should_write_unlearned_est_scalar(est_sc, cur_sc) {
                                        h.set_vol_scalar(est_sc).is_ok()
                                    } else {
                                        false
                                    }
                                } else {
                                    h.set_vol_db(target_db).is_ok()
                                };
                                if write_ok {
                                    let (mut db_after, mut sc_after, _) = h
                                        .get_vol_db_scalar_mute()
                                        .unwrap_or((target_db, cur_sc, false));
                                    if self.cfg.volume_limit_enabled
                                        && !has_learned
                                        && sc_after >= ceiling - 0.002
                                    {
                                        self.agc_state.ceiling_db_learned =
                                            Some((self.cfg.volume_limit, db_after));
                                    }
                                    if self.cfg.volume_limit_enabled && sc_after > ceiling + 0.002 {
                                        if h.set_vol_scalar(ceiling).is_ok() {
                                            if let Ok((dc, sc, _)) = h.get_vol_db_scalar_mute() {
                                                db_after = dc;
                                                sc_after = sc;
                                                self.agc_state.ceiling_db_learned =
                                                    Some((self.cfg.volume_limit, dc));
                                            }
                                        }
                                    }
                                    self.agc_state.last_applied_scalar = sc_after;
                                    self.agc_state.last_applied_boost_db =
                                        (db_after - self.agc_state.base_db).max(0.0);
                                    self.agc_state.boost_applied =
                                        self.agc_state.last_applied_boost_db > 0.05;
                                }
                            }
                        }
                    }
                }
            }
        }
        if unsafe { IsWindowVisible(self.popup_hwnd) != 0 } {
            let now = unsafe { GetTickCount64() };
            if now.saturating_sub(self.last_agc_repaint_tick) >= 100 {
                self.last_agc_repaint_tick = now;
                unsafe { InvalidateRect(self.popup_hwnd, ptr::null(), 0) };
            }
        }
    }

    fn free_all_icons(&mut self) {
        for (_, (h, _)) in self.app_icons.drain() {
            if !h.is_null() {
                unsafe { DestroyIcon(h) };
            }
        }
        self.clear_dev_icon_cache();
    }

    fn resolve_tray_icon_request(&self) -> (usize, Option<(String, String, String, u32, bool, i32)>, Option<(String, String, String, u32, bool, i32)>, String, String, String, u32, u16) {
        if self.devices.is_empty() && !self.icons[5].is_null() {
            return (5, None, None, String::new(), String::new(), String::new(), 0, 0xE74F);
        }
        let def_info = self
            .devices
            .iter()
            .find(|d| d.is_default)
            .map(|d| (d.id.clone(), d.icon_path.clone(), d.form_factor, d.glyph));
        let (def_id, def_icon_path, def_ff, def_glyph) =
            def_info.unwrap_or_else(|| (String::new(), String::new(), 1, 0xE7F5));
        let spec = self.cfg.get_device_icon_spec(&def_id).to_string();
        let idx = icon_index_for_volume(self.default_muted, self.default_vol);
        if self.cfg.display_device_icon_at_tray {
            let sm_sz = unsafe { GetSystemMetrics(SM_CXSMICON).max(16) };
            let want_key = (
                def_id.clone(),
                spec.clone(),
                def_icon_path.clone(),
                def_ff,
                self.default_muted,
                sm_sz,
            );
            let cached_ok = self
                .tray_dev_icon
                .as_ref()
                .map(|(ck, h)| *ck == want_key && !h.is_null())
                .unwrap_or(false);
            if cached_ok {
                return (idx, Some(want_key), None, def_id, spec, def_icon_path, def_ff, def_glyph);
            }
            return (idx, Some(want_key.clone()), Some(want_key), def_id, spec, def_icon_path, def_ff, def_glyph);
        }
        (idx, None, None, def_id, spec, def_icon_path, def_ff, VOLUME_GLYPHS[idx])
    }

    fn apply_devices_snapshot(&mut self, devs: Vec<AudioDevice>) {
        self.devices = devs;
        if self.selected_dev_id.is_none()
            || !self
                .devices
                .iter()
                .any(|d| eq_opt_dev_id(Some(d.id.as_str()), self.selected_dev_id.as_deref()))
        {
            self.selected_dev_id = self
                .devices
                .iter()
                .find(|d| d.is_default)
                .or_else(|| self.devices.first())
                .map(|d| d.id.clone());
        }
        let dev_id_snap = self.selected_dev_id.clone();
        let dev_ref = dev_id_snap.as_deref();
        let def_id_snap = self.devices.iter().find(|d| d.is_default).map(|d| d.id.clone());
        let (v, m) = self
            .devices
            .iter()
            .find(|d| eq_opt_dev_id(Some(d.id.as_str()), dev_ref))
            .map(|d| (d.volume, d.muted))
            .unwrap_or_else(|| audio::get_master_volume_mute(dev_ref).unwrap_or((0, false)));
        self.master_vol = v;
        self.master_muted = m;
        if eq_opt_dev_id(dev_ref, def_id_snap.as_deref()) || def_id_snap.is_none() {
            self.default_vol = v;
            self.default_muted = m;
        } else {
            let (dv, dm) = self
                .devices
                .iter()
                .find(|d| d.is_default)
                .map(|d| (d.volume, d.muted))
                .unwrap_or_else(|| audio::get_master_volume_mute(None).unwrap_or((0, false)));
            self.default_vol = dv;
            self.default_muted = dm;
        }
        self.reattach_agc_if_active(false);
        if self.agc_state.active {
            if eq_opt_dev_id(def_id_snap.as_deref(), Some(self.agc_state.device_id.as_str())) {
                self.agc_muted = self.default_muted;
                if self.agc_state.boost_applied {
                    self.default_vol = (self.agc_state.base_scalar * 100.0).round() as u32;
                }
            }
            if self.agc_state.boost_applied
                && eq_opt_dev_id(dev_ref, Some(self.agc_state.device_id.as_str()))
            {
                self.master_vol = (self.agc_state.base_scalar * 100.0).round() as u32;
            }
        }
        self.update_tray_icon(false);
    }

    fn refresh_devices_only(&mut self) {
        let devs = audio::list_playback_devices().unwrap_or_default();
        self.apply_devices_snapshot(devs);
    }

    fn refresh_audio(&mut self, rebuild_drag_cache: bool) {
        self.refresh_devices_only();
        let dev_id_snap = self.selected_dev_id.clone();
        let dev_ref = dev_id_snap.as_deref();
        self.sessions = audio::list_sessions(dev_ref, &self.cfg).unwrap_or_default();
        self.apply_session_display_vols();
        if rebuild_drag_cache {
            self.drag_cache = DragCache::build(dev_ref);
        }
    }

    fn update_tray_icon(&mut self, force_add: bool) {
        if SMOKE_MODE.load(Ordering::Acquire) {
            return;
        }
        let tip = if self.devices.is_empty() {
            if self.cfg.language == AppLang::En {
                "No playback devices".to_string()
            } else {
                "Нет устройств вывода".to_string()
            }
        } else {
            let fallback = if self.cfg.language == AppLang::En {
                "Audio"
            } else {
                "Аудио"
            };
            let def_name = self
                .devices
                .iter()
                .find(|d| d.is_default)
                .map(|d| d.name.as_str())
                .unwrap_or(fallback);
            format_tray_tooltip(def_name, self.default_vol, self.default_muted, self.cfg.language)
        };
        let mut sz_tip = [0u16; 128];
        for (i, ch) in tip.encode_utf16().take(127).enumerate() {
            sz_tip[i] = ch;
        }
        let (fallback_idx, want_dev_key, load_dev_key, def_id, spec, def_icon_path, def_ff, glyph) = self.resolve_tray_icon_request();
        let next_key = (
            def_id,
            spec,
            def_icon_path,
            def_ff,
            self.cfg.display_device_icon_at_tray,
            self.default_muted,
            self.light_taskbar,
            glyph,
        );
        let key_changed = self.last_icon_key != next_key;
        if !force_add && !key_changed && self.last_tray_tip == tip {
            return;
        }
        let now = unsafe { GetTickCount64() };
        if !force_add && !key_changed && self.drag.is_some() && now.saturating_sub(self.last_tray_ipc_tick) < 80 {
            return;
        }
        self.last_icon_key = next_key;
        self.last_tray_tip = tip;
        let prev_force = self.pending_win32.tray_update.as_ref().map(|t| t.force_add).unwrap_or(false);
        // Defer Shell_NotifyIconW and any DLL icon extraction outside &mut *STATE.
        self.pending_win32.tray_update = Some(PendingTrayIcon {
            hwnd: self.tray_hwnd,
            force_add: force_add || prev_force,
            fallback_idx,
            want_dev_key,
            load_dev_key,
            tip: sz_tip,
        });
    }

    fn unregister_hotkeys(&self) {
        for id in HK_CYCLE_DEVICES..=HK_AGC_TOGGLE {
            unsafe { UnregisterHotKey(self.tray_hwnd, id) };
        }
        for i in 0..self.cfg.app_hotkeys.len().min(MAX_APP_HOTKEYS) {
            for off in 0..3 {
                unsafe { UnregisterHotKey(self.tray_hwnd, HK_APP_BASE + (i as i32) * 3 + off) };
            }
        }
        for i in 0..self.cfg.device_hotkeys.len() {
            for off in 0..4 {
                unsafe { UnregisterHotKey(self.tray_hwnd, HK_DEV_BASE + (i as i32) * 4 + off) };
            }
        }
    }

    fn register_one_hk(&mut self, id: i32, label: &str, raw: &str) {
        if raw.trim().is_empty() {
            return;
        }
        match parse_hotkey(raw) {
            Ok(Some(hk)) => {
                let ok = unsafe { RegisterHotKey(self.tray_hwnd, id, hk.modifiers | MOD_NOREPEAT, hk.vk) != 0 };
                if !ok {
                    let msg = format!("{label}={raw}: CONFLICT/FAIL");
                    crate::config::append_log(&format!("[HOTKEY] {msg}"));
                    self.hotkey_failures.push(msg);
                } else {
                    crate::config::append_log(&format!("[HOTKEY] {label}={raw}: OK"));
                }
            }
            Ok(None) => {}
            Err(e) => {
                let msg = format!("{label}={raw}: ERR ({e})");
                crate::config::append_log(&format!("[HOTKEY] {msg}"));
                self.hotkey_failures.push(msg);
            }
        }
    }

    fn register_hotkeys(&mut self) {
        self.hotkey_failures.clear();
        let globals = [
            (HK_CYCLE_DEVICES, "cycle_devices".to_string(), self.cfg.cycle_devices_hotkey.clone()),
            (HK_OPEN_MIXER, "open_mixer".to_string(), self.cfg.open_mixer_hotkey.clone()),
            (HK_VOL_UP, "volume_up".to_string(), self.cfg.volume_up_hotkey.clone()),
            (HK_VOL_DOWN, "volume_down".to_string(), self.cfg.volume_down_hotkey.clone()),
            (HK_MUTE, "device_mute".to_string(), self.cfg.device_mute_hotkey.clone()),
            (HK_FG_UP, "fg_volume_up".to_string(), self.cfg.fg_volume_up_hotkey.clone()),
            (HK_FG_DOWN, "fg_volume_down".to_string(), self.cfg.fg_volume_down_hotkey.clone()),
            (HK_FG_MUTE, "fg_volume_mute".to_string(), self.cfg.fg_volume_mute_hotkey.clone()),
            (HK_AGC_TOGGLE, "agc_toggle".to_string(), self.cfg.agc_toggle_hotkey.clone()),
        ];
        for (id, label, raw) in globals {
            self.register_one_hk(id, &label, &raw);
        }
        let app_hks = self.cfg.app_hotkeys.clone();
        if app_hks.len() > MAX_APP_HOTKEYS {
            crate::config::append_log(&format!(
                "[WARN] app_hotkeys capped at {MAX_APP_HOTKEYS} (configured {})",
                app_hks.len()
            ));
        }
        for (i, h) in app_hks.iter().take(MAX_APP_HOTKEYS).enumerate() {
            let base = HK_APP_BASE + (i as i32) * 3;
            self.register_one_hk(base, &format!("app[{}].up", h.label), &h.primary_hotkey);
            self.register_one_hk(base + 1, &format!("app[{}].down", h.label), &h.secondary_hotkey);
            self.register_one_hk(base + 2, &format!("app[{}].mute", h.label), &h.mute_hotkey);
        }
        let dev_hks = self.cfg.device_hotkeys.clone();
        for (i, h) in dev_hks.iter().enumerate() {
            let base = HK_DEV_BASE + (i as i32) * 4;
            self.register_one_hk(base, &format!("dev[{}].activate", h.label), &h.primary_hotkey);
            self.register_one_hk(base + 1, &format!("dev[{}].mute", h.label), &h.secondary_hotkey);
            self.register_one_hk(base + 2, &format!("dev[{}].vol_up", h.label), &h.vol_up_hotkey);
            self.register_one_hk(base + 3, &format!("dev[{}].vol_down", h.label), &h.vol_down_hotkey);
        }
    }

    fn dpi_scale(&self, hwnd: *mut c_void) -> f32 {
        let dpi = unsafe { GetDpiForWindow(hwnd) };
        if dpi == 0 { 1.0 } else { (dpi as f32) / 96.0 }
    }

    fn schedule_debounced_save(&mut self) {
        self.dirty_save = true;
        unsafe { SetTimer(self.tray_hwnd, TIMER_DEBOUNCE_SAVE, 450, ptr::null_mut()) };
    }

    fn flush_debounced_save(&mut self) {
        unsafe { KillTimer(self.tray_hwnd, TIMER_DEBOUNCE_SAVE) };
        if self.dirty_save {
            self.dirty_save = false;
            if let Err(e) = save_config(&ini_path_next_to_exe(), &self.cfg) {
                crate::config::append_log(&format!("[ERROR] save_config flush: {e}"));
            }
        }
    }

    fn measure_osd_width(&mut self, text: &str, s: f32) -> i32 {
        let sc = |v: i32| ((v as f32) * s).round() as i32;
        let min_w = sc(260);
        let max_w = sc(460);
        let font = self.fonts.ensure_osd_font(sc(14));
        unsafe {
            let dc = CreateCompatibleDC(ptr::null_mut());
            if dc.is_null() {
                return sc(300);
            }
            let old = SelectObject(dc, font);
            let tw = measure_text_width(dc, text);
            SelectObject(dc, old);
            DeleteDC(dc);
            (tw + sc(36)).clamp(min_w, max_w)
        }
    }

    fn show_osd(&mut self, text: &str) {
        self.show_osd_inner(text, false, None);
    }

    fn show_osd_force(&mut self, text: &str) {
        self.show_osd_inner(text, true, None);
    }

    fn show_osd_inner(&mut self, text: &str, force: bool, preview_draft: Option<&AppConfig>) {
        if self.osd_hwnd.is_null() {
            return;
        }
        let (osd_enabled, screen_idx, osd_pos, v_indent, h_indent, disp_sec) = {
            let cfg = preview_draft.unwrap_or(&self.cfg);
            (
                cfg.osd_enabled,
                cfg.selected_screen_index,
                cfg.osd_position,
                cfg.osd_vertical_indent,
                cfg.osd_horizontal_indent,
                cfg.osd_display_sec,
            )
        };
        if !force && preview_draft.is_none() && !osd_enabled {
            return;
        }
        self.osd_text = text.to_string();
        self.osd_preview_dark = preview_draft.map(|d| effective_is_dark(d.theme_mode));
        let (wa, h_mon) = monitor_work_area_and_handle(screen_idx);
        let s = monitor_dpi_scale(h_mon, self.osd_hwnd);
        let sc = |v: i32| ((v as f32) * s).round() as i32;
        let w = self.measure_osd_width(text, s);
        let h = sc(46);
        let (x, y) = compute_osd_rect(
            wa,
            w,
            h,
            osd_pos,
            sc(v_indent),
            sc(h_indent),
        );
        let ms = (disp_sec.clamp(MIN_OSD_SEC, MAX_OSD_SEC)) * 1000;
        let dark = self.osd_preview_dark.unwrap_or(self.dark_popup);
        self.pending_win32.osd_show = Some((self.osd_hwnd, x, y, w, h, ms, dark));
    }

    fn show_osd_preview(&mut self, draft: &AppConfig) {
        self.show_osd_inner("volumey-rs: 65%", true, Some(draft));
    }

    fn popup_layout_dims_for_monitor(&self, wa: Rect, h_mon: *mut c_void) -> (i32, i32) {
        let s = monitor_dpi_scale(h_mon, self.popup_hwnd);
        let w = ((self.cfg.window_width.clamp(MIN_WIN_WIDTH, MAX_WIN_WIDTH) as f32) * s).round() as i32;
        let dev_rows = ((self.devices.len() + 1) / 2).clamp(1, 5) as i32;
        let sess_rows = self.sessions.len().clamp(1, 6) as i32;
        let compact_agc = is_agc_compact(w, s);
        let agc_h = if self.agc_state.active {
            if compact_agc { 122 } else { 96 }
        } else {
            0
        };
        let min_logical_h = compute_popup_min_logical_height(
            self.devices.len(),
            self.agc_state.active,
            compact_agc,
            self.cfg.device_view_at_bottom,
        );
        let auto_logical_h = 48 + (dev_rows * 40 + 4) + 72 + agc_h + (sess_rows * 54 - 6).max(48) + 22;
        let logical_h = self
            .cfg
            .window_height
            .map(|vh| vh.clamp(min_logical_h, MAX_WIN_HEIGHT))
            .unwrap_or(auto_logical_h.max(min_logical_h));
        let max_w = (wa.right - wa.left).max(280);
        let max_h = (wa.bottom - wa.top - 16).max(260);
        (w.min(max_w), ((logical_h as f32) * s).round().min(max_h as f32) as i32)
    }

    fn start_edit(&mut self, target: EditTarget) {
        let initial = match &target {
            EditTarget::MasterVol => self.master_vol.to_string(),
            EditTarget::SessionVol(key) => self
                .sessions
                .iter()
                .find(|s| &s.key == key)
                .map(|s| s.volume.to_string())
                .unwrap_or_else(|| "0".to_string()),
            EditTarget::AgcTargetDb => self.cfg.agc_target_db.to_string(),
            EditTarget::AgcAttackMs => self.cfg.agc_attack_ms.to_string(),
            EditTarget::AgcReleaseMs => self.cfg.agc_release_ms.to_string(),
            EditTarget::AgcMaxBoostDb => self.cfg.agc_max_boost_db.to_string(),
        };
        let cursor = initial.chars().count();
        self.active_edit = Some(PopupEdit {
            target,
            text: initial,
            cursor,
            select_all: true,
        });
        if !self.popup_hwnd.is_null() {
            unsafe { InvalidateRect(self.popup_hwnd, ptr::null(), 0) };
        }
    }

    fn commit_edit(&mut self) {
        let Some(ed) = self.active_edit.take() else {
            return;
        };
        let is_empty = ed.text.trim().is_empty();
        match ed.target {
            EditTarget::MasterVol => {
                // Keep Master unchanged on empty clear to avoid accidental jump to 100%.
                if !is_empty {
                    if let Some(raw_v) = parse_bounded_u32(&ed.text, 0, 100) {
                        let dev_snap = self.selected_dev_id.clone();
                        self.apply_user_master_vol(dev_snap.as_deref(), raw_v);
                    }
                }
            }
            EditTarget::SessionVol(key) => {
                let raw_opt = if is_empty {
                    Some(100)
                } else {
                    parse_bounded_u32(&ed.text, 0, 100)
                };
                if let Some(raw_v) = raw_opt {
                    let vol = crate::config::clamp_volume_with_limit(raw_v, &self.cfg);
                    self.apply_session_vol_user(&key, vol);
                }
            }
            EditTarget::AgcTargetDb => {
                let changed = if is_empty {
                    reset_popup_cfg_field(&mut self.cfg, &EditTarget::AgcTargetDb)
                } else if let Some(v) = parse_signed_nonpos_db(&ed.text) {
                    let ch = self.cfg.agc_target_db != v;
                    self.cfg.agc_target_db = v;
                    ch
                } else {
                    false
                };
                if changed {
                    if let Err(e) = save_config(&ini_path_next_to_exe(), &self.cfg) {
                        crate::config::append_log(&format!("[ERROR] save_config commit_edit target_db: {e}"));
                    }
                }
            }
            EditTarget::AgcAttackMs => {
                let changed = if is_empty {
                    reset_popup_cfg_field(&mut self.cfg, &EditTarget::AgcAttackMs)
                } else if let Some(v) = parse_bounded_u32(&ed.text, MIN_AGC_TIME_MS, MAX_AGC_TIME_MS) {
                    let ch = self.cfg.agc_attack_ms != v;
                    self.cfg.agc_attack_ms = v;
                    ch
                } else {
                    false
                };
                if changed {
                    if let Err(e) = save_config(&ini_path_next_to_exe(), &self.cfg) {
                        crate::config::append_log(&format!("[ERROR] save_config commit_edit attack_ms: {e}"));
                    }
                }
            }
            EditTarget::AgcReleaseMs => {
                let changed = if is_empty {
                    reset_popup_cfg_field(&mut self.cfg, &EditTarget::AgcReleaseMs)
                } else if let Some(v) = parse_bounded_u32(&ed.text, MIN_AGC_TIME_MS, MAX_AGC_TIME_MS) {
                    let ch = self.cfg.agc_release_ms != v;
                    self.cfg.agc_release_ms = v;
                    ch
                } else {
                    false
                };
                if changed {
                    if let Err(e) = save_config(&ini_path_next_to_exe(), &self.cfg) {
                        crate::config::append_log(&format!("[ERROR] save_config commit_edit release_ms: {e}"));
                    }
                }
            }
            EditTarget::AgcMaxBoostDb => {
                let changed = if is_empty {
                    reset_popup_cfg_field(&mut self.cfg, &EditTarget::AgcMaxBoostDb)
                } else if let Some(v) = parse_bounded_u32(&ed.text, MIN_AGC_GAIN_DB, MAX_AGC_GAIN_DB) {
                    let ch = self.cfg.agc_max_boost_db != v;
                    self.cfg.agc_max_boost_db = v;
                    ch
                } else {
                    false
                };
                if changed {
                    if let Err(e) = save_config(&ini_path_next_to_exe(), &self.cfg) {
                        crate::config::append_log(&format!("[ERROR] save_config commit_edit max_boost_db: {e}"));
                    }
                }
            }
        }
        if !self.popup_hwnd.is_null() {
            unsafe { InvalidateRect(self.popup_hwnd, ptr::null(), 0) };
        }
    }

    fn apply_session_vol_user(&mut self, key: &str, vol: u32) {
        let on_agc_dev = self
            .session_leveler
            .as_ref()
            .map(|l| eq_opt_dev_id(self.selected_dev_id.as_deref(), Some(l.device_id.as_str())))
            .unwrap_or(false);
        if on_agc_dev {
            if let Some(ref mut lvl) = self.session_leveler {
                if let Err(e) = lvl.set_user_volume(key, vol, &self.cfg) {
                    crate::config::append_log(&format!("[WARN] leveler set_user_volume({key}): 0x{e:08X}"));
                    return;
                }
            }
        } else if self.drag_cache.set_session_vol(key, vol, &self.cfg).is_err() {
            let _ = audio::set_session_volume(self.selected_dev_id.as_deref(), key, vol, &self.cfg);
        }
        if self.cfg.sync_app_volume {
            for s in &mut self.sessions {
                s.volume = vol;
            }
        } else if let Some(s) = self.sessions.iter_mut().find(|s| s.key == key) {
            s.volume = vol;
        }
    }

    fn on_popup_hidden(&mut self) {
        if self.active_edit.is_some() {
            self.commit_edit();
        }
        self.flush_debounced_save();
        unsafe { KillTimer(self.tray_hwnd, TIMER_POPUP_SYNC) };
        if !self.agc_state.active {
            if let Some(ref mut watcher) = self.audio_watcher {
                watcher.unbind_sessions();
            }
        }
        self.drag = None;
        self.drag_cache = DragCache::empty();
        self.hover_idx = None;
        self.pressed_idx = None;
        self.tracking_mouse = false;
        self.back_buf.destroy();
    }

    fn apply_config(&mut self, new_cfg: AppConfig) {
        self.unregister_hotkeys();
        self.cfg = new_cfg;
        self.dark_popup = effective_is_dark(self.cfg.theme_mode);
        self.cached_palette = Palette::for_mode(self.dark_popup);
        self.clear_dev_icon_cache();
        self.register_hotkeys();
        self.refresh_audio(false);
        if !self.popup_hwnd.is_null() {
            self.pending_win32.dwm_popup = Some((self.popup_hwnd, self.dark_popup));
        }
        if !self.osd_hwnd.is_null() {
            self.pending_win32.dwm_osd = Some((self.osd_hwnd, self.dark_popup));
        }
    }

    fn sync_popup_after_device_switch(&mut self) {
        let vis = !self.popup_hwnd.is_null() && unsafe { IsWindowVisible(self.popup_hwnd) != 0 };
        self.refresh_audio(vis);
        if vis {
            let bind_id = if self.agc_state.active && !self.agc_state.device_id.is_empty() {
                Some(self.agc_state.device_id.clone())
            } else {
                self.selected_dev_id.clone()
            };
            if let Some(ref mut watcher) = self.audio_watcher {
                watcher.rebind_endpoint();
                watcher.rebind_sessions(bind_id.as_deref());
            }
            self.resize_popup_for_content();
            unsafe { InvalidateRect(self.popup_hwnd, ptr::null(), 0) };
        }
    }

    fn handle_menu_cmd(&mut self, cmd: usize, dev_ids: &[String]) -> Option<MenuShellAction> {
        if cmd >= CMD_DEV_BASE {
            if let Some(dev_id) = dev_ids.get(cmd - CMD_DEV_BASE).cloned() {
                let mut switch_err = false;
                if self.cfg.auto_switch_on_device_select {
                    match audio::switch_output_and_linked_mic(&dev_id, &self.cfg.device_mics) {
                        Ok(mic_res) => {
                            self.last_self_switch_tick = unsafe { GetTickCount64() };
                            self.last_self_switch_id = Some(dev_id.clone());
                            self.last_synced_output_id = Some(dev_id.clone());
                            self.selected_dev_id = Some(dev_id.clone());
                            let dname = self
                                .devices
                                .iter()
                                .find(|d| eq_dev_id(&d.id, &dev_id))
                                .map(|d| d.name.clone())
                                .unwrap_or_else(|| dev_id.clone());
                            self.show_osd(&format_switch_osd(&dname, &mic_res, self.cfg.language));
                        }
                        Err(e) => {
                            crate::config::append_log(&format!("[ERROR] set_default_device {dev_id}: 0x{e:08X}"));
                            switch_err = true;
                        }
                    }
                } else {
                    self.selected_dev_id = Some(dev_id.clone());
                }
                self.sync_popup_after_device_switch();
                if switch_err {
                    self.show_osd_force(if self.cfg.language == AppLang::En { "Failed to switch device" } else { "Не удалось переключить устройство" });
                }
            }
            return None;
        }
        match cmd {
            CMD_CYCLE_DEV => match audio::cycle_device_with_mic(&self.cfg.cycle_devices, &self.cfg.device_mics) {
                Ok((d, mic_res)) => {
                    self.last_self_switch_tick = unsafe { GetTickCount64() };
                    self.last_self_switch_id = Some(d.id.clone());
                    self.last_synced_output_id = Some(d.id.clone());
                    self.selected_dev_id = Some(d.id);
                    self.sync_popup_after_device_switch();
                    self.show_osd(&format_switch_osd(&d.name, &mic_res, self.cfg.language));
                }
                Err(e) => {
                    crate::config::append_log(&format!("[ERROR] cycle_device: {e}"));
                    self.show_osd_force(if self.cfg.language == AppLang::En { "Cycle device failed" } else { "Ошибка переключения устройства" });
                }
            },
            CMD_MUTE => {
                match audio::toggle_master_mute(None) {
                    Ok(m) => {
                        self.default_muted = m;
                        if self.agc_state.active {
                            self.agc_muted = m;
                        }
                        if self.selected_is_default_device() {
                            self.master_muted = m;
                            if !self.popup_hwnd.is_null() && unsafe { IsWindowVisible(self.popup_hwnd) != 0 } {
                                unsafe { InvalidateRect(self.popup_hwnd, ptr::null(), 0) };
                            }
                        }
                        self.update_tray_icon(false);
                        self.show_osd(fmt_mute_state(m, self.cfg.language));
                    }
                    Err(e) => {
                        crate::config::append_log(&format!("[ERROR] toggle_master_mute: 0x{e:08X}"));
                        self.show_osd_force(if self.cfg.language == AppLang::En { "Mute failed" } else { "Ошибка Mute" });
                    }
                }
            }
            CMD_TOGGLE_AGC => {
                self.toggle_agc();
            }
            CMD_TOGGLE_TRAY_DEV_ICON => {
                self.cfg.display_device_icon_at_tray = !self.cfg.display_device_icon_at_tray;
                if let Err(e) = save_config(&ini_path_next_to_exe(), &self.cfg) {
                    crate::config::append_log(&format!("[ERROR] save_config tray icon toggle: {e}"));
                }
                self.clear_dev_icon_cache();
                self.update_tray_icon(false);
            }
            CMD_EDIT_INI => {
                let p = ini_path_next_to_exe();
                return Some(MenuShellAction::EditIni(format!("\"{}\"", p.display())));
            }
            CMD_RELOAD_INI => {
                let loaded = load_config(&ini_path_next_to_exe());
                self.apply_config(loaded);
            }
            CMD_WIN_SOUND_SETTINGS => {
                return Some(MenuShellAction::WinSoundSettings);
            }
            CMD_SOUND_CPL => {
                return Some(MenuShellAction::SoundCpl);
            }
            _ => {}
        }
        None
    }

    fn step_fg_volume(&mut self, delta: i32) {
        let use_lvl = self.agc_state.active && self.session_leveler.is_some();
        let lvl_res = if use_lvl {
            self.session_leveler.as_mut().and_then(|l| l.step_foreground_volume(delta, &self.cfg))
        } else {
            None
        };
        if let Some((name, v)) = lvl_res {
            self.apply_session_display_vols();
            self.show_osd(&format!("{name}: {v}%"));
        } else if !use_lvl {
            match audio::step_foreground_volume(delta, &self.cfg) {
                Ok(Some((name, v))) => {
                    if self.selected_is_default_device() && !self.popup_hwnd.is_null() && unsafe { IsWindowVisible(self.popup_hwnd) != 0 } {
                        let nk = audio::unicode_key(&name);
                        for s in &mut self.sessions {
                            if self.cfg.sync_app_volume
                                || audio::unicode_key(&s.display_name) == nk
                            {
                                s.volume = v;
                            }
                        }
                    }
                    self.show_osd(&format!("{name}: {v}%"));
                }
                Ok(None) if !self.cfg.music_app_name.trim().is_empty() => {
                    if let Ok(Some((name, v))) = audio::step_session_volume(None, &self.cfg.music_app_name, delta, &self.cfg) {
                        if self.selected_is_default_device() && !self.popup_hwnd.is_null() && unsafe { IsWindowVisible(self.popup_hwnd) != 0 } {
                            let mk = audio::unicode_key(self.cfg.music_app_name.trim());
                            for s in &mut self.sessions {
                                if self.cfg.sync_app_volume
                                    || audio::session_matches_target(&s.key, &s.exe_path, &self.cfg.music_app_name)
                                    || audio::unicode_key(&s.display_name) == mk
                                {
                                    s.volume = v;
                                }
                            }
                        }
                        self.show_osd(&format!("{name}: {v}%"));
                    }
                }
                _ => {}
            }
        } else if !self.cfg.music_app_name.trim().is_empty() {
            let target = self.cfg.music_app_name.clone();
            if let Some((name, v)) = self.session_leveler.as_mut().and_then(|l| l.step_user_volume(&target, delta, &self.cfg)) {
                self.apply_session_display_vols();
                self.show_osd(&format!("{name}: {v}%"));
            }
        }
    }

    fn handle_hotkey(&mut self, id: i32) {
        let step = self.cfg.volume_step as i32;
        if id == HK_CYCLE_DEVICES {
            match audio::cycle_device_with_mic(&self.cfg.cycle_devices, &self.cfg.device_mics) {
                Ok((d, mic_res)) => {
                    self.last_self_switch_tick = unsafe { GetTickCount64() };
                    self.last_self_switch_id = Some(d.id.clone());
                    self.last_synced_output_id = Some(d.id.clone());
                    self.selected_dev_id = Some(d.id);
                    self.sync_popup_after_device_switch();
                    self.show_osd(&format_switch_osd(&d.name, &mic_res, self.cfg.language));
                }
                Err(e) => crate::config::append_log(&format!("[ERROR] cycle hotkey: {e}")),
            }
            return;
        }
        match id {
            HK_VOL_UP => {
                let cur = if self.agc_state.active && self.agc_state.boost_applied {
                    (self.agc_state.base_scalar * 100.0).round() as u32
                } else {
                    audio::get_master_volume_mute(None)
                        .map(|(v, _)| v)
                        .unwrap_or(self.default_vol)
                };
                let next = crate::config::clamp_volume_with_limit((cur as i32 + step).clamp(0, 100) as u32, &self.cfg);
                self.apply_user_master_vol(None, next);
                let lbl = if self.cfg.language == AppLang::En { "Volume" } else { "Громкость" };
                self.show_osd(&format!("{lbl}: {next}%"));
            }
            HK_VOL_DOWN => {
                let cur = if self.agc_state.active && self.agc_state.boost_applied {
                    (self.agc_state.base_scalar * 100.0).round() as u32
                } else {
                    audio::get_master_volume_mute(None)
                        .map(|(v, _)| v)
                        .unwrap_or(self.default_vol)
                };
                let next = crate::config::clamp_volume_with_limit((cur as i32 - step).clamp(0, 100) as u32, &self.cfg);
                self.apply_user_master_vol(None, next);
                let lbl = if self.cfg.language == AppLang::En { "Volume" } else { "Громкость" };
                self.show_osd(&format!("{lbl}: {next}%"));
            }
            HK_AGC_TOGGLE => {
                self.toggle_agc();
            }
            HK_MUTE => {
                if let Ok(m) = audio::toggle_master_mute(None) {
                    self.default_muted = m;
                    if self.agc_state.active {
                        self.agc_muted = m;
                    }
                    let def_id = self.devices.iter().find(|d| d.is_default).map(|d| d.id.as_str());
                    if eq_opt_dev_id(self.selected_dev_id.as_deref(), def_id) || def_id.is_none() {
                        self.master_muted = m;
                    }
                    self.update_tray_icon(false);
                    self.show_osd(fmt_mute_state(m, self.cfg.language));
                }
            }
            HK_FG_UP => self.step_fg_volume(step),
            HK_FG_DOWN => self.step_fg_volume(-step),
            HK_FG_MUTE => match audio::toggle_foreground_mute(&self.cfg) {
                Ok(Some((name, m))) => {
                    if self.selected_is_default_device() && !self.popup_hwnd.is_null() && unsafe { IsWindowVisible(self.popup_hwnd) != 0 } {
                        let nk = audio::unicode_key(&name);
                        for s in &mut self.sessions {
                            if audio::unicode_key(&s.display_name) == nk {
                                s.muted = m;
                            }
                        }
                    }
                    let txt = fmt_mute_state(m, self.cfg.language);
                    self.show_osd(&format!("{name}: {txt}"));
                }
                Ok(None) if !self.cfg.music_app_name.trim().is_empty() => {
                    if let Ok(m) = audio::toggle_session_mute(None, &self.cfg.music_app_name) {
                        if self.selected_is_default_device() && !self.popup_hwnd.is_null() && unsafe { IsWindowVisible(self.popup_hwnd) != 0 } {
                            let mk = audio::unicode_key(self.cfg.music_app_name.trim());
                            for s in &mut self.sessions {
                                if audio::session_matches_target(&s.key, &s.exe_path, &self.cfg.music_app_name)
                                    || audio::unicode_key(&s.display_name) == mk
                                {
                                    s.muted = m;
                                }
                            }
                        }
                        let txt = fmt_mute_state(m, self.cfg.language);
                        self.show_osd(&format!("{}: {txt}", self.cfg.music_app_name));
                    }
                }
                _ => {}
            },
            _ if id >= HK_APP_BASE && id < HK_DEV_BASE => {
                let idx = ((id - HK_APP_BASE) / 3) as usize;
                let off = (id - HK_APP_BASE) % 3;
                if let Some(h) = self.cfg.app_hotkeys.get(idx).cloned() {
                    match off {
                        0 | 1 => {
                            let d = if off == 0 { step } else { -step };
                            let use_lvl = self.agc_state.active && self.session_leveler.is_some();
                            if use_lvl {
                                if let Some((n, v)) = self.session_leveler.as_mut().and_then(|l| l.step_user_volume(&h.target_key, d, &self.cfg)) {
                                    self.apply_session_display_vols();
                                    self.show_osd(&format!("{n}: {v}%"));
                                }
                            } else if let Ok(Some((n, v))) = audio::step_session_volume(None, &h.target_key, d, &self.cfg) {
                                if self.selected_is_default_device() && !self.popup_hwnd.is_null() && unsafe { IsWindowVisible(self.popup_hwnd) != 0 } {
                                    let tk = audio::unicode_key(h.target_key.trim());
                                    for s in &mut self.sessions {
                                        if self.cfg.sync_app_volume
                                            || audio::session_matches_target(&s.key, &s.exe_path, &h.target_key)
                                            || audio::unicode_key(&s.display_name) == tk
                                        {
                                            s.volume = v;
                                        }
                                    }
                                }
                                self.show_osd(&format!("{n}: {v}%"));
                            }
                        }
                        _ => {
                            if let Ok(m) = audio::toggle_session_mute(None, &h.target_key) {
                                if self.selected_is_default_device() && !self.popup_hwnd.is_null() && unsafe { IsWindowVisible(self.popup_hwnd) != 0 } {
                                    let tk = audio::unicode_key(h.target_key.trim());
                                    for s in &mut self.sessions {
                                        if audio::session_matches_target(&s.key, &s.exe_path, &h.target_key)
                                            || audio::unicode_key(&s.display_name) == tk
                                        {
                                            s.muted = m;
                                        }
                                    }
                                }
                                let txt = if self.cfg.language == AppLang::En {
                                    if m { "Muted" } else { "Unmuted" }
                                } else if m {
                                    "Без звука"
                                } else {
                                    "Звук вкл"
                                };
                                self.show_osd(&format!("{}: {txt}", h.label));
                            }
                        }
                    }
                }
            }
            _ if id >= HK_DEV_BASE => {
                let idx = ((id - HK_DEV_BASE) / 4) as usize;
                let off = (id - HK_DEV_BASE) % 4;
                if let Some(h) = self.cfg.device_hotkeys.get(idx).cloned() {
                    match off {
                        0 => match audio::switch_output_and_linked_mic(&h.target_key, &self.cfg.device_mics) {
                            Ok(mic_res) => {
                                self.last_self_switch_tick = unsafe { GetTickCount64() };
                                self.last_self_switch_id = Some(h.target_key.clone());
                                self.last_synced_output_id = Some(h.target_key.clone());
                                self.selected_dev_id = Some(h.target_key);
                                self.sync_popup_after_device_switch();
                                self.show_osd(&format_switch_osd(&h.label, &mic_res, self.cfg.language));
                            }
                            Err(e) => crate::config::append_log(&format!("[ERROR] dev hotkey set_default_device {}: 0x{e:08X}", h.label)),
                        },
                        1 => {
                            if let Ok(m) = audio::toggle_master_mute(Some(&h.target_key)) {
                                let txt = if self.cfg.language == AppLang::En {
                                    if m { "Muted" } else { "Unmuted" }
                                } else if m {
                                    "Без звука"
                                } else {
                                    "Звук вкл"
                                };
                                self.show_osd(&format!("{}: {txt}", h.label));
                                let def_id = self.devices.iter().find(|d| d.is_default).map(|d| d.id.as_str());
                                if eq_opt_dev_id(def_id, Some(&h.target_key)) {
                                    self.default_muted = m;
                                    if self.agc_state.active {
                                        self.agc_muted = m;
                                    }
                                }
                                if eq_opt_dev_id(self.selected_dev_id.as_deref(), Some(&h.target_key)) {
                                    self.master_muted = m;
                                }
                                self.update_tray_icon(false);
                            }
                        }
                        2 | 3 => {
                            let d = if off == 2 { step } else { -step };
                            let cur_opt = if self.agc_state.active
                                && self.agc_state.boost_applied
                                && eq_dev_id(&h.target_key, &self.agc_state.device_id)
                            {
                                Some((self.agc_state.base_scalar * 100.0).round() as u32)
                            } else {
                                audio::get_master_volume_mute(Some(&h.target_key))
                                    .ok()
                                    .map(|(v, _)| v)
                            };
                            if let Some(cur) = cur_opt {
                                let next = crate::config::clamp_volume_with_limit((cur as i32 + d).clamp(0, 100) as u32, &self.cfg);
                                self.apply_user_master_vol(Some(&h.target_key), next);
                                self.show_osd(&format!("{}: {next}%", h.label));
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        if unsafe { IsWindowVisible(self.popup_hwnd) != 0 } {
            unsafe { InvalidateRect(self.popup_hwnd, ptr::null(), 0) };
        }
    }

    fn draw_popup(&mut self) {
        if self.popup_hwnd.is_null() {
            return;
        }
        let mut ps: PaintStruct = unsafe { std::mem::zeroed() };
        let screen_dc = unsafe { BeginPaint(self.popup_hwnd, &mut ps) };
        let mut cr = Rect::default();
        unsafe { GetClientRect(self.popup_hwnd, &mut cr) };
        let w = (cr.right - cr.left).max(1);
        let h = (cr.bottom - cr.top).max(1);
        let dpi = unsafe { GetDpiForWindow(self.popup_hwnd) };
        let s = if dpi == 0 { 1.0 } else { (dpi as f32) / 96.0 };
        let dev_ico_sz = ((18.0 * s).round() as i32).max(16);
        let now_tick = unsafe { GetTickCount64() };

        // Touch cached icons for LRU freshness before immutable lookups during render_popup_surface.
        for sess in &self.sessions {
            if !sess.exe_path.is_empty() {
                if let Some(entry) = self.app_icons.get_mut(&sess.exe_path) {
                    entry.1 = now_tick;
                }
            }
        }
        for d in &self.devices {
            let spec = self.cfg.get_device_icon_spec(&d.id);
            if let Some(c) = self.popup_dev_icons.iter_mut().find(|c| {
                eq_dev_id(&c.dev_id, &d.id) && c.spec == spec && c.icon_path == d.icon_path && c.size_px == dev_ico_sz
            }) {
                c.last_used = now_tick;
            }
        }

        self.fonts.ensure(dpi, s);
        let mem_dc = self.back_buf.ensure(screen_dc, w, h);

        let params = AgcParams::from_config(&self.cfg);
        let agc_disp = AgcDisplay {
            active: self.agc_state.active,
            on_selected_dev: self.agc_state.active
                && eq_opt_dev_id(self.selected_dev_id.as_deref(), Some(self.agc_state.device_id.as_str())),
            muted: self.agc_muted,
            applied_factor: self.agc_state.applied_atten_factor,
            using_loopback: self.agc_state.using_loopback,
            win_loudness_eq: self.agc_state.win_loudness_eq_active,
            gain_db: self.agc_state.gain_db,
            peak_db: self.agc_state.last_peak_db,
            gate_db: params.gate_db,
            target_db: params.target_db,
            attack_ms: self.cfg.agc_attack_ms,
            release_ms: self.cfg.agc_release_ms,
            max_boost_db: self.cfg.agc_max_boost_db,
            preset: AgcPreset::detect(&self.cfg),
        };

        let app_icons_ref = &self.app_icons;
        let dev_icons_ref = &self.popup_dev_icons;
        let cfg_ref = &self.cfg;
        let mut icon_fn = |p: &str| {
            if p.is_empty() {
                ptr::null_mut()
            } else {
                app_icons_ref.get(p).map(|&(h, _)| h).unwrap_or(ptr::null_mut())
            }
        };
        let mut dev_icon_fn = |d: &AudioDevice| {
            let spec = cfg_ref.get_device_icon_spec(&d.id);
            dev_icons_ref
                .iter()
                .find(|c| {
                    eq_dev_id(&c.dev_id, &d.id)
                        && c.spec == spec
                        && c.icon_path == d.icon_path
                        && c.size_px == dev_ico_sz
                })
                .map(|c| c.hicon)
                .unwrap_or(ptr::null_mut())
        };
        let active_scrub_target = match &self.drag {
            Some((DragTarget::Scrub { target, moved: true, .. }, _)) => Some(target),
            _ => None,
        };
        // Reuse hits Vec capacity across repaints; missing icons are pre-warmed outside &mut *STATE.
        let mut hits = std::mem::take(&mut self.hits);
        let (max_scroll, clip_rc) = render_popup_surface(
            mem_dc,
            w,
            h,
            s,
            cfg_ref,
            &self.cached_palette,
            &self.devices,
            self.selected_dev_id.as_deref(),
            self.master_vol,
            self.master_muted,
            &self.sessions,
            self.scroll_y,
            self.hover_idx,
            self.pressed_idx,
            &self.hotkey_failures,
            &agc_disp,
            self.active_edit.as_ref(),
            active_scrub_target,
            &self.fonts,
            &mut hits,
            &mut icon_fn,
            &mut dev_icon_fn,
        );
        self.hits = hits;
        self.max_scroll = max_scroll;
        self.scroll_y = self.scroll_y.min(max_scroll);
        self.sessions_clip_rc = clip_rc;

        unsafe {
            BitBlt(screen_dc, 0, 0, w, h, mem_dc, 0, 0, SRCCOPY);
            EndPaint(self.popup_hwnd, &ps);
        }
        if self.recalc_hover {
            self.recalc_hover = false;
            let mut pt = Point::default();
            unsafe {
                GetCursorPos(&mut pt);
                ScreenToClient(self.popup_hwnd, &mut pt);
            }
            let nh = self.hits.iter().position(|hit| in_rect(hit.rc, pt.x, pt.y));
            if nh != self.hover_idx {
                self.hover_idx = nh;
                unsafe { InvalidateRect(self.popup_hwnd, ptr::null(), 0) };
            }
        }
    }

    fn draw_osd(&mut self) {
        let mut ps: PaintStruct = unsafe { std::mem::zeroed() };
        let hdc = unsafe { BeginPaint(self.osd_hwnd, &mut ps) };
        let mut cr = Rect::default();
        unsafe { GetClientRect(self.osd_hwnd, &mut cr) };
        let w = (cr.right - cr.left).max(1);
        let h = (cr.bottom - cr.top).max(1);
        let s = self.dpi_scale(self.osd_hwnd);
        let sc = |v: i32| ((v as f32) * s).round() as i32;
        let preview_pal;
        let pal = if let Some(dark) = self.osd_preview_dark {
            preview_pal = Palette::for_mode(dark);
            &preview_pal
        } else {
            &self.cached_palette
        };
        let font = self.fonts.ensure_osd_font(sc(14));
        unsafe {
            SetBkMode(hdc, TRANSPARENT_BK);
            let gp = GpCanvas::from_hdc(hdc);
            if let Some(ref g) = gp {
                g.fill_rect(0.0, 0.0, w as f32, h as f32, pal.bg.argb(255));
                g.stroke_round_rect(0.5, 0.5, (w - 1) as f32, (h - 1) as f32, sc(8) as f32, 1.2, pal.accent.argb(255));
            } else {
                crate::gdiplus::fill_rect_opaque(hdc, 0, 0, w, h, pal.bg.argb(255));
            }
            drop(gp);
            let old = SelectObject(hdc, font);
            draw_text_line(
                hdc,
                &self.osd_text,
                Rect { left: sc(14), top: 0, right: w - sc(14), bottom: h },
                pal.text.colorref(),
                DT_CENTER | DT_END_ELLIPSIS,
            );
            SelectObject(hdc, old);
            EndPaint(self.osd_hwnd, &ps);
        }
    }

    fn apply_drag_at(&mut self, x: i32, y: i32) {
        let Some((target, trc)) = self.drag.clone() else {
            return;
        };
        if let DragTarget::Scrub {
            target: scrub_target,
            start_x,
            last_x,
            mut accum,
            moved,
        } = target
        {
            let mut pt = Point::default();
            unsafe { GetCursorPos(&mut pt) };
            let s = self.dpi_scale(self.popup_hwnd).max(0.5);
            if !moved {
                if (pt.x - start_x).abs() < scrub_threshold_px(s) {
                    return;
                }
                self.drag = Some((
                    DragTarget::Scrub {
                        target: scrub_target,
                        start_x,
                        last_x: pt.x,
                        accum: 0.0,
                        moved: true,
                    },
                    trc,
                ));
                unsafe { InvalidateRect(self.popup_hwnd, ptr::null(), 0) };
                return;
            }
            let dx = pt.x - last_x;
            let fine = unsafe { GetKeyState(VK_SHIFT) < 0 };
            let fast = unsafe { GetKeyState(VK_CONTROL) < 0 };
            let rate = match scrub_target {
                EditTarget::AgcTargetDb => 0.25,
                EditTarget::AgcAttackMs => adaptive_ms_scrub_rate(self.cfg.agc_attack_ms),
                EditTarget::AgcReleaseMs => adaptive_ms_scrub_rate(self.cfg.agc_release_ms),
                EditTarget::AgcMaxBoostDb => 0.20,
                EditTarget::MasterVol | EditTarget::SessionVol(_) => 0.50,
            };
            let step = advance_scrub_accum(&mut accum, dx, s, rate, fine, fast);
            let mut changed = false;
            let mut hit_bound = false;
            if step != 0 {
                match &scrub_target {
                    EditTarget::AgcTargetDb => {
                        let cur = self.cfg.agc_target_db as i64;
                        let next = (cur + step).clamp(MIN_AGC_DB as i64, MAX_AGC_DB as i64) as i32;
                        if next != self.cfg.agc_target_db {
                            self.cfg.agc_target_db = next;
                            changed = true;
                        } else {
                            hit_bound = true;
                        }
                    }
                    EditTarget::AgcAttackMs => {
                        let cur = self.cfg.agc_attack_ms as i64;
                        let next = (cur + step).clamp(MIN_AGC_TIME_MS as i64, MAX_AGC_TIME_MS as i64) as u32;
                        if next != self.cfg.agc_attack_ms {
                            self.cfg.agc_attack_ms = next;
                            changed = true;
                        } else {
                            hit_bound = true;
                        }
                    }
                    EditTarget::AgcReleaseMs => {
                        let cur = self.cfg.agc_release_ms as i64;
                        let next = (cur + step).clamp(MIN_AGC_TIME_MS as i64, MAX_AGC_TIME_MS as i64) as u32;
                        if next != self.cfg.agc_release_ms {
                            self.cfg.agc_release_ms = next;
                            changed = true;
                        } else {
                            hit_bound = true;
                        }
                    }
                    EditTarget::AgcMaxBoostDb => {
                        let cur = self.cfg.agc_max_boost_db as i64;
                        let next = (cur + step).clamp(MIN_AGC_GAIN_DB as i64, MAX_AGC_GAIN_DB as i64) as u32;
                        if next != self.cfg.agc_max_boost_db {
                            self.cfg.agc_max_boost_db = next;
                            changed = true;
                        } else {
                            hit_bound = true;
                        }
                    }
                    EditTarget::MasterVol => {
                        let cur = self.master_vol as i64;
                        let raw = (cur + step).clamp(0, 100) as u32;
                        let next = crate::config::clamp_volume_with_limit(raw, &self.cfg);
                        if next != self.master_vol {
                            let dev_snap = self.selected_dev_id.clone();
                            self.apply_user_master_vol(dev_snap.as_deref(), next);
                            changed = true;
                        } else {
                            hit_bound = true;
                        }
                    }
                    EditTarget::SessionVol(key) => {
                        let cur_opt = self.sessions.iter().find(|ss| ss.key == *key).map(|ss| ss.volume);
                        if let Some(cur) = cur_opt {
                            let raw = (cur as i64 + step).clamp(0, 100) as u32;
                            let next = crate::config::clamp_volume_with_limit(raw, &self.cfg);
                            if next != cur {
                                let k = key.clone();
                                self.apply_session_vol_user(&k, next);
                                changed = true;
                            } else {
                                hit_bound = true;
                            }
                        }
                    }
                }
                if hit_bound {
                    accum = 0.0;
                }
            }
            self.drag = Some((
                DragTarget::Scrub {
                    target: scrub_target,
                    start_x,
                    last_x: pt.x,
                    accum,
                    moved: true,
                },
                trc,
            ));
            if changed {
                unsafe { InvalidateRect(self.popup_hwnd, ptr::null(), 0) };
            }
            return;
        }
        if let DragTarget::WindowMove(ox, oy) = target {
            let mut pt = Point::default();
            unsafe { GetCursorPos(&mut pt) };
            let nx = pt.x - ox;
            let ny = pt.y - oy;
            let z = if self.cfg.always_on_top { HWND_TOPMOST } else { HWND_NOTOPMOST };
            if !self.popup_hwnd.is_null() {
                self.pending_win32.popup_pos = Some((self.popup_hwnd, z, nx, ny, 0, 0, SWP_NOACTIVATE | SWP_NOSIZE));
            }
            if self.cfg.remember_last_position {
                self.cfg.window_left = Some(nx);
                self.cfg.window_top = Some(ny);
            }
            let _ = y;
            return;
        }
        if let DragTarget::SessionScroll { track_top, track_h, thumb_h, max_scroll } = target {
            let usable = (track_h - thumb_h).max(1) as f32;
            let frac = (((y - track_top) as f32) - (thumb_h as f32) * 0.5).clamp(0.0, usable) / usable;
            let next_scroll = (frac * (max_scroll as f32)).round() as i32;
            if next_scroll != self.scroll_y {
                self.scroll_y = next_scroll.clamp(0, max_scroll);
                unsafe { InvalidateRect(self.popup_hwnd, ptr::null(), 0) };
            }
            return;
        }
        if let DragTarget::WindowResize {
            edge,
            start_cursor,
            start_rect,
        } = target
        {
            let mut pt = Point::default();
            unsafe { GetCursorPos(&mut pt) };
            let dx = pt.x - start_cursor.x;
            let dy = pt.y - start_cursor.y;
            let s = self.dpi_scale(self.popup_hwnd).max(0.5);
            let sc = |v: i32| ((v as f32) * s).round() as i32;
            let wa = monitor_work_area_for_cursor()
                .map(|(r, _)| r)
                .unwrap_or_else(|| monitor_work_area(self.cfg.selected_screen_index));
            let wa_w = (wa.right - wa.left).max(sc(MIN_WIN_WIDTH));
            let wa_h = (wa.bottom - wa.top).max(sc(260));
            let min_w = sc(MIN_WIN_WIDTH);
            let max_w = wa_w;
            let est_w = if edge & RESIZE_RIGHT != 0 {
                (start_rect.right - start_rect.left + dx).clamp(min_w, max_w)
            } else if edge & RESIZE_LEFT != 0 {
                (start_rect.right - start_rect.left - dx).clamp(min_w, max_w)
            } else {
                start_rect.right - start_rect.left
            };
            let compact_agc = is_agc_compact(est_w, s);
            let min_logical_h = compute_popup_min_logical_height(
                self.devices.len(),
                self.agc_state.active,
                compact_agc,
                self.cfg.device_view_at_bottom,
            );
            let max_h = (wa_h - sc(16)).max(sc(260));
            let min_h = sc(min_logical_h).min(max_h);
            let nr = compute_resized_rect(start_rect, edge, dx, dy, min_w, max_w, min_h, max_h);
            let nw = (nr.right - nr.left).max(min_w);
            let nh = (nr.bottom - nr.top).max(min_h);
            let z = if self.cfg.always_on_top { HWND_TOPMOST } else { HWND_NOTOPMOST };
            if !self.popup_hwnd.is_null() {
                self.pending_win32.popup_pos = Some((self.popup_hwnd, z, nr.left, nr.top, nw, nh, SWP_NOACTIVATE));
            }
            self.cfg.window_width = ((nw as f32) / s).round().clamp(MIN_WIN_WIDTH as f32, MAX_WIN_WIDTH as f32) as i32;
            if edge & (RESIZE_TOP | RESIZE_BOTTOM) != 0 {
                self.cfg.window_height = Some(((nh as f32) / s).round().clamp(MIN_WIN_HEIGHT as f32, MAX_WIN_HEIGHT as f32) as i32);
            }
            if self.cfg.remember_last_position {
                self.cfg.window_left = Some(nr.left);
                self.cfg.window_top = Some(nr.top);
            }
            return;
        }
        let w = (trc.right - trc.left).max(1) as f32;
        let pct = (((x - trc.left) as f32) / w).clamp(0.0, 1.0);
        if matches!(target, DragTarget::AgcTarget) {
            let next_db = meter_frac_to_target_db(pct);
            if next_db != self.cfg.agc_target_db {
                self.cfg.agc_target_db = next_db;
                unsafe { InvalidateRect(self.popup_hwnd, ptr::null(), 0) };
            }
            return;
        }
        let raw_vol = (pct * 100.0).round() as u32;
        let vol = crate::config::clamp_volume_with_limit(raw_vol, &self.cfg);
        match target {
            DragTarget::Master => {
                let dev_snap = self.selected_dev_id.clone();
                self.apply_user_master_vol(dev_snap.as_deref(), vol);
            }
            DragTarget::Session(key) => {
                self.apply_session_vol_user(&key, vol);
            }
            DragTarget::AgcTarget
            | DragTarget::Scrub { .. }
            | DragTarget::SessionScroll { .. }
            | DragTarget::WindowMove(_, _)
            | DragTarget::WindowResize { .. } => {}
        }
        unsafe { InvalidateRect(self.popup_hwnd, ptr::null(), 0) };
    }
}

fn on_settings_saved(cfg: AppConfig) {
    if let Err(e) = save_config(&ini_path_next_to_exe(), &cfg) {
        crate::config::append_log(&format!("[ERROR] save_config failed: {e}"));
    }
    unsafe {
        if let Some(failures) = with_state_mut(|st| {
            st.apply_config(cfg.clone());
            st.hotkey_failures.clone()
        }) {
            flush_pending_win32_from_state();
            settings_ui::update_hotkey_failures_if_open(failures);
        } else if state_is_borrowed() {
            let tray_hwnd = STATE_TRAY_HWND.get();
            if !tray_hwnd.is_null() {
                STATE_DEFERRED_SAVE_CFG.with(|c| {
                    if let Ok(mut g) = c.try_borrow_mut() {
                        *g = Some(cfg);
                    }
                });
                PostMessageW(tray_hwnd, WM_APP_DEFERRED_SETTINGS_SAVED, 0, 0);
            }
        }
    }
}

fn on_settings_closed() {}

fn on_preview_osd(draft: AppConfig) {
    unsafe {
        if with_state_mut(|st| st.show_osd_preview(&draft)).is_some() {
            flush_pending_win32_from_state();
        } else if state_is_borrowed() {
            let tray_hwnd = STATE_TRAY_HWND.get();
            if !tray_hwnd.is_null() {
                STATE_DEFERRED_PREVIEW_CFG.with(|c| {
                    if let Ok(mut g) = c.try_borrow_mut() {
                        *g = Some(draft);
                    }
                });
                PostMessageW(tray_hwnd, WM_APP_DEFERRED_PREVIEW_OSD, 0, 0);
            }
        }
    }
}

unsafe fn hide_popup_from_state() {
    let Some(hwnd) = with_state_mut(|st| {
        if st.active_edit.is_some() {
            st.commit_edit();
        }
        st.popup_hwnd
    }) else {
        return;
    };
    ReleaseCapture();
    ShowWindow(hwnd, SW_HIDE);
    let _ = with_state_mut(|st| st.on_popup_hidden());
    flush_pending_win32_from_state();
}

unsafe fn warm_popup_icons_outside_borrow(hwnd: *mut c_void) {
    let dpi = GetDpiForWindow(hwnd);
    let s = if dpi == 0 { 1.0 } else { (dpi as f32) / 96.0 };
    let dev_ico_sz = ((18.0 * s).round() as i32).max(16);
    let now = GetTickCount64();
    let Some((missing_apps, missing_devs)) = with_state_ref(|st| {
        let apps: Vec<String> = st
            .sessions
            .iter()
            .filter(|x| !x.exe_path.is_empty())
            .filter(|x| match st.app_icons.get(&x.exe_path) {
                Some(&(h, ts)) => h.is_null() && now.saturating_sub(ts) >= 10_000,
                None => true,
            })
            .map(|x| x.exe_path.clone())
            .collect();
        let devs: Vec<(String, String, String, u32)> = st
            .devices
            .iter()
            .filter_map(|d| {
                let spec = st.cfg.get_device_icon_spec(&d.id);
                let cached = st.popup_dev_icons.iter().any(|c| {
                    eq_dev_id(&c.dev_id, &d.id) && c.spec == spec && c.icon_path == d.icon_path && c.size_px == dev_ico_sz
                });
                if cached {
                    None
                } else {
                    Some((d.id.clone(), spec.to_string(), d.icon_path.clone(), d.form_factor))
                }
            })
            .collect();
        (apps, devs)
    }) else {
        return;
    };
    if missing_apps.is_empty() && missing_devs.is_empty() {
        return;
    }
    // Load shell/DLL icons with NO active STATE borrow to prevent STA reentrant aliasing UB.
    let mut loaded_apps = Vec::with_capacity(missing_apps.len());
    for p in missing_apps {
        let mut sfi = ShFileInfoW {
            h_icon: ptr::null_mut(),
            i_icon: 0,
            dw_attributes: 0,
            sz_display_name: [0; 260],
            sz_type_name: [0; 80],
        };
        let wp = wide(&p);
        let ok = SHGetFileInfoW(wp.as_ptr(), 0, &mut sfi, std::mem::size_of::<ShFileInfoW>() as u32, SHGFI_ICON | SHGFI_SMALLICON);
        loaded_apps.push((p, if ok != 0 { sfi.h_icon } else { ptr::null_mut() }));
    }
    let mut loaded_devs = Vec::with_capacity(missing_devs.len());
    for (dev_id, spec, icon_path, ff) in missing_devs {
        let h = icons::load_device_hicon(&spec, &icon_path, ff, dev_ico_sz);
        loaded_devs.push((dev_id, spec, icon_path, h));
    }
    if with_state_mut(|st| {
        for (p, h) in loaded_apps.drain(..) {
            st.insert_app_icon(p, h, now);
        }
        for (dev_id, spec, icon_path, h) in loaded_devs.drain(..) {
            st.insert_popup_dev_icon(dev_id, spec, icon_path, dev_ico_sz, h, now);
        }
    })
    .is_none()
    {
        for (_, h) in loaded_apps {
            if !h.is_null() {
                DestroyIcon(h);
            }
        }
        for (_, _, _, h) in loaded_devs {
            if !h.is_null() {
                DestroyIcon(h);
            }
        }
    }
}

unsafe fn show_menu_from_state() {
    if state_is_none() || state_is_borrowed() {
        return;
    }
    // Fetch playback devices outside STATE borrow to avoid holding mutable borrow across COM RPC.
    let fresh_devs = audio::list_playback_devices().unwrap_or_default();
    let Some((menu, tray_hwnd, dev_ids)) = with_state_mut(|st| {
        st.apply_devices_snapshot(fresh_devs);
        let is_en = st.cfg.language == AppLang::En;
        let t = |ru: &'static str, en: &'static str| if is_en { en } else { ru };
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return None;
        }
        AppendMenuW(menu, MF_STRING, CMD_OPEN_MIXER, wide(t("Открыть микшер", "Open mixer")).as_ptr());
        AppendMenuW(menu, MF_STRING, CMD_CYCLE_DEV, wide(t("Переключить устройство", "Cycle audio device")).as_ptr());
        let mf = MF_STRING | if st.default_muted { MF_CHECKED } else { 0 };
        AppendMenuW(menu, mf, CMD_MUTE, wide(t("Выключить звук", "Mute")).as_ptr());
        let af = MF_STRING | if st.agc_state.active { MF_CHECKED } else { 0 };
        AppendMenuW(menu, af, CMD_TOGGLE_AGC, wide(t("Выравнивание громкости (дБ)", "Auto-Leveler (dB)")).as_ptr());
        let dif = MF_STRING | if st.cfg.display_device_icon_at_tray { MF_CHECKED } else { 0 };
        AppendMenuW(menu, dif, CMD_TOGGLE_TRAY_DEV_ICON, wide(t("Значок устройства в трее", "Device icon in tray")).as_ptr());
        if !st.hotkey_failures.is_empty() {
            AppendMenuW(
                menu,
                MF_STRING,
                CMD_HOTKEY_CONFLICTS,
                wide(&format!("{} ({})...", t("Конфликт хоткеев", "Hotkey conflicts"), st.hotkey_failures.len())).as_ptr(),
            );
        }
        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        let mut dev_ids: Vec<String> = Vec::with_capacity(st.devices.len());
        for (i, d) in st.devices.iter().enumerate() {
            let flags = MF_STRING | if d.is_default { MF_CHECKED } else { 0 };
            let escaped = escape_menu_amp(&d.name);
            AppendMenuW(menu, flags, CMD_DEV_BASE + i, wide(&escaped).as_ptr());
            dev_ids.push(d.id.clone());
        }
        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        AppendMenuW(menu, MF_STRING, CMD_WIN_SOUND_SETTINGS, wide(t("Параметры звука Windows", "Windows Sound Settings")).as_ptr());
        AppendMenuW(menu, MF_STRING, CMD_SOUND_CPL, wide(t("Звук (Панель управления)", "Sound Control Panel")).as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        AppendMenuW(menu, MF_STRING, CMD_SETTINGS, wide(t("Настройки...", "Settings...")).as_ptr());
        AppendMenuW(menu, MF_STRING, CMD_EDIT_INI, wide(t("Редактировать INI", "Edit INI")).as_ptr());
        AppendMenuW(menu, MF_STRING, CMD_RELOAD_INI, wide(t("Перезагрузить INI", "Reload INI")).as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        AppendMenuW(menu, MF_STRING, CMD_EXIT, wide(t("Выход", "Exit")).as_ptr());
        Some((menu, st.tray_hwnd, dev_ids))
    })
    .flatten() else {
        return;
    };
    flush_pending_win32_from_state();
    let mut pt = Point::default();
    GetCursorPos(&mut pt);
    SetForegroundWindow(tray_hwnd);
    let cmd = TrackPopupMenu(
        menu,
        TPM_RIGHTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD,
        pt.x,
        pt.y,
        0,
        tray_hwnd,
        ptr::null(),
    ) as usize;
    PostMessageW(tray_hwnd, WM_NULL, 0, 0);
    DestroyMenu(menu);
    if cmd == 0 || state_is_none() {
        return;
    }
    if cmd == CMD_SETTINGS || cmd == CMD_HOTKEY_CONFLICTS {
        hide_popup_from_state();
        let Some((cfg_clone, failures)) = with_state_ref(|st| {
            (st.cfg.clone(), st.hotkey_failures.clone())
        }) else {
            return;
        };
        if cmd == CMD_HOTKEY_CONFLICTS {
            settings_ui::open_settings_on_tab(cfg_clone, settings_ui::SettingsTab::Hotkeys, failures, on_settings_saved, on_settings_closed, on_preview_osd);
        } else {
            settings_ui::open_settings_on_tab(cfg_clone, settings_ui::SettingsTab::General, failures, on_settings_saved, on_settings_closed, on_preview_osd);
        }
        return;
    }
    if cmd == CMD_OPEN_MIXER {
        toggle_popup_from_state(false);
        return;
    }
    if cmd == CMD_EXIT {
        settings_ui::close_settings_if_open();
        PostMessageW(tray_hwnd, WM_CLOSE, 0, 0);
        return;
    }
    let shell_act = with_state_mut(|st| st.handle_menu_cmd(cmd, &dev_ids)).flatten();
    flush_pending_win32_from_state();
    if let Some(act) = shell_act {
        run_shell_action(act);
    }
}

unsafe fn open_popup_from_state(from_tray_click: bool) {
    let Some((hwnd, x, y, w, h, z, dark_popup)) = with_state_mut(|st| {
        st.refresh_audio(true);
        let (wa, h_mon, anchor) = if st.cfg.remember_last_position {
            match (st.cfg.window_left, st.cfg.window_top) {
                (Some(lx), Some(ly)) => {
                    let (w_a, hm) = monitor_work_area_and_handle_for_point(Point { x: lx, y: ly })
                        .unwrap_or_else(|| monitor_work_area_and_handle(st.cfg.selected_screen_index));
                    (w_a, hm, Some(Point { x: lx, y: ly }))
                }
                _ => {
                    let (w_a, hm) = monitor_work_area_and_handle(st.cfg.selected_screen_index);
                    (w_a, hm, None)
                }
            }
        } else if from_tray_click {
            if let Some((w_a, hm, pt)) = monitor_work_area_and_handle_for_cursor() {
                (w_a, hm, Some(pt))
            } else {
                let (w_a, hm) = monitor_work_area_and_handle(st.cfg.selected_screen_index);
                (w_a, hm, None)
            }
        } else {
            let (w_a, hm) = monitor_work_area_and_handle(st.cfg.selected_screen_index);
            (w_a, hm, None)
        };
        let (w, h) = st.popup_layout_dims_for_monitor(wa, h_mon);
        let (x, y) = if st.cfg.remember_last_position {
            if let (Some(lx), Some(ly)) = (st.cfg.window_left, st.cfg.window_top) {
                (
                    lx.clamp(wa.left, (wa.right - w).max(wa.left)),
                    ly.clamp(wa.top, (wa.bottom - h).max(wa.top)),
                )
            } else {
                compute_popup_pos(wa, w, h, None)
            }
        } else {
            compute_popup_pos(wa, w, h, anchor)
        };
        st.scroll_y = 0;
        let bind_id = if st.agc_state.active && !st.agc_state.device_id.is_empty() {
            st.agc_state.win_loudness_eq_active =
                audio::detect_windows_loudness_eq(&st.agc_state.device_id);
            Some(st.agc_state.device_id.clone())
        } else {
            st.selected_dev_id.clone()
        };
        if let Some(ref mut watcher) = st.audio_watcher {
            watcher.rebind_sessions(bind_id.as_deref());
        }
        SetTimer(st.tray_hwnd, TIMER_POPUP_SYNC, 600, ptr::null_mut());
        STATE_SUPPRESS_DPI.set(true);
        let z = if st.cfg.always_on_top { HWND_TOPMOST } else { HWND_NOTOPMOST };
        (st.popup_hwnd, x, y, w, h, z, st.dark_popup)
    }) else {
        return;
    };
    apply_dwm_frame(hwnd, dark_popup);
    SetWindowPos(hwnd, z as *mut c_void, x, y, w, h, SWP_SHOWWINDOW);
    STATE_SUPPRESS_DPI.set(false);
    ShowWindow(hwnd, SW_SHOW);
    SetForegroundWindow(hwnd);
    InvalidateRect(hwnd, ptr::null(), 0);
    flush_pending_win32_from_state();
}

unsafe fn toggle_popup_from_state(from_tray_click: bool) {
    let Some(popup_enabled_hwnd) = with_state_ref(|st| {
        if !st.cfg.popup_enabled {
            None
        } else {
            Some(st.popup_hwnd)
        }
    }) else {
        return;
    };
    let Some(_) = popup_enabled_hwnd else {
        show_menu_from_state();
        return;
    };
    let Some((vis, too_soon)) = with_state_ref(|st| {
        (
            IsWindowVisible(st.popup_hwnd) != 0,
            GetTickCount64().saturating_sub(st.last_deactivate_tick) < 220,
        )
    }) else {
        return;
    };
    if vis {
        hide_popup_from_state();
        return;
    }
    if from_tray_click && too_soon {
        return;
    }
    open_popup_from_state(from_tray_click);
}

unsafe extern "system" fn tray_wnd_proc(hwnd: *mut c_void, msg: u32, w: usize, l: isize) -> isize {
    if msg == WM_DESTROY {
        PostQuitMessage(0);
        return 0;
    }
    if state_is_none() {
        return DefWindowProcW(hwnd, msg, w, l);
    }
    let tb_msg = STATE_TASKBAR_MSG.get();
    if state_is_borrowed() {
        if msg == WM_CLOSE {
            PostMessageW(hwnd, WM_CLOSE, 0, 0);
            return 0;
        }
        if msg == tb_msg && tb_msg != 0 {
            PostMessageW(hwnd, msg, 0, 0);
            return 0;
        }
        match msg {
            WM_SETTINGCHANGE => {
                if is_theme_setting_change(l) {
                    PostMessageW(hwnd, WM_APP_DEFERRED_THEME, 0, 0);
                }
                return 0;
            }
            WM_AUDIO_EVENT
            | WM_AUDIO_VOL_CHANGED
            | WM_SHOW_MIXER
            | WM_HOTKEY
            | WM_COMMAND
            | WM_APP_DEFERRED_THEME
            | WM_APP_DEFERRED_SETTINGS_SAVED
            | WM_APP_DEFERRED_PREVIEW_OSD => {
                PostMessageW(hwnd, msg, w, l);
                return 0;
            }
            WM_TRAY => {
                let ev = (l as u32) & 0xFFFF;
                if ev == WM_LBUTTONUP || ev == WM_RBUTTONUP || ev == WM_CONTEXTMENU || ev == WM_MBUTTONUP {
                    PostMessageW(hwnd, WM_TRAY, w, l);
                }
                return 0;
            }
            WM_TIMER => {
                if w == TIMER_SMOKE_EXIT {
                    PostMessageW(hwnd, WM_CLOSE, 0, 0);
                } else if w == TIMER_AUDIO_COALESCE {
                    SetTimer(hwnd, TIMER_AUDIO_COALESCE, 50, ptr::null_mut());
                } else if w == TIMER_DEBOUNCE_SAVE {
                    SetTimer(hwnd, TIMER_DEBOUNCE_SAVE, 100, ptr::null_mut());
                }
                return 0;
            }
            _ => return DefWindowProcW(hwnd, msg, w, l),
        }
    }
    if msg == tb_msg && tb_msg != 0 {
        let _ = with_state_mut(|st| st.update_tray_icon(true));
        flush_pending_win32_from_state();
        return 0;
    }
    match msg {
        WM_APP_DEFERRED_THEME => {
            apply_theme_change_from_state();
            0
        }
        WM_APP_DEFERRED_SETTINGS_SAVED => {
            let cfg_opt = STATE_DEFERRED_SAVE_CFG.with(|c| c.try_borrow_mut().ok().and_then(|mut g| g.take()));
            if let Some(cfg) = cfg_opt {
                if let Some(failures) = with_state_mut(|st| {
                    st.apply_config(cfg);
                    st.hotkey_failures.clone()
                }) {
                    flush_pending_win32_from_state();
                    settings_ui::update_hotkey_failures_if_open(failures);
                }
            }
            0
        }
        WM_APP_DEFERRED_PREVIEW_OSD => {
            let draft_opt = STATE_DEFERRED_PREVIEW_CFG.with(|c| c.try_borrow_mut().ok().and_then(|mut g| g.take()));
            if let Some(draft) = draft_opt {
                if with_state_mut(|st| st.show_osd_preview(&draft)).is_some() {
                    flush_pending_win32_from_state();
                }
            }
            0
        }
        WM_SETTINGCHANGE => {
            if !is_theme_setting_change(l) {
                return 0;
            }
            apply_theme_change_from_state();
            0
        }
        WM_AUDIO_EVENT => {
            SetTimer(hwnd, TIMER_AUDIO_COALESCE, 35, ptr::null_mut());
            0
        }
        WM_AUDIO_VOL_CHANGED => {
            let _ = with_state_mut(|st| {
                let vol = ((w >> 1) as u32).min(100);
                let muted = (w & 1) != 0;
                let is_self = l != 0;
                let sel_is_def = st.selected_is_default_device();
                let dragging_master = matches!(st.drag, Some((DragTarget::Master, _)));
                if st.agc_state.active {
                    st.agc_muted = muted;
                    if !is_self {
                        st.resync_agc_baseline();
                    }
                }
                let disp_vol = if st.agc_state.active && st.agc_state.boost_applied {
                    (st.agc_state.base_scalar * 100.0).round() as u32
                } else {
                    vol
                };
                st.default_vol = disp_vol;
                st.default_muted = muted;
                if sel_is_def && !dragging_master {
                    st.master_vol = disp_vol;
                    st.master_muted = muted;
                    if IsWindowVisible(st.popup_hwnd) != 0 {
                        InvalidateRect(st.popup_hwnd, ptr::null(), 0);
                    }
                }
                st.update_tray_icon(false);
                if !is_self && st.cfg.osd_react_all {
                    let fallback = if st.cfg.language == AppLang::En {
                        "Audio"
                    } else {
                        "Аудио"
                    };
                    let def_name = st
                        .devices
                        .iter()
                        .find(|d| d.is_default)
                        .map(|d| d.name.as_str())
                        .unwrap_or(fallback);
                    let txt = format_tray_tooltip(def_name, disp_vol, muted, st.cfg.language);
                    st.show_osd(&txt);
                }
            });
            flush_pending_win32_from_state();
            0
        }
        WM_SHOW_MIXER => {
            if let Some(pop_hwnd) = with_state_ref(|st| st.popup_hwnd) {
                if IsWindowVisible(pop_hwnd) != 0 {
                    SetForegroundWindow(pop_hwnd);
                } else {
                    open_popup_from_state(false);
                }
            }
            0
        }
        WM_TRAY => {
            let ev = (l as u32) & 0xFFFF;
            if ev == WM_LBUTTONUP {
                toggle_popup_from_state(true);
            } else if ev == WM_MBUTTONUP {
                let _ = with_state_mut(|st| match audio::toggle_master_mute(None) {
                    Ok(m) => {
                        st.default_muted = m;
                        if st.agc_state.active {
                            st.agc_muted = m;
                        }
                        if st.selected_is_default_device() {
                            st.master_muted = m;
                            if IsWindowVisible(st.popup_hwnd) != 0 {
                                InvalidateRect(st.popup_hwnd, ptr::null(), 0);
                            }
                        }
                        st.update_tray_icon(false);
                        st.show_osd(fmt_mute_state(m, st.cfg.language));
                    }
                    Err(e) => {
                        crate::config::append_log(&format!("[ERROR] tray middle-click mute: 0x{e:08X}"));
                        st.show_osd_force(if st.cfg.language == AppLang::En { "Mute failed" } else { "Ошибка Mute" });
                    }
                });
                flush_pending_win32_from_state();
            } else if ev == WM_RBUTTONUP {
                show_menu_from_state();
            }
            0
        }
        WM_COMMAND => {
            let cmd = w & 0xFFFF;
            if cmd == CMD_SETTINGS || cmd == CMD_HOTKEY_CONFLICTS {
                hide_popup_from_state();
                if let Some((cfg_clone, failures)) = with_state_ref(|st| {
                    (st.cfg.clone(), st.hotkey_failures.clone())
                }) {
                    if cmd == CMD_HOTKEY_CONFLICTS {
                        settings_ui::open_settings_on_tab(cfg_clone, settings_ui::SettingsTab::Hotkeys, failures, on_settings_saved, on_settings_closed, on_preview_osd);
                    } else {
                        settings_ui::open_settings_on_tab(cfg_clone, settings_ui::SettingsTab::General, failures, on_settings_saved, on_settings_closed, on_preview_osd);
                    }
                }
            } else if cmd == CMD_OPEN_MIXER {
                toggle_popup_from_state(false);
            } else if cmd == CMD_EXIT {
                settings_ui::close_settings_if_open();
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            } else {
                let shell_act = with_state_mut(|st| {
                    let dev_ids: Vec<String> = st.devices.iter().map(|d| d.id.clone()).collect();
                    st.handle_menu_cmd(cmd, &dev_ids)
                })
                .flatten();
                flush_pending_win32_from_state();
                if let Some(act) = shell_act {
                    run_shell_action(act);
                }
            }
            0
        }
        WM_HOTKEY => {
            let id = w as i32;
            if id == HK_OPEN_MIXER {
                toggle_popup_from_state(false);
            } else {
                let _ = with_state_mut(|st| st.handle_hotkey(id));
                flush_pending_win32_from_state();
            }
            0
        }
        WM_TIMER => {
            if w == TIMER_SMOKE_EXIT {
                KillTimer(hwnd, TIMER_SMOKE_EXIT);
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            } else if w == TIMER_DEBOUNCE_SAVE {
                let _ = with_state_mut(|st| st.flush_debounced_save());
            } else if w == TIMER_AGC {
                let _ = with_state_mut(|st| st.tick_agc());
                flush_pending_win32_from_state();
            } else if w == TIMER_AUDIO_COALESCE {
                let Some((mask, vis, last_sw_tick, last_sw_id)) = with_state_mut(|st| {
                    if st.drag.is_some() || st.active_edit.is_some() || st.pressed_idx.is_some() {
                        SetTimer(hwnd, TIMER_AUDIO_COALESCE, 150, ptr::null_mut());
                        return None;
                    }
                    KillTimer(hwnd, TIMER_AUDIO_COALESCE);
                    Some((
                        st.pending_audio_events.swap(0, Ordering::AcqRel),
                        IsWindowVisible(st.popup_hwnd) != 0,
                        st.last_self_switch_tick,
                        st.last_self_switch_id.clone(),
                    ))
                })
                .flatten() else {
                    return 0;
                };
                let now_ev = GetTickCount64();
                // Verify actual default endpoint in Windows outside STATE borrow so external switch inside 350 ms is never dropped.
                let skip_self_default = (mask & AUDIO_EV_DEVICES) == 0
                    && (mask & AUDIO_EV_DEFAULT) != 0
                    && now_ev.saturating_sub(last_sw_tick) < 350
                    && eq_opt_dev_id(audio::get_default_playback_device_id().as_deref(), last_sw_id.as_deref());
                let pending_mic_sync = with_state_mut(|st| {
                    let mut mic_sync: Option<(String, String, Vec<crate::config::DeviceMicLink>, AppLang)> = None;
                    let did_dev_refresh = (mask & (AUDIO_EV_DEVICES | AUDIO_EV_DEFAULT) != 0) && !skip_self_default;
                    if did_dev_refresh {
                        if mask & AUDIO_EV_DEFAULT != 0 {
                            if let Some(ref mut watcher) = st.audio_watcher {
                                watcher.rebind_endpoint();
                            }
                            st.selected_dev_id = None;
                        }
                        st.refresh_audio(vis);
                        if mask & AUDIO_EV_DEFAULT != 0 {
                            let def_now = st
                                .devices
                                .iter()
                                .find(|d| d.is_default)
                                .map(|d| (d.id.clone(), d.name.clone()));
                            if let Some((new_id, new_name)) = def_now {
                                let changed = st
                                    .last_synced_output_id
                                    .as_deref()
                                    .map(|prev| !eq_dev_id(prev, &new_id))
                                    .unwrap_or(true);
                                st.last_synced_output_id = Some(new_id.clone());
                                if changed && st.cfg.sync_mic_on_external_switch {
                                    mic_sync = Some((new_id, new_name, st.cfg.device_mics.clone(), st.cfg.language));
                                }
                            }
                        }
                        if mask & AUDIO_EV_DEFAULT != 0 && vis {
                            let bind_id = if st.agc_state.active && !st.agc_state.device_id.is_empty() {
                                Some(st.agc_state.device_id.clone())
                            } else {
                                st.selected_dev_id.clone()
                            };
                            if let Some(ref mut watcher) = st.audio_watcher {
                                watcher.rebind_sessions(bind_id.as_deref());
                            }
                        }
                        if vis {
                            st.resize_popup_for_content();
                            InvalidateRect(st.popup_hwnd, ptr::null(), 0);
                        }
                    }
                    if mask & AUDIO_EV_SESSIONS != 0 && (vis || st.agc_state.active) {
                        if st.agc_state.active {
                            let agc_dev = st.agc_state.device_id.clone();
                            if let Some(ref mut lvl) = st.session_leveler {
                                if eq_dev_id(&lvl.device_id, &agc_dev) {
                                    let _ = lvl.refresh_sessions(&st.cfg);
                                }
                            }
                        }
                        if vis && !did_dev_refresh {
                            let dev_id_snap = st.selected_dev_id.clone();
                            let dev_ref = dev_id_snap.as_deref();
                            if let Ok(new_sess) = audio::list_sessions(dev_ref, &st.cfg) {
                                st.sessions = new_sess;
                                st.apply_session_display_vols();
                                st.drag_cache = DragCache::build(dev_ref);
                                st.resize_popup_for_content();
                                InvalidateRect(st.popup_hwnd, ptr::null(), 0);
                            }
                        }
                    }
                    mic_sync
                })
                .flatten();
                if let Some((new_id, new_name, device_mics, lang)) = pending_mic_sync {
                    let mic_res = audio::sync_linked_mic(&new_id, &device_mics);
                    if matches!(
                        mic_res,
                        audio::MicSyncResult::Switched(_)
                            | audio::MicSyncResult::OfflineOrFailed { .. }
                    ) {
                        let _ = with_state_mut(|st| {
                            st.show_osd(&format_switch_osd(&new_name, &mic_res, lang));
                        });
                    }
                }
            } else if w == TIMER_POPUP_SYNC {
                let _ = with_state_mut(|st| {
                    if IsWindowVisible(st.popup_hwnd) == 0 {
                        KillTimer(hwnd, TIMER_POPUP_SYNC);
                    } else if st.drag.is_none() && st.active_edit.is_none() && st.pressed_idx.is_none() {
                        let dev_id_snap = st.selected_dev_id.clone();
                        let dev_ref = dev_id_snap.as_deref();
                        let def_id = st.devices.iter().find(|d| d.is_default).map(|d| d.id.clone());
                        let sel_is_def = eq_opt_dev_id(dev_ref, def_id.as_deref()) || def_id.is_none();
                        let new_sess = audio::list_sessions(dev_ref, &st.cfg).ok();
                        let new_master = audio::get_master_volume_mute(dev_ref).ok();
                        let mut changed = false;
                        let mut sess_struct_changed = false;
                        if let Some(mut ns) = new_sess {
                            if let Some(ref mut lvl) = st.session_leveler {
                                if eq_opt_dev_id(dev_ref, Some(lvl.device_id.as_str())) {
                                    lvl.sync_live_user_vols();
                                    for s in &mut ns {
                                        if let Some(v) = lvl.user_volume_pct(&s.key) {
                                            s.volume = v;
                                        }
                                    }
                                }
                            }
                            if ns != st.sessions {
                                if ns.len() != st.sessions.len()
                                    || ns.iter().zip(st.sessions.iter()).any(|(a, b)| a.key != b.key)
                                {
                                    sess_struct_changed = true;
                                }
                                st.sessions = ns;
                                changed = true;
                            }
                        }
                        if let Some((nv, nm)) = new_master {
                            let on_boosted_agc = st.agc_state.active
                                && st.agc_state.boost_applied
                                && eq_opt_dev_id(dev_ref, Some(st.agc_state.device_id.as_str()));
                            if nm != st.master_muted {
                                st.master_muted = nm;
                                if sel_is_def {
                                    st.default_muted = nm;
                                    if st.agc_state.active {
                                        st.agc_muted = nm;
                                    }
                                }
                                st.update_tray_icon(false);
                                changed = true;
                            }
                            if !on_boosted_agc && nv != st.master_vol {
                                st.master_vol = nv;
                                if sel_is_def {
                                    st.default_vol = nv;
                                }
                                st.update_tray_icon(false);
                                changed = true;
                            }
                        }
                        if sess_struct_changed {
                            if let Some(ref mut lvl) = st.session_leveler {
                                if eq_opt_dev_id(dev_ref, Some(lvl.device_id.as_str())) {
                                    let _ = lvl.refresh_sessions(&st.cfg);
                                }
                            }
                            st.drag_cache = DragCache::build(dev_ref);
                            st.resize_popup_for_content();
                        }
                        if changed {
                            InvalidateRect(st.popup_hwnd, ptr::null(), 0);
                        }
                    }
                });
            }
            flush_pending_win32_from_state();
            0
        }
        WM_CLOSE => {
            KillTimer(hwnd, TIMER_AUDIO_COALESCE);
            KillTimer(hwnd, TIMER_POPUP_SYNC);
            settings_ui::close_settings_if_open();
            let Some((popup_hwnd, osd_hwnd)) = with_state_mut(|st| {
                st.pending_win32 = PendingWin32Ops::default();
                st.commit_edit();
                st.flush_debounced_save();
                st.disable_agc(true, true);
                if let Some(ref mut watcher) = st.audio_watcher {
                    watcher.stop();
                }
                st.audio_watcher = None;
                if !SMOKE_MODE.load(Ordering::Acquire) {
                    st.unregister_hotkeys();
                }
                let pop = st.popup_hwnd;
                let osd = st.osd_hwnd;
                st.popup_hwnd = ptr::null_mut();
                st.osd_hwnd = ptr::null_mut();
                (pop, osd)
            }) else {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
                return 0;
            };
            if !SMOKE_MODE.load(Ordering::Acquire) {
                let nid = NotifyIconDataW::new(hwnd, 1, 0, 0, ptr::null_mut(), [0; 128]);
                Shell_NotifyIconW(NIM_DELETE, &nid);
            }
            if !popup_hwnd.is_null() {
                DestroyWindow(popup_hwnd);
            }
            if !osd_hwnd.is_null() {
                DestroyWindow(osd_hwnd);
            }
            DestroyWindow(hwnd);
            0
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

unsafe extern "system" fn popup_wnd_proc(hwnd: *mut c_void, msg: u32, w: usize, l: isize) -> isize {
    if msg == WM_ERASEBKGND {
        return 1;
    }
    if state_is_none() {
        return DefWindowProcW(hwnd, msg, w, l);
    }
    if state_is_borrowed() {
        match msg {
            WM_PAINT => {
                let mut ps: PaintStruct = std::mem::zeroed();
                BeginPaint(hwnd, &mut ps);
                EndPaint(hwnd, &ps);
                PostMessageW(hwnd, WM_APP_DEFERRED_REPAINT, 0, 0);
                return 0;
            }
            WM_CLOSE => {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
                return 0;
            }
            WM_ACTIVATE => {
                if (w & 0xFFFF) == 0 {
                    PostMessageW(hwnd, WM_APP_DEFERRED_DEACTIVATE, 0, 0);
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
            WM_DPICHANGED => {
                if l != 0 {
                    if STATE_SUPPRESS_DPI.get() {
                        InvalidateRect(hwnd, ptr::null(), 0);
                    } else {
                        STATE_DEFERRED_POPUP_DPI.set(Some(*(l as *const Rect)));
                        PostMessageW(hwnd, WM_APP_DEFERRED_DPI, 0, 0);
                    }
                }
                return 0;
            }
            _ => return DefWindowProcW(hwnd, msg, w, l),
        }
    }
    match msg {
        WM_APP_DEFERRED_REPAINT => {
            InvalidateRect(hwnd, ptr::null(), 0);
            0
        }
        WM_APP_DEFERRED_DEACTIVATE => {
            if IsWindowVisible(hwnd) != 0 && GetForegroundWindow() != hwnd {
                let _ = with_state_mut(|st| st.last_deactivate_tick = GetTickCount64());
                hide_popup_from_state();
            }
            0
        }
        WM_APP_DEFERRED_DPI => {
            if let Some(nr) = STATE_DEFERRED_POPUP_DPI.take() {
                if STATE_SUPPRESS_DPI.get() {
                    InvalidateRect(hwnd, ptr::null(), 0);
                } else if let Some((x, y, pw, ph)) = with_state_ref(|st| {
                    let (wa, h_mon) = monitor_work_area_and_handle_for_point(Point {
                        x: nr.left,
                        y: nr.top,
                    })
                    .unwrap_or_else(|| monitor_work_area_and_handle(st.cfg.selected_screen_index));
                    let (pw, ph) = st.popup_layout_dims_for_monitor(wa, h_mon);
                    let px = nr.left.clamp(wa.left, (wa.right - pw).max(wa.left));
                    let py = nr.top.clamp(wa.top, (wa.bottom - ph).max(wa.top));
                    (px, py, pw, ph)
                }) {
                    SetWindowPos(
                        hwnd,
                        ptr::null_mut(),
                        x,
                        y,
                        pw,
                        ph,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
            }
            0
        }
        WM_PAINT => {
            warm_popup_icons_outside_borrow(hwnd);
            let _ = with_state_mut(|st| st.draw_popup());
            0
        }
        WM_CLOSE => {
            hide_popup_from_state();
            0
        }
        WM_DPICHANGED => {
            if l != 0 {
                if STATE_SUPPRESS_DPI.get() {
                    InvalidateRect(hwnd, ptr::null(), 0);
                } else {
                    let nr = &*(l as *const Rect);
                    if let Some((x, y, pw, ph)) = with_state_ref(|st| {
                        let (wa, h_mon) = monitor_work_area_and_handle_for_point(Point {
                            x: nr.left,
                            y: nr.top,
                        })
                        .unwrap_or_else(|| monitor_work_area_and_handle(st.cfg.selected_screen_index));
                        let (pw, ph) = st.popup_layout_dims_for_monitor(wa, h_mon);
                        let px = nr.left.clamp(wa.left, (wa.right - pw).max(wa.left));
                        let py = nr.top.clamp(wa.top, (wa.bottom - ph).max(wa.top));
                        (px, py, pw, ph)
                    }) {
                        SetWindowPos(
                            hwnd,
                            ptr::null_mut(),
                            x,
                            y,
                            pw,
                            ph,
                            SWP_NOZORDER | SWP_NOACTIVATE,
                        );
                        InvalidateRect(hwnd, ptr::null(), 0);
                    }
                }
            }
            0
        }
        WM_ACTIVATE => {
            if (w & 0xFFFF) == 0 && IsWindowVisible(hwnd) != 0 {
                let _ = with_state_mut(|st| st.last_deactivate_tick = GetTickCount64());
                hide_popup_from_state();
            }
            0
        }
        WM_CAPTURECHANGED => {
            let _ = with_state_mut(|st| {
                match st.drag {
                    Some((DragTarget::WindowMove(_, _), _)) => {
                        if st.cfg.remember_last_position {
                            if let Err(e) = save_config(&ini_path_next_to_exe(), &st.cfg) {
                                crate::config::append_log(&format!("[ERROR] save_config on capture changed: {e}"));
                            }
                        }
                    }
                    Some((DragTarget::WindowResize { .. }, _)) => {
                        if let Err(e) = save_config(&ini_path_next_to_exe(), &st.cfg) {
                            crate::config::append_log(&format!("[ERROR] save_config on resize capture changed: {e}"));
                        }
                    }
                    Some((DragTarget::AgcTarget, _)) => {
                        if let Err(e) = save_config(&ini_path_next_to_exe(), &st.cfg) {
                            crate::config::append_log(&format!("[ERROR] save_config agc target capture: {e}"));
                        }
                    }
                    Some((DragTarget::Master, _)) => {
                        st.resync_agc_baseline();
                        st.update_tray_icon(false);
                    }
                    Some((DragTarget::Scrub { ref target, moved: true, .. }, _)) => match target {
                        EditTarget::AgcTargetDb
                        | EditTarget::AgcAttackMs
                        | EditTarget::AgcReleaseMs
                        | EditTarget::AgcMaxBoostDb => {
                            if let Err(e) = save_config(&ini_path_next_to_exe(), &st.cfg) {
                                crate::config::append_log(&format!("[ERROR] save_config scrub capture: {e}"));
                            }
                        }
                        EditTarget::MasterVol => {
                            st.resync_agc_baseline();
                            st.update_tray_icon(false);
                        }
                        EditTarget::SessionVol(_) => {}
                    },
                    _ => {}
                }
                st.drag = None;
                st.pressed_idx = None;
            });
            flush_pending_win32_from_state();
            InvalidateRect(hwnd, ptr::null(), 0);
            0
        }
        WM_SETCURSOR => {
            if (l as u32 & 0xFFFF) == HTCLIENT {
                let mut pt = Point::default();
                GetCursorPos(&mut pt);
                ScreenToClient(hwnd, &mut pt);
                let mut cr = Rect::default();
                GetClientRect(hwnd, &mut cr);
                let cid_opt = with_state_ref(|st| {
                    let s = st.dpi_scale(hwnd);
                    let border = ((6.0 * s).round() as i32).max(6);
                    let edge = detect_resize_edge(pt.x, pt.y, cr.right - cr.left, cr.bottom - cr.top, border);
                    if edge != 0 {
                        match edge {
                            e if e == (RESIZE_LEFT | RESIZE_TOP) || e == (RESIZE_RIGHT | RESIZE_BOTTOM) => IDC_SIZENWSE,
                            e if e == (RESIZE_RIGHT | RESIZE_TOP) || e == (RESIZE_LEFT | RESIZE_BOTTOM) => IDC_SIZENESW,
                            e if (e & (RESIZE_LEFT | RESIZE_RIGHT)) != 0 => IDC_SIZEWE,
                            _ => IDC_SIZENS,
                        }
                    } else if matches!(st.drag, Some((DragTarget::Scrub { .. }, _))) {
                        IDC_SIZEWE
                    } else if let Some(hit) = st.hits.iter().find(|h| in_rect(h.rc, pt.x, pt.y)) {
                        let is_editing_this = st.active_edit.as_ref().map(|e| match (&e.target, &hit.kind) {
                            (EditTarget::MasterVol, HitKind::MasterVolInput) => true,
                            (EditTarget::SessionVol(a), HitKind::SessionVolInput(b)) => a == b,
                            (EditTarget::AgcTargetDb, HitKind::AgcTargetInput) => true,
                            (EditTarget::AgcAttackMs, HitKind::AgcAttackInput) => true,
                            (EditTarget::AgcReleaseMs, HitKind::AgcReleaseInput) => true,
                            (EditTarget::AgcMaxBoostDb, HitKind::AgcBoostInput) => true,
                            _ => false,
                        }).unwrap_or(false);
                        match hit.kind {
                            HitKind::HeaderDrag => IDC_SIZEALL,
                            HitKind::AgcTargetInput
                            | HitKind::AgcAttackInput
                            | HitKind::AgcReleaseInput
                            | HitKind::AgcBoostInput
                            | HitKind::MasterVolInput
                            | HitKind::SessionVolInput(_) => {
                                if is_editing_this { IDC_IBEAM } else { IDC_SIZEWE }
                            }
                            HitKind::HeaderAgc
                            | HitKind::HotkeyWarning
                            | HitKind::OpenSoundCpl
                            | HitKind::OpenDevicesTab
                            | HitKind::AgcPreset(_)
                            | HitKind::AgcTargetSlider
                            | HitKind::HeaderSettings
                            | HitKind::DevicePill(_)
                            | HitKind::MasterMute
                            | HitKind::MasterSlider
                            | HitKind::SessionMute(_)
                            | HitKind::SessionSlider(_)
                            | HitKind::SessionScroll { .. } => IDC_HAND,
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
        WM_KEYDOWN => {
            let mut should_hide = false;
            let mut need_flush = false;
            let _ = with_state_mut(|st| {
                if let Some(ref mut ed) = st.active_edit {
                    let ctrl = GetKeyState(VK_CONTROL) < 0;
                    if w == VK_ESCAPE {
                        st.active_edit = None;
                        InvalidateRect(hwnd, ptr::null(), 0);
                    } else if w == VK_RETURN {
                        st.commit_edit();
                        need_flush = true;
                    } else if w == VK_A && ctrl {
                        ed.select_all = true;
                        InvalidateRect(hwnd, ptr::null(), 0);
                    } else if w == VK_C && ctrl {
                        let txt = ed.text.clone();
                        clipboard_write_text(hwnd, &txt);
                    } else if w == VK_X && ctrl {
                        if ed.select_all {
                            let txt = ed.text.clone();
                            clipboard_write_text(hwnd, &txt);
                            ed.text.clear();
                            ed.cursor = 0;
                            ed.select_all = false;
                            InvalidateRect(hwnd, ptr::null(), 0);
                        }
                    } else if w == VK_V && ctrl {
                        if let Some(clip) = clipboard_read_text(hwnd) {
                            let allow_minus = matches!(ed.target, EditTarget::AgcTargetDb);
                            ed.insert_str(&clip, allow_minus);
                            InvalidateRect(hwnd, ptr::null(), 0);
                        }
                    } else if w == VK_BACK {
                        ed.backspace();
                        InvalidateRect(hwnd, ptr::null(), 0);
                    } else if w == VK_DELETE {
                        ed.delete_fwd();
                        InvalidateRect(hwnd, ptr::null(), 0);
                    } else if w == VK_LEFT {
                        if ed.select_all {
                            ed.cursor = 0;
                            ed.select_all = false;
                        } else {
                            ed.cursor = ed.cursor.saturating_sub(1);
                        }
                        InvalidateRect(hwnd, ptr::null(), 0);
                    } else if w == VK_RIGHT {
                        if ed.select_all {
                            ed.cursor = ed.char_len();
                            ed.select_all = false;
                        } else {
                            ed.cursor = (ed.cursor + 1).min(ed.char_len());
                        }
                        InvalidateRect(hwnd, ptr::null(), 0);
                    } else if w == VK_HOME {
                        ed.cursor = 0;
                        ed.select_all = false;
                        InvalidateRect(hwnd, ptr::null(), 0);
                    } else if w == VK_END {
                        ed.cursor = ed.char_len();
                        ed.select_all = false;
                        InvalidateRect(hwnd, ptr::null(), 0);
                    }
                } else if w == VK_ESCAPE {
                    should_hide = true;
                }
            });
            if need_flush {
                flush_pending_win32_from_state();
            }
            if should_hide {
                hide_popup_from_state();
            }
            0
        }
        WM_CHAR => {
            let _ = with_state_mut(|st| {
                if let Some(ref mut ed) = st.active_edit {
                    let allow_minus = matches!(ed.target, EditTarget::AgcTargetDb);
                    if let Some(ch) = char::from_u32(w as u32) {
                        if ch.is_ascii_digit() || (allow_minus && ch == '-') {
                            let mut buf = [0u8; 4];
                            let s = ch.encode_utf8(&mut buf);
                            ed.insert_str(s, allow_minus);
                            InvalidateRect(hwnd, ptr::null(), 0);
                        }
                    }
                }
            });
            0
        }
        WM_LBUTTONDOWN => {
            let x = (l as u32 & 0xFFFF) as i16 as i32;
            let y = ((l as u32 >> 16) & 0xFFFF) as i16 as i32;
            let mut need_capture = false;
            let _ = with_state_mut(|st| {
                let mut cr = Rect::default();
                GetClientRect(hwnd, &mut cr);
                let s = st.dpi_scale(hwnd);
                let border = ((6.0 * s).round() as i32).max(6);
                let edge = detect_resize_edge(x, y, cr.right - cr.left, cr.bottom - cr.top, border);
                if edge != 0 {
                    if st.active_edit.is_some() {
                        st.commit_edit();
                    }
                    let mut wr = Rect::default();
                    GetWindowRect(hwnd, &mut wr);
                    let mut pt = Point::default();
                    GetCursorPos(&mut pt);
                    st.drag = Some((
                        DragTarget::WindowResize {
                            edge,
                            start_cursor: pt,
                            start_rect: wr,
                        },
                        wr,
                    ));
                    need_capture = true;
                } else {
                    let hit_idx = st.hits.iter().position(|hit| in_rect(hit.rc, x, y));
                    if let Some(i) = hit_idx {
                        let hit_kind = st.hits[i].kind.clone();
                        let clicking_same_edit = st.active_edit.as_ref().map(|e| match (&e.target, &hit_kind) {
                            (EditTarget::MasterVol, HitKind::MasterVolInput) => true,
                            (EditTarget::SessionVol(a), HitKind::SessionVolInput(b)) => a == b,
                            (EditTarget::AgcTargetDb, HitKind::AgcTargetInput) => true,
                            (EditTarget::AgcAttackMs, HitKind::AgcAttackInput) => true,
                            (EditTarget::AgcReleaseMs, HitKind::AgcReleaseInput) => true,
                            (EditTarget::AgcMaxBoostDb, HitKind::AgcBoostInput) => true,
                            _ => false,
                        }).unwrap_or(false);
                        if st.active_edit.is_some() && !clicking_same_edit {
                            st.commit_edit();
                        }
                        st.pressed_idx = Some(i);
                        InvalidateRect(hwnd, ptr::null(), 0);
                        if clicking_same_edit {
                            if let Some(ref mut ed) = st.active_edit {
                                ed.select_all = false;
                                ed.cursor = ed.char_len();
                            }
                        } else {
                            match hit_kind {
                                HitKind::MasterVolInput
                                | HitKind::SessionVolInput(_)
                                | HitKind::AgcTargetInput
                                | HitKind::AgcAttackInput
                                | HitKind::AgcReleaseInput
                                | HitKind::AgcBoostInput => {
                                    let target = match hit_kind {
                                        HitKind::MasterVolInput => EditTarget::MasterVol,
                                        HitKind::SessionVolInput(k) => EditTarget::SessionVol(k),
                                        HitKind::AgcTargetInput => EditTarget::AgcTargetDb,
                                        HitKind::AgcAttackInput => EditTarget::AgcAttackMs,
                                        HitKind::AgcReleaseInput => EditTarget::AgcReleaseMs,
                                        HitKind::AgcBoostInput => EditTarget::AgcMaxBoostDb,
                                        _ => unreachable!(),
                                    };
                                    let mut pt = Point::default();
                                    GetCursorPos(&mut pt);
                                    let trc = st.hits[i].rc;
                                    st.drag = Some((
                                        DragTarget::Scrub {
                                            target,
                                            start_x: pt.x,
                                            last_x: pt.x,
                                            accum: 0.0,
                                            moved: false,
                                        },
                                        trc,
                                    ));
                                    need_capture = true;
                                }
                                HitKind::AgcTargetSlider => {
                                    let trc = st.hits[i].rc;
                                    st.drag = Some((DragTarget::AgcTarget, trc));
                                    need_capture = true;
                                    st.apply_drag_at(x, y);
                                }
                                HitKind::HeaderDrag => {
                                    let mut wr = Rect::default();
                                    GetWindowRect(hwnd, &mut wr);
                                    let mut pt = Point::default();
                                    GetCursorPos(&mut pt);
                                    st.drag = Some((DragTarget::WindowMove(pt.x - wr.left, pt.y - wr.top), wr));
                                    need_capture = true;
                                }
                                HitKind::MasterSlider => {
                                    let trc = st.hits[i].rc;
                                    st.drag = Some((DragTarget::Master, trc));
                                    need_capture = true;
                                    st.apply_drag_at(x, y);
                                }
                                HitKind::SessionSlider(key) => {
                                    let trc = st.hits[i].rc;
                                    st.drag = Some((DragTarget::Session(key), trc));
                                    need_capture = true;
                                    st.apply_drag_at(x, y);
                                }
                                HitKind::SessionScroll { track_top, track_h, thumb_h, max_scroll } => {
                                    let trc = st.hits[i].rc;
                                    st.drag = Some((
                                        DragTarget::SessionScroll { track_top, track_h, thumb_h, max_scroll },
                                        trc,
                                    ));
                                    need_capture = true;
                                    st.apply_drag_at(x, y);
                                }
                                // Discrete buttons fire on WM_LBUTTONUP inside the same HitRect.
                                HitKind::HeaderAgc
                                | HitKind::HotkeyWarning
                                | HitKind::OpenSoundCpl
                                | HitKind::OpenDevicesTab
                                | HitKind::AgcPreset(_)
                                | HitKind::HeaderSettings
                                | HitKind::DevicePill(_)
                                | HitKind::MasterMute
                                | HitKind::SessionMute(_) => {}
                            }
                        }
                    } else if st.active_edit.is_some() {
                        st.commit_edit();
                    }
                }
            });
            if need_capture {
                SetCapture(hwnd);
            }
            flush_pending_win32_from_state();
            0
        }
        WM_MOUSEMOVE => {
            let _ = with_state_mut(|st| {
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
                if st.drag.is_some() {
                    st.apply_drag_at(x, y);
                } else {
                    let nh = st.hits.iter().position(|hit| in_rect(hit.rc, x, y));
                    if nh != st.hover_idx {
                        st.hover_idx = nh;
                        InvalidateRect(hwnd, ptr::null(), 0);
                    }
                }
            });
            flush_pending_win32_from_state();
            0
        }
        WM_MOUSELEAVE => {
            let _ = with_state_mut(|st| {
                st.tracking_mouse = false;
                let mut changed = false;
                if st.hover_idx.is_some() {
                    st.hover_idx = None;
                    changed = true;
                }
                if st.drag.is_none() && st.pressed_idx.is_some() {
                    st.pressed_idx = None;
                    changed = true;
                }
                if changed {
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
            });
            0
        }
        WM_LBUTTONUP => {
            let x = (l as u32 & 0xFFFF) as i16 as i32;
            let y = ((l as u32 >> 16) & 0xFFFF) as i16 as i32;
            let mut open_settings_tab: Option<(AppConfig, settings_ui::SettingsTab, Vec<String>)> = None;
            let mut open_sound_cpl = false;
            let mut pending_pill_switch: Option<(String, bool, Vec<crate::config::DeviceMicLink>, AppLang, String)> = None;
            let need_release = with_state_mut(|st| {
                let was_dragging = st.drag.is_some();
                match st.drag {
                    Some((DragTarget::WindowMove(_, _), _)) => {
                        if st.cfg.remember_last_position {
                            if let Err(e) = save_config(&ini_path_next_to_exe(), &st.cfg) {
                                crate::config::append_log(&format!("[ERROR] save_config on drag end: {e}"));
                            }
                        }
                    }
                    Some((DragTarget::WindowResize { .. }, _)) => {
                        if let Err(e) = save_config(&ini_path_next_to_exe(), &st.cfg) {
                            crate::config::append_log(&format!("[ERROR] save_config on resize end: {e}"));
                        }
                    }
                    Some((DragTarget::AgcTarget, _)) => {
                        if let Err(e) = save_config(&ini_path_next_to_exe(), &st.cfg) {
                            crate::config::append_log(&format!("[ERROR] save_config agc target drag end: {e}"));
                        }
                    }
                    Some((DragTarget::Master, _)) => {
                        st.resync_agc_baseline();
                        st.update_tray_icon(false);
                    }
                    Some((DragTarget::Scrub { ref target, moved, .. }, _)) => {
                        if !moved {
                            let t_click = target.clone();
                            st.drag = None;
                            st.pressed_idx = None;
                            st.start_edit(t_click);
                        } else {
                            match target {
                                EditTarget::AgcTargetDb
                                | EditTarget::AgcAttackMs
                                | EditTarget::AgcReleaseMs
                                | EditTarget::AgcMaxBoostDb => {
                                    if let Err(e) = save_config(&ini_path_next_to_exe(), &st.cfg) {
                                        crate::config::append_log(&format!("[ERROR] save_config scrub end: {e}"));
                                    }
                                }
                                EditTarget::MasterVol => {
                                    st.resync_agc_baseline();
                                    st.update_tray_icon(false);
                                }
                                EditTarget::SessionVol(_) => {}
                            }
                        }
                    }
                    _ => {}
                }
                let pressed_hit = if !was_dragging {
                    st.pressed_idx.and_then(|pi| st.hits.get(pi)).and_then(|h| {
                        if in_rect(h.rc, x, y) {
                            Some(h.kind.clone())
                        } else {
                            None
                        }
                    })
                } else {
                    None
                };
                st.drag = None;
                st.pressed_idx = None;
                if let Some(kind) = pressed_hit {
                    match kind {
                        HitKind::HeaderAgc => {
                            st.toggle_agc();
                        }
                        HitKind::HeaderSettings => {
                            open_settings_tab = Some((st.cfg.clone(), settings_ui::SettingsTab::General, st.hotkey_failures.clone()));
                        }
                        HitKind::HotkeyWarning => {
                            open_settings_tab = Some((st.cfg.clone(), settings_ui::SettingsTab::Hotkeys, st.hotkey_failures.clone()));
                        }
                        HitKind::OpenDevicesTab => {
                            open_settings_tab = Some((st.cfg.clone(), settings_ui::SettingsTab::DevicesAndLimits, st.hotkey_failures.clone()));
                        }
                        HitKind::OpenSoundCpl => {
                            open_sound_cpl = true;
                        }
                        HitKind::AgcPreset(idx) => {
                            if let Some(preset) = AgcPreset::from_index(idx) {
                                preset.apply_to(&mut st.cfg);
                                if let Err(e) = save_config(&ini_path_next_to_exe(), &st.cfg) {
                                    crate::config::append_log(&format!("[ERROR] save_config agc preset: {e}"));
                                }
                            }
                        }
                        HitKind::DevicePill(id) => {
                            let dname = st
                                .devices
                                .iter()
                                .find(|d| eq_dev_id(&d.id, &id))
                                .map(|d| d.name.clone())
                                .unwrap_or_else(|| id.clone());
                            pending_pill_switch = Some((
                                id,
                                st.cfg.auto_switch_on_device_select,
                                st.cfg.device_mics.clone(),
                                st.cfg.language,
                                dname,
                            ));
                        }
                        HitKind::MasterMute => {
                            let dev_snap = st.selected_dev_id.clone();
                            let def_id = st.devices.iter().find(|d| d.is_default).map(|d| d.id.clone());
                            match audio::toggle_master_mute(dev_snap.as_deref()) {
                                Ok(m) => {
                                    st.master_muted = m;
                                    if eq_opt_dev_id(dev_snap.as_deref(), def_id.as_deref()) || def_id.is_none() {
                                        st.default_muted = m;
                                        if st.agc_state.active {
                                            st.agc_muted = m;
                                        }
                                    }
                                    st.update_tray_icon(false);
                                }
                                Err(e) => {
                                    crate::config::append_log(&format!("[ERROR] popup toggle_master_mute: 0x{e:08X}"));
                                    st.show_osd_force(if st.cfg.language == AppLang::En { "Mute failed" } else { "Ошибка Mute" });
                                }
                            }
                        }
                        HitKind::SessionMute(key) => {
                            match audio::toggle_session_mute(st.selected_dev_id.as_deref(), &key) {
                                Ok(m) => {
                                    if let Some(s) = st.sessions.iter_mut().find(|s| s.key == key) {
                                        s.muted = m;
                                    }
                                }
                                Err(e) => {
                                    crate::config::append_log(&format!("[ERROR] popup toggle_session_mute({key}): 0x{e:08X}"));
                                }
                            }
                        }
                        _ => {}
                    }
                }
                InvalidateRect(hwnd, ptr::null(), 0);
                was_dragging
            })
            .unwrap_or(false);
            // Invoke switch_output_and_linked_mic outside STATE borrow to prevent STA reentrant aliasing UB.
            if let Some((id, auto_switch, device_mics, lang, dname)) = pending_pill_switch {
                let sw_res = if auto_switch {
                    Some(audio::switch_output_and_linked_mic(&id, &device_mics))
                } else {
                    None
                };
                let _ = with_state_mut(|st| {
                    let mut switch_err = false;
                    let mut mic_osd: Option<String> = None;
                    match sw_res {
                        Some(Ok(mic_res)) => {
                            st.last_self_switch_tick = GetTickCount64();
                            st.last_self_switch_id = Some(id.clone());
                            st.last_synced_output_id = Some(id.clone());
                            st.selected_dev_id = Some(id.clone());
                            if matches!(
                                mic_res,
                                audio::MicSyncResult::Switched(_)
                                    | audio::MicSyncResult::OfflineOrFailed { .. }
                            ) {
                                mic_osd = Some(format_switch_osd(&dname, &mic_res, lang));
                            }
                            if let Some(ref mut watcher) = st.audio_watcher {
                                watcher.rebind_endpoint();
                                let bind_id = if st.agc_state.active {
                                    st.agc_state.device_id.as_str()
                                } else {
                                    id.as_str()
                                };
                                watcher.rebind_sessions(Some(bind_id));
                            }
                        }
                        Some(Err(e)) => {
                            crate::config::append_log(&format!("[ERROR] popup set_default_device {id}: 0x{e:08X}"));
                            switch_err = true;
                        }
                        None => {
                            st.selected_dev_id = Some(id.clone());
                            if let Some(ref mut watcher) = st.audio_watcher {
                                let bind_id = if st.agc_state.active {
                                    st.agc_state.device_id.as_str()
                                } else {
                                    id.as_str()
                                };
                                watcher.rebind_sessions(Some(bind_id));
                            }
                        }
                    }
                    st.refresh_audio(true);
                    st.resize_popup_for_content();
                    if switch_err {
                        st.show_osd_force(if lang == AppLang::En { "Failed to switch device" } else { "Не удалось переключить устройство" });
                    } else if let Some(txt) = mic_osd {
                        st.show_osd(&txt);
                    }
                    InvalidateRect(hwnd, ptr::null(), 0);
                });
            }
            flush_pending_win32_from_state();
            if let Some((cfg_clone, tab, failures)) = open_settings_tab {
                hide_popup_from_state();
                settings_ui::open_settings_on_tab(cfg_clone, tab, failures, on_settings_saved, on_settings_closed, on_preview_osd);
            } else if open_sound_cpl {
                run_shell_action(MenuShellAction::SoundCpl);
            } else if need_release {
                ReleaseCapture();
            }
            0
        }
        WM_RBUTTONUP => {
            let x = (l as u32 & 0xFFFF) as i16 as i32;
            let y = ((l as u32 >> 16) & 0xFFFF) as i16 as i32;
            let need_repaint = with_state_mut(|st| {
                let Some(hit_kind) = st.hits.iter().find(|h| in_rect(h.rc, x, y)).map(|h| h.kind.clone()) else {
                    if st.active_edit.is_some() {
                        st.commit_edit();
                        return true;
                    }
                    return false;
                };
                let same_edit = st.active_edit.as_ref().map(|e| match (&e.target, &hit_kind) {
                    (EditTarget::MasterVol, HitKind::MasterVolInput) => true,
                    (EditTarget::SessionVol(a), HitKind::SessionVolInput(b)) => a == b,
                    (EditTarget::AgcTargetDb, HitKind::AgcTargetInput) => true,
                    (EditTarget::AgcAttackMs, HitKind::AgcAttackInput) => true,
                    (EditTarget::AgcReleaseMs, HitKind::AgcReleaseInput) => true,
                    (EditTarget::AgcMaxBoostDb, HitKind::AgcBoostInput) => true,
                    _ => false,
                }).unwrap_or(false);
                let mut repaint = false;
                if same_edit {
                    st.active_edit = None;
                    repaint = true;
                } else if st.active_edit.is_some() {
                    st.commit_edit();
                    repaint = true;
                }
                let save_if = |cfg: &AppConfig, changed: bool, tag: &str| {
                    if changed {
                        if let Err(e) = save_config(&ini_path_next_to_exe(), cfg) {
                            crate::config::append_log(&format!("[ERROR] save_config rmb reset {tag}: {e}"));
                        }
                    }
                };
                match hit_kind {
                    HitKind::AgcTargetInput | HitKind::AgcTargetSlider => {
                        let ch = reset_popup_cfg_field(&mut st.cfg, &EditTarget::AgcTargetDb);
                        save_if(&st.cfg, ch, "target_db");
                        repaint |= ch;
                    }
                    HitKind::AgcAttackInput => {
                        let ch = reset_popup_cfg_field(&mut st.cfg, &EditTarget::AgcAttackMs);
                        save_if(&st.cfg, ch, "attack_ms");
                        repaint |= ch;
                    }
                    HitKind::AgcReleaseInput => {
                        let ch = reset_popup_cfg_field(&mut st.cfg, &EditTarget::AgcReleaseMs);
                        save_if(&st.cfg, ch, "release_ms");
                        repaint |= ch;
                    }
                    HitKind::AgcBoostInput => {
                        let ch = reset_popup_cfg_field(&mut st.cfg, &EditTarget::AgcMaxBoostDb);
                        save_if(&st.cfg, ch, "max_boost_db");
                        repaint |= ch;
                    }
                    HitKind::AgcPreset(_) => {
                        let ch = reset_agc_preset_to_default(&mut st.cfg);
                        save_if(&st.cfg, ch, "preset");
                        repaint |= ch;
                    }
                    HitKind::SessionVolInput(key) | HitKind::SessionSlider(key) => {
                        let vol = crate::config::clamp_volume_with_limit(100, &st.cfg);
                        st.apply_session_vol_user(&key, vol);
                        repaint = true;
                    }
                    // Master volume intentionally unchanged on RMB reset to avoid sudden 100% blasts.
                    HitKind::MasterVolInput | HitKind::MasterSlider => {}
                    _ => {}
                }
                repaint
            })
            .unwrap_or(false);
            flush_pending_win32_from_state();
            if need_repaint {
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            0
        }
        WM_MOUSEWHEEL => {
            let scrolled = with_state_mut(|st| {
                if st.active_edit.is_some() {
                    st.commit_edit();
                }
                let delta = ((w >> 16) & 0xFFFF) as i16 as i32;
                let mut pt = Point {
                    x: (l as u32 & 0xFFFF) as i16 as i32,
                    y: ((l as u32 >> 16) & 0xFFFF) as i16 as i32,
                };
                ScreenToClient(hwnd, &mut pt);
                let mut handled = false;
                let mut hit_kind_found: Option<HitKind> = None;
                for hit in &st.hits {
                    if in_rect(hit.rc, pt.x, pt.y) {
                        match &hit.kind {
                            HitKind::AgcTargetSlider
                            | HitKind::AgcTargetInput
                            | HitKind::AgcAttackInput
                            | HitKind::AgcReleaseInput
                            | HitKind::AgcBoostInput
                            | HitKind::MasterSlider
                            | HitKind::MasterVolInput
                            | HitKind::SessionSlider(_)
                            | HitKind::SessionVolInput(_) => {
                                hit_kind_found = Some(hit.kind.clone());
                                break;
                            }
                            _ => {}
                        }
                    }
                }
                if let Some(hk) = hit_kind_found {
                    let notches = (delta.abs() / 120).max(1);
                    let dir = if delta > 0 { 1 } else { -1 };
                    let fine = GetKeyState(VK_SHIFT) < 0;
                    let fast = GetKeyState(VK_CONTROL) < 0;
                    match hk {
                        HitKind::AgcTargetSlider | HitKind::AgcTargetInput => {
                            let d = dir * notches * if fast { 3 } else { 1 };
                            st.cfg.agc_target_db = (st.cfg.agc_target_db + d).clamp(MIN_AGC_DB, MAX_AGC_DB);
                            st.schedule_debounced_save();
                            handled = true;
                        }
                        HitKind::AgcAttackInput => {
                            let step_ms = if fine {
                                1
                            } else if fast {
                                25
                            } else if st.cfg.agc_attack_ms < 20 {
                                2
                            } else {
                                5
                            };
                            let next = (st.cfg.agc_attack_ms as i32 + dir * notches * step_ms)
                                .clamp(MIN_AGC_TIME_MS as i32, MAX_AGC_TIME_MS as i32) as u32;
                            st.cfg.agc_attack_ms = next;
                            st.schedule_debounced_save();
                            handled = true;
                        }
                        HitKind::AgcReleaseInput => {
                            let step_ms = if fine { 5 } else if fast { 100 } else { 25 };
                            let next = (st.cfg.agc_release_ms as i32 + dir * notches * step_ms)
                                .clamp(MIN_AGC_TIME_MS as i32, MAX_AGC_TIME_MS as i32) as u32;
                            st.cfg.agc_release_ms = next;
                            st.schedule_debounced_save();
                            handled = true;
                        }
                        HitKind::AgcBoostInput => {
                            let d = dir * notches * if fast { 5 } else { 1 };
                            st.cfg.agc_max_boost_db = (st.cfg.agc_max_boost_db as i32 + d)
                                .clamp(MIN_AGC_GAIN_DB as i32, MAX_AGC_GAIN_DB as i32) as u32;
                            st.schedule_debounced_save();
                            handled = true;
                        }
                        HitKind::MasterSlider | HitKind::MasterVolInput => {
                            let s_step = if fine { 1 } else if fast { (st.cfg.volume_step as i32).max(1) * 2 } else { st.cfg.volume_step as i32 };
                            let next = (st.master_vol as i32 + dir * notches * s_step).clamp(0, 100) as u32;
                            let dev_snap = st.selected_dev_id.clone();
                            st.apply_user_master_vol(dev_snap.as_deref(), next);
                            handled = true;
                        }
                        HitKind::SessionSlider(key) | HitKind::SessionVolInput(key) => {
                            let s_step = if fine { 1 } else if fast { (st.cfg.volume_step as i32).max(1) * 2 } else { st.cfg.volume_step as i32 };
                            let next_opt = st.sessions.iter().find(|s| s.key == key).map(|s| {
                                crate::config::clamp_volume_with_limit(
                                    (s.volume as i32 + dir * notches * s_step).clamp(0, 100) as u32,
                                    &st.cfg,
                                )
                            });
                            if let Some(next) = next_opt {
                                st.apply_session_vol_user(&key, next);
                            }
                            handled = true;
                        }
                        _ => {}
                    }
                }
                let mut did_scroll = false;
                if !handled && st.max_scroll > 0 {
                    let s = st.dpi_scale(hwnd);
                    let notches = (delta.abs() / 120).max(1);
                    let scroll_step = ((44.0 * s).round() as i32) * notches;
                    let dir = if delta > 0 { -scroll_step } else { scroll_step };
                    let prev = st.scroll_y;
                    st.scroll_y = (st.scroll_y + dir).clamp(0, st.max_scroll);
                    if st.scroll_y != prev {
                        st.recalc_hover = true;
                        did_scroll = true;
                    }
                }
                did_scroll
            })
            .unwrap_or(false);
            flush_pending_win32_from_state();
            InvalidateRect(hwnd, ptr::null(), 0);
            if scrolled {
                UpdateWindow(hwnd);
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

unsafe extern "system" fn osd_wnd_proc(hwnd: *mut c_void, msg: u32, w: usize, l: isize) -> isize {
    if msg == WM_ERASEBKGND {
        return 1;
    }
    if msg == WM_DPICHANGED {
        if l != 0 {
            let nr = &*(l as *const Rect);
            SetWindowPos(
                hwnd,
                ptr::null_mut(),
                nr.left,
                nr.top,
                (nr.right - nr.left).max(200),
                (nr.bottom - nr.top).max(36),
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            InvalidateRect(hwnd, ptr::null(), 0);
        }
        return 0;
    }
    if state_is_none() {
        return DefWindowProcW(hwnd, msg, w, l);
    }
    if state_is_borrowed() {
        match msg {
            WM_PAINT => {
                let mut ps: PaintStruct = std::mem::zeroed();
                BeginPaint(hwnd, &mut ps);
                EndPaint(hwnd, &ps);
                PostMessageW(hwnd, WM_APP_DEFERRED_REPAINT, 0, 0);
                return 0;
            }
            WM_CLOSE => {
                KillTimer(hwnd, TIMER_OSD_HIDE);
                ShowWindow(hwnd, SW_HIDE);
                PostMessageW(hwnd, WM_APP_DEFERRED_OSD_CLEAR, 0, 0);
                return 0;
            }
            WM_TIMER => {
                if w == TIMER_OSD_HIDE {
                    KillTimer(hwnd, TIMER_OSD_HIDE);
                    ShowWindow(hwnd, SW_HIDE);
                    PostMessageW(hwnd, WM_APP_DEFERRED_OSD_CLEAR, 0, 0);
                }
                return 0;
            }
            _ => return DefWindowProcW(hwnd, msg, w, l),
        }
    }
    match msg {
        WM_APP_DEFERRED_REPAINT => {
            InvalidateRect(hwnd, ptr::null(), 0);
            0
        }
        WM_APP_DEFERRED_OSD_CLEAR => {
            let _ = with_state_mut(|st| st.osd_preview_dark = None);
            0
        }
        WM_CLOSE => {
            KillTimer(hwnd, TIMER_OSD_HIDE);
            ShowWindow(hwnd, SW_HIDE);
            let _ = with_state_mut(|st| st.osd_preview_dark = None);
            0
        }
        WM_PAINT => {
            let _ = with_state_mut(|st| st.draw_osd());
            0
        }
        WM_TIMER => {
            if w == TIMER_OSD_HIDE {
                KillTimer(hwnd, TIMER_OSD_HIDE);
                ShowWindow(hwnd, SW_HIDE);
                let _ = with_state_mut(|st| st.osd_preview_dark = None);
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

pub fn run_tray(cfg: AppConfig, smoke_ms: Option<u32>, open_on_start: bool) -> i32 {
    set_dpi_aware();
    if let Err(e) = audio::init_com() {
        crate::config::append_log(&format!("[ERROR] COM init failed 0x{e:08X}"));
        return 1;
    }
    let is_smoke = smoke_ms.is_some();
    SMOKE_MODE.store(is_smoke, Ordering::SeqCst);

    unsafe {
        let h_inst = GetModuleHandleW(ptr::null());
        let cursor = LoadCursorW(ptr::null_mut(), IDC_ARROW);

        let tray_cls = wide(if is_smoke { "VolumeyRSSmokeTrayClass" } else { "VolumeyRSTrayClass" });
        let wc_tray = WndClassExW {
            cb_size: std::mem::size_of::<WndClassExW>() as u32,
            style: 0,
            lpfn_wnd_proc: Some(tray_wnd_proc),
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: h_inst,
            h_icon: ptr::null_mut(),
            h_cursor: cursor,
            hbr_background: ptr::null_mut(),
            lpsz_menu_name: ptr::null(),
            lpsz_class_name: tray_cls.as_ptr(),
            h_icon_sm: ptr::null_mut(),
        };
        RegisterClassExW(&wc_tray);

        let pop_cls = wide(if is_smoke { "VolumeyRSSmokePopupClass" } else { "VolumeyRSPopupClass" });
        let wc_pop = WndClassExW {
            cb_size: std::mem::size_of::<WndClassExW>() as u32,
            style: 0,
            lpfn_wnd_proc: Some(popup_wnd_proc),
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: h_inst,
            h_icon: ptr::null_mut(),
            h_cursor: cursor,
            hbr_background: ptr::null_mut(),
            lpsz_menu_name: ptr::null(),
            lpsz_class_name: pop_cls.as_ptr(),
            h_icon_sm: ptr::null_mut(),
        };
        RegisterClassExW(&wc_pop);

        let osd_cls = wide(if is_smoke { "VolumeyRSSmokeOsdClass" } else { "VolumeyRSOsdClass" });
        let wc_osd = WndClassExW {
            cb_size: std::mem::size_of::<WndClassExW>() as u32,
            style: 0,
            lpfn_wnd_proc: Some(osd_wnd_proc),
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: h_inst,
            h_icon: ptr::null_mut(),
            h_cursor: cursor,
            hbr_background: ptr::null_mut(),
            lpsz_menu_name: ptr::null(),
            lpsz_class_name: osd_cls.as_ptr(),
            h_icon_sm: ptr::null_mut(),
        };
        RegisterClassExW(&wc_osd);

        let tray_hwnd = CreateWindowExW(0, tray_cls.as_ptr(), wide("volumey-rs").as_ptr(), 0, 0, 0, 0, 0, ptr::null_mut(), ptr::null_mut(), h_inst, ptr::null_mut());
        let popup_hwnd = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, pop_cls.as_ptr(), wide("Volume Mixer").as_ptr(), WS_POPUP, 0, 0, cfg.window_width, 320, ptr::null_mut(), ptr::null_mut(), h_inst, ptr::null_mut());
        let osd_hwnd = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, osd_cls.as_ptr(), wide("OSD").as_ptr(), WS_POPUP, 0, 0, 300, 46, ptr::null_mut(), ptr::null_mut(), h_inst, ptr::null_mut());
        if tray_hwnd.is_null() || popup_hwnd.is_null() || osd_hwnd.is_null() {
            crate::config::append_log("[ERROR] CreateWindowExW failed during startup");
            if !osd_hwnd.is_null() {
                DestroyWindow(osd_hwnd);
            }
            if !popup_hwnd.is_null() {
                DestroyWindow(popup_hwnd);
            }
            if !tray_hwnd.is_null() {
                DestroyWindow(tray_hwnd);
            }
            return 1;
        }

        let dark_popup = effective_is_dark(cfg.theme_mode);
        let cached_palette = Palette::for_mode(dark_popup);
        apply_dwm_frame(popup_hwnd, dark_popup);
        apply_dwm_frame(osd_hwnd, dark_popup);

        let light_tb = is_light_taskbar();
        let icons = build_volume_icons(light_tb);
        let valid_cnt = icons.iter().filter(|h| !h.is_null()).count();
        crate::config::append_log(&format!("[ICON] light_taskbar={light_tb} dark_popup={dark_popup} valid={valid_cnt}/6"));
        let tb_msg = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
        let pending_audio_events = Arc::new(AtomicU32::new(0));
        let audio_watcher = match AudioWatcher::new(
            tray_hwnd,
            WM_AUDIO_EVENT,
            WM_AUDIO_VOL_CHANGED,
            Arc::clone(&pending_audio_events),
        ) {
            Ok(w) => {
                crate::config::append_log("[WATCHER] WASAPI event callbacks active (0 idle polling)");
                Some(w)
            }
            Err(e) => {
                crate::config::append_log(&format!("[WARN] AudioWatcher init failed 0x{e:08X}"));
                None
            }
        };

        let boxed = Box::new(AppState {
            cfg,
            tray_hwnd,
            popup_hwnd,
            osd_hwnd,
            icons,
            popup_dev_icons: Vec::new(),
            tray_dev_icon: None,
            light_taskbar: light_tb,
            dark_popup,
            last_dwm_dark_popup: Some(dark_popup),
            last_dwm_dark_osd: Some(dark_popup),
            cached_palette,
            fonts: FontCache::empty(),
            back_buf: BackBuffer::empty(),
            last_icon_key: (String::new(), String::new(), String::new(), 0, false, false, !light_tb, 0),
            last_tray_tip: String::new(),
            last_tray_ipc_tick: 0,
            devices: Vec::new(),
            sessions: Vec::new(),
            selected_dev_id: None,
            last_synced_output_id: None,
            last_self_switch_tick: 0,
            last_self_switch_id: None,
            default_vol: 0,
            default_muted: false,
            master_vol: 0,
            master_muted: false,
            agc_muted: false,
            agc_state: AgcState::default(),
            agc_handle: None,
            agc_factor_bits: Arc::new(AtomicU32::new(1.0f32.to_bits())),
            loopback_meter: None,
            session_leveler: None,
            agc_sess_refresh_tick: 0,
            agc_reattach_attempts: 0,
            agc_next_reattach_tick: 0,
            agc_stable_since_tick: 0,
            last_agc_repaint_tick: 0,
            last_agc_tick_ms: 0,
            active_edit: None,
            pending_audio_events,
            audio_watcher,
            hits: Vec::new(),
            hover_idx: None,
            pressed_idx: None,
            recalc_hover: false,
            tracking_mouse: false,
            drag: None,
            drag_cache: DragCache::empty(),
            scroll_y: 0,
            max_scroll: 0,
            sessions_clip_rc: Rect::default(),
            app_icons: HashMap::new(),
            osd_text: String::new(),
            osd_preview_dark: None,
            hotkey_failures: Vec::new(),
            last_deactivate_tick: 0,
            dirty_save: false,
            pending_win32: PendingWin32Ops::default(),
        });
        STATE_TRAY_HWND.set(tray_hwnd);
        STATE_TASKBAR_MSG.set(tb_msg);
        STATE_SUPPRESS_DPI.set(false);
        STATE_DEFERRED_POPUP_DPI.set(None);
        STATE.with(|c| {
            if let Ok(mut g) = c.try_borrow_mut() {
                *g = Some(boxed);
            }
        });
        let (dev_cnt, sess_cnt, hk_fail_cnt) = with_state_mut(|st| {
            if open_on_start {
                st.refresh_audio(false);
            } else {
                st.refresh_devices_only();
            }
            st.last_synced_output_id = st
                .devices
                .iter()
                .find(|d| d.is_default)
                .map(|d| d.id.clone());
            if !is_smoke {
                st.update_tray_icon(true);
                st.register_hotkeys();
            }
            (st.devices.len(), st.sessions.len(), st.hotkey_failures.len())
        })
        .unwrap_or((0, 0, 0));
        flush_pending_win32_from_state();
        crate::config::append_log(&format!(
            "[START] volumey-rs ready: devices={} sessions={} hotkey_failures={}",
            dev_cnt,
            sess_cnt,
            hk_fail_cnt
        ));

        if let Some(ms) = smoke_ms {
            SetTimer(tray_hwnd, TIMER_SMOKE_EXIT, ms.max(50), ptr::null_mut());
        } else if open_on_start {
            PostMessageW(tray_hwnd, WM_SHOW_MIXER, 0, 0);
        }

        let mut msg: Msg = std::mem::zeroed();
        while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        STATE_TRAY_HWND.set(ptr::null_mut());
        STATE_TASKBAR_MSG.set(0);
        STATE_SUPPRESS_DPI.set(false);
        STATE_DEFERRED_POPUP_DPI.set(None);
        STATE_DEFERRED_SAVE_CFG.with(|c| {
            if let Ok(mut g) = c.try_borrow_mut() {
                *g = None;
            }
        });
        STATE_DEFERRED_PREVIEW_CFG.with(|c| {
            if let Ok(mut g) = c.try_borrow_mut() {
                *g = None;
            }
        });
        if let Some(mut owned) = STATE.with(|c| c.try_borrow_mut().ok().and_then(|mut g| g.take())) {
            owned.flush_debounced_save();
            owned.disable_agc(true, true);
            if let Some(ref mut watcher) = owned.audio_watcher {
                watcher.stop();
            }
            owned.audio_watcher = None;
            owned.fonts.destroy();
            owned.back_buf.destroy();
            owned.free_all_icons();
            destroy_volume_icons(&mut owned.icons);
            drop(owned);
        }
        crate::gdiplus::shutdown_gdiplus();
        audio::cleanup_com_thread();
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_index_matches_volume_bands() {
        assert_eq!(icon_index_for_volume(true, 100), 0);
        assert_eq!(icon_index_for_volume(false, 0), 1);
        assert_eq!(icon_index_for_volume(false, 20), 2);
        assert_eq!(icon_index_for_volume(false, 50), 3);
        assert_eq!(icon_index_for_volume(false, 90), 4);
    }

    #[test]
    fn osd_position_corners() {
        let wa = Rect { left: 0, top: 0, right: 1920, bottom: 1040 };
        assert_eq!(compute_osd_rect(wa, 300, 46, OsdPosition::TopLeft, 20, 10), (10, 20));
        assert_eq!(compute_osd_rect(wa, 300, 46, OsdPosition::TopRight, 20, 10), (1610, 20));
        assert_eq!(compute_osd_rect(wa, 300, 46, OsdPosition::BottomLeft, 20, 10), (10, 974));
        assert_eq!(compute_osd_rect(wa, 300, 46, OsdPosition::BottomRight, 20, 10), (1610, 974));
        // Huge indents must clamp strictly inside work area.
        assert_eq!(compute_osd_rect(wa, 300, 46, OsdPosition::TopLeft, 5000, 5000), (1620, 994));
        assert_eq!(compute_osd_rect(wa, 300, 46, OsdPosition::BottomRight, 5000, 5000), (0, 0));
    }

    #[test]
    fn embedded_tray_icos_are_valid_png_frames() {
        let all = [
            ICO_DARK_MUTE, ICO_DARK_LOW, ICO_DARK_MID, ICO_DARK_HIGH, ICO_DARK_NODEV,
            ICO_LIGHT_MUTE, ICO_LIGHT_LOW, ICO_LIGHT_MID, ICO_LIGHT_HIGH, ICO_LIGHT_NODEV,
        ];
        let png_sig = b"\x89PNG\r\n\x1a\n";
        for ico in all {
            let frame = extract_ico_frame(ico).expect("valid ico frame");
            assert!(frame.len() > 8 && &frame[..8] == png_sig);
        }
    }

    #[test]
    fn compute_popup_pos_adapts_to_all_taskbar_edges() {
        let wa = Rect { left: 0, top: 0, right: 1920, bottom: 1040 };
        assert_eq!(compute_popup_pos(wa, 400, 300, Some(Point { x: 1850, y: 1020 })), (1508, 728));
        assert_eq!(compute_popup_pos(wa, 400, 300, Some(Point { x: 1850, y: 20 })), (1508, 12));
        assert_eq!(compute_popup_pos(wa, 400, 300, Some(Point { x: 30, y: 1020 })), (12, 728));
        assert_eq!(compute_popup_pos(wa, 400, 300, Some(Point { x: 30, y: 20 })), (12, 12));
        assert_eq!(compute_popup_pos(wa, 400, 300, None), (1508, 728));
    }

    #[test]
    fn tray_tooltip_has_no_app_name_prefix() {
        let ru = format_tray_tooltip("Динамики (Realtek(R) Audio)", 22, false, AppLang::Ru);
        assert_eq!(ru, "Динамики (Realtek(R) Audio): 22%");
        assert!(!ru.contains("volumey-rs"));
        let ru_m = format_tray_tooltip("Динамики (Realtek(R) Audio)", 22, true, AppLang::Ru);
        assert_eq!(ru_m, "Динамики (Realtek(R) Audio): Без звука");
        let en_m = format_tray_tooltip("Speakers (HD Audio)", 50, true, AppLang::En);
        assert_eq!(en_m, "Speakers (HD Audio): Muted");
        assert_eq!(format_agc_btn_label(false, 0.0, false), "Выровнять");
        assert_eq!(format_agc_btn_label(true, 3.2, false), "Выровнять");
        assert_eq!(format_agc_btn_label(true, -5.4, true), "Leveler");
        assert_eq!(format_agc_btn_label(true, -0.1, false), "Выровнять");
    }

    #[test]
    fn resize_edge_detection_and_clamping() {
        assert_eq!(detect_resize_edge(100, 100, 400, 350, 6), 0);
        assert_eq!(detect_resize_edge(2, 100, 400, 350, 6), RESIZE_LEFT);
        assert_eq!(detect_resize_edge(398, 100, 400, 350, 6), RESIZE_RIGHT);
        assert_eq!(detect_resize_edge(100, 2, 400, 350, 6), RESIZE_TOP);
        assert_eq!(detect_resize_edge(100, 348, 400, 350, 6), RESIZE_BOTTOM);
        assert_eq!(detect_resize_edge(392, 342, 400, 350, 6), RESIZE_RIGHT | RESIZE_BOTTOM);
        assert_eq!(detect_resize_edge(8, 8, 400, 350, 6), RESIZE_LEFT | RESIZE_TOP);
        assert_eq!(detect_resize_edge(392, 8, 400, 350, 6), RESIZE_RIGHT | RESIZE_TOP);
        assert_eq!(detect_resize_edge(8, 342, 400, 350, 6), RESIZE_LEFT | RESIZE_BOTTOM);

        let start = Rect { left: 100, top: 100, right: 500, bottom: 450 };
        let r_rb = compute_resized_rect(start, RESIZE_RIGHT | RESIZE_BOTTOM, 100, -200, 340, 900, 240, 900);
        assert_eq!((r_rb.left, r_rb.top, r_rb.right, r_rb.bottom), (100, 100, 600, 340));

        // Left/top drag keeps right/bottom anchored and respects min/max bounds.
        let r_lt = compute_resized_rect(start, RESIZE_LEFT | RESIZE_TOP, 200, -1000, 340, 900, 240, 600);
        assert_eq!((r_lt.right, r_lt.bottom), (500, 450));
        assert_eq!(r_lt.right - r_lt.left, 340);
        assert_eq!(r_lt.bottom - r_lt.top, 600);
    }

    #[test]
    fn agc_meter_and_target_db_mapping_has_zero_dead_zones() {
        assert_eq!(db_to_meter_frac(-96.0), 0.0);
        assert_eq!(db_to_meter_frac(-48.0), 0.0);
        assert!((db_to_meter_frac(-24.0) - 0.5).abs() < 0.001);
        assert_eq!(db_to_meter_frac(0.0), 1.0);
        assert_eq!(db_to_meter_frac(6.0), 1.0);

        assert_eq!(meter_frac_to_target_db(0.0), -48);
        assert_eq!(meter_frac_to_target_db(0.25), -36);
        assert_eq!(meter_frac_to_target_db(0.5), -24);
        assert_eq!(meter_frac_to_target_db(0.75), -12);
        assert_eq!(meter_frac_to_target_db(1.0), 0);
        assert_eq!(meter_frac_to_target_db(db_to_meter_frac(-16.0)), -16);
    }

    #[test]
    fn popup_inline_numeric_parsers_handle_edge_cases() {
        assert_eq!(parse_signed_nonpos_db("30"), Some(-30));
        assert_eq!(parse_signed_nonpos_db("-30"), Some(-30));
        assert_eq!(parse_signed_nonpos_db("0"), Some(0));
        assert_eq!(parse_signed_nonpos_db("-120"), Some(MIN_AGC_DB));
        assert_eq!(parse_signed_nonpos_db("-"), None);
        assert_eq!(parse_signed_nonpos_db(""), None);
        assert_eq!(parse_signed_nonpos_db("abc"), None);

        assert_eq!(parse_bounded_u32("100", 0, 100), Some(100));
        assert_eq!(parse_bounded_u32("250", 0, 100), Some(100));
        assert_eq!(parse_bounded_u32("-5", 1, 60_000), Some(1));
        assert_eq!(parse_bounded_u32("2500", 1, 60_000), Some(2500));
        assert_eq!(parse_bounded_u32("", 0, 100), None);

        let def = AppConfig::default();
        let mut cfg = AppConfig::default();
        cfg.agc_target_db = -28;
        cfg.agc_attack_ms = 120;
        cfg.agc_release_ms = 1400;
        cfg.agc_hold_ms = 900;
        cfg.agc_return_ms = 3200;
        cfg.agc_max_boost_db = 9;
        assert!(reset_popup_cfg_field(&mut cfg, &EditTarget::AgcTargetDb));
        assert_eq!(cfg.agc_target_db, def.agc_target_db);
        assert!(!reset_popup_cfg_field(&mut cfg, &EditTarget::AgcTargetDb));
        assert!(reset_popup_cfg_field(&mut cfg, &EditTarget::AgcAttackMs));
        assert!(reset_popup_cfg_field(&mut cfg, &EditTarget::AgcReleaseMs));
        assert!(reset_popup_cfg_field(&mut cfg, &EditTarget::AgcMaxBoostDb));
        assert!(reset_agc_preset_to_default(&mut cfg));
        assert_eq!(cfg.agc_attack_ms, def.agc_attack_ms);
        assert_eq!(cfg.agc_release_ms, def.agc_release_ms);
        assert_eq!(cfg.agc_hold_ms, def.agc_hold_ms);
        assert_eq!(cfg.agc_return_ms, def.agc_return_ms);
        assert_eq!(cfg.agc_max_boost_db, def.agc_max_boost_db);
        assert!(!reset_agc_preset_to_default(&mut cfg));
        assert!(!reset_popup_cfg_field(&mut cfg, &EditTarget::MasterVol));

        let mut ed = PopupEdit {
            target: EditTarget::AgcTargetDb,
            text: "-16".to_string(),
            cursor: 3,
            select_all: false,
        };
        ed.cursor = 1;
        ed.insert_str("2", true);
        assert_eq!(ed.text, "-216");
        assert_eq!(ed.cursor, 2);
        ed.delete_fwd();
        assert_eq!(ed.text, "-26");
        ed.backspace();
        assert_eq!(ed.text, "-6");
        // Paste with zero valid characters must preserve existing text even when select_all is active.
        ed.select_all = true;
        ed.insert_str("abc ", true);
        assert_eq!(ed.text, "-6");
        assert!(ed.select_all);
        assert_eq!(
            intersect_rect(
                Rect { left: 10, top: 10, right: 50, bottom: 50 },
                Rect { left: 30, top: 30, right: 80, bottom: 80 }
            )
            .map(|r| (r.left, r.top, r.right, r.bottom)),
            Some((30, 30, 50, 50))
        );
        assert!(intersect_rect(
            Rect { left: 0, top: 0, right: 10, bottom: 10 },
            Rect { left: 20, top: 20, right: 30, bottom: 30 }
        )
        .is_none());
    }

    #[test]
    fn popup_min_logical_height_prevents_content_underflow() {
        assert_eq!(compute_popup_min_logical_height(2, false, false, false), 226);
        assert_eq!(compute_popup_min_logical_height(2, true, false, false), 322);
        assert_eq!(compute_popup_min_logical_height(2, true, true, false), 348);
        assert_eq!(compute_popup_min_logical_height(4, true, false, true), 366);
        assert!(compute_popup_min_logical_height(1, false, false, false) >= MIN_WIN_HEIGHT);
    }

    #[test]
    fn notify_icon_data_matches_win32_v2_size() {
        let expected = if cfg!(target_pointer_width = "64") { 952 } else { 936 };
        assert_eq!(std::mem::size_of::<NotifyIconDataW>(), expected);
    }

    #[test]
    fn resync_baseline_ignores_spurious_rail_notify_but_adopts_external_slam() {
        // Spurious OnNotify at 100% while AGC itself pushed scalar to 1.0 must NOT latch base=1.0.
        let r1 = compute_resync_baseline(-12.0, 0.45, 1.0, 12.0, true, 0.0, 1.0, -63.5, 0.0);
        assert_eq!(r1, (-12.0, 0.45, 1.0, 12.0, true));

        // Genuine user slam from 0.60 down to 0.0 must adopt base=0.0 and clear boost_applied.
        let r2 = compute_resync_baseline(-12.0, 0.45, 0.60, 4.0, true, -63.5, 0.0, -63.5, 0.0);
        assert_eq!(r2, (-63.5, 0.0, 0.0, 0.0, false));

        // Genuine user slam from 0.80 up to 1.0 must adopt base=1.0 and clear boost_applied.
        let r3 = compute_resync_baseline(-12.0, 0.45, 0.80, 6.0, true, 0.0, 1.0, -63.5, 0.0);
        assert_eq!(r3, (0.0, 1.0, 1.0, 0.0, false));

        // Large drop during boost that would clamp base_scalar to 0.0 must reset baseline cleanly.
        let r4 = compute_resync_baseline(-12.0, 0.45, 0.65, 8.0, true, -34.0, 0.10, -63.5, 0.0);
        assert_eq!(r4, (-34.0, 0.10, 0.10, 0.0, false));
    }

    #[test]
    fn atten_factor_needs_sync_handles_deep_cut_unity_and_empty_handles() {
        // Deep attenuation step (-40 dB -> -36.5 dB: 0.01 -> 0.0149) must NOT be dropped by a 0.005 flat threshold.
        assert!(atten_factor_needs_sync(0.0149, 0.01, 0.01, true));
        // Small jitter inside proportional tolerance at -40 dB (0.01 -> 0.0101) stays quiet.
        assert!(!atten_factor_needs_sync(0.0101, 0.01, 0.01, true));
        // Return to exact unity (0.996 -> 1.0) must always sync.
        assert!(atten_factor_needs_sync(1.0, 0.996, 0.996, true));
        // Disappeared handles while still reporting attenuation must sync back to 1.0.
        assert!(atten_factor_needs_sync(0.5, 0.5, 0.5, false));
        // Leveler/UI factor divergence must trigger sync.
        assert!(atten_factor_needs_sync(0.5, 0.5, 0.49, true));
    }

    #[test]
    fn scrub_accumulator_handles_dpi_fine_fast_and_threshold() {
        let mut acc = 0.0f32;
        assert_eq!(advance_scrub_accum(&mut acc, 2, 1.0, 0.25, false, false), 0);
        assert_eq!(advance_scrub_accum(&mut acc, 2, 1.0, 0.25, false, false), 1);
        assert!(acc.abs() < 1e-5);

        // 200% DPI keeps physical travel identical to 100%.
        assert_eq!(advance_scrub_accum(&mut acc, 8, 2.0, 0.25, false, false), 1);

        // Fine (Shift = 0.25x) and Fast (Ctrl = 4x).
        assert_eq!(advance_scrub_accum(&mut acc, 4, 1.0, 1.0, true, false), 1);
        assert_eq!(advance_scrub_accum(&mut acc, 2, 1.0, 1.0, false, true), 8);

        // Adaptive ms rates scale smoothly across attack/release ranges.
        assert_eq!(adaptive_ms_scrub_rate(40), 0.5);
        assert_eq!(adaptive_ms_scrub_rate(300), 2.0);
        assert_eq!(adaptive_ms_scrub_rate(1000), 5.0);
        assert_eq!(adaptive_ms_scrub_rate(3000), 20.0);

        assert_eq!(scrub_threshold_px(1.0), 4);
        assert_eq!(scrub_threshold_px(1.5), 6);
    }

    #[test]
    fn format_switch_osd_formats_linked_and_offline_mics() {
        assert_eq!(
            format_switch_osd("Headset", &audio::MicSyncResult::NotLinked, AppLang::Ru),
            "Headset"
        );
        assert_eq!(
            format_switch_osd("Headset", &audio::MicSyncResult::AlreadyDefault("USB Mic".into()), AppLang::Ru),
            "Headset"
        );
        assert_eq!(
            format_switch_osd("Headset", &audio::MicSyncResult::Switched("USB Mic".into()), AppLang::Ru),
            "Headset + USB Mic"
        );
        assert_eq!(
            format_switch_osd(
                "Headset",
                &audio::MicSyncResult::OfflineOrFailed { mic_name: "USB Mic".into(), hr: 0 },
                AppLang::Ru
            ),
            "Headset (мик. отключен)"
        );
        assert_eq!(
            format_switch_osd(
                "Headset",
                &audio::MicSyncResult::OfflineOrFailed { mic_name: "USB Mic".into(), hr: 0 },
                AppLang::En
            ),
            "Headset (mic offline)"
        );
    }

    #[test]
    fn escape_menu_amp_and_case_insensitive_dev_id() {
        let plain = escape_menu_amp("Speakers (Realtek Audio)");
        assert!(matches!(plain, std::borrow::Cow::Borrowed(_)));
        assert_eq!(plain, "Speakers (Realtek Audio)");
        assert_eq!(escape_menu_amp("Bang & Olufsen & Co"), "Bang && Olufsen && Co");
        assert!(eq_opt_dev_id(Some("{0.0.0.00000000}.{ABCDEF}"), Some("{0.0.0.00000000}.{abcdef}")));
        assert!(!eq_opt_dev_id(Some("a"), None));
        assert!(eq_opt_dev_id(None, None));
    }

    #[test]
    fn unlearned_est_scalar_and_agc_backoff_bounds() {
        assert!(!should_write_unlearned_est_scalar(0.500, 0.501));
        assert!(should_write_unlearned_est_scalar(0.503, 0.500));
        assert_eq!(agc_reattach_backoff_ms(0), Some(500));
        assert_eq!(agc_reattach_backoff_ms(1), Some(1000));
        assert_eq!(agc_reattach_backoff_ms(2), Some(2000));
        assert_eq!(agc_reattach_backoff_ms(3), Some(5000));
        assert_eq!(agc_reattach_backoff_ms(4), Some(5000));
        assert_eq!(agc_reattach_backoff_ms(5), None);
    }

    #[test]
    fn state_refcell_reentrancy_returns_none_without_panic() {
        STATE.with(|c| {
            let _hold = c.borrow_mut();
            assert!(state_is_borrowed());
            assert!(with_state_mut(|_| 1u32).is_none());
            assert!(with_state_ref(|_| 1u32).is_none());
        });
        assert!(!state_is_borrowed());
    }
}
