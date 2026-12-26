use crate::audio::{self, AudioDevice};
use crate::config::{
    format_hotkey_from_vk, AppConfig, AppLang, CycleDeviceEntry, EntityHotkey, OsdPosition,
    ThemeMode, MOD_ALT, MOD_CONTROL, MOD_SHIFT, MOD_WIN,
};
use crate::gdiplus::GpCanvas;
use crate::icons;
use crate::theme::{apply_dwm_frame, effective_is_dark, Palette};
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr;

const WM_DESTROY: u32 = 0x0002;
const WM_PAINT: u32 = 0x000F;
const WM_CLOSE: u32 = 0x0010;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_SETCURSOR: u32 = 0x0020;
const WM_KEYDOWN: u32 = 0x0100;
const WM_SYSKEYDOWN: u32 = 0x0104;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_CHAR: u32 = 0x0102;
const WM_MOUSEWHEEL: u32 = 0x020A;
const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_DPICHANGED: u32 = 0x02E0;
const HTCLIENT: u32 = 1;
const TME_LEAVE: u32 = 0x0000_0002;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_NOACTIVATE: u32 = 0x0010;
const LOGPIXELSX: i32 = 88;

const WS_OVERLAPPED: u32 = 0x0000_0000;
const WS_CAPTION: u32 = 0x00C0_0000;
const WS_SYSMENU: u32 = 0x0008_0000;
const WS_MINIMIZEBOX: u32 = 0x0002_0000;
const WS_VISIBLE: u32 = 0x1000_0000;
const SW_SHOW: i32 = 5;
const TRANSPARENT_BK: i32 = 1;
const DT_LEFT: u32 = 0x0000;
const DT_CENTER: u32 = 0x0001;
const DT_VCENTER: u32 = 0x0004;
const DT_SINGLELINE: u32 = 0x0020;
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
const IDC_ARROW: usize = 32512;
const IDC_IBEAM: usize = 32513;
const IDC_HAND: usize = 32649;
const MF_STRING: u32 = 0x0000;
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
    fn IsWindow(hwnd: *mut c_void) -> i32;
    fn GetClientRect(hwnd: *mut c_void, rect: *mut Rect) -> i32;
    fn InvalidateRect(hwnd: *mut c_void, rect: *const Rect, erase: i32) -> i32;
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum SettingsTab {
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
    CycleEnum(EnumId),
    CaptureHotkey(HotkeySlot),
    ClearHotkey(HotkeySlot),
    FocusText(TextField),
    ToggleCycleDevice(usize),
    MoveCycleDevice(usize, i32),
    PreviewOsd,
    ResetDefaults,
    AddRunningAppHotkey,
    RemoveAppHotkey(usize),
    AddDeviceHotkeyPicker,
    RemoveDeviceHotkey(usize),
    PickDeviceIcon(usize),
    SaveAndApply,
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
}

#[derive(Clone, Copy)]
enum StepId {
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
    PickAppToAdd,
    PickDeviceToAdd,
    PickDeviceIcon(usize),
}

pub fn scaled_settings_client_size(dpi: u32) -> (i32, i32) {
    let s = if dpi == 0 { 1.0 } else { (dpi as f32) / 96.0 };
    (((640.0 * s).round() as i32).max(480), ((560.0 * s).round() as i32).max(420))
}

struct SettingsState {
    hwnd: *mut c_void,
    draft: AppConfig,
    launch_at_startup: bool,
    initial_launch_at_startup: bool,
    devices: Vec<AudioDevice>,
    dev_icon_previews: HashMap<(usize, String, i32), *mut c_void>,
    tab: SettingsTab,
    recording: Option<HotkeySlot>,
    focused_text: Option<TextField>,
    hits: Vec<Hit>,
    hover_idx: Option<usize>,
    pressed_idx: Option<usize>,
    tracking_mouse: bool,
    scroll_y: i32,
    max_scroll: i32,
    on_save: fn(AppConfig),
    on_close: fn(),
    on_preview_osd: fn(AppConfig),
}

static mut SETTINGS: *mut SettingsState = ptr::null_mut();
static mut SETTINGS_CLASS_REG: bool = false;

pub fn open_settings(
    cfg: AppConfig,
    on_save: fn(AppConfig),
    on_close: fn(),
    on_preview_osd: fn(AppConfig),
) {
    unsafe {
        if !SETTINGS.is_null() {
            let st = &*SETTINGS;
            if IsWindow(st.hwnd) != 0 {
                SetForegroundWindow(st.hwnd);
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
        if !SETTINGS_CLASS_REG {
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
            SETTINGS_CLASS_REG = true;
        }
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_VISIBLE;
        let (cw, ch) = scaled_settings_client_size(dpi);
        let mut wr = Rect { left: 0, top: 0, right: cw, bottom: ch };
        AdjustWindowRectEx(&mut wr, style, 0, 0);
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
        apply_dwm_frame(hwnd, dark);
        let devices = audio::list_playback_devices().unwrap_or_default();
        let startup_on = crate::config::is_launch_at_startup();
        SETTINGS = Box::into_raw(Box::new(SettingsState {
            hwnd,
            draft: cfg,
            launch_at_startup: startup_on,
            initial_launch_at_startup: startup_on,
            devices,
            dev_icon_previews: HashMap::new(),
            tab: SettingsTab::General,
            recording: None,
            focused_text: None,
            hits: Vec::new(),
            hover_idx: None,
            pressed_idx: None,
            tracking_mouse: false,
            scroll_y: 0,
            max_scroll: 0,
            on_save,
            on_close,
            on_preview_osd,
        }));
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        InvalidateRect(hwnd, ptr::null(), 0);
    }
}

pub fn close_settings_if_open() {
    unsafe {
        if !SETTINGS.is_null() {
            let hwnd = (*SETTINGS).hwnd;
            if IsWindow(hwnd) != 0 {
                DestroyWindow(hwnd);
            }
        }
    }
}

impl SettingsState {
    fn clear_dev_icon_previews(&mut self) {
        for (_, h) in self.dev_icon_previews.drain() {
            if !h.is_null() {
                unsafe { DestroyIcon(h) };
            }
        }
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

    fn handle_action(&mut self, act: HitAction) -> Option<PostAction> {
        match act {
            HitAction::Tab(t) => {
                self.tab = t;
                self.scroll_y = 0;
                self.recording = None;
                self.focused_text = None;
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
            },
            HitAction::StepField(id, delta) => match id {
                StepId::VolumeStep => self.draft.volume_step = (self.draft.volume_step as i32 + delta).clamp(1, 20) as u32,
                StepId::WindowWidth => self.draft.window_width = (self.draft.window_width + delta * 16).clamp(340, 900),
                StepId::ScreenIndex => self.draft.selected_screen_index = (self.draft.selected_screen_index as i32 + delta).clamp(0, 5) as usize,
                StepId::OsdVIndent => self.draft.osd_vertical_indent = (self.draft.osd_vertical_indent + delta * 4).clamp(0, 400),
                StepId::OsdHIndent => self.draft.osd_horizontal_indent = (self.draft.osd_horizontal_indent + delta * 4).clamp(0, 400),
                StepId::OsdSec => self.draft.osd_display_sec = (self.draft.osd_display_sec as i32 + delta).clamp(1, 15) as u32,
                StepId::VolumeLimit => self.draft.volume_limit = (self.draft.volume_limit as i32 + delta * 5).clamp(10, 100) as u32,
                StepId::AgcTargetDb => self.draft.agc_target_db = (self.draft.agc_target_db + delta).clamp(-24, -6),
                StepId::AgcMaxBoostDb => self.draft.agc_max_boost_db = (self.draft.agc_max_boost_db as i32 + delta).clamp(0, 18) as u32,
                StepId::AgcMaxCutDb => self.draft.agc_max_cut_db = (self.draft.agc_max_cut_db as i32 + delta).clamp(0, 24) as u32,
            },
            HitAction::CycleEnum(id) => match id {
                EnumId::ThemeMode => {
                    self.draft.theme_mode = match self.draft.theme_mode {
                        ThemeMode::Auto => ThemeMode::Light,
                        ThemeMode::Light => ThemeMode::Dark,
                        ThemeMode::Dark => ThemeMode::Auto,
                    };
                    apply_dwm_frame(self.hwnd, effective_is_dark(self.draft.theme_mode));
                }
                EnumId::Language => {
                    self.draft.language = match self.draft.language {
                        AppLang::Ru => AppLang::En,
                        AppLang::En => AppLang::Ru,
                    };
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
                self.focused_text = Some(tf);
            }
            HitAction::ToggleCycleDevice(idx) => {
                if let Some(dev) = self.devices.get(idx) {
                    if let Some(pos) = self.draft.cycle_devices.iter().position(|e| e.id == dev.id) {
                        self.draft.cycle_devices.remove(pos);
                    } else {
                        self.draft.cycle_devices.push(CycleDeviceEntry {
                            id: dev.id.clone(),
                            name: dev.name.clone(),
                        });
                    }
                }
            }
            HitAction::MoveCycleDevice(pos, delta) => {
                let len = self.draft.cycle_devices.len() as i32;
                let dst = pos as i32 + delta;
                if pos < self.draft.cycle_devices.len() && dst >= 0 && dst < len {
                    self.draft.cycle_devices.swap(pos, dst as usize);
                }
            }
            HitAction::PreviewOsd => {
                let snap = self.draft.clone();
                (self.on_preview_osd)(snap);
                return None;
            }
            HitAction::ResetDefaults => {
                self.draft = AppConfig::default();
                self.recording = None;
                self.focused_text = None;
                apply_dwm_frame(self.hwnd, effective_is_dark(self.draft.theme_mode));
            }
            HitAction::AddRunningAppHotkey => {
                return Some(PostAction::PickAppToAdd);
            }
            HitAction::RemoveAppHotkey(i) => {
                if i < self.draft.app_hotkeys.len() {
                    self.draft.app_hotkeys.remove(i);
                    self.recording = None;
                }
            }
            HitAction::AddDeviceHotkeyPicker => {
                return Some(PostAction::PickDeviceToAdd);
            }
            HitAction::RemoveDeviceHotkey(i) => {
                if i < self.draft.device_hotkeys.len() {
                    self.draft.device_hotkeys.remove(i);
                    self.recording = None;
                }
            }
            HitAction::PickDeviceIcon(i) => {
                return Some(PostAction::PickDeviceIcon(i));
            }
            HitAction::SaveAndApply => {
                if self.launch_at_startup != self.initial_launch_at_startup {
                    if let Err(e) = crate::config::set_launch_at_startup(self.launch_at_startup) {
                        crate::config::append_log(&format!("[WARN] set_launch_at_startup: {e}"));
                    }
                }
                return Some(PostAction::SaveAndClose(self.on_save, self.draft.clone()));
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
            DrawTextW(hdc, w.as_ptr(), (w.len() as i32) - 1, &mut rc, fmt | DT_SINGLELINE | DT_VCENTER);
        }
    }

    fn paint(&mut self) {
        let mut ps: PaintStruct = unsafe { std::mem::zeroed() };
        let screen_dc = unsafe { BeginPaint(self.hwnd, &mut ps) };
        let mut cr = Rect::default();
        unsafe { GetClientRect(self.hwnd, &mut cr) };
        let w = (cr.right - cr.left).max(1);
        let h = (cr.bottom - cr.top).max(1);

        let dark = effective_is_dark(self.draft.theme_mode);
        let pal = Palette::for_mode(dark);
        let s = self.scale();
        let sc = |v: i32| ((v as f32) * s).round() as i32;

        unsafe {
            let mem_dc = CreateCompatibleDC(screen_dc);
            let bm = CreateCompatibleBitmap(screen_dc, w, h);
            let old_bm = SelectObject(mem_dc, bm);
            SetBkMode(mem_dc, TRANSPARENT_BK);

            let f_title = CreateFontW(-sc(18), 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 5, 0, wide("Segoe UI").as_ptr());
            let f_body = CreateFontW(-sc(13), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide("Segoe UI").as_ptr());
            let f_bold = CreateFontW(-sc(13), 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 5, 0, wide("Segoe UI").as_ptr());
            let f_old = SelectObject(mem_dc, f_body);

            self.hits.clear();
            let gp = GpCanvas::from_hdc(mem_dc);
            if let Some(ref g) = gp {
                g.fill_rect(0.0, 0.0, w as f32, h as f32, pal.bg.argb(255));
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

            // Content card
            let card_rc = Rect { left: sc(20), top: sc(96), right: w - sc(20), bottom: h - sc(64) };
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
            let rx = card_rc.right - sc(16);
            let mut y = card_rc.top + sc(14) - self.scroll_y;
            let row_h = sc(34);

            let draw_toggle = |hits: &mut Vec<Hit>, y: i32, label: &str, val: bool, id: ToggleId| {
                if y >= card_rc.top + sc(4) && y + row_h <= card_rc.bottom - sc(2) {
                    let sw_w = sc(44);
                    let sw_h = sc(22);
                    let sx = rx - sw_w;
                    let sy = y + (row_h - sw_h) / 2;
                    let trc = Rect { left: sx - sc(4), top: y, right: rx, bottom: y + row_h };
                    let h_idx = hits.len();
                    let is_hov = hover_idx == Some(h_idx);
                    let is_prs = pressed_idx == Some(h_idx);
                    if (is_hov || is_prs) && gp.is_some() {
                        let g = gp.as_ref().unwrap();
                        let hbg = if is_prs { pal.header_btn_pressed.argb(255) } else { pal.card_hover.argb(255) };
                        let hbc = if is_prs { pal.accent.argb(255) } else { pal.border_hover.argb(255) };
                        g.fill_round_rect((sx - sc(6)) as f32, (sy - sc(4)) as f32, (sw_w + sc(10)) as f32, (sw_h + sc(8)) as f32, sc(14) as f32, hbg);
                        g.stroke_round_rect((sx - sc(6)) as f32, (sy - sc(4)) as f32, (sw_w + sc(10)) as f32, (sw_h + sc(8)) as f32, sc(14) as f32, 1.0, hbc);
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
                    hits.push(Hit { rc: trc, action: HitAction::Toggle(id) });
                }
            };

            let draw_stepper = |hits: &mut Vec<Hit>, y: i32, label: &str, val_str: &str, id: StepId| {
                if y >= card_rc.top + sc(4) && y + row_h <= card_rc.bottom - sc(2) {
                    Self::draw_text(mem_dc, label, Rect { left: lx, top: y, right: rx - sc(128), bottom: y + row_h }, pal.text.colorref(), DT_LEFT | DT_END_ELLIPSIS);
                    let b_minus = Rect { left: rx - sc(116), top: y + sc(4), right: rx - sc(86), bottom: y + row_h - sc(4) };
                    let b_val = Rect { left: rx - sc(84), top: y, right: rx - sc(32), bottom: y + row_h };
                    let b_plus = Rect { left: rx - sc(30), top: y + sc(4), right: rx, bottom: y + row_h - sc(4) };
                    let m_idx = hits.len();
                    hits.push(Hit { rc: b_minus, action: HitAction::StepField(id, -1) });
                    let p_idx = hits.len();
                    hits.push(Hit { rc: b_plus, action: HitAction::StepField(id, 1) });
                    if let Some(ref g) = gp {
                        for (rc_b, idx_b) in [(b_minus, m_idx), (b_plus, p_idx)] {
                            let hov = hover_idx == Some(idx_b);
                            let prs = pressed_idx == Some(idx_b);
                            let bg = if prs { pal.header_btn_pressed.argb(255) } else if hov { pal.header_btn_hover.argb(255) } else { pal.header_btn_bg.argb(255) };
                            let bc = if prs { pal.accent.argb(255) } else if hov { pal.border_hover.argb(255) } else { pal.border.argb(255) };
                            g.fill_round_rect(rc_b.left as f32, rc_b.top as f32, (rc_b.right - rc_b.left) as f32, (rc_b.bottom - rc_b.top) as f32, sc(5) as f32, bg);
                            g.stroke_round_rect(rc_b.left as f32, rc_b.top as f32, (rc_b.right - rc_b.left) as f32, (rc_b.bottom - rc_b.top) as f32, sc(5) as f32, if hov || prs { 1.2 } else { 1.0 }, bc);
                        }
                    }
                    Self::draw_text(mem_dc, "-", b_minus, pal.text.colorref(), DT_CENTER);
                    Self::draw_text(mem_dc, val_str, b_val, pal.text.colorref(), DT_CENTER);
                    Self::draw_text(mem_dc, "+", b_plus, pal.text.colorref(), DT_CENTER);
                }
            };

            let draw_enum = |hits: &mut Vec<Hit>, y: i32, label: &str, val_str: &str, id: EnumId| {
                if y >= card_rc.top + sc(4) && y + row_h <= card_rc.bottom - sc(2) {
                    Self::draw_text(mem_dc, label, Rect { left: lx, top: y, right: rx - sc(160), bottom: y + row_h }, pal.text.colorref(), DT_LEFT | DT_END_ELLIPSIS);
                    let brc = Rect { left: rx - sc(150), top: y + sc(4), right: rx, bottom: y + row_h - sc(4) };
                    let h_idx = hits.len();
                    hits.push(Hit { rc: brc, action: HitAction::CycleEnum(id) });
                    let hov = hover_idx == Some(h_idx);
                    let prs = pressed_idx == Some(h_idx);
                    if let Some(ref g) = gp {
                        let bg = if prs { pal.header_btn_pressed.argb(255) } else if hov { pal.header_btn_hover.argb(255) } else { pal.header_btn_bg.argb(255) };
                        let bc = if prs { pal.accent.argb(255) } else if hov { pal.border_hover.argb(255) } else { pal.border.argb(255) };
                        g.fill_round_rect(brc.left as f32, brc.top as f32, (brc.right - brc.left) as f32, (brc.bottom - brc.top) as f32, sc(5) as f32, bg);
                        g.stroke_round_rect(brc.left as f32, brc.top as f32, (brc.right - brc.left) as f32, (brc.bottom - brc.top) as f32, sc(5) as f32, if hov || prs { 1.2 } else { 1.0 }, bc);
                    }
                    Self::draw_text(mem_dc, val_str, brc, pal.text.colorref(), DT_CENTER);
                }
            };

            let draw_text_input = |hits: &mut Vec<Hit>, y: i32, label: &str, val: &str, focused: bool, tf: TextField| {
                if y >= card_rc.top + sc(4) && y + row_h <= card_rc.bottom - sc(2) {
                    Self::draw_text(mem_dc, label, Rect { left: lx, top: y, right: rx - sc(200), bottom: y + row_h }, pal.text.colorref(), DT_LEFT | DT_END_ELLIPSIS);
                    let brc = Rect { left: rx - sc(190), top: y + sc(4), right: rx, bottom: y + row_h - sc(4) };
                    let h_idx = hits.len();
                    hits.push(Hit { rc: brc, action: HitAction::FocusText(tf) });
                    let hov = hover_idx == Some(h_idx);
                    if let Some(ref g) = gp {
                        g.fill_round_rect(brc.left as f32, brc.top as f32, (brc.right - brc.left) as f32, (brc.bottom - brc.top) as f32, sc(5) as f32, pal.bg.argb(255));
                        let bcol = if focused { pal.accent.argb(255) } else if hov { pal.border_hover.argb(255) } else { pal.border.argb(255) };
                        g.stroke_round_rect(brc.left as f32, brc.top as f32, (brc.right - brc.left) as f32, (brc.bottom - brc.top) as f32, sc(5) as f32, if focused || hov { 1.3 } else { 1.1 }, bcol);
                    }
                    let disp = if val.is_empty() && !focused { "(default)" } else { val };
                    let tcol = if val.is_empty() && !focused { pal.text_dim.colorref() } else { pal.text.colorref() };
                    Self::draw_text(mem_dc, disp, Rect { left: brc.left + sc(8), top: brc.top, right: brc.right - sc(6), bottom: brc.bottom }, tcol, DT_LEFT | DT_END_ELLIPSIS);
                }
            };

            match self.tab {
                SettingsTab::General => {
                    let theme_label = match self.draft.theme_mode {
                        ThemeMode::Auto => tr("Авто (Windows)", "Auto (Windows)"),
                        ThemeMode::Light => tr("Светлая", "Light"),
                        ThemeMode::Dark => tr("Темная", "Dark"),
                    };
                    draw_enum(&mut self.hits, y, tr("Тема оформления", "Theme"), theme_label, EnumId::ThemeMode);
                    y += row_h;
                    draw_enum(&mut self.hits, y, tr("Язык интерфейса", "Language"), if is_en_local { "English" } else { "Русский" }, EnumId::Language);
                    y += row_h;
                    draw_stepper(&mut self.hits, y, tr("Шаг громкости (%)", "Volume step (%)"), &format!("{}%", self.draft.volume_step), StepId::VolumeStep);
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
                    draw_stepper(&mut self.hits, y, tr("Ширина окна (px)", "Window width (px)"), &format!("{}", self.draft.window_width), StepId::WindowWidth);
                    y += row_h;
                    draw_stepper(&mut self.hits, y, tr("Индекс монитора", "Screen index"), &format!("{}", self.draft.selected_screen_index), StepId::ScreenIndex);
                    y += row_h;
                    draw_text_input(&mut self.hits, y, tr("Имя системных звуков", "System sounds label"), &self.draft.system_sounds_name, self.focused_text == Some(TextField::SystemSoundsName), TextField::SystemSoundsName);
                }
                SettingsTab::Hotkeys => {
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
                        if y >= card_rc.top + sc(4) && y + row_h <= card_rc.bottom - sc(2) {
                            Self::draw_text(mem_dc, label, Rect { left: lx, top: y, right: rx - sc(220), bottom: y + row_h }, pal.text.colorref(), DT_LEFT | DT_END_ELLIPSIS);
                            let active = self.recording.as_ref() == Some(&slot);
                            let cur = if active {
                                tr("Нажмите клавиши...", "Press keys...").to_string()
                            } else {
                                let v = self.get_slot_str(&slot);
                                if v.is_empty() { tr("(не задано)", "(none)").to_string() } else { v.to_string() }
                            };
                            let brc = Rect { left: rx - sc(210), top: y + sc(4), right: rx - sc(38), bottom: y + row_h - sc(4) };
                            let crc = Rect { left: rx - sc(32), top: y + sc(4), right: rx, bottom: y + row_h - sc(4) };
                            let b_idx = self.hits.len();
                            self.hits.push(Hit { rc: brc, action: HitAction::CaptureHotkey(slot.clone()) });
                            let c_idx = self.hits.len();
                            self.hits.push(Hit { rc: crc, action: HitAction::ClearHotkey(slot) });
                            let b_hov = hover_idx == Some(b_idx);
                            let b_prs = pressed_idx == Some(b_idx);
                            let c_hov = hover_idx == Some(c_idx);
                            if let Some(ref g) = gp {
                                let bg = if active { pal.accent_soft.argb(255) } else if b_prs { pal.header_btn_pressed.argb(255) } else if b_hov { pal.header_btn_hover.argb(255) } else { pal.header_btn_bg.argb(255) };
                                let bc = if active || b_prs { pal.accent.argb(255) } else if b_hov { pal.border_hover.argb(255) } else { pal.border.argb(255) };
                                g.fill_round_rect(brc.left as f32, brc.top as f32, (brc.right - brc.left) as f32, (brc.bottom - brc.top) as f32, sc(5) as f32, bg);
                                g.stroke_round_rect(brc.left as f32, brc.top as f32, (brc.right - brc.left) as f32, (brc.bottom - brc.top) as f32, sc(5) as f32, if active || b_hov || b_prs { 1.3 } else { 1.0 }, bc);
                                g.fill_round_rect(crc.left as f32, crc.top as f32, (crc.right - crc.left) as f32, (crc.bottom - crc.top) as f32, sc(5) as f32, if c_hov { pal.danger_hover.argb(255) } else { pal.danger_bg.argb(255) });
                                if c_hov {
                                    g.stroke_round_rect(crc.left as f32, crc.top as f32, (crc.right - crc.left) as f32, (crc.bottom - crc.top) as f32, sc(5) as f32, 1.2, pal.danger.argb(255));
                                }
                            }
                            Self::draw_text(mem_dc, &cur, brc, pal.text.colorref(), DT_CENTER | DT_END_ELLIPSIS);
                            Self::draw_text(mem_dc, "x", crc, pal.danger.colorref(), DT_CENTER);
                        }
                        y += row_h;
                    }
                    // Per-app hotkeys
                    y += sc(6);
                    if y >= card_rc.top + sc(4) && y + row_h <= card_rc.bottom - sc(2) {
                        SelectObject(mem_dc, f_bold);
                        Self::draw_text(mem_dc, tr("Хоткеи для приложений", "Per-app hotkeys"), Rect { left: lx, top: y, right: rx - sc(130), bottom: y + row_h }, pal.text_dim.colorref(), DT_LEFT);
                        let add_rc = Rect { left: rx - sc(124), top: y + sc(4), right: rx, bottom: y + row_h - sc(4) };
                        let add_idx = self.hits.len();
                        self.hits.push(Hit { rc: add_rc, action: HitAction::AddRunningAppHotkey });
                        let add_hov = hover_idx == Some(add_idx);
                        if let Some(ref g) = gp {
                            g.fill_round_rect(add_rc.left as f32, add_rc.top as f32, (add_rc.right - add_rc.left) as f32, (add_rc.bottom - add_rc.top) as f32, sc(5) as f32, if add_hov { pal.card_selected_hover.argb(255) } else { pal.accent_soft.argb(255) });
                            if add_hov {
                                g.stroke_round_rect(add_rc.left as f32, add_rc.top as f32, (add_rc.right - add_rc.left) as f32, (add_rc.bottom - add_rc.top) as f32, sc(5) as f32, 1.2, pal.accent.argb(255));
                            }
                        }
                        Self::draw_text(mem_dc, tr("+ Добавить", "+ Add app"), add_rc, pal.accent.colorref(), DT_CENTER);
                        SelectObject(mem_dc, f_body);
                    }
                    y += row_h;
                    let app_count = self.draft.app_hotkeys.len();
                    for i in 0..app_count {
                        if y >= card_rc.top + sc(4) && y + row_h <= card_rc.bottom - sc(2) {
                            let label = self.draft.app_hotkeys[i].label.clone();
                            Self::draw_text(mem_dc, &label, Rect { left: lx, top: y, right: lx + sc(130), bottom: y + row_h }, pal.text.colorref(), DT_LEFT | DT_END_ELLIPSIS);
                            let mut bx = lx + sc(138);
                            for (slot, short_hint) in [
                                (HotkeySlot::AppUp(i), "+"),
                                (HotkeySlot::AppDown(i), "-"),
                                (HotkeySlot::AppMute(i), "M"),
                            ] {
                                let brc = Rect { left: bx, top: y + sc(5), right: bx + sc(96), bottom: y + row_h - sc(5) };
                                let crc = Rect { left: bx + sc(98), top: y + sc(5), right: bx + sc(116), bottom: y + row_h - sc(5) };
                                let active = self.recording.as_ref() == Some(&slot);
                                let v = self.get_slot_str(&slot);
                                let disp = if active { "...".to_string() } else if v.is_empty() { short_hint.to_string() } else { v.to_string() };
                                let b_idx = self.hits.len();
                                self.hits.push(Hit { rc: brc, action: HitAction::CaptureHotkey(slot.clone()) });
                                let c_idx = self.hits.len();
                                self.hits.push(Hit { rc: crc, action: HitAction::ClearHotkey(slot) });
                                let b_hov = hover_idx == Some(b_idx);
                                let c_hov = hover_idx == Some(c_idx);
                                if let Some(ref g) = gp {
                                    let bg = if active { pal.accent_soft.argb(255) } else if b_hov { pal.header_btn_hover.argb(255) } else { pal.header_btn_bg.argb(255) };
                                    g.fill_round_rect(brc.left as f32, brc.top as f32, sc(96) as f32, (brc.bottom - brc.top) as f32, sc(5) as f32, bg);
                                    g.stroke_round_rect(brc.left as f32, brc.top as f32, sc(96) as f32, (brc.bottom - brc.top) as f32, sc(5) as f32, if active || b_hov { 1.2 } else { 1.0 }, if active { pal.accent.argb(255) } else if b_hov { pal.border_hover.argb(255) } else { pal.border.argb(255) });
                                    g.fill_round_rect(crc.left as f32, crc.top as f32, sc(18) as f32, (crc.bottom - crc.top) as f32, sc(5) as f32, if c_hov { pal.danger_hover.argb(255) } else { pal.danger_bg.argb(255) });
                                    if c_hov {
                                        g.stroke_round_rect(crc.left as f32, crc.top as f32, sc(18) as f32, (crc.bottom - crc.top) as f32, sc(5) as f32, 1.2, pal.danger.argb(255));
                                    }
                                }
                                Self::draw_text(mem_dc, &disp, brc, pal.text.colorref(), DT_CENTER | DT_END_ELLIPSIS);
                                Self::draw_text(mem_dc, "x", crc, pal.danger.colorref(), DT_CENTER);
                                bx += sc(122);
                            }
                            let del_rc = Rect { left: rx - sc(28), top: y + sc(5), right: rx, bottom: y + row_h - sc(5) };
                            let d_idx = self.hits.len();
                            self.hits.push(Hit { rc: del_rc, action: HitAction::RemoveAppHotkey(i) });
                            let d_hov = hover_idx == Some(d_idx);
                            if let Some(ref g) = gp {
                                g.fill_round_rect(del_rc.left as f32, del_rc.top as f32, sc(28) as f32, (del_rc.bottom - del_rc.top) as f32, sc(5) as f32, if d_hov { pal.danger_hover.argb(255) } else { pal.danger_bg.argb(255) });
                                if d_hov {
                                    g.stroke_round_rect(del_rc.left as f32, del_rc.top as f32, sc(28) as f32, (del_rc.bottom - del_rc.top) as f32, sc(5) as f32, 1.2, pal.danger.argb(255));
                                }
                            }
                            Self::draw_text(mem_dc, "x", del_rc, pal.danger.colorref(), DT_CENTER);
                        }
                        y += row_h;
                    }
                    // Per-device hotkeys
                    y += sc(6);
                    if y >= card_rc.top + sc(4) && y + row_h <= card_rc.bottom - sc(2) {
                        SelectObject(mem_dc, f_bold);
                        Self::draw_text(mem_dc, tr("Хоткеи для устройств", "Per-device hotkeys"), Rect { left: lx, top: y, right: rx - sc(130), bottom: y + row_h }, pal.text_dim.colorref(), DT_LEFT);
                        if self.devices.iter().any(|d| {
                            !self.draft.device_hotkeys.iter().any(|h| h.target_key == d.id)
                        }) {
                            let add_rc = Rect { left: rx - sc(124), top: y + sc(4), right: rx, bottom: y + row_h - sc(4) };
                            let add_idx = self.hits.len();
                            self.hits.push(Hit { rc: add_rc, action: HitAction::AddDeviceHotkeyPicker });
                            let add_hov = hover_idx == Some(add_idx);
                            if let Some(ref g) = gp {
                                g.fill_round_rect(add_rc.left as f32, add_rc.top as f32, (add_rc.right - add_rc.left) as f32, (add_rc.bottom - add_rc.top) as f32, sc(5) as f32, if add_hov { pal.card_selected_hover.argb(255) } else { pal.accent_soft.argb(255) });
                                if add_hov {
                                    g.stroke_round_rect(add_rc.left as f32, add_rc.top as f32, (add_rc.right - add_rc.left) as f32, (add_rc.bottom - add_rc.top) as f32, sc(5) as f32, 1.2, pal.accent.argb(255));
                                }
                            }
                            Self::draw_text(mem_dc, tr("+ Добавить", "+ Add dev"), add_rc, pal.accent.colorref(), DT_CENTER);
                        }
                        SelectObject(mem_dc, f_body);
                    }
                    y += row_h;
                    let dev_hk_count = self.draft.device_hotkeys.len();
                    for i in 0..dev_hk_count {
                        if y >= card_rc.top + sc(4) && y + row_h <= card_rc.bottom - sc(2) {
                            let label = self.draft.device_hotkeys[i].label.clone();
                            Self::draw_text(mem_dc, &label, Rect { left: lx, top: y, right: lx + sc(160), bottom: y + row_h }, pal.text.colorref(), DT_LEFT | DT_END_ELLIPSIS);
                            let mut bx = lx + sc(168);
                            for (slot, hint) in [
                                (HotkeySlot::DevActivate(i), tr("Выбрать", "Activate")),
                                (HotkeySlot::DevMute(i), "Mute"),
                            ] {
                                let brc = Rect { left: bx, top: y + sc(5), right: bx + sc(128), bottom: y + row_h - sc(5) };
                                let crc = Rect { left: bx + sc(130), top: y + sc(5), right: bx + sc(148), bottom: y + row_h - sc(5) };
                                let v = self.get_slot_str(&slot);
                                let disp = if self.recording.as_ref() == Some(&slot) { "...".to_string() } else if v.is_empty() { hint.to_string() } else { v.to_string() };
                                let active = self.recording.as_ref() == Some(&slot);
                                let b_idx = self.hits.len();
                                self.hits.push(Hit { rc: brc, action: HitAction::CaptureHotkey(slot.clone()) });
                                let c_idx = self.hits.len();
                                self.hits.push(Hit { rc: crc, action: HitAction::ClearHotkey(slot) });
                                let b_hov = hover_idx == Some(b_idx);
                                let c_hov = hover_idx == Some(c_idx);
                                if let Some(ref g) = gp {
                                    let bg = if active { pal.accent_soft.argb(255) } else if b_hov { pal.header_btn_hover.argb(255) } else { pal.header_btn_bg.argb(255) };
                                    g.fill_round_rect(brc.left as f32, brc.top as f32, sc(128) as f32, (brc.bottom - brc.top) as f32, sc(5) as f32, bg);
                                    g.stroke_round_rect(brc.left as f32, brc.top as f32, sc(128) as f32, (brc.bottom - brc.top) as f32, sc(5) as f32, if active || b_hov { 1.2 } else { 1.0 }, if active { pal.accent.argb(255) } else if b_hov { pal.border_hover.argb(255) } else { pal.border.argb(255) });
                                    g.fill_round_rect(crc.left as f32, crc.top as f32, sc(18) as f32, (crc.bottom - crc.top) as f32, sc(5) as f32, if c_hov { pal.danger_hover.argb(255) } else { pal.danger_bg.argb(255) });
                                    if c_hov {
                                        g.stroke_round_rect(crc.left as f32, crc.top as f32, sc(18) as f32, (crc.bottom - crc.top) as f32, sc(5) as f32, 1.2, pal.danger.argb(255));
                                    }
                                }
                                Self::draw_text(mem_dc, &disp, brc, pal.text.colorref(), DT_CENTER | DT_END_ELLIPSIS);
                                Self::draw_text(mem_dc, "x", crc, pal.danger.colorref(), DT_CENTER);
                                bx += sc(156);
                            }
                            let del_rc = Rect { left: rx - sc(28), top: y + sc(5), right: rx, bottom: y + row_h - sc(5) };
                            let d_idx = self.hits.len();
                            self.hits.push(Hit { rc: del_rc, action: HitAction::RemoveDeviceHotkey(i) });
                            let d_hov = hover_idx == Some(d_idx);
                            if let Some(ref g) = gp {
                                g.fill_round_rect(del_rc.left as f32, del_rc.top as f32, sc(28) as f32, (del_rc.bottom - del_rc.top) as f32, sc(5) as f32, if d_hov { pal.danger_hover.argb(255) } else { pal.danger_bg.argb(255) });
                                if d_hov {
                                    g.stroke_round_rect(del_rc.left as f32, del_rc.top as f32, sc(28) as f32, (del_rc.bottom - del_rc.top) as f32, sc(5) as f32, 1.2, pal.danger.argb(255));
                                }
                            }
                            Self::draw_text(mem_dc, "x", del_rc, pal.danger.colorref(), DT_CENTER);
                        }
                        y += row_h;
                        if y >= card_rc.top + sc(4) && y + row_h <= card_rc.bottom - sc(2) {
                            Self::draw_text(mem_dc, tr("  Громкость +/-", "  Volume +/-"), Rect { left: lx, top: y, right: lx + sc(160), bottom: y + row_h }, pal.text_dim.colorref(), DT_LEFT | DT_END_ELLIPSIS);
                            let mut bx = lx + sc(168);
                            for (slot, hint) in [
                                (HotkeySlot::DevUp(i), "+"),
                                (HotkeySlot::DevDown(i), "-"),
                            ] {
                                let brc = Rect { left: bx, top: y + sc(5), right: bx + sc(128), bottom: y + row_h - sc(5) };
                                let crc = Rect { left: bx + sc(130), top: y + sc(5), right: bx + sc(148), bottom: y + row_h - sc(5) };
                                let v = self.get_slot_str(&slot);
                                let disp = if self.recording.as_ref() == Some(&slot) { "...".to_string() } else if v.is_empty() { hint.to_string() } else { v.to_string() };
                                let active = self.recording.as_ref() == Some(&slot);
                                let b_idx = self.hits.len();
                                self.hits.push(Hit { rc: brc, action: HitAction::CaptureHotkey(slot.clone()) });
                                let c_idx = self.hits.len();
                                self.hits.push(Hit { rc: crc, action: HitAction::ClearHotkey(slot) });
                                let b_hov = hover_idx == Some(b_idx);
                                let c_hov = hover_idx == Some(c_idx);
                                if let Some(ref g) = gp {
                                    let bg = if active { pal.accent_soft.argb(255) } else if b_hov { pal.header_btn_hover.argb(255) } else { pal.header_btn_bg.argb(255) };
                                    g.fill_round_rect(brc.left as f32, brc.top as f32, sc(128) as f32, (brc.bottom - brc.top) as f32, sc(5) as f32, bg);
                                    g.stroke_round_rect(brc.left as f32, brc.top as f32, sc(128) as f32, (brc.bottom - brc.top) as f32, sc(5) as f32, if active || b_hov { 1.2 } else { 1.0 }, if active { pal.accent.argb(255) } else if b_hov { pal.border_hover.argb(255) } else { pal.border.argb(255) });
                                    g.fill_round_rect(crc.left as f32, crc.top as f32, sc(18) as f32, (crc.bottom - crc.top) as f32, sc(5) as f32, if c_hov { pal.danger_hover.argb(255) } else { pal.danger_bg.argb(255) });
                                    if c_hov {
                                        g.stroke_round_rect(crc.left as f32, crc.top as f32, sc(18) as f32, (crc.bottom - crc.top) as f32, sc(5) as f32, 1.2, pal.danger.argb(255));
                                    }
                                }
                                Self::draw_text(mem_dc, &disp, brc, pal.text.colorref(), DT_CENTER | DT_END_ELLIPSIS);
                                Self::draw_text(mem_dc, "x", crc, pal.danger.colorref(), DT_CENTER);
                                bx += sc(156);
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
                    draw_stepper(&mut self.hits, y, tr("Отступ по вертикали (px)", "Vertical indent (px)"), &format!("{}px", self.draft.osd_vertical_indent), StepId::OsdVIndent);
                    y += row_h;
                    draw_stepper(&mut self.hits, y, tr("Отступ по горизонтали (px)", "Horizontal indent (px)"), &format!("{}px", self.draft.osd_horizontal_indent), StepId::OsdHIndent);
                    y += row_h;
                    draw_stepper(&mut self.hits, y, tr("Время показа (с)", "Display time (s)"), &format!("{}s", self.draft.osd_display_sec), StepId::OsdSec);
                    y += row_h;
                    draw_toggle(&mut self.hits, y, tr("Реагировать на все изменения громкости", "React to all volume changes"), self.draft.osd_react_all, ToggleId::OsdReactAll);
                    y += row_h + sc(10);
                    if y >= card_rc.top + sc(4) && y + row_h <= card_rc.bottom - sc(2) {
                        let prc = Rect { left: lx, top: y + sc(2), right: lx + sc(210), bottom: y + row_h - sc(2) };
                        let p_idx = self.hits.len();
                        self.hits.push(Hit { rc: prc, action: HitAction::PreviewOsd });
                        let p_hov = hover_idx == Some(p_idx);
                        let p_prs = pressed_idx == Some(p_idx);
                        if let Some(ref g) = gp {
                            let bg = if p_prs { pal.header_btn_pressed.argb(255) } else if p_hov { pal.card_selected_hover.argb(255) } else { pal.accent_soft.argb(255) };
                            g.fill_round_rect(prc.left as f32, prc.top as f32, (prc.right - prc.left) as f32, (prc.bottom - prc.top) as f32, sc(6) as f32, bg);
                            g.stroke_round_rect(prc.left as f32, prc.top as f32, (prc.right - prc.left) as f32, (prc.bottom - prc.top) as f32, sc(6) as f32, if p_hov || p_prs { 1.3 } else { 1.0 }, pal.accent.argb(255));
                        }
                        SelectObject(mem_dc, f_bold);
                        Self::draw_text(mem_dc, tr("Показать пример OSD", "Preview OSD"), prc, pal.accent.colorref(), DT_CENTER);
                        SelectObject(mem_dc, f_body);
                    }
                }
                SettingsTab::DevicesAndLimits => {
                    draw_toggle(&mut self.hits, y, tr("Ограничение максимальной громкости", "Enable volume limit"), self.draft.volume_limit_enabled, ToggleId::VolumeLimitOn);
                    y += row_h;
                    draw_stepper(&mut self.hits, y, tr("Порог лимита (%)", "Volume limit (%)"), &format!("{}%", self.draft.volume_limit), StepId::VolumeLimit);
                    y += row_h;
                    draw_toggle(&mut self.hits, y, tr("Синхронизировать громкость приложений", "Sync app volumes"), self.draft.sync_app_volume, ToggleId::SyncAppVolume);
                    y += row_h;
                    draw_toggle(&mut self.hits, y, tr("Сохранять баланс каналов", "Prevent resetting volume balance"), self.draft.prevent_balance_reset, ToggleId::PreventBalance);
                    y += row_h;
                    draw_text_input(&mut self.hits, y, tr("Музыкальное приложение (exe)", "Music app name (exe)"), &self.draft.music_app_name, self.focused_text == Some(TextField::MusicAppName), TextField::MusicAppName);
                    y += row_h;
                    draw_stepper(&mut self.hits, y, tr("Автовыравнивание: цель (дБ)", "Auto-Leveler: target (dB)"), &format!("{} dB", self.draft.agc_target_db), StepId::AgcTargetDb);
                    y += row_h;
                    draw_stepper(&mut self.hits, y, tr("Автовыравнивание: макс. усиление", "Auto-Leveler: max boost"), &format!("+{} dB", self.draft.agc_max_boost_db), StepId::AgcMaxBoostDb);
                    y += row_h;
                    draw_stepper(&mut self.hits, y, tr("Автовыравнивание: макс. ослабление", "Auto-Leveler: max cut"), &format!("-{} dB", self.draft.agc_max_cut_db), StepId::AgcMaxCutDb);
                    y += row_h + sc(8);
                    SelectObject(mem_dc, f_bold);
                    Self::draw_text(mem_dc, tr("Устройства в цикле переключения:", "Devices in cycle list:"), Rect { left: lx, top: y, right: rx, bottom: y + row_h }, pal.text_dim.colorref(), DT_LEFT);
                    SelectObject(mem_dc, f_body);
                    y += row_h;
                    // Render checked cycle devices first in exact cycle order with ^ / v reorder buttons.
                    let cycle_len = self.draft.cycle_devices.len();
                    for cpos in 0..cycle_len {
                        if y >= card_rc.top + sc(4) && y + row_h <= card_rc.bottom - sc(2) {
                            let entry_id = self.draft.cycle_devices[cpos].id.clone();
                            let entry_name = self.devices.iter().find(|d| d.id == entry_id).map(|d| d.name.clone()).unwrap_or_else(|| self.draft.cycle_devices[cpos].name.clone());
                            let dev_idx_opt = self.devices.iter().position(|d| d.id == entry_id);
                            let row_rc = Rect { left: lx, top: y, right: rx - sc(68), bottom: y + row_h };
                            let r_idx = self.hits.len();
                            if let Some(didx) = dev_idx_opt {
                                self.hits.push(Hit { rc: row_rc, action: HitAction::ToggleCycleDevice(didx) });
                            }
                            let up_rc = Rect { left: rx - sc(60), top: y + sc(5), right: rx - sc(32), bottom: y + row_h - sc(5) };
                            let dn_rc = Rect { left: rx - sc(28), top: y + sc(5), right: rx, bottom: y + row_h - sc(5) };
                            let up_idx = self.hits.len();
                            if cpos > 0 {
                                self.hits.push(Hit { rc: up_rc, action: HitAction::MoveCycleDevice(cpos, -1) });
                            }
                            let dn_idx = self.hits.len();
                            if cpos + 1 < cycle_len {
                                self.hits.push(Hit { rc: dn_rc, action: HitAction::MoveCycleDevice(cpos, 1) });
                            }
                            let r_hov = dev_idx_opt.is_some() && hover_idx == Some(r_idx);
                            let r_prs = dev_idx_opt.is_some() && pressed_idx == Some(r_idx);
                            if (r_hov || r_prs) && gp.is_some() {
                                let g = gp.as_ref().unwrap();
                                g.fill_round_rect((lx - sc(6)) as f32, (y + sc(2)) as f32, (rx - lx + sc(12)) as f32, (row_h - sc(4)) as f32, sc(6) as f32, if r_prs { pal.header_btn_pressed.argb(255) } else { pal.card_hover.argb(255) });
                                g.stroke_round_rect((lx - sc(6)) as f32, (y + sc(2)) as f32, (rx - lx + sc(12)) as f32, (row_h - sc(4)) as f32, sc(6) as f32, 1.0, if r_prs { pal.accent.argb(255) } else { pal.border_hover.argb(255) });
                            }
                            let box_rc = Rect { left: lx, top: y + sc(7), right: lx + sc(18), bottom: y + sc(25) };
                            if let Some(ref g) = gp {
                                g.fill_round_rect(box_rc.left as f32, box_rc.top as f32, sc(18) as f32, sc(18) as f32, sc(4) as f32, pal.accent.argb(255));
                                let u_hov = cpos > 0 && hover_idx == Some(up_idx);
                                let d_hov = cpos + 1 < cycle_len && hover_idx == Some(dn_idx);
                                g.fill_round_rect(up_rc.left as f32, up_rc.top as f32, sc(28) as f32, (up_rc.bottom - up_rc.top) as f32, sc(5) as f32, if u_hov { pal.header_btn_hover.argb(255) } else { pal.header_btn_bg.argb(255) });
                                g.stroke_round_rect(up_rc.left as f32, up_rc.top as f32, sc(28) as f32, (up_rc.bottom - up_rc.top) as f32, sc(5) as f32, 1.0, if u_hov { pal.border_hover.argb(255) } else { pal.border.argb(255) });
                                g.fill_round_rect(dn_rc.left as f32, dn_rc.top as f32, sc(28) as f32, (dn_rc.bottom - dn_rc.top) as f32, sc(5) as f32, if d_hov { pal.header_btn_hover.argb(255) } else { pal.header_btn_bg.argb(255) });
                                g.stroke_round_rect(dn_rc.left as f32, dn_rc.top as f32, sc(28) as f32, (dn_rc.bottom - dn_rc.top) as f32, sc(5) as f32, 1.0, if d_hov { pal.border_hover.argb(255) } else { pal.border.argb(255) });
                            }
                            Self::draw_text(mem_dc, "v", box_rc, pal.text_on_accent.colorref(), DT_CENTER);
                            Self::draw_text(mem_dc, "^", up_rc, if cpos > 0 { pal.text.colorref() } else { pal.text_dim.colorref() }, DT_CENTER);
                            Self::draw_text(mem_dc, "v", dn_rc, if cpos + 1 < cycle_len { pal.text.colorref() } else { pal.text_dim.colorref() }, DT_CENTER);
                            Self::draw_text(mem_dc, &format!("{}. {}", cpos + 1, entry_name), Rect { left: lx + sc(28), top: y, right: rx - sc(68), bottom: y + row_h }, pal.text.colorref(), DT_LEFT | DT_END_ELLIPSIS);
                        }
                        y += row_h;
                    }
                    for (idx, dev) in self.devices.iter().enumerate() {
                        if self.draft.cycle_devices.iter().any(|e| e.id == dev.id) {
                            continue;
                        }
                        if y >= card_rc.top + sc(4) && y + row_h <= card_rc.bottom - sc(2) {
                            let row_rc = Rect { left: lx, top: y, right: rx, bottom: y + row_h };
                            let r_idx = self.hits.len();
                            self.hits.push(Hit { rc: row_rc, action: HitAction::ToggleCycleDevice(idx) });
                            let r_hov = hover_idx == Some(r_idx);
                            let r_prs = pressed_idx == Some(r_idx);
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
                    // Per-device custom icons (mixer & tray)
                    y += sc(8);
                    if y >= card_rc.top + sc(4) && y + row_h <= card_rc.bottom - sc(2) {
                        SelectObject(mem_dc, f_bold);
                        Self::draw_text(
                            mem_dc,
                            tr("Иконки устройств (панель и трей):", "Device icons (mixer & tray):"),
                            Rect { left: lx, top: y, right: rx, bottom: y + row_h },
                            pal.text_dim.colorref(),
                            DT_LEFT,
                        );
                        SelectObject(mem_dc, f_body);
                    }
                    y += row_h;
                    let ico_sz = sc(18).max(16);
                    for idx in 0..self.devices.len() {
                        if y >= card_rc.top + sc(4) && y + row_h <= card_rc.bottom - sc(2) {
                            let (dev_id, dev_name, dev_ip, dev_ff) = {
                                let d = &self.devices[idx];
                                (d.id.clone(), d.name.clone(), d.icon_path.clone(), d.form_factor)
                            };
                            let spec = self.draft.get_device_icon_spec(&dev_id).to_string();
                            let key = (idx, spec.clone(), ico_sz);
                            let hicon = *self
                                .dev_icon_previews
                                .entry(key)
                                .or_insert_with(|| icons::load_device_hicon(&spec, &dev_ip, dev_ff, ico_sz));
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
                                Rect { left: lx + sc(26), top: y, right: rx - sc(182), bottom: y + row_h },
                                pal.text.colorref(),
                                DT_LEFT | DT_END_ELLIPSIS,
                            );
                            let brc = Rect { left: rx - sc(174), top: y + sc(4), right: rx, bottom: y + row_h - sc(4) };
                            let b_idx = self.hits.len();
                            self.hits.push(Hit { rc: brc, action: HitAction::PickDeviceIcon(idx) });
                            let b_hov = hover_idx == Some(b_idx);
                            let b_prs = pressed_idx == Some(b_idx);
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
                        }
                        y += row_h;
                    }
                }
            }

            self.max_scroll = (y + row_h + self.scroll_y - (card_rc.bottom - sc(8))).max(0);
            if self.scroll_y > self.max_scroll {
                self.scroll_y = self.max_scroll;
            }

            // Bottom Reset / Cancel / Save bar
            SelectObject(mem_dc, f_bold);
            let reset_rc = Rect { left: sc(20), top: h - sc(48), right: sc(130), bottom: h - sc(14) };
            let cancel_rc = Rect { left: w - sc(248), top: h - sc(48), right: w - sc(140), bottom: h - sc(14) };
            let save_rc = Rect { left: w - sc(130), top: h - sc(48), right: w - sc(20), bottom: h - sc(14) };
            let reset_idx = self.hits.len();
            self.hits.push(Hit { rc: reset_rc, action: HitAction::ResetDefaults });
            let cancel_idx = self.hits.len();
            self.hits.push(Hit { rc: cancel_rc, action: HitAction::Cancel });
            let save_idx = self.hits.len();
            self.hits.push(Hit { rc: save_rc, action: HitAction::SaveAndApply });
            if let Some(ref g) = gp {
                let r_hov = hover_idx == Some(reset_idx);
                let r_prs = pressed_idx == Some(reset_idx);
                let rbg = if r_prs { pal.danger_hover.argb(255) } else if r_hov { pal.danger_hover.argb(255) } else { pal.danger_bg.argb(255) };
                g.fill_round_rect(reset_rc.left as f32, reset_rc.top as f32, sc(110) as f32, sc(34) as f32, sc(6) as f32, rbg);
                if r_hov || r_prs {
                    g.stroke_round_rect(reset_rc.left as f32, reset_rc.top as f32, sc(110) as f32, sc(34) as f32, sc(6) as f32, 1.2, pal.danger.argb(255));
                }
                let c_hov = hover_idx == Some(cancel_idx);
                let c_prs = pressed_idx == Some(cancel_idx);
                let cbg = if c_prs { pal.header_btn_pressed.argb(255) } else if c_hov { pal.header_btn_hover.argb(255) } else { pal.header_btn_bg.argb(255) };
                g.fill_round_rect(cancel_rc.left as f32, cancel_rc.top as f32, sc(108) as f32, sc(34) as f32, sc(6) as f32, cbg);
                g.stroke_round_rect(cancel_rc.left as f32, cancel_rc.top as f32, sc(108) as f32, sc(34) as f32, sc(6) as f32, if c_hov || c_prs { 1.2 } else { 1.0 }, if c_prs { pal.accent.argb(255) } else if c_hov { pal.border_hover.argb(255) } else { pal.border.argb(255) });
                let s_hov = hover_idx == Some(save_idx);
                let s_prs = pressed_idx == Some(save_idx);
                let sbg = if s_prs { pal.border_selected.argb(220) } else if s_hov { pal.accent_hover.argb(255) } else { pal.accent.argb(255) };
                g.fill_round_rect(save_rc.left as f32, save_rc.top as f32, sc(110) as f32, sc(34) as f32, sc(6) as f32, sbg);
            }
            Self::draw_text(mem_dc, tr("Сбросить", "Reset"), reset_rc, pal.danger.colorref(), DT_CENTER);
            Self::draw_text(mem_dc, tr("Отмена", "Cancel"), cancel_rc, pal.text.colorref(), DT_CENTER);
            Self::draw_text(mem_dc, tr("Сохранить", "Save"), save_rc, pal.text_on_accent.colorref(), DT_CENTER);

            drop(gp);
            SelectObject(mem_dc, f_old);
            DeleteObject(f_title);
            DeleteObject(f_body);
            DeleteObject(f_bold);

            BitBlt(screen_dc, 0, 0, w, h, mem_dc, 0, 0, SRCCOPY);
            SelectObject(mem_dc, old_bm);
            DeleteObject(bm);
            DeleteDC(mem_dc);
            EndPaint(self.hwnd, &ps);
        }
    }
}

unsafe extern "system" fn settings_wnd_proc(hwnd: *mut c_void, msg: u32, w: usize, l: isize) -> isize {
    if msg == WM_CLOSE {
        DestroyWindow(hwnd);
        return 0;
    }
    if msg == WM_DESTROY {
        if !SETTINGS.is_null() {
            let mut owned = Box::from_raw(SETTINGS);
            SETTINGS = ptr::null_mut();
            owned.clear_dev_icon_previews();
            (owned.on_close)();
        }
        return 0;
    }
    if msg == WM_DPICHANGED {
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
    if SETTINGS.is_null() {
        return DefWindowProcW(hwnd, msg, w, l);
    }
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let st = &mut *SETTINGS;
            st.paint();
            0
        }
        WM_SETCURSOR => {
            if (l as u32 & 0xFFFF) == HTCLIENT {
                let st = &*SETTINGS;
                let mut pt = Point::default();
                GetCursorPos(&mut pt);
                ScreenToClient(hwnd, &mut pt);
                let cid = if let Some(hit) = st.hits.iter().find(|h| in_rect(h.rc, pt.x, pt.y)) {
                    match hit.action {
                        HitAction::FocusText(_) => IDC_IBEAM,
                        _ => IDC_HAND,
                    }
                } else {
                    IDC_ARROW
                };
                let hc = LoadCursorW(ptr::null_mut(), cid);
                if !hc.is_null() {
                    SetCursor(hc);
                }
                return 1;
            }
            DefWindowProcW(hwnd, msg, w, l)
        }
        WM_MOUSEMOVE => {
            let st = &mut *SETTINGS;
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
            let nh = st.hits.iter().position(|hit| in_rect(hit.rc, x, y));
            if nh != st.hover_idx {
                st.hover_idx = nh;
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            0
        }
        WM_MOUSELEAVE => {
            let st = &mut *SETTINGS;
            st.tracking_mouse = false;
            if st.hover_idx.is_some() || st.pressed_idx.is_some() {
                st.hover_idx = None;
                st.pressed_idx = None;
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            0
        }
        WM_LBUTTONDOWN => {
            // Drop &mut *SETTINGS before invoking on_save or posting WM_CLOSE (prevents UAF/reentrancy).
            let post_act = {
                let st = &mut *SETTINGS;
                let x = (l as u32 & 0xFFFF) as i16 as i32;
                let y = ((l as u32 >> 16) & 0xFFFF) as i16 as i32;
                let hit_pos = st.hits.iter().position(|hit| in_rect(hit.rc, x, y));
                st.pressed_idx = hit_pos;
                if let Some(pos) = hit_pos {
                    let act = st.hits[pos].action.clone();
                    InvalidateRect(hwnd, ptr::null(), 0);
                    st.handle_action(act)
                } else {
                    st.recording = None;
                    st.focused_text = None;
                    InvalidateRect(hwnd, ptr::null(), 0);
                    None
                }
            };
            if let Some(pa) = post_act {
                match pa {
                    PostAction::CloseOnly => {
                        PostMessageW(hwnd, WM_CLOSE, 0, 0);
                    }
                    PostAction::SaveAndClose(cb, cfg) => {
                        cb(cfg);
                        PostMessageW(hwnd, WM_CLOSE, 0, 0);
                    }
                    PostAction::PickAppToAdd => {
                        let candidates: Vec<(String, String)> = {
                            let st = &*SETTINGS;
                            audio::list_sessions(None, &st.draft)
                                .unwrap_or_default()
                                .into_iter()
                                .filter(|s| !s.is_system_sounds && !st.draft.app_hotkeys.iter().any(|h| h.target_key == s.key))
                                .map(|s| (s.key, s.display_name))
                                .collect()
                        };
                        if !candidates.is_empty() {
                            let menu = CreatePopupMenu();
                            if !menu.is_null() {
                                for (i, (_, label)) in candidates.iter().enumerate() {
                                    AppendMenuW(menu, MF_STRING, 100 + i, wide(label).as_ptr());
                                }
                                let mut pt = Point::default();
                                GetCursorPos(&mut pt);
                                SetForegroundWindow(hwnd);
                                let cmd = TrackPopupMenu(menu, TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD, pt.x, pt.y, 0, hwnd, ptr::null()) as usize;
                                PostMessageW(hwnd, WM_NULL, 0, 0);
                                DestroyMenu(menu);
                                if cmd >= 100 && !SETTINGS.is_null() {
                                    if let Some((key, label)) = candidates.get(cmd - 100) {
                                        let st = &mut *SETTINGS;
                                        if !st.draft.app_hotkeys.iter().any(|h| h.target_key == *key) {
                                            st.draft.app_hotkeys.push(EntityHotkey {
                                                target_key: key.clone(),
                                                label: label.clone(),
                                                primary_hotkey: String::new(),
                                                secondary_hotkey: String::new(),
                                                mute_hotkey: String::new(),
                                                vol_up_hotkey: String::new(),
                                                vol_down_hotkey: String::new(),
                                            });
                                            InvalidateRect(hwnd, ptr::null(), 0);
                                        }
                                    }
                                }
                            }
                        }
                    }
                    PostAction::PickDeviceToAdd => {
                        let candidates: Vec<(String, String)> = {
                            let st = &*SETTINGS;
                            st.devices
                                .iter()
                                .filter(|d| !st.draft.device_hotkeys.iter().any(|h| h.target_key == d.id))
                                .map(|d| (d.id.clone(), d.name.clone()))
                                .collect()
                        };
                        if !candidates.is_empty() {
                            let menu = CreatePopupMenu();
                            if !menu.is_null() {
                                for (i, (_, label)) in candidates.iter().enumerate() {
                                    AppendMenuW(menu, MF_STRING, 200 + i, wide(label).as_ptr());
                                }
                                let mut pt = Point::default();
                                GetCursorPos(&mut pt);
                                SetForegroundWindow(hwnd);
                                let cmd = TrackPopupMenu(menu, TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD, pt.x, pt.y, 0, hwnd, ptr::null()) as usize;
                                PostMessageW(hwnd, WM_NULL, 0, 0);
                                DestroyMenu(menu);
                                if cmd >= 200 && !SETTINGS.is_null() {
                                    if let Some((id, label)) = candidates.get(cmd - 200) {
                                        let st = &mut *SETTINGS;
                                        if !st.draft.device_hotkeys.iter().any(|h| h.target_key == *id) {
                                            st.draft.device_hotkeys.push(EntityHotkey {
                                                target_key: id.clone(),
                                                label: label.clone(),
                                                primary_hotkey: String::new(),
                                                secondary_hotkey: String::new(),
                                                mute_hotkey: String::new(),
                                                vol_up_hotkey: String::new(),
                                                vol_down_hotkey: String::new(),
                                            });
                                            InvalidateRect(hwnd, ptr::null(), 0);
                                        }
                                    }
                                }
                            }
                        }
                    }
                    PostAction::PickDeviceIcon(dev_idx) => {
                        let info_opt = {
                            let st = &*SETTINGS;
                            st.devices.get(dev_idx).map(|d| {
                                (
                                    d.id.clone(),
                                    st.draft.get_device_icon_spec(&d.id).to_string(),
                                    st.draft.language == AppLang::En,
                                )
                            })
                        };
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
                                if !SETTINGS.is_null() {
                                    if cmd >= 300 && cmd < 300 + icons::ICON_PRESETS.len() {
                                        let preset_id = icons::ICON_PRESETS[cmd - 300].0;
                                        let st = &mut *SETTINGS;
                                        st.draft.set_device_icon_spec(&dev_id, preset_id.to_string());
                                        st.clear_dev_icon_previews();
                                        InvalidateRect(hwnd, ptr::null(), 0);
                                    } else if cmd == 350 {
                                        if let Some(chosen) = icons::pick_ico_file_dialog(hwnd, is_en) {
                                            let st = &mut *SETTINGS;
                                            st.draft.set_device_icon_spec(&dev_id, format!("file:{chosen}"));
                                            st.clear_dev_icon_previews();
                                            InvalidateRect(hwnd, ptr::null(), 0);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            0
        }
        WM_LBUTTONUP => {
            let st = &mut *SETTINGS;
            if st.pressed_idx.is_some() {
                st.pressed_idx = None;
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            0
        }
        WM_MOUSEWHEEL => {
            let st = &mut *SETTINGS;
            let delta = ((w >> 16) & 0xFFFF) as i16 as i32;
            st.scroll_y = (st.scroll_y - delta / 3).clamp(0, st.max_scroll);
            InvalidateRect(hwnd, ptr::null(), 0);
            0
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let should_close = {
                let st = &mut *SETTINGS;
                if let Some(slot) = st.recording.clone() {
                    if w == VK_ESCAPE {
                        st.recording = None;
                    } else {
                        let mut mods = 0u32;
                        if GetKeyState(VK_CONTROL) < 0 { mods |= MOD_CONTROL; }
                        if GetKeyState(VK_MENU) < 0 { mods |= MOD_ALT; }
                        if GetKeyState(VK_SHIFT) < 0 { mods |= MOD_SHIFT; }
                        if GetKeyState(VK_LWIN) < 0 || GetKeyState(VK_RWIN) < 0 { mods |= MOD_WIN; }
                        if let Some(hk) = format_hotkey_from_vk(mods, w as u32) {
                            st.set_slot_str(slot, hk);
                            st.recording = None;
                        }
                    }
                    InvalidateRect(hwnd, ptr::null(), 0);
                    false
                } else if st.focused_text.is_some() && (w == VK_ESCAPE || w == VK_RETURN) {
                    st.focused_text = None;
                    InvalidateRect(hwnd, ptr::null(), 0);
                    false
                } else {
                    w == VK_ESCAPE
                }
            };
            if should_close {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            }
            0
        }
        WM_CHAR => {
            let st = &mut *SETTINGS;
            if let Some(tf) = st.focused_text.clone() {
                let target = match tf {
                    TextField::SystemSoundsName => &mut st.draft.system_sounds_name,
                    TextField::MusicAppName => &mut st.draft.music_app_name,
                };
                if w == VK_BACK {
                    target.pop();
                } else if w >= 0x20 && w != 0x7F {
                    if let Some(ch) = char::from_u32(w as u32) {
                        if target.chars().count() < 48 {
                            target.push(ch);
                        }
                    }
                }
                InvalidateRect(hwnd, ptr::null(), 0);
                return 0;
            }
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
}
