use crate::agc::{KWeightFilter, LufsWindow};
use crate::config::{AppConfig, CycleDeviceEntry, DeviceMicLink};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{fence, AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

#[repr(C)]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

#[repr(C)]
#[derive(Copy, Clone, PartialEq, Eq)]
struct PropertyKey {
    fmtid: Guid,
    pid: u32,
}

#[repr(C)]
struct PropVariant {
    vt: u16,
    r1: u16,
    r2: u16,
    r3: u16,
    val: usize,
    val2: usize,
}

const CLSCTX_ALL: u32 = 23;
const COINIT_APARTMENTTHREADED: u32 = 0x2;
const COINIT_MULTITHREADED: u32 = 0x0;
const RPC_E_CHANGED_MODE: i32 = 0x8001_0106u32 as i32;
const E_RENDER: i32 = 0;
const E_CAPTURE: i32 = 1;
const DEVICE_STATE_ACTIVE: u32 = 1;
const STGM_READ: u32 = 0;
const VT_UI4: u16 = 19;
const VT_LPWSTR: u16 = 31;
const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
const E_NOTFOUND: i32 = 0x8007_0490u32 as i32;
const E_NOINTERFACE: i32 = 0x8000_4002u32 as i32;
const AUDCLNT_SHAREMODE_SHARED: u32 = 0;
const AUDCLNT_STREAMFLAGS_LOOPBACK: u32 = 0x0002_0000;
const AUDCLNT_STREAMFLAGS_EVENTCALLBACK: u32 = 0x0004_0000;
const AUDCLNT_BUFFERFLAGS_SILENT: u32 = 0x2;
const AUDCLNT_BUFFER_EMPTY: i32 = 0x0889_0001;
const AUDCLNT_E_DEVICE_INVALIDATED: i32 = 0x8889_0004u32 as i32;
const AUDCLNT_E_SERVICE_NOT_RUNNING: i32 = 0x8889_0010u32 as i32;
const HKEY_LOCAL_MACHINE: isize = -2147483646;
const KEY_READ: u32 = 0x20019;
const REG_DWORD: u32 = 4;
const REG_BINARY: u32 = 3;
const WAVE_FORMAT_PCM: u16 = 1;
const WAVE_FORMAT_IEEE_FLOAT: u16 = 3;
const WAVE_FORMAT_EXTENSIBLE: u16 = 0xFFFE;

pub const AUDIO_EV_DEVICES: u32 = 1;
pub const AUDIO_EV_DEFAULT: u32 = 2;
pub const AUDIO_EV_SESSIONS: u32 = 4;

pub const OUR_EVENT_CONTEXT: Guid = Guid {
    data1: 0x7A4F9E21,
    data2: 0x3C8B,
    data3: 0x4D1E,
    data4: [0x9F, 0x22, 0x6A, 0x84, 0xC1, 0x05, 0xB3, 0xE7],
};

const IID_I_UNKNOWN: Guid = Guid {
    data1: 0x00000000,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};
const IID_IMM_NOTIFICATION_CLIENT: Guid = Guid {
    data1: 0x7991EEC9,
    data2: 0x7E89,
    data3: 0x4D85,
    data4: [0x83, 0x90, 0x6C, 0x70, 0x3C, 0xEC, 0x60, 0xC0],
};
const IID_I_AUDIO_ENDPOINT_VOLUME_CALLBACK: Guid = Guid {
    data1: 0x657804FA,
    data2: 0xD6AD,
    data3: 0x4496,
    data4: [0x8A, 0x60, 0x35, 0x27, 0x52, 0xAF, 0x4F, 0x89],
};
const IID_I_AUDIO_SESSION_NOTIFICATION: Guid = Guid {
    data1: 0x641DD20B,
    data2: 0x4D41,
    data3: 0x49CC,
    data4: [0xAB, 0xA3, 0x17, 0x4B, 0x94, 0x77, 0xBB, 0x08],
};

const CLSID_MM_DEVICE_ENUMERATOR: Guid = Guid {
    data1: 0xBCDE0395,
    data2: 0xE52F,
    data3: 0x467C,
    data4: [0x8E, 0x3D, 0xC4, 0x57, 0x92, 0x91, 0x69, 0x2E],
};
const IID_IMM_DEVICE_ENUMERATOR: Guid = Guid {
    data1: 0xA95664D2,
    data2: 0x9614,
    data3: 0x4F35,
    data4: [0xA7, 0x46, 0xDE, 0x8D, 0xB6, 0x36, 0x17, 0xE6],
};
const IID_I_AUDIO_ENDPOINT_VOLUME: Guid = Guid {
    data1: 0x5CDF2C82,
    data2: 0x841E,
    data3: 0x4546,
    data4: [0x97, 0x22, 0x0C, 0xF7, 0x40, 0x78, 0x22, 0x9A],
};
const IID_I_AUDIO_SESSION_MANAGER2: Guid = Guid {
    data1: 0x77AA99A0,
    data2: 0x1BD6,
    data3: 0x484F,
    data4: [0x8B, 0xC7, 0x2C, 0x65, 0x4C, 0x9A, 0x9B, 0x6F],
};
const IID_I_AUDIO_SESSION_CONTROL2: Guid = Guid {
    data1: 0xBFB7FF88,
    data2: 0x7239,
    data3: 0x4FC9,
    data4: [0x8F, 0xA2, 0x07, 0xC9, 0x50, 0xBE, 0x9C, 0x6D],
};
const IID_I_SIMPLE_AUDIO_VOLUME: Guid = Guid {
    data1: 0x87CE5498,
    data2: 0x68D6,
    data3: 0x44E5,
    data4: [0x92, 0x15, 0x6D, 0xA4, 0x7E, 0xF8, 0x83, 0xD8],
};
const IID_I_CHANNEL_AUDIO_VOLUME: Guid = Guid {
    data1: 0x1C158861,
    data2: 0xB533,
    data3: 0x4B30,
    data4: [0xB1, 0xCF, 0xE8, 0x53, 0xE5, 0x1C, 0x59, 0xB8],
};
const CLSID_POLICY_CONFIG_CLIENT: Guid = Guid {
    data1: 0x870AF99C,
    data2: 0x171D,
    data3: 0x4F9E,
    data4: [0xAF, 0x0D, 0xE6, 0x3D, 0xF4, 0x0C, 0x2B, 0xC9],
};
const IID_I_POLICY_CONFIG: Guid = Guid {
    data1: 0xF8679F50,
    data2: 0x850A,
    data3: 0x41CF,
    data4: [0x9C, 0x72, 0x43, 0x0F, 0x29, 0x02, 0x90, 0xC8],
};
const IID_I_AUDIO_METER_INFORMATION: Guid = Guid {
    data1: 0xC02216F6,
    data2: 0x8C67,
    data3: 0x4B5B,
    data4: [0x9D, 0x00, 0xD0, 0x08, 0xE7, 0x3E, 0x00, 0x64],
};
const IID_I_AUDIO_CLIENT: Guid = Guid {
    data1: 0x1CB9AD4C,
    data2: 0xDBFA,
    data3: 0x4C32,
    data4: [0xB1, 0x78, 0xC2, 0xF5, 0x68, 0xA7, 0x03, 0xB2],
};
const IID_I_AUDIO_CAPTURE_CLIENT: Guid = Guid {
    data1: 0xC8ADBD64,
    data2: 0xE71E,
    data3: 0x48A0,
    data4: [0xA4, 0xDE, 0x18, 0x5C, 0x39, 0x5C, 0xD3, 0x17],
};
const KSDATAFORMAT_SUBTYPE_IEEE_FLOAT: Guid = Guid {
    data1: 0x00000003,
    data2: 0x0000,
    data3: 0x0010,
    data4: [0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71],
};
const KSDATAFORMAT_SUBTYPE_PCM: Guid = Guid {
    data1: 0x00000001,
    data2: 0x0000,
    data3: 0x0010,
    data4: [0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71],
};

#[repr(C, packed)]
#[derive(Copy, Clone)]
struct WaveFormatEx {
    w_format_tag: u16,
    n_channels: u16,
    n_samples_per_sec: u32,
    n_avg_bytes_per_sec: u32,
    n_block_align: u16,
    w_bits_per_sample: u16,
    cb_size: u16,
}

#[repr(C, packed)]
#[derive(Copy, Clone)]
struct WaveFormatExtensible {
    format: WaveFormatEx,
    samples: u16,
    dw_channel_mask: u32,
    sub_format: Guid,
}
const PKEY_DEVICE_FRIENDLY_NAME: PropertyKey = PropertyKey {
    fmtid: Guid {
        data1: 0xA45C254E,
        data2: 0xDF1C,
        data3: 0x4EFD,
        data4: [0x80, 0x20, 0x67, 0xD1, 0x46, 0xA8, 0x50, 0xE0],
    },
    pid: 14,
};
const PKEY_DEVICE_CLASS_ICON_PATH: PropertyKey = PropertyKey {
    fmtid: Guid {
        data1: 0x259ABFFC,
        data2: 0x50A7,
        data3: 0x47CE,
        data4: [0xAF, 0x08, 0x68, 0xC9, 0xA7, 0xD7, 0x33, 0x66],
    },
    pid: 12,
};
const PKEY_AUDIO_ENDPOINT_FORM_FACTOR: PropertyKey = PropertyKey {
    fmtid: Guid {
        data1: 0x1DA5D803,
        data2: 0xD492,
        data3: 0x4EDD,
        data4: [0x8C, 0x23, 0xE0, 0xC0, 0xFF, 0xEE, 0x7F, 0x0E],
    },
    pid: 0,
};

#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(pv_reserved: *mut c_void, dw_co_init: u32) -> i32;
    fn CoUninitialize();
    fn CoCreateInstance(
        rclsid: *const Guid,
        p_unk_outer: *mut c_void,
        dw_cls_context: u32,
        riid: *const Guid,
        ppv: *mut *mut c_void,
    ) -> i32;
    fn CoTaskMemFree(pv: *mut c_void);
    fn PropVariantClear(pvar: *mut PropVariant) -> i32;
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

#[link(name = "kernel32")]
extern "system" {
    fn OpenProcess(desired_access: u32, inherit_handle: i32, process_id: u32) -> *mut c_void;
    fn QueryFullProcessImageNameW(
        h_process: *mut c_void,
        flags: u32,
        exe_name: *mut u16,
        size: *mut u32,
    ) -> i32;
    fn CloseHandle(h_object: *mut c_void) -> i32;
    fn GetTickCount64() -> u64;
    fn CreateEventW(
        attrs: *mut c_void,
        manual_reset: i32,
        initial_state: i32,
        name: *const u16,
    ) -> *mut c_void;
    fn SetEvent(h_event: *mut c_void) -> i32;
    fn WaitForMultipleObjects(
        count: u32,
        handles: *const *mut c_void,
        wait_all: i32,
        milliseconds: u32,
    ) -> u32;
}

#[link(name = "user32")]
extern "system" {
    fn GetForegroundWindow() -> *mut c_void;
    fn GetWindowThreadProcessId(hwnd: *mut c_void, lpdw_process_id: *mut u32) -> u32;
    fn PostMessageW(hwnd: *mut c_void, msg: u32, w: usize, l: isize) -> i32;
}

pub struct ComPtr(*mut c_void);

impl ComPtr {
    unsafe fn from_raw(ptr: *mut c_void) -> Option<Self> {
        if ptr.is_null() {
            None
        } else {
            Some(Self(ptr))
        }
    }

    unsafe fn vtbl(&self, idx: usize) -> *mut c_void {
        let vtable = *(self.0 as *const *const *mut c_void);
        *vtable.add(idx)
    }

    unsafe fn query_interface(&self, iid: &Guid) -> Result<ComPtr, i32> {
        type FnQI = unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32;
        let func: FnQI = std::mem::transmute(self.vtbl(0));
        let mut out: *mut c_void = ptr::null_mut();
        let hr = func(self.0, iid, &mut out);
        if hr < 0 || out.is_null() {
            Err(hr)
        } else {
            Ok(ComPtr(out))
        }
    }

    #[inline]
    unsafe fn clone_ref(&self) -> ComPtr {
        type FnAddRef = unsafe extern "system" fn(*mut c_void) -> u32;
        let func: FnAddRef = std::mem::transmute(self.vtbl(1));
        let _ = func(self.0);
        ComPtr(self.0)
    }
}

impl Drop for ComPtr {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                type FnRelease = unsafe extern "system" fn(*mut c_void) -> u32;
                let func: FnRelease = std::mem::transmute(self.vtbl(2));
                let _ = func(self.0);
            }
            self.0 = ptr::null_mut();
        }
    }
}

pub fn init_com() -> Result<(), i32> {
    let hr = unsafe { CoInitializeEx(ptr::null_mut(), COINIT_APARTMENTTHREADED) };
    if hr >= 0 || hr == RPC_E_CHANGED_MODE {
        Ok(())
    } else {
        Err(hr)
    }
}

unsafe fn wide_ptr_to_string(p: *const u16) -> String {
    if p.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    while *p.add(len) != 0 {
        len += 1;
    }
    String::from_utf16_lossy(std::slice::from_raw_parts(p, len))
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Unicode-aware lowercase matching for Cyrillic device names and paths.
pub fn unicode_key(s: &str) -> String {
    s.to_lowercase()
}

pub fn match_device_name(device_name: &str, needle: &str) -> bool {
    !needle.is_empty() && unicode_key(device_name).contains(&unicode_key(needle))
}

pub fn classify_device_glyph_ex(name: &str, form_factor: u32, icon_path: &str) -> u16 {
    if matches!(form_factor, 3 | 5) {
        return 0xE7F6; // Headphones / Headset
    }
    if form_factor == 9 {
        return 0xE7F4; // DisplayMonitor / HDMI
    }
    let ip_low = icon_path.to_ascii_lowercase();
    if ip_low.contains("-3011") || ip_low.contains("-3015") {
        return 0xE7F6;
    }
    if ip_low.contains("-3017") {
        return 0xE7F4;
    }
    if ip_low.contains("-3050") {
        return 0xE702;
    }
    classify_device_glyph(name)
}

pub fn classify_device_glyph(name: &str) -> u16 {
    let low = unicode_key(name);
    if low.contains("headphone") || low.contains("headset") || low.contains("наушник") || low.contains("гарнитур") || low.contains("airpods") {
        0xE7F6 // Headphone
    } else if low.contains("bluetooth") || low.contains("stereo") || low.contains("станци") || low.contains("алис") || low.contains("jbl") {
        0xE702 // Bluetooth
    } else if low.contains("hdmi") || low.contains("display") || low.contains("nvidia") || low.contains("monitor") || low.contains("телевизор") {
        0xE7F4 // TVMonitor
    } else {
        0xE7F5 // Speakers
    }
}

fn create_enumerator() -> Result<ComPtr, i32> {
    let mut raw: *mut c_void = ptr::null_mut();
    let hr = unsafe {
        CoCreateInstance(
            &CLSID_MM_DEVICE_ENUMERATOR,
            ptr::null_mut(),
            CLSCTX_ALL,
            &IID_IMM_DEVICE_ENUMERATOR,
            &mut raw,
        )
    };
    if hr < 0 {
        return Err(hr);
    }
    unsafe { ComPtr::from_raw(raw).ok_or(-1) }
}

thread_local! {
    static CACHED_ENUM: RefCell<Option<ComPtr>> = const { RefCell::new(None) };
    static PID_EXE_CACHE: RefCell<HashMap<u32, (Option<String>, u64)>> = RefCell::new(HashMap::new());
}

pub fn cleanup_com_thread() {
    CACHED_ENUM.with(|cell| {
        let _ = cell.borrow_mut().take();
    });
    PID_EXE_CACHE.with(|cell| {
        cell.borrow_mut().clear();
    });
    unsafe { CoUninitialize() };
}

fn is_recoverable_com_service_err(hr: i32) -> bool {
    matches!(
        hr as u32,
        0x8889_0017 | 0x8889_0004 | 0x8007_06BA | 0x8007_06BE | 0x8001_0108
    )
}

fn with_enumerator<T, F>(mut f: F) -> Result<T, i32>
where
    F: FnMut(&ComPtr) -> Result<T, i32>,
{
    let cached = CACHED_ENUM.with(|cell| {
        cell.borrow().as_ref().map(|e| unsafe { e.clone_ref() })
    });
    let en = match cached {
        Some(e) => e,
        None => {
            let created = create_enumerator()?;
            let dup = unsafe { created.clone_ref() };
            CACHED_ENUM.with(|cell| {
                *cell.borrow_mut() = Some(dup);
            });
            created
        }
    };
    let first = f(&en);
    match first {
        Ok(v) => return Ok(v),
        Err(hr) if !is_recoverable_com_service_err(hr) => return Err(hr),
        Err(_) => {}
    }
    // Retry once with a fresh enumerator only on RPC / audio-service restart errors.
    let fresh = create_enumerator()?;
    let res = f(&fresh);
    if res.is_ok() {
        CACHED_ENUM.with(|cell| {
            *cell.borrow_mut() = Some(fresh);
        });
    }
    res
}

unsafe fn get_default_endpoint_for_flow(en: &ComPtr, flow: i32, role: i32) -> Result<ComPtr, i32> {
    type FnGetDef = unsafe extern "system" fn(*mut c_void, i32, i32, *mut *mut c_void) -> i32;
    let func: FnGetDef = std::mem::transmute(en.vtbl(4));
    let mut raw: *mut c_void = ptr::null_mut();
    let hr = func(en.0, flow, role, &mut raw);
    if hr < 0 {
        return Err(hr);
    }
    ComPtr::from_raw(raw).ok_or(-1)
}

unsafe fn get_default_endpoint(en: &ComPtr) -> Result<ComPtr, i32> {
    get_default_endpoint_for_flow(en, E_RENDER, 0)
}

unsafe fn get_endpoint_by_id(en: &ComPtr, device_id: &str) -> Result<ComPtr, i32> {
    type FnGetDev = unsafe extern "system" fn(*mut c_void, *const u16, *mut *mut c_void) -> i32;
    let func: FnGetDev = std::mem::transmute(en.vtbl(5));
    let wid = to_wide_null(device_id);
    let mut raw: *mut c_void = ptr::null_mut();
    let hr = func(en.0, wid.as_ptr(), &mut raw);
    if hr < 0 {
        return Err(hr);
    }
    ComPtr::from_raw(raw).ok_or(-1)
}

unsafe fn device_id(dev: &ComPtr) -> Result<String, i32> {
    type FnGetId = unsafe extern "system" fn(*mut c_void, *mut *mut u16) -> i32;
    let func: FnGetId = std::mem::transmute(dev.vtbl(5));
    let mut raw: *mut u16 = ptr::null_mut();
    let hr = func(dev.0, &mut raw);
    if hr < 0 || raw.is_null() {
        return Err(hr);
    }
    let s = wide_ptr_to_string(raw);
    CoTaskMemFree(raw as *mut c_void);
    Ok(s)
}

unsafe fn device_properties(dev: &ComPtr) -> (String, String, u32) {
    type FnOpenStore = unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32;
    type FnGetVal = unsafe extern "system" fn(*mut c_void, *const PropertyKey, *mut PropVariant) -> i32;
    let open_fn: FnOpenStore = std::mem::transmute(dev.vtbl(4));
    let mut store_raw: *mut c_void = ptr::null_mut();
    if open_fn(dev.0, STGM_READ, &mut store_raw) < 0 {
        return ("Audio Device".to_string(), String::new(), 10);
    }
    let Some(store) = ComPtr::from_raw(store_raw) else {
        return ("Audio Device".to_string(), String::new(), 10);
    };
    let get_fn: FnGetVal = std::mem::transmute(store.vtbl(5));
    let zero_pv = || PropVariant {
        vt: 0,
        r1: 0,
        r2: 0,
        r3: 0,
        val: 0,
        val2: 0,
    };

    let mut pv_name = zero_pv();
    let mut name = "Audio Device".to_string();
    if get_fn(store.0, &PKEY_DEVICE_FRIENDLY_NAME, &mut pv_name) >= 0
        && pv_name.vt == VT_LPWSTR
        && pv_name.val != 0
    {
        name = wide_ptr_to_string(pv_name.val as *const u16);
    }
    let _ = PropVariantClear(&mut pv_name);

    let mut pv_icon = zero_pv();
    let mut icon_path = String::new();
    if get_fn(store.0, &PKEY_DEVICE_CLASS_ICON_PATH, &mut pv_icon) >= 0
        && pv_icon.vt == VT_LPWSTR
        && pv_icon.val != 0
    {
        icon_path = wide_ptr_to_string(pv_icon.val as *const u16);
    }
    let _ = PropVariantClear(&mut pv_icon);

    let mut pv_ff = zero_pv();
    let mut form_factor = 10u32;
    if get_fn(store.0, &PKEY_AUDIO_ENDPOINT_FORM_FACTOR, &mut pv_ff) >= 0 && pv_ff.vt == VT_UI4 {
        form_factor = (pv_ff.val & 0xFFFF_FFFF) as u32;
    }
    let _ = PropVariantClear(&mut pv_ff);

    (name, icon_path, form_factor)
}

unsafe fn activate_audio_meter(dev: &ComPtr) -> Result<ComPtr, i32> {
    type FnActivate = unsafe extern "system" fn(
        *mut c_void,
        *const Guid,
        u32,
        *mut c_void,
        *mut *mut c_void,
    ) -> i32;
    let func: FnActivate = std::mem::transmute(dev.vtbl(3));
    let mut raw: *mut c_void = ptr::null_mut();
    let hr = func(
        dev.0,
        &IID_I_AUDIO_METER_INFORMATION,
        CLSCTX_ALL,
        ptr::null_mut(),
        &mut raw,
    );
    if hr < 0 {
        return Err(hr);
    }
    ComPtr::from_raw(raw).ok_or(-1)
}

pub struct AgcHandle {
    pub device_id: String,
    ep: ComPtr,
    meter: ComPtr,
    pub min_db: f32,
    pub max_db: f32,
}

impl AgcHandle {
    pub fn open_default() -> Result<Self, i32> {
        with_enumerator(|en| {
            let dev = unsafe { get_default_endpoint(en)? };
            let id = unsafe { device_id(&dev)? };
            let ep = unsafe { activate_endpoint_volume(&dev)? };
            let meter = unsafe { activate_audio_meter(&dev)? };
            let mut min_db = -65.25f32;
            let mut max_db = 0.0f32;
            let mut inc_db = 0.0f32;
            let hr_range = unsafe {
                type FnRange = unsafe extern "system" fn(*mut c_void, *mut f32, *mut f32, *mut f32) -> i32;
                // IAudioEndpointVolume::GetVolumeRange is vtable index 20 (16 is GetVolumeStepInfo).
                let get_range: FnRange = std::mem::transmute(ep.vtbl(20));
                get_range(ep.0, &mut min_db, &mut max_db, &mut inc_db)
            };
            if hr_range < 0
                || !min_db.is_finite()
                || !max_db.is_finite()
                || (max_db - min_db) < 1.0
                || min_db > -1.0
            {
                min_db = -65.25;
                max_db = 0.0;
            }
            Ok(Self {
                device_id: id,
                ep,
                meter,
                min_db,
                max_db,
            })
        })
    }

    pub fn get_peak(&self) -> Result<f32, i32> {
        type FnPeak = unsafe extern "system" fn(*mut c_void, *mut f32) -> i32;
        let mut peak = 0.0f32;
        let hr = unsafe {
            let func: FnPeak = std::mem::transmute(self.meter.vtbl(3));
            func(self.meter.0, &mut peak)
        };
        if hr < 0 { Err(hr) } else { Ok(peak.clamp(0.0, 1.0)) }
    }

    pub fn get_vol_db_scalar_mute(&self) -> Result<(f32, f32, bool), i32> {
        type FnGetF = unsafe extern "system" fn(*mut c_void, *mut f32) -> i32;
        type FnGetM = unsafe extern "system" fn(*mut c_void, *mut i32) -> i32;
        let mut db = 0.0f32;
        let mut scalar = 0.0f32;
        let mut mute = 0i32;
        unsafe {
            let gdb: FnGetF = std::mem::transmute(self.ep.vtbl(8));
            let gsc: FnGetF = std::mem::transmute(self.ep.vtbl(9));
            let gm: FnGetM = std::mem::transmute(self.ep.vtbl(15));
            let h1 = gdb(self.ep.0, &mut db);
            if h1 < 0 {
                return Err(h1);
            }
            let h2 = gsc(self.ep.0, &mut scalar);
            if h2 < 0 {
                return Err(h2);
            }
            let _ = gm(self.ep.0, &mut mute);
        }
        Ok((db, scalar.clamp(0.0, 1.0), mute != 0))
    }

    pub fn set_vol_db(&self, db: f32) -> Result<(), i32> {
        type FnSetDb = unsafe extern "system" fn(*mut c_void, f32, *const Guid) -> i32;
        let target = db.clamp(self.min_db, self.max_db);
        let hr = unsafe {
            let func: FnSetDb = std::mem::transmute(self.ep.vtbl(6));
            func(self.ep.0, target, &OUR_EVENT_CONTEXT)
        };
        if hr < 0 { Err(hr) } else { Ok(()) }
    }

    pub fn set_vol_scalar(&self, scalar: f32) -> Result<(), i32> {
        type FnSetScalar = unsafe extern "system" fn(*mut c_void, f32, *const Guid) -> i32;
        let hr = unsafe {
            let func: FnSetScalar = std::mem::transmute(self.ep.vtbl(7));
            func(self.ep.0, scalar.clamp(0.0, 1.0), &OUR_EVENT_CONTEXT)
        };
        if hr < 0 { Err(hr) } else { Ok(()) }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum SampleFmt {
    Float32,
    Pcm16,
    Pcm24Packed,
    Pcm24In32,
    Pcm32,
}

/// Extracts the endpoint GUID `{...}` suffix from a WASAPI endpoint ID `{0.0.0.00000000}.{...}`.
pub fn extract_endpoint_guid(device_id: &str) -> Option<&str> {
    let idx = device_id.rfind("}.")?;
    let guid = &device_id[idx + 2..];
    if guid.starts_with('{') && guid.ends_with('}') && guid.len() >= 38 {
        Some(guid)
    } else {
        None
    }
}

/// Parses Windows `FxProperties` `{fc52a749-4be9-4510-896e-966ba6525980},3` (`VT_BOOL` in `REG_BINARY`).
pub fn parse_loudness_eq_prop_bytes(bytes: &[u8]) -> bool {
    bytes.len() >= 10 && bytes[0] == 0x0B && bytes[1] == 0x00 && bytes[8] == 0xFF && bytes[9] == 0xFF
}

/// Read-only check for native Windows Loudness Equalization on the given render endpoint (no admin needed).
pub fn detect_windows_loudness_eq(device_id: &str) -> bool {
    let Some(guid) = extract_endpoint_guid(device_id) else {
        return false;
    };
    let subkey = to_wide_null(&format!(
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Render\{guid}\FxProperties"
    ));
    let mut hkey: isize = 0;
    let rc = unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, subkey.as_ptr(), 0, KEY_READ, &mut hkey) };
    if rc != 0 || hkey == 0 {
        return false;
    }
    let disabled_name = to_wide_null("{1da5d803-d492-4edd-8c23-e0c0ffee7f0e},5");
    let mut typ = 0u32;
    let mut dw = 0u32;
    let mut len = 4u32;
    let sysfx_disabled = unsafe {
        RegQueryValueExW(
            hkey,
            disabled_name.as_ptr(),
            ptr::null_mut(),
            &mut typ,
            (&mut dw as *mut u32) as *mut u8,
            &mut len,
        ) == 0
            && typ == REG_DWORD
            && dw == 1
    };
    let enabled = if sysfx_disabled {
        false
    } else {
        let eq_name = to_wide_null("{fc52a749-4be9-4510-896e-966ba6525980},3");
        let mut buf = [0u8; 32];
        let mut btyp = 0u32;
        let mut blen = buf.len() as u32;
        unsafe {
            RegQueryValueExW(
                hkey,
                eq_name.as_ptr(),
                ptr::null_mut(),
                &mut btyp,
                buf.as_mut_ptr(),
                &mut blen,
            ) == 0
                && btyp == REG_BINARY
                && parse_loudness_eq_prop_bytes(&buf[..(blen as usize).min(buf.len())])
        }
    };
    unsafe { RegCloseKey(hkey) };
    enabled
}

const LOOPBACK_STARTING: u32 = 0;
const LOOPBACK_RUNNING: u32 = 1;
const LOOPBACK_FAILED: u32 = 2;
const LOOPBACK_INVALIDATED: u32 = 3;
const MAX_FACTOR_HIST: usize = 128;

pub(crate) fn should_record_factor(
    hist: &VecDeque<(Instant, f32)>,
    now: Instant,
    latest_f: f32,
) -> bool {
    match hist.back() {
        None => true,
        Some(&(prev_ts, prev_f)) => {
            (latest_f - prev_f).abs() > 1e-4
                || now.saturating_duration_since(prev_ts) >= Duration::from_millis(5)
        }
    }
}

pub(crate) fn select_delayed_factor(
    hist: &mut VecDeque<(Instant, f32)>,
    now: Instant,
    latency: Duration,
    fallback: f32,
) -> f32 {
    let mut cur_f = hist.front().map(|&(_, f)| f).unwrap_or(fallback);
    while let Some(&(ts, f)) = hist.front() {
        if now.saturating_duration_since(ts) >= latency {
            cur_f = f;
            if hist.len() > 1 {
                hist.pop_front();
            } else {
                break;
            }
        } else {
            break;
        }
    }
    cur_f
}

pub(crate) fn compute_loopback_latency_ms(stream_lat_ms: u64, dev_period_ms: u64) -> u64 {
    stream_lat_ms.saturating_add(dev_period_ms).saturating_add(20).clamp(35, 300)
}

fn detect_external_base_edit(prev_base: f32, actual: f32, applied_factor: f32) -> f32 {
    let f = applied_factor.clamp(crate::agc::MIN_ATTEN_FACTOR, 1.0);
    let expected = (prev_base * f).clamp(0.0, 1.0);
    let thresh = (0.03 * f).max(0.0005);
    if (actual - expected).abs() > thresh {
        (actual / f).clamp(0.0, 1.0)
    } else {
        prev_base
    }
}

static LOOPBACK_GENERATION: AtomicU32 = AtomicU32::new(0);

struct EventHandle(*mut c_void);

unsafe impl Send for EventHandle {}
unsafe impl Sync for EventHandle {}

impl EventHandle {
    fn new(manual_reset: bool) -> Option<Self> {
        let h = unsafe { CreateEventW(ptr::null_mut(), if manual_reset { 1 } else { 0 }, 0, ptr::null()) };
        if h.is_null() { None } else { Some(Self(h)) }
    }

    #[inline]
    fn raw(&self) -> *mut c_void {
        self.0
    }
}

impl Drop for EventHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CloseHandle(self.0) };
            self.0 = ptr::null_mut();
        }
    }
}

/// Real-time WASAPI Loopback capture thread computing delayed pre-attenuation ITU-R BS.1770 K-weighted RMS & peak.
pub struct LoopbackMeter {
    stop: Arc<AtomicBool>,
    stopped_once: bool,
    stop_event: Option<Arc<EventHandle>>,
    exited: Arc<AtomicBool>,
    state: Arc<AtomicU32>,
    rms_bits: Arc<AtomicU32>,
    peak_bits: Arc<AtomicU32>,
    thread: Option<JoinHandle<()>>,
}

#[inline]
fn decode_soft_sample(s_raw: f32, inv_f: f32) -> f32 {
    if s_raw.is_finite() && s_raw.abs() >= 3e-6 {
        let x = s_raw * inv_f;
        if x.abs() <= 1.0 {
            x
        } else {
            x.signum() * (1.0 + (x.abs() - 1.0).tanh() * 0.5)
        }
    } else {
        0.0
    }
}

fn process_loopback_raw(
    raw: &[u8],
    frame_bytes: usize,
    ch_cnt: usize,
    sample_fmt: SampleFmt,
    inv_f: f32,
    kw: &mut KWeightFilter,
    tick_peak: &mut f32,
) -> f64 {
    if frame_bytes == 0 || ch_cnt == 0 || raw.is_empty() {
        return 0.0;
    }
    let mut sum_sq = 0.0f64;
    let inv_ch = 1.0 / (ch_cnt as f64);
    match sample_fmt {
        SampleFmt::Float32 => {
            let need = ch_cnt * 4;
            for frame in raw.chunks_exact(frame_bytes) {
                if frame.len() < need {
                    break;
                }
                let mut frame_e = 0.0f64;
                for (ch, sbytes) in frame[..need].chunks_exact(4).enumerate() {
                    let s_raw = f32::from_le_bytes([sbytes[0], sbytes[1], sbytes[2], sbytes[3]]);
                    let s = decode_soft_sample(s_raw, inv_f);
                    let a = s.abs().min(1.0);
                    if a > *tick_peak { *tick_peak = a; }
                    let kw_s = kw.process_sample(ch, s);
                    frame_e += kw_s * kw_s;
                }
                sum_sq += frame_e * inv_ch;
            }
        }
        SampleFmt::Pcm16 => {
            let need = ch_cnt * 2;
            for frame in raw.chunks_exact(frame_bytes) {
                if frame.len() < need {
                    break;
                }
                let mut frame_e = 0.0f64;
                for (ch, sbytes) in frame[..need].chunks_exact(2).enumerate() {
                    let s_raw = i16::from_le_bytes([sbytes[0], sbytes[1]]) as f32 / 32768.0;
                    let s = decode_soft_sample(s_raw, inv_f);
                    let a = s.abs().min(1.0);
                    if a > *tick_peak { *tick_peak = a; }
                    let kw_s = kw.process_sample(ch, s);
                    frame_e += kw_s * kw_s;
                }
                sum_sq += frame_e * inv_ch;
            }
        }
        SampleFmt::Pcm24Packed => {
            let need = ch_cnt * 3;
            for frame in raw.chunks_exact(frame_bytes) {
                if frame.len() < need {
                    break;
                }
                let mut frame_e = 0.0f64;
                for (ch, sbytes) in frame[..need].chunks_exact(3).enumerate() {
                    let raw_i = ((sbytes[0] as i32) << 8)
                        | ((sbytes[1] as i32) << 16)
                        | ((sbytes[2] as i32) << 24);
                    let s_raw = (raw_i >> 8) as f32 / 8_388_608.0;
                    let s = decode_soft_sample(s_raw, inv_f);
                    let a = s.abs().min(1.0);
                    if a > *tick_peak { *tick_peak = a; }
                    let kw_s = kw.process_sample(ch, s);
                    frame_e += kw_s * kw_s;
                }
                sum_sq += frame_e * inv_ch;
            }
        }
        SampleFmt::Pcm24In32 => {
            let need = ch_cnt * 4;
            for frame in raw.chunks_exact(frame_bytes) {
                if frame.len() < need {
                    break;
                }
                let mut frame_e = 0.0f64;
                for (ch, sbytes) in frame[..need].chunks_exact(4).enumerate() {
                    let v = i32::from_le_bytes([sbytes[0], sbytes[1], sbytes[2], sbytes[3]]) >> 8;
                    let s_raw = v as f32 / 8_388_608.0;
                    let s = decode_soft_sample(s_raw, inv_f);
                    let a = s.abs().min(1.0);
                    if a > *tick_peak { *tick_peak = a; }
                    let kw_s = kw.process_sample(ch, s);
                    frame_e += kw_s * kw_s;
                }
                sum_sq += frame_e * inv_ch;
            }
        }
        SampleFmt::Pcm32 => {
            let need = ch_cnt * 4;
            for frame in raw.chunks_exact(frame_bytes) {
                if frame.len() < need {
                    break;
                }
                let mut frame_e = 0.0f64;
                for (ch, sbytes) in frame[..need].chunks_exact(4).enumerate() {
                    let v = i32::from_le_bytes([sbytes[0], sbytes[1], sbytes[2], sbytes[3]]);
                    let s_raw = v as f32 / 2_147_483_648.0;
                    let s = decode_soft_sample(s_raw, inv_f);
                    let a = s.abs().min(1.0);
                    if a > *tick_peak { *tick_peak = a; }
                    let kw_s = kw.process_sample(ch, s);
                    frame_e += kw_s * kw_s;
                }
                sum_sq += frame_e * inv_ch;
            }
        }
    }
    sum_sq
}

impl LoopbackMeter {
    /// Non-blocking start: returns immediately without stalling the Win32 UI thread.
    pub fn start(device_id: String, applied_factor_bits: Arc<AtomicU32>) -> Self {
        let my_gen = LOOPBACK_GENERATION.fetch_add(1, Ordering::AcqRel).wrapping_add(1);
        let stop = Arc::new(AtomicBool::new(false));
        let exited = Arc::new(AtomicBool::new(false));
        let state = Arc::new(AtomicU32::new(LOOPBACK_STARTING));
        let rms_bits = Arc::new(AtomicU32::new(0.0f32.to_bits()));
        let peak_bits = Arc::new(AtomicU32::new(0.0f32.to_bits()));
        let stop_event = EventHandle::new(true).map(Arc::new);
        let stop_ev_t = stop_event.clone();

        let stop_t = Arc::clone(&stop);
        let exited_t = Arc::clone(&exited);
        let state_t = Arc::clone(&state);
        let rms_t = Arc::clone(&rms_bits);
        let pk_t = Arc::clone(&peak_bits);

        let thread = thread::spawn(move || {
            let hr_com = unsafe { CoInitializeEx(ptr::null_mut(), COINIT_MULTITHREADED) };
            let should_uninit = hr_com >= 0;
            let sample_ev = EventHandle::new(false);
            let sample_raw = sample_ev.as_ref().map(|e| e.raw()).unwrap_or(ptr::null_mut());
            let setup = unsafe { Self::init_loopback_client(&device_id, sample_raw) };
            let (client, capture, channels, sample_rate, sample_fmt, frame_bytes, latency_ms, use_event) = match setup {
                Ok(v) => {
                    if stop_t.load(Ordering::Acquire)
                        || LOOPBACK_GENERATION.load(Ordering::Acquire) != my_gen
                    {
                        let (client, capture, _, _, _, _, _, _) = v;
                        unsafe {
                            type FnStop = unsafe extern "system" fn(*mut c_void) -> i32;
                            let stop_fn: FnStop = std::mem::transmute(client.vtbl(11));
                            let _ = stop_fn(client.0);
                        }
                        drop(capture);
                        drop(client);
                        drop(sample_ev);
                        if should_uninit {
                            unsafe { CoUninitialize() };
                        }
                        exited_t.store(true, Ordering::Release);
                        return;
                    }
                    state_t.store(LOOPBACK_RUNNING, Ordering::Release);
                    v
                }
                Err(e) => {
                    crate::config::append_log(&format!("[WARN] LoopbackMeter init failed 0x{e:08X}"));
                    state_t.store(LOOPBACK_FAILED, Ordering::Release);
                    drop(sample_ev);
                    if should_uninit {
                        unsafe { CoUninitialize() };
                    }
                    exited_t.store(true, Ordering::Release);
                    return;
                }
            };

            let mut kw = KWeightFilter::new(sample_rate);
            let mut win = LufsWindow::new(sample_rate, 300);
            let silence_frames_10ms = (sample_rate / 100).max(80);
            let mut silent_ticks: u32 = 0;
            let mut consecutive_errs: u32 = 0;
            // Adapt factor lookup delay from WASAPI GetStreamLatency + GetDevicePeriod (handles BT A2DP).
            let mut factor_hist: VecDeque<(Instant, f32)> = VecDeque::with_capacity(MAX_FACTOR_HIST);
            let latency = Duration::from_millis(latency_ms);
            let stop_h = stop_ev_t.as_ref().map(|e| e.raw()).unwrap_or(ptr::null_mut());

            while !stop_t.load(Ordering::Acquire)
                && LOOPBACK_GENERATION.load(Ordering::Acquire) == my_gen
            {
                let now = Instant::now();
                let latest_f = f32::from_bits(applied_factor_bits.load(Ordering::Acquire))
                    .clamp(crate::agc::MIN_ATTEN_FACTOR, 1.0);
                if should_record_factor(&factor_hist, now, latest_f) {
                    if factor_hist.len() >= MAX_FACTOR_HIST {
                        factor_hist.pop_front();
                    }
                    factor_hist.push_back((now, latest_f));
                }
                let cur_f = select_delayed_factor(&mut factor_hist, now, latency, latest_f);
                let inv_f = 1.0 / cur_f.max(crate::agc::MIN_ATTEN_FACTOR);
                let mut got_frames = false;
                let mut tick_peak = 0.0f32;
                let mut fatal_error = false;
                let mut packets = 0u32;
                loop {
                    let mut next_frames = 0u32;
                    let hr_sz = unsafe {
                        type FnNext = unsafe extern "system" fn(*mut c_void, *mut u32) -> i32;
                        let f: FnNext = std::mem::transmute(capture.vtbl(5));
                        f(capture.0, &mut next_frames)
                    };
                    if hr_sz == AUDCLNT_E_DEVICE_INVALIDATED || hr_sz == AUDCLNT_E_SERVICE_NOT_RUNNING {
                        state_t.store(LOOPBACK_INVALIDATED, Ordering::Release);
                        fatal_error = true;
                        break;
                    }
                    if hr_sz < 0 {
                        consecutive_errs = consecutive_errs.saturating_add(1);
                        if consecutive_errs >= 10 {
                            state_t.store(LOOPBACK_INVALIDATED, Ordering::Release);
                            fatal_error = true;
                        }
                        break;
                    }
                    if next_frames == 0 {
                        consecutive_errs = 0;
                        break;
                    }
                    let mut data_ptr: *mut u8 = ptr::null_mut();
                    let mut frames_read = 0u32;
                    let mut flags = 0u32;
                    let mut dev_pos = 0u64;
                    let mut qpc_pos = 0u64;
                    let hr_buf = unsafe {
                        type FnGetBuf = unsafe extern "system" fn(
                            *mut c_void,
                            *mut *mut u8,
                            *mut u32,
                            *mut u32,
                            *mut u64,
                            *mut u64,
                        ) -> i32;
                        let f: FnGetBuf = std::mem::transmute(capture.vtbl(3));
                        f(capture.0, &mut data_ptr, &mut frames_read, &mut flags, &mut dev_pos, &mut qpc_pos)
                    };
                    if hr_buf == AUDCLNT_E_DEVICE_INVALIDATED || hr_buf == AUDCLNT_E_SERVICE_NOT_RUNNING {
                        state_t.store(LOOPBACK_INVALIDATED, Ordering::Release);
                        fatal_error = true;
                        break;
                    }
                    if hr_buf == AUDCLNT_BUFFER_EMPTY {
                        break;
                    }
                    if hr_buf < 0 {
                        consecutive_errs = consecutive_errs.saturating_add(1);
                        if consecutive_errs >= 10 {
                            state_t.store(LOOPBACK_INVALIDATED, Ordering::Release);
                            fatal_error = true;
                        }
                        break;
                    }
                    consecutive_errs = 0;
                    if frames_read > 0 {
                        got_frames = true;
                        if (flags & AUDCLNT_BUFFERFLAGS_SILENT) != 0 || data_ptr.is_null() {
                            win.push_block(0.0, frames_read);
                        } else {
                            let ch_cnt = (channels as usize).max(1);
                            let total_bytes = (frames_read as usize).saturating_mul(frame_bytes);
                            let raw = unsafe { std::slice::from_raw_parts(data_ptr, total_bytes) };
                            let sum_sq = process_loopback_raw(
                                raw,
                                frame_bytes,
                                ch_cnt,
                                sample_fmt,
                                inv_f,
                                &mut kw,
                                &mut tick_peak,
                            );
                            win.push_block(sum_sq, frames_read);
                        }
                    }
                    unsafe {
                        type FnRel = unsafe extern "system" fn(*mut c_void, u32) -> i32;
                        let f: FnRel = std::mem::transmute(capture.vtbl(4));
                        let _ = f(capture.0, frames_read);
                    }
                    if frames_read == 0 {
                        break;
                    }
                    packets += 1;
                    if packets >= 64 {
                        break;
                    }
                }
                if fatal_error {
                    break;
                }
                if got_frames {
                    silent_ticks = 0;
                    pk_t.store(tick_peak.min(1.0).to_bits(), Ordering::Release);
                } else {
                    silent_ticks = silent_ticks.saturating_add(1);
                    if silent_ticks >= 2 {
                        win.push_block(0.0, silence_frames_10ms);
                        pk_t.store(0.0f32.to_bits(), Ordering::Release);
                    }
                }
                rms_t.store(win.rms_linear().to_bits(), Ordering::Release);

                if use_event && !sample_raw.is_null() && !stop_h.is_null() {
                    let handles = [stop_h, sample_raw];
                    let wres = unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, 20) };
                    if wres == 0 {
                        break;
                    }
                } else if !stop_h.is_null() {
                    let handles = [stop_h];
                    let wres = unsafe { WaitForMultipleObjects(1, handles.as_ptr(), 0, 10) };
                    if wres == 0 {
                        break;
                    }
                } else {
                    thread::sleep(Duration::from_millis(10));
                }
            }

            unsafe {
                type FnStop = unsafe extern "system" fn(*mut c_void) -> i32;
                let stop_fn: FnStop = std::mem::transmute(client.vtbl(11));
                let _ = stop_fn(client.0);
            }
            drop(capture);
            drop(client);
            drop(sample_ev);
            drop(stop_ev_t);
            if should_uninit {
                unsafe { CoUninitialize() };
            }
            exited_t.store(true, Ordering::Release);
        });

        Self {
            stop,
            stopped_once: false,
            stop_event,
            exited,
            state,
            rms_bits,
            peak_bits,
            thread: Some(thread),
        }
    }

    unsafe fn init_loopback_client(
        device_id: &str,
        sample_ev: *mut c_void,
    ) -> Result<(ComPtr, ComPtr, u16, u32, SampleFmt, usize, u64, bool), i32> {
        let en = create_enumerator()?;
        let dev = if !device_id.is_empty() {
            get_endpoint_by_id(&en, device_id)?
        } else {
            get_default_endpoint(&en)?
        };
        type FnActivate = unsafe extern "system" fn(
            *mut c_void,
            *const Guid,
            u32,
            *mut c_void,
            *mut *mut c_void,
        ) -> i32;
        let act: FnActivate = std::mem::transmute(dev.vtbl(3));
        let mut cli_raw: *mut c_void = ptr::null_mut();
        let hr_a = act(dev.0, &IID_I_AUDIO_CLIENT, CLSCTX_ALL, ptr::null_mut(), &mut cli_raw);
        if hr_a < 0 {
            return Err(hr_a);
        }
        let mut client = ComPtr::from_raw(cli_raw).ok_or(-1)?;

        type FnGetFmt = unsafe extern "system" fn(*mut c_void, *mut *mut WaveFormatEx) -> i32;
        let gfmt: FnGetFmt = std::mem::transmute(client.vtbl(8));
        let mut fmt_ptr: *mut WaveFormatEx = ptr::null_mut();
        let hr_f = gfmt(client.0, &mut fmt_ptr);
        if hr_f < 0 || fmt_ptr.is_null() {
            return Err(if hr_f < 0 { hr_f } else { -1 });
        }

        let wfx = ptr::read_unaligned(fmt_ptr);
        let tag = wfx.w_format_tag;
        let channels = wfx.n_channels;
        let sample_rate = wfx.n_samples_per_sec;
        let bits = wfx.w_bits_per_sample;
        let block_align = wfx.n_block_align as usize;
        let cb_size = wfx.cb_size;
        if channels == 0 || sample_rate == 0 {
            CoTaskMemFree(fmt_ptr as *mut c_void);
            return Err(-2);
        }

        let sample_fmt = if tag == WAVE_FORMAT_IEEE_FLOAT && bits == 32 {
            SampleFmt::Float32
        } else if tag == WAVE_FORMAT_PCM && bits == 16 {
            SampleFmt::Pcm16
        } else if tag == WAVE_FORMAT_PCM && bits == 24 {
            SampleFmt::Pcm24Packed
        } else if tag == WAVE_FORMAT_PCM && bits == 32 {
            SampleFmt::Pcm32
        } else if tag == WAVE_FORMAT_EXTENSIBLE && cb_size >= 22 {
            let ext = ptr::read_unaligned(fmt_ptr as *const WaveFormatExtensible);
            let sub = ext.sub_format;
            if sub == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT && bits == 32 {
                SampleFmt::Float32
            } else if sub == KSDATAFORMAT_SUBTYPE_PCM && bits == 16 {
                SampleFmt::Pcm16
            } else if sub == KSDATAFORMAT_SUBTYPE_PCM && bits == 24 {
                SampleFmt::Pcm24Packed
            } else if sub == KSDATAFORMAT_SUBTYPE_PCM && bits == 32 && ext.samples == 24 {
                SampleFmt::Pcm24In32
            } else if sub == KSDATAFORMAT_SUBTYPE_PCM && bits == 32 {
                SampleFmt::Pcm32
            } else {
                CoTaskMemFree(fmt_ptr as *mut c_void);
                return Err(-2);
            }
        } else {
            CoTaskMemFree(fmt_ptr as *mut c_void);
            return Err(-2);
        };

        type FnInit = unsafe extern "system" fn(
            *mut c_void,
            u32,
            u32,
            i64,
            i64,
            *const WaveFormatEx,
            *const Guid,
        ) -> i32;
        type FnSetEvent = unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32;
        let init_fn: FnInit = std::mem::transmute(client.vtbl(3));
        let mut use_event = false;
        let hr_i = if !sample_ev.is_null() {
            let hr_ev = init_fn(
                client.0,
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
                500_000,
                0,
                fmt_ptr,
                ptr::null(),
            );
            if hr_ev >= 0 {
                let set_ev: FnSetEvent = std::mem::transmute(client.vtbl(13));
                let hr_set = set_ev(client.0, sample_ev);
                if hr_set < 0 {
                    CoTaskMemFree(fmt_ptr as *mut c_void);
                    return Err(hr_set);
                }
                use_event = true;
                hr_ev
            } else {
                // Activate a fresh IAudioClient before retrying without EVENTCALLBACK (strict single-Initialize COM contract).
                drop(client);
                let mut cli_fb_raw: *mut c_void = ptr::null_mut();
                let hr_fb_act = act(dev.0, &IID_I_AUDIO_CLIENT, CLSCTX_ALL, ptr::null_mut(), &mut cli_fb_raw);
                if hr_fb_act < 0 {
                    CoTaskMemFree(fmt_ptr as *mut c_void);
                    return Err(hr_fb_act);
                }
                let Some(fb_client) = ComPtr::from_raw(cli_fb_raw) else {
                    CoTaskMemFree(fmt_ptr as *mut c_void);
                    return Err(-1);
                };
                client = fb_client;
                let init_fb: FnInit = std::mem::transmute(client.vtbl(3));
                init_fb(
                    client.0,
                    AUDCLNT_SHAREMODE_SHARED,
                    AUDCLNT_STREAMFLAGS_LOOPBACK,
                    500_000,
                    0,
                    fmt_ptr,
                    ptr::null(),
                )
            }
        } else {
            init_fn(
                client.0,
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_LOOPBACK,
                500_000,
                0,
                fmt_ptr,
                ptr::null(),
            )
        };
        CoTaskMemFree(fmt_ptr as *mut c_void);
        if hr_i < 0 {
            return Err(hr_i);
        }

        // IAudioClient vtable: GetStreamLatency=5, GetDevicePeriod=9, Start=10, SetEventHandle=13, GetService=14.
        type FnGetLat = unsafe extern "system" fn(*mut c_void, *mut i64) -> i32;
        let glat: FnGetLat = std::mem::transmute(client.vtbl(5));
        let mut lat_hns = 0i64;
        let stream_lat_ms = if glat(client.0, &mut lat_hns) >= 0 && lat_hns > 0 {
            (lat_hns / 10_000) as u64
        } else {
            20
        };
        type FnGetPeriod = unsafe extern "system" fn(*mut c_void, *mut i64, *mut i64) -> i32;
        let gper: FnGetPeriod = std::mem::transmute(client.vtbl(9));
        let mut def_per_hns = 0i64;
        let mut min_per_hns = 0i64;
        let dev_period_ms = if gper(client.0, &mut def_per_hns, &mut min_per_hns) >= 0 && def_per_hns > 0 {
            (def_per_hns / 10_000) as u64
        } else {
            10
        };
        let latency_ms = compute_loopback_latency_ms(stream_lat_ms, dev_period_ms);

        type FnGetSvc = unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32;
        let gsvc: FnGetSvc = std::mem::transmute(client.vtbl(14));
        let mut cap_raw: *mut c_void = ptr::null_mut();
        let hr_s = gsvc(client.0, &IID_I_AUDIO_CAPTURE_CLIENT, &mut cap_raw);
        if hr_s < 0 {
            return Err(hr_s);
        }
        let capture = ComPtr::from_raw(cap_raw).ok_or(-1)?;

        type FnStart = unsafe extern "system" fn(*mut c_void) -> i32;
        let start_fn: FnStart = std::mem::transmute(client.vtbl(10));
        let hr_st = start_fn(client.0);
        if hr_st < 0 {
            return Err(hr_st);
        }
        let bps = match sample_fmt {
            SampleFmt::Pcm16 => 2,
            SampleFmt::Pcm24Packed => 3,
            _ => 4,
        };
        let frame_bytes = block_align.max((channels as usize) * bps);
        Ok((client, capture, channels, sample_rate, sample_fmt, frame_bytes, latency_ms, use_event))
    }

    pub fn read_rms_peak(&self) -> (f32, f32) {
        (
            f32::from_bits(self.rms_bits.load(Ordering::Acquire)),
            f32::from_bits(self.peak_bits.load(Ordering::Acquire)),
        )
    }

    pub fn is_running(&self) -> bool {
        self.state.load(Ordering::Acquire) == LOOPBACK_RUNNING
    }

    pub fn is_failed(&self) -> bool {
        self.state.load(Ordering::Acquire) == LOOPBACK_FAILED
    }

    pub fn is_invalidated(&self) -> bool {
        self.state.load(Ordering::Acquire) == LOOPBACK_INVALIDATED
    }

    fn signal_stop(&self) {
        self.stop.store(true, Ordering::Release);
        if let Some(ref ev) = self.stop_event {
            unsafe { let _ = SetEvent(ev.raw()); }
        }
    }

    /// Non-blocking shutdown for UI thread: signals stop event immediately, waits briefly for clean exit.
    pub fn stop_nonblocking(&mut self) {
        if self.stopped_once {
            return;
        }
        self.stopped_once = true;
        self.signal_stop();
        if self.exited.load(Ordering::Acquire) {
            if let Some(th) = self.thread.take() {
                let _ = th.join();
            }
            return;
        }
        for _ in 0..3 {
            thread::sleep(Duration::from_millis(5));
            if self.exited.load(Ordering::Acquire) {
                if let Some(th) = self.thread.take() {
                    let _ = th.join();
                }
                return;
            }
        }
        let _ = self.thread.take();
    }

    pub fn stop_and_join(&mut self) {
        self.stopped_once = true;
        self.signal_stop();
        if let Some(th) = self.thread.take() {
            let _ = th.join();
        }
    }
}

impl Drop for LoopbackMeter {
    fn drop(&mut self) {
        self.stop_nonblocking();
        // Arc<EventHandle> keeps the handle valid if the detached worker is still inside WaitForMultipleObjects.
        self.stop_event = None;
    }
}

struct SessionEntry {
    handles: Vec<(String /* instance_id */, ComPtr, f32 /* per-handle base scalar */)>,
    user_vol: f32,
    display_name: String,
    exe_path: String,
    pids: Vec<u32>,
    is_sys: bool,
}

#[cfg(test)]
fn compute_multi_handle_update(bases: &mut [f32], actuals: &[f32], prev_f: f32, new_f: f32) -> f32 {
    let pf = prev_f.clamp(crate::agc::MIN_ATTEN_FACTOR, 1.0);
    let nf = new_f.clamp(crate::agc::MIN_ATTEN_FACTOR, 1.0);
    let mut max_base = 0.0f32;
    for (base, &actual) in bases.iter_mut().zip(actuals.iter()) {
        *base = detect_external_base_edit(*base, actual, pf);
        if *base > max_base {
            max_base = *base;
        }
        let _ = (*base * nf).clamp(0.0, 1.0);
    }
    max_base
}

fn eval_multi_handle_write_result(ok_count: usize, first_err: Option<i32>) -> Result<(), i32> {
    if ok_count > 0 {
        Ok(())
    } else if let Some(e) = first_err {
        Err(e)
    } else {
        Err(E_NOTFOUND)
    }
}

/// Manages per-session WASAPI attenuation preserving each sub-session's own baseline scalar.
pub struct SessionLeveler {
    pub device_id: String,
    entries: BTreeMap<String, SessionEntry>,
    pub applied_factor: f32,
}

pub(crate) fn resolve_refresh_session_base(
    matched_prev: Option<f32>,
    actual_opt: Option<f32>,
    cur_factor: f32,
) -> Option<(f32, bool)> {
    match (matched_prev, actual_opt) {
        (Some(prev_base), Some(actual)) => {
            Some((detect_external_base_edit(prev_base, actual, cur_factor), false))
        }
        (Some(prev_base), None) => Some((prev_base, false)),
        (None, Some(actual)) => Some((actual, cur_factor < 0.995)),
        (None, None) => None,
    }
}

impl SessionLeveler {
    pub fn open(device_id: &str, cfg: &AppConfig) -> Result<Self, i32> {
        let mut me = Self {
            device_id: device_id.to_string(),
            entries: BTreeMap::new(),
            applied_factor: 1.0,
        };
        me.refresh_sessions(cfg)?;
        Ok(me)
    }

    pub fn refresh_sessions(&mut self, cfg: &AppConfig) -> Result<(), i32> {
        let cur_factor = self.applied_factor.clamp(crate::agc::MIN_ATTEN_FACTOR, 1.0);
        let mut next_entries: BTreeMap<String, SessionEntry> = BTreeMap::new();
        let dev_id = self.device_id.clone();
        with_enumerator(|en| {
            let dev = unsafe {
                if !dev_id.is_empty() {
                    get_endpoint_by_id(en, &dev_id)?
                } else {
                    get_default_endpoint(en)?
                }
            };
            enumerate_session_handles(&dev, true, &mut |key, inst_id, is_sys, _, pid, exe, sav| {
                let dup = unsafe { sav.clone_ref() };
                {
                    let actual_opt = unsafe { sav_get_vol_scalar(&dup).ok() };
                    let next_idx = next_entries.get(key).map_or(0, |e| e.handles.len());
                    let matched_prev = self.entries.get(key).and_then(|old_entry| {
                        if !inst_id.is_empty() {
                            old_entry
                                .handles
                                .iter()
                                .find(|(oid, _, _)| oid == inst_id)
                                .map(|(_, _, b)| *b)
                        } else {
                            old_entry.handles.get(next_idx).map(|(_, _, b)| *b)
                        }
                    });
                    let Some((base, needs_init_atten)) =
                        resolve_refresh_session_base(matched_prev, actual_opt, cur_factor)
                    else {
                        return;
                    };
                    if needs_init_atten {
                        let target = (base * cur_factor).clamp(0.0, 1.0);
                        if let Err(e) = unsafe { preserve_and_set_sav_scalar(&dup, target, cfg.prevent_balance_reset) } {
                            crate::config::append_log(&format!(
                                "[WARN] leveler init atten failed key={key}: 0x{e:08X}"
                            ));
                            return;
                        }
                    }
                    let entry = next_entries.entry(key.to_string()).or_insert_with(|| SessionEntry {
                        handles: Vec::new(),
                        user_vol: 0.0,
                        display_name: friendly_app_name(is_sys, exe, pid, cfg),
                        exe_path: exe.to_string(),
                        pids: Vec::new(),
                        is_sys,
                    });
                    if !entry.pids.contains(&pid) {
                        entry.pids.push(pid);
                    }
                    if base > entry.user_vol {
                        entry.user_vol = base;
                    }
                    entry.handles.push((inst_id.to_string(), dup, base));
                }
            })
        })?;
        next_entries.retain(|_, e| !e.handles.is_empty());
        self.entries = next_entries;
        Ok(())
    }

    pub fn sync_live_user_vols(&mut self) {
        let pf = self.applied_factor.clamp(crate::agc::MIN_ATTEN_FACTOR, 1.0);
        for entry in self.entries.values_mut() {
            sync_entry_user_vol_from_com(entry, pf);
        }
    }

    pub fn user_volume_pct(&self, key: &str) -> Option<u32> {
        self.entries
            .get(key)
            .map(|e| (e.user_vol.clamp(0.0, 1.0) * 100.0).round() as u32)
    }

    pub fn set_user_volume(&mut self, key: &str, vol_0_100: u32, cfg: &AppConfig) -> Result<(), i32> {
        let clamped = crate::config::clamp_volume_with_limit(vol_0_100, cfg);
        let user_sc = (clamped as f32) / 100.0;
        let factor = self.applied_factor.clamp(crate::agc::MIN_ATTEN_FACTOR, 1.0);
        let target_sc = (user_sc * factor).clamp(0.0, 1.0);
        if !self.entries.contains_key(key) {
            let _ = self.refresh_sessions(cfg);
        }
        let (mut ok_count, mut first_err) = {
            let Some(entry) = self.entries.get_mut(key) else {
                return Err(E_NOTFOUND);
            };
            write_entry_handles(entry, user_sc, target_sc, cfg.prevent_balance_reset)
        };
        if ok_count == 0 {
            let _ = self.refresh_sessions(cfg);
            if let Some(entry) = self.entries.get_mut(key) {
                let retry = write_entry_handles(entry, user_sc, target_sc, cfg.prevent_balance_reset);
                ok_count = retry.0;
                first_err = retry.1;
            }
        }
        eval_multi_handle_write_result(ok_count, first_err)?;
        if let Some(e) = first_err {
            crate::config::append_log(&format!(
                "[WARN] leveler set_user_volume({key}): partial handle error 0x{e:08X} (ok={ok_count})"
            ));
        }
        if let Some(entry) = self.entries.get_mut(key) {
            entry.user_vol = user_sc;
        }
        if cfg.sync_app_volume {
            for (ok, oentry) in &mut self.entries {
                if ok != key {
                    let (o_ok, _) = write_entry_handles(oentry, user_sc, target_sc, cfg.prevent_balance_reset);
                    if o_ok > 0 {
                        oentry.user_vol = user_sc;
                    }
                }
            }
        }
        Ok(())
    }

    pub fn step_user_volume(&mut self, target: &str, delta: i32, cfg: &AppConfig) -> Option<(String, u32)> {
        let found_key = self
            .entries
            .iter()
            .find(|(k, e)| session_matches_target(k, &e.exe_path, target))
            .map(|(k, _)| k.clone())
            .or_else(|| {
                let _ = self.refresh_sessions(cfg);
                self.entries
                    .iter()
                    .find(|(k, e)| session_matches_target(k, &e.exe_path, target))
                    .map(|(k, _)| k.clone())
            })?;
        let pf = self.applied_factor.clamp(crate::agc::MIN_ATTEN_FACTOR, 1.0);
        let (name, cur_pct) = {
            let e = self.entries.get_mut(&found_key)?;
            sync_entry_user_vol_from_com(e, pf);
            (e.display_name.clone(), (e.user_vol.clamp(0.0, 1.0) * 100.0).round() as i32)
        };
        let raw = (cur_pct + delta).clamp(0, 100) as u32;
        let next = crate::config::clamp_volume_with_limit(raw, cfg);
        self.set_user_volume(&found_key, next, cfg).ok()?;
        Some((name, next))
    }

    pub fn step_foreground_volume(&mut self, delta: i32, cfg: &AppConfig) -> Option<(String, u32)> {
        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd.is_null() {
            return None;
        }
        let mut fg_pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, &mut fg_pid) };
        if fg_pid == 0 {
            return None;
        }
        let fg_key = process_exe_path(fg_pid)
            .map(|p| unicode_key(&p))
            .unwrap_or_else(|| format!("pid:{fg_pid}"));
        let mut hit = self
            .entries
            .iter()
            .find(|(k, e)| **k == fg_key || (!e.is_sys && e.pids.contains(&fg_pid)))
            .map(|(k, _)| k.clone());
        if hit.is_none() {
            let _ = self.refresh_sessions(cfg);
            hit = self
                .entries
                .iter()
                .find(|(k, e)| **k == fg_key || (!e.is_sys && e.pids.contains(&fg_pid)))
                .map(|(k, _)| k.clone());
        }
        let key = hit?;
        let pf = self.applied_factor.clamp(crate::agc::MIN_ATTEN_FACTOR, 1.0);
        let (name, cur_pct) = {
            let e = self.entries.get_mut(&key)?;
            sync_entry_user_vol_from_com(e, pf);
            (e.display_name.clone(), (e.user_vol.clamp(0.0, 1.0) * 100.0).round() as i32)
        };
        let raw = (cur_pct + delta).clamp(0, 100) as u32;
        let next = crate::config::clamp_volume_with_limit(raw, cfg);
        self.set_user_volume(&key, next, cfg).ok()?;
        Some((name, next))
    }

    pub fn has_handles(&self) -> bool {
        self.entries.values().any(|e| !e.handles.is_empty())
    }

    pub fn applied_factor(&self) -> f32 {
        self.applied_factor
    }

    pub fn apply_factor(&mut self, new_factor: f32, prevent_balance_reset: bool) -> f32 {
        let nf = new_factor.clamp(crate::agc::MIN_ATTEN_FACTOR, 1.0);
        let prev_f = self.applied_factor.clamp(crate::agc::MIN_ATTEN_FACTOR, 1.0);
        let mut total_handles = 0usize;
        let mut needed_writes = 0usize;
        let mut ok_writes = 0usize;
        for entry in self.entries.values_mut() {
            let mut max_base = 0.0f32;
            for (_, sav, base) in &mut entry.handles {
                total_handles += 1;
                let actual = unsafe { sav_get_vol_scalar(sav).unwrap_or(*base * prev_f) };
                *base = detect_external_base_edit(*base, actual, prev_f);
                if *base > max_base {
                    max_base = *base;
                }
                let target = (*base * nf).clamp(0.0, 1.0);
                let write_deadband = if nf >= 0.9999 {
                    1e-4
                } else {
                    (*base * nf * 0.02).clamp(1e-4, 0.004)
                };
                if (target - actual).abs() >= write_deadband {
                    needed_writes += 1;
                    if unsafe { preserve_and_set_sav_scalar(sav, target, prevent_balance_reset) }.is_ok() {
                        ok_writes += 1;
                    }
                }
            }
            if !entry.handles.is_empty() {
                entry.user_vol = max_base;
            }
        }
        self.applied_factor = next_applied_factor(prev_f, nf, total_handles, needed_writes, ok_writes);
        self.applied_factor
    }

    pub fn restore_all(&mut self, prevent_balance_reset: bool) {
        let pf = self.applied_factor.clamp(crate::agc::MIN_ATTEN_FACTOR, 1.0);
        if pf >= 0.9999 {
            self.applied_factor = 1.0;
            return;
        }
        for entry in self.entries.values_mut() {
            for (_, sav, base) in &mut entry.handles {
                let target = if let Ok(actual) = unsafe { sav_get_vol_scalar(sav) } {
                    *base = detect_external_base_edit(*base, actual, pf);
                    *base
                } else {
                    *base
                };
                let _ = unsafe { preserve_and_set_sav_scalar(sav, target, prevent_balance_reset) };
            }
        }
        self.applied_factor = 1.0;
    }
}

fn sync_entry_user_vol_from_com(entry: &mut SessionEntry, applied_factor: f32) {
    let mut max_base = 0.0f32;
    let mut read_any = false;
    for (_, sav, base) in &mut entry.handles {
        if let Ok(actual) = unsafe { sav_get_vol_scalar(sav) } {
            *base = detect_external_base_edit(*base, actual, applied_factor);
            if *base > max_base {
                max_base = *base;
            }
            read_any = true;
        }
    }
    if read_any {
        entry.user_vol = max_base;
    }
}

fn write_entry_handles(
    entry: &mut SessionEntry,
    user_sc: f32,
    target_sc: f32,
    prevent_balance_reset: bool,
) -> (usize, Option<i32>) {
    let mut first_err = None;
    let mut ok_count = 0usize;
    for (_, sav, base) in &mut entry.handles {
        if let Err(e) = unsafe { preserve_and_set_sav_scalar(sav, target_sc, prevent_balance_reset) } {
            if first_err.is_none() {
                first_err = Some(e);
            }
        } else {
            *base = user_sc;
            ok_count += 1;
        }
    }
    (ok_count, first_err)
}

pub(crate) fn next_applied_factor(
    prev_f: f32,
    desired_f: f32,
    total_handles: usize,
    needed_writes: usize,
    ok_writes: usize,
) -> f32 {
    let pf = prev_f.clamp(crate::agc::MIN_ATTEN_FACTOR, 1.0);
    let df = desired_f.clamp(crate::agc::MIN_ATTEN_FACTOR, 1.0);
    if total_handles == 0 {
        return 1.0;
    }
    if needed_writes > 0 && ok_writes == 0 {
        return pf;
    }
    df
}

unsafe fn activate_endpoint_volume(dev: &ComPtr) -> Result<ComPtr, i32> {
    type FnActivate = unsafe extern "system" fn(
        *mut c_void,
        *const Guid,
        u32,
        *mut c_void,
        *mut *mut c_void,
    ) -> i32;
    let func: FnActivate = std::mem::transmute(dev.vtbl(3));
    let mut raw: *mut c_void = ptr::null_mut();
    let hr = func(dev.0, &IID_I_AUDIO_ENDPOINT_VOLUME, CLSCTX_ALL, ptr::null_mut(), &mut raw);
    if hr < 0 {
        return Err(hr);
    }
    ComPtr::from_raw(raw).ok_or(-1)
}

unsafe fn endpoint_get_vol_mute(ep: &ComPtr) -> (u32, bool) {
    type FnGetScalar = unsafe extern "system" fn(*mut c_void, *mut f32) -> i32;
    type FnGetMute = unsafe extern "system" fn(*mut c_void, *mut i32) -> i32;
    let mut lvl = 0.0f32;
    let mut mute = 0i32;
    let gv: FnGetScalar = std::mem::transmute(ep.vtbl(9));
    let gm: FnGetMute = std::mem::transmute(ep.vtbl(15));
    let _ = gv(ep.0, &mut lvl);
    let _ = gm(ep.0, &mut mute);
    ((lvl.clamp(0.0, 1.0) * 100.0).round() as u32, mute != 0)
}

unsafe fn endpoint_set_vol(ep: &ComPtr, vol_0_100: u32) -> Result<(), i32> {
    type FnSetScalar = unsafe extern "system" fn(*mut c_void, f32, *const Guid) -> i32;
    let sv: FnSetScalar = std::mem::transmute(ep.vtbl(7));
    let lvl = (vol_0_100.min(100) as f32) / 100.0;
    let hr = sv(ep.0, lvl, &OUR_EVENT_CONTEXT);
    if hr < 0 { Err(hr) } else { Ok(()) }
}

unsafe fn endpoint_set_mute(ep: &ComPtr, muted: bool) -> Result<(), i32> {
    type FnSetMute = unsafe extern "system" fn(*mut c_void, i32, *const Guid) -> i32;
    let sm: FnSetMute = std::mem::transmute(ep.vtbl(14));
    let hr = sm(ep.0, if muted { 1 } else { 0 }, &OUR_EVENT_CONTEXT);
    if hr < 0 { Err(hr) } else { Ok(()) }
}

/// Scales channel levels proportionally so channel balance is preserved when raising/lowering volume.
#[cfg(test)]
pub fn apply_channel_balance_preserve(channels: &[f32], target_scalar: f32) -> Vec<f32> {
    if channels.is_empty() {
        return Vec::new();
    }
    let max_ch = channels.iter().copied().fold(0.0f32, f32::max);
    if max_ch <= 0.0001 {
        return vec![target_scalar.clamp(0.0, 1.0); channels.len()];
    }
    let scale = target_scalar.clamp(0.0, 1.0) / max_ch;
    channels.iter().map(|&c| (c * scale).clamp(0.0, 1.0)).collect()
}

unsafe fn preserve_and_set_sav_scalar(sav: &ComPtr, scalar_0_1: f32, preserve_balance: bool) -> Result<(), i32> {
    let target = scalar_0_1.clamp(0.0, 1.0);
    let mut stack_levels = [1.0f32; 16];
    let mut restore_cav: Option<(ComPtr, usize)> = None;
    if preserve_balance {
        if let Ok(cav) = sav.query_interface(&IID_I_CHANNEL_AUDIO_VOLUME) {
            type FnGetCount = unsafe extern "system" fn(*mut c_void, *mut u32) -> i32;
            type FnGetChan = unsafe extern "system" fn(*mut c_void, u32, *mut f32) -> i32;
            let gc: FnGetCount = std::mem::transmute(cav.vtbl(3));
            let mut n = 0u32;
            if gc(cav.0, &mut n) >= 0 && n > 1 && n <= 16 {
                let gch: FnGetChan = std::mem::transmute(cav.vtbl(5));
                let cnt = n as usize;
                let mut ok = true;
                for i in 0..cnt {
                    if gch(cav.0, i as u32, &mut stack_levels[i]) < 0 {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    let slice = &stack_levels[..cnt];
                    let min_l = slice.iter().copied().fold(f32::MAX, f32::min);
                    let max_l = slice.iter().copied().fold(0.0f32, f32::max);
                    // Only restore exact captured per-channel levels when an intentional imbalance exists.
                    if (max_l - min_l) > 0.02 {
                        restore_cav = Some((cav, cnt));
                    }
                }
            }
        }
    }
    // Apply master session scalar FIRST; do not mutate channels if SetMasterVolume fails.
    sav_set_vol_raw(sav, target)?;
    if let Some((cav, cnt)) = restore_cav {
        type FnSetAll = unsafe extern "system" fn(*mut c_void, u32, *const f32, *const Guid) -> i32;
        let sa: FnSetAll = std::mem::transmute(cav.vtbl(6));
        let _ = sa(cav.0, cnt as u32, stack_levels.as_ptr(), &OUR_EVENT_CONTEXT);
    }
    Ok(())
}

unsafe fn preserve_and_set_sav_vol(sav: &ComPtr, vol_0_100: u32, preserve_balance: bool) -> Result<(), i32> {
    preserve_and_set_sav_scalar(sav, (vol_0_100.min(100) as f32) / 100.0, preserve_balance)
}

unsafe fn sav_get_vol_scalar(sav: &ComPtr) -> Result<f32, i32> {
    type FnGetV = unsafe extern "system" fn(*mut c_void, *mut f32) -> i32;
    let mut lvl = 0.0f32;
    let gv: FnGetV = std::mem::transmute(sav.vtbl(4));
    let hr = gv(sav.0, &mut lvl);
    if hr < 0 {
        Err(hr)
    } else {
        Ok(lvl.clamp(0.0, 1.0))
    }
}

unsafe fn sav_get_vol_mute(sav: &ComPtr) -> (u32, bool) {
    type FnGetV = unsafe extern "system" fn(*mut c_void, *mut f32) -> i32;
    type FnGetM = unsafe extern "system" fn(*mut c_void, *mut i32) -> i32;
    let mut lvl = 0.0f32;
    let mut m = 0i32;
    let gv: FnGetV = std::mem::transmute(sav.vtbl(4));
    let gm: FnGetM = std::mem::transmute(sav.vtbl(6));
    let _ = gv(sav.0, &mut lvl);
    let _ = gm(sav.0, &mut m);
    ((lvl.clamp(0.0, 1.0) * 100.0).round() as u32, m != 0)
}

unsafe fn sav_set_vol_raw(sav: &ComPtr, lvl: f32) -> Result<(), i32> {
    type FnSetV = unsafe extern "system" fn(*mut c_void, f32, *const Guid) -> i32;
    let sv: FnSetV = std::mem::transmute(sav.vtbl(3));
    let hr = sv(sav.0, lvl.clamp(0.0, 1.0), &OUR_EVENT_CONTEXT);
    if hr < 0 { Err(hr) } else { Ok(()) }
}

unsafe fn sav_set_mute(sav: &ComPtr, muted: bool) -> Result<(), i32> {
    type FnSetM = unsafe extern "system" fn(*mut c_void, i32, *const Guid) -> i32;
    let sm: FnSetM = std::mem::transmute(sav.vtbl(5));
    let hr = sm(sav.0, if muted { 1 } else { 0 }, &OUR_EVENT_CONTEXT);
    if hr < 0 { Err(hr) } else { Ok(()) }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioDevice {
    pub id: String,
    pub name: String,
    pub is_default: bool,
    pub volume: u32,
    pub muted: bool,
    pub glyph: u16,
    pub icon_path: String,
    pub form_factor: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioSession {
    pub key: String,
    pub display_name: String,
    pub exe_path: String,
    pub is_system_sounds: bool,
    pub is_music: bool,
    pub active: bool,
    pub volume: u32,
    pub muted: bool,
}

fn is_music_app_match(key: &str, exe: &str, music_app_name: &str) -> bool {
    let m = music_app_name.trim();
    !m.is_empty() && session_matches_target(key, exe, m)
}

fn sort_sessions_for_display(items: &mut [AudioSession]) {
    // Keep row positions stable when apps start/stop playing audio (no active-flag reordering).
    items.sort_by(|a, b| {
        a.is_system_sounds
            .cmp(&b.is_system_sounds)
            .then_with(|| b.is_music.cmp(&a.is_music))
            .then_with(|| unicode_key(&a.display_name).cmp(&unicode_key(&b.display_name)))
            .then_with(|| a.key.cmp(&b.key))
    });
}

/// Cached COM handles held while popup is open/dragging so WM_MOUSEMOVE causes zero COM enumeration.
pub struct DragCache {
    master_ep: Option<ComPtr>,
    session_savs: BTreeMap<String, Vec<ComPtr>>,
}

impl DragCache {
    pub fn empty() -> Self {
        Self {
            master_ep: None,
            session_savs: BTreeMap::new(),
        }
    }

    pub fn build(dev_id_opt: Option<&str>) -> Self {
        let mut master_ep = None;
        let mut session_savs: BTreeMap<String, Vec<ComPtr>> = BTreeMap::new();
        let _ = with_enumerator(|en| {
            let dev_res = unsafe {
                match dev_id_opt {
                    Some(id) if !id.is_empty() => get_endpoint_by_id(en, id),
                    _ => get_default_endpoint(en),
                }
            };
            if let Ok(dev) = dev_res {
                master_ep = unsafe { activate_endpoint_volume(&dev).ok() };
                let _ = enumerate_session_handles(&dev, false, &mut |key, _, _, _, _, _, sav| {
                    session_savs
                        .entry(key.to_string())
                        .or_default()
                        .push(unsafe { sav.clone_ref() });
                });
            }
            Ok(())
        });
        Self {
            master_ep,
            session_savs,
        }
    }

    pub fn set_master_vol(&self, vol: u32) -> Result<(), i32> {
        let Some(ref ep) = self.master_ep else {
            return Err(E_NOTFOUND);
        };
        unsafe { endpoint_set_vol(ep, vol) }
    }

    pub fn set_session_vol(&self, key: &str, vol: u32, cfg: &AppConfig) -> Result<(), i32> {
        let Some(list) = self.session_savs.get(key) else {
            return Err(E_NOTFOUND);
        };
        let clamped = crate::config::clamp_volume_with_limit(vol, cfg);
        let mut first_err = None;
        let mut ok_count = 0usize;
        for sav in list {
            if let Err(e) = unsafe { preserve_and_set_sav_vol(sav, clamped, cfg.prevent_balance_reset) } {
                if first_err.is_none() {
                    first_err = Some(e);
                }
            } else {
                ok_count += 1;
            }
        }
        eval_multi_handle_write_result(ok_count, first_err)?;
        if let Some(e) = first_err {
            crate::config::append_log(&format!(
                "[WARN] drag set_session_vol({key}): partial handle error 0x{e:08X} (ok={ok_count})"
            ));
        }
        if cfg.sync_app_volume {
            for (ok, olist) in &self.session_savs {
                if ok != key {
                    for sav in olist {
                        let _ = unsafe { preserve_and_set_sav_vol(sav, clamped, cfg.prevent_balance_reset) };
                    }
                }
            }
        }
        Ok(())
    }
}

fn list_devices_by_flow(flow: i32, light: bool) -> Result<Vec<AudioDevice>, i32> {
    with_enumerator(|en| {
        let def_id = if light {
            String::new()
        } else {
            unsafe {
                get_default_endpoint_for_flow(en, flow, 0)
                    .and_then(|d| device_id(&d))
                    .unwrap_or_default()
            }
        };
        type FnEnum = unsafe extern "system" fn(*mut c_void, i32, u32, *mut *mut c_void) -> i32;
        type FnCount = unsafe extern "system" fn(*mut c_void, *mut u32) -> i32;
        type FnItem = unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32;

        let mut out = Vec::new();
        unsafe {
            let enum_fn: FnEnum = std::mem::transmute(en.vtbl(3));
            let mut col_raw: *mut c_void = ptr::null_mut();
            let hr = enum_fn(en.0, flow, DEVICE_STATE_ACTIVE, &mut col_raw);
            if hr < 0 {
                return Err(hr);
            }
            let Some(col) = ComPtr::from_raw(col_raw) else {
                return Ok(out);
            };
            let cnt_fn: FnCount = std::mem::transmute(col.vtbl(3));
            let item_fn: FnItem = std::mem::transmute(col.vtbl(4));
            let mut cnt = 0u32;
            if cnt_fn(col.0, &mut cnt) < 0 {
                return Ok(out);
            }
            for i in 0..cnt {
                let mut dev_raw: *mut c_void = ptr::null_mut();
                if item_fn(col.0, i, &mut dev_raw) < 0 {
                    continue;
                }
                let Some(dev) = ComPtr::from_raw(dev_raw) else {
                    continue;
                };
                let Ok(id) = device_id(&dev) else { continue };
                let (name, icon_path, form_factor) = device_properties(&dev);
                if light {
                    out.push(AudioDevice {
                        is_default: false,
                        id,
                        name,
                        volume: 0,
                        muted: false,
                        glyph: 0xE720,
                        icon_path: String::new(),
                        form_factor: 0,
                    });
                    continue;
                }
                let glyph = if flow == E_CAPTURE {
                    0xE720
                } else {
                    classify_device_glyph_ex(&name, form_factor, &icon_path)
                };
                let (vol, muted) = activate_endpoint_volume(&dev)
                    .map(|ep| endpoint_get_vol_mute(&ep))
                    .unwrap_or((0, false));
                out.push(AudioDevice {
                    is_default: id == def_id,
                    id,
                    name,
                    volume: vol,
                    muted,
                    glyph,
                    icon_path,
                    form_factor,
                });
            }
        }
        Ok(out)
    })
}

pub fn list_playback_devices() -> Result<Vec<AudioDevice>, i32> {
    list_devices_by_flow(E_RENDER, false)
}

pub fn list_capture_devices() -> Result<Vec<AudioDevice>, i32> {
    list_devices_by_flow(E_CAPTURE, false)
}

pub fn list_capture_devices_light() -> Result<Vec<AudioDevice>, i32> {
    list_devices_by_flow(E_CAPTURE, true)
}

pub fn get_default_playback_device_id() -> Option<String> {
    with_enumerator(|en| {
        let dev = unsafe { get_default_endpoint(en)? };
        unsafe { device_id(&dev) }
    })
    .ok()
}

pub fn get_default_capture_device_id(role: i32) -> Option<String> {
    with_enumerator(|en| {
        let dev = unsafe { get_default_endpoint_for_flow(en, E_CAPTURE, role)? };
        unsafe { device_id(&dev) }
    })
    .ok()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MicSyncResult {
    NotLinked,
    AlreadyDefault(String),
    Switched(String),
    OfflineOrFailed { mic_name: String, hr: i32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum MicSwitchPlan {
    NotLinked,
    AlreadyDefault(String),
    Offline(String),
    Switch { mic_id: String, mic_name: String },
}

pub(crate) fn plan_linked_mic_switch(
    output_id: &str,
    links: &[DeviceMicLink],
    active_caps: &[AudioDevice],
    cur_console_mic: Option<&str>,
    cur_multimedia_mic: Option<&str>,
    cur_comm_mic: Option<&str>,
) -> MicSwitchPlan {
    let oid = output_id.trim();
    let Some(link) = links
        .iter()
        .find(|m| m.output_id.eq_ignore_ascii_case(oid) && !m.mic_id.trim().is_empty())
    else {
        return MicSwitchPlan::NotLinked;
    };
    let Some(cap) = active_caps
        .iter()
        .find(|c| c.id.eq_ignore_ascii_case(link.mic_id.trim()))
    else {
        let fallback = if link.mic_name.trim().is_empty() {
            link.mic_id.clone()
        } else {
            link.mic_name.clone()
        };
        return MicSwitchPlan::Offline(fallback);
    };
    let already_console = cur_console_mic
        .map(|c| c.eq_ignore_ascii_case(&cap.id))
        .unwrap_or(false);
    let already_multimedia = cur_multimedia_mic
        .map(|c| c.eq_ignore_ascii_case(&cap.id))
        .unwrap_or(false);
    let already_comm = cur_comm_mic
        .map(|c| c.eq_ignore_ascii_case(&cap.id))
        .unwrap_or(false);
    if already_console && already_multimedia && already_comm {
        MicSwitchPlan::AlreadyDefault(cap.name.clone())
    } else {
        MicSwitchPlan::Switch {
            mic_id: cap.id.clone(),
            mic_name: cap.name.clone(),
        }
    }
}

pub fn sync_linked_mic(output_id: &str, links: &[DeviceMicLink]) -> MicSyncResult {
    let oid = output_id.trim();
    if !links
        .iter()
        .any(|m| m.output_id.eq_ignore_ascii_case(oid) && !m.mic_id.trim().is_empty())
    {
        return MicSyncResult::NotLinked;
    }
    let active_caps = list_capture_devices_light().unwrap_or_default();
    let cur_console = get_default_capture_device_id(0);
    let cur_multimedia = get_default_capture_device_id(1);
    let cur_comm = get_default_capture_device_id(2);
    match plan_linked_mic_switch(
        oid,
        links,
        &active_caps,
        cur_console.as_deref(),
        cur_multimedia.as_deref(),
        cur_comm.as_deref(),
    ) {
        MicSwitchPlan::NotLinked => MicSyncResult::NotLinked,
        MicSwitchPlan::AlreadyDefault(name) => MicSyncResult::AlreadyDefault(name),
        MicSwitchPlan::Offline(mic_name) => {
            crate::config::append_log(&format!("[WARN] linked mic offline for {oid}: {mic_name}"));
            MicSyncResult::OfflineOrFailed { mic_name, hr: 0 }
        }
        MicSwitchPlan::Switch { mic_id, mic_name } => match set_default_device(&mic_id) {
            Ok(()) => MicSyncResult::Switched(mic_name),
            Err(hr) => {
                crate::config::append_log(&format!(
                    "[WARN] linked mic switch ({mic_name} / {mic_id}) failed HRESULT=0x{hr:08X}"
                ));
                MicSyncResult::OfflineOrFailed { mic_name, hr }
            }
        },
    }
}

pub fn switch_output_and_linked_mic(
    output_id: &str,
    links: &[DeviceMicLink],
) -> Result<MicSyncResult, i32> {
    set_default_device(output_id)?;
    Ok(sync_linked_mic(output_id, links))
}

pub fn set_default_device(dev_id: &str) -> Result<(), i32> {
    let mut raw: *mut c_void = ptr::null_mut();
    let hr = unsafe {
        CoCreateInstance(
            &CLSID_POLICY_CONFIG_CLIENT,
            ptr::null_mut(),
            CLSCTX_ALL,
            &IID_I_POLICY_CONFIG,
            &mut raw,
        )
    };
    if hr < 0 {
        return Err(hr);
    }
    let pc = unsafe { ComPtr::from_raw(raw).ok_or(-1)? };
    type FnSetDefault = unsafe extern "system" fn(*mut c_void, *const u16, i32) -> i32;
    let wid = to_wide_null(dev_id);
    unsafe {
        let func: FnSetDefault = std::mem::transmute(pc.vtbl(13));
        for role in 0..=2 {
            let r = func(pc.0, wid.as_ptr(), role);
            if r < 0 {
                return Err(r);
            }
        }
    }
    Ok(())
}

pub(crate) fn select_next_cycle_device<'a>(
    active: &'a [AudioDevice],
    configured: &[CycleDeviceEntry],
) -> Option<&'a AudioDevice> {
    if active.is_empty() {
        return None;
    }
    if active.len() == 1 {
        return Some(&active[0]);
    }

    let mut ordered: Vec<&AudioDevice> = Vec::new();
    for entry in configured {
        let hit = if !entry.id.is_empty() {
            active.iter().find(|d| d.id.eq_ignore_ascii_case(&entry.id))
        } else {
            let ek = unicode_key(&entry.name);
            active
                .iter()
                .find(|d| !ek.is_empty() && unicode_key(&d.name) == ek)
                .or_else(|| active.iter().find(|d| match_device_name(&d.name, &entry.name)))
        };
        if let Some(dev) = hit {
            if !ordered.iter().any(|x| x.id.eq_ignore_ascii_case(&dev.id)) {
                ordered.push(dev);
            }
        }
    }
    let pool: Vec<&AudioDevice> = if ordered.len() >= 2 {
        ordered
    } else {
        active.iter().collect()
    };

    let next_idx = match pool.iter().position(|d| d.is_default) {
        Some(cur) => (cur + 1) % pool.len(),
        None => 0,
    };
    Some(pool[next_idx])
}

pub fn cycle_device_with_mic(
    configured: &[CycleDeviceEntry],
    links: &[DeviceMicLink],
) -> Result<(AudioDevice, MicSyncResult), String> {
    let active = list_playback_devices().map_err(|e| format!("list devices HRESULT=0x{e:08X}"))?;
    let next = select_next_cycle_device(&active, configured)
        .ok_or_else(|| "no active playback devices".to_string())?
        .clone();
    if active.len() < 2 {
        return Ok((next, MicSyncResult::NotLinked));
    }
    let mic_res = switch_output_and_linked_mic(&next.id, links)
        .map_err(|e| format!("SetDefaultEndpoint failed HRESULT=0x{e:08X}"))?;
    Ok((next, mic_res))
}

#[allow(dead_code)]
pub fn cycle_device(configured: &[CycleDeviceEntry]) -> Result<AudioDevice, String> {
    cycle_device_with_mic(configured, &[]).map(|(d, _)| d)
}

pub fn get_master_volume_mute(dev_id_opt: Option<&str>) -> Result<(u32, bool), i32> {
    with_enumerator(|en| {
        let dev = unsafe {
            match dev_id_opt {
                Some(id) if !id.is_empty() => get_endpoint_by_id(en, id)?,
                _ => get_default_endpoint(en)?,
            }
        };
        let ep = unsafe { activate_endpoint_volume(&dev)? };
        Ok(unsafe { endpoint_get_vol_mute(&ep) })
    })
}

pub fn set_master_volume(dev_id_opt: Option<&str>, vol_0_100: u32, cfg: &AppConfig) -> Result<(), i32> {
    let clamped = crate::config::clamp_volume_with_limit(vol_0_100, cfg);
    with_enumerator(|en| {
        let dev = unsafe {
            match dev_id_opt {
                Some(id) if !id.is_empty() => get_endpoint_by_id(en, id)?,
                _ => get_default_endpoint(en)?,
            }
        };
        let ep = unsafe { activate_endpoint_volume(&dev)? };
        unsafe { endpoint_set_vol(&ep, clamped) }
    })
}

#[allow(dead_code)]
pub fn step_master_volume(dev_id_opt: Option<&str>, delta: i32, cfg: &AppConfig) -> Result<(u32, bool), i32> {
    let (cur, muted) = get_master_volume_mute(dev_id_opt)?;
    let raw_next = (cur as i32 + delta).clamp(0, 100) as u32;
    let next = crate::config::clamp_volume_with_limit(raw_next, cfg);
    set_master_volume(dev_id_opt, next, cfg)?;
    Ok((next, muted))
}

pub fn toggle_master_mute(dev_id_opt: Option<&str>) -> Result<bool, i32> {
    with_enumerator(|en| {
        let dev = unsafe {
            match dev_id_opt {
                Some(id) if !id.is_empty() => get_endpoint_by_id(en, id)?,
                _ => get_default_endpoint(en)?,
            }
        };
        let ep = unsafe { activate_endpoint_volume(&dev)? };
        let (_, muted) = unsafe { endpoint_get_vol_mute(&ep) };
        let next = !muted;
        unsafe { endpoint_set_mute(&ep, next)? };
        Ok(next)
    })
}

fn process_exe_path(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    let now = unsafe { GetTickCount64() };
    if let Some((hit, ts)) = PID_EXE_CACHE.with(|c| c.borrow().get(&pid).cloned()) {
        let ttl = if hit.is_some() { 5_000 } else { 10_000 };
        if now.saturating_sub(ts) < ttl {
            return hit;
        }
    }
    let resolved = unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            None
        } else {
            let mut stack_buf = [0u16; 512];
            let mut sz = stack_buf.len() as u32;
            let ok = QueryFullProcessImageNameW(h, 0, stack_buf.as_mut_ptr(), &mut sz);
            let out = if ok != 0 && sz > 0 && sz < stack_buf.len() as u32 {
                Some(String::from_utf16_lossy(&stack_buf[..sz as usize]))
            } else {
                let mut heap_buf = vec![0u16; 2048];
                let mut sz2 = heap_buf.len() as u32;
                let ok2 = QueryFullProcessImageNameW(h, 0, heap_buf.as_mut_ptr(), &mut sz2);
                if ok2 != 0 && sz2 > 0 {
                    Some(String::from_utf16_lossy(&heap_buf[..sz2 as usize]))
                } else {
                    None
                }
            };
            CloseHandle(h);
            out
        }
    };
    PID_EXE_CACHE.with(|c| {
        let mut m = c.borrow_mut();
        if m.len() >= 128 {
            m.retain(|_, (v, ts)| {
                let ttl = if v.is_some() { 5_000 } else { 10_000 };
                now.saturating_sub(*ts) < ttl
            });
            if m.len() >= 128 {
                if let Some(oldest_pid) = m.iter().min_by_key(|(_, (_, ts))| *ts).map(|(&k, _)| k) {
                    m.remove(&oldest_pid);
                }
            }
        }
        m.insert(pid, (resolved.clone(), now));
    });
    resolved
}

fn friendly_app_name(is_sys: bool, exe_path: &str, pid: u32, cfg: &AppConfig) -> String {
    if is_sys {
        if !cfg.system_sounds_name.trim().is_empty() {
            return cfg.system_sounds_name.trim().to_string();
        }
        return match cfg.language {
            crate::config::AppLang::En => "System Sounds".to_string(),
            crate::config::AppLang::Ru => "Системные звуки".to_string(),
        };
    }
    if !exe_path.is_empty() {
        let stem = std::path::Path::new(exe_path)
            .file_stem()
            .and_then(|n| n.to_str())
            .unwrap_or("App");
        let mut chars = stem.chars();
        return match chars.next() {
            Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
            None => stem.to_string(),
        };
    }
    format!("PID {pid}")
}

fn enumerate_session_handles<F>(dev: &ComPtr, need_inst_id: bool, cb: &mut F) -> Result<(), i32>
where
    F: FnMut(&str, &str, bool, i32, u32, &str, &ComPtr),
{
    unsafe {
        type FnActivate = unsafe extern "system" fn(
            *mut c_void,
            *const Guid,
            u32,
            *mut c_void,
            *mut *mut c_void,
        ) -> i32;
        type FnGetEnum = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32;
        type FnGetCount = unsafe extern "system" fn(*mut c_void, *mut i32) -> i32;
        type FnGetSession = unsafe extern "system" fn(*mut c_void, i32, *mut *mut c_void) -> i32;
        type FnGetState = unsafe extern "system" fn(*mut c_void, *mut i32) -> i32;
        type FnGetInstId = unsafe extern "system" fn(*mut c_void, *mut *mut u16) -> i32;
        type FnGetPid = unsafe extern "system" fn(*mut c_void, *mut u32) -> i32;
        type FnIsSys = unsafe extern "system" fn(*mut c_void) -> i32;

        let act: FnActivate = std::mem::transmute(dev.vtbl(3));
        let mut mgr_raw: *mut c_void = ptr::null_mut();
        let hr = act(dev.0, &IID_I_AUDIO_SESSION_MANAGER2, CLSCTX_ALL, ptr::null_mut(), &mut mgr_raw);
        if hr < 0 {
            return Err(hr);
        }
        let Some(mgr) = ComPtr::from_raw(mgr_raw) else {
            return Ok(());
        };
        let ge: FnGetEnum = std::mem::transmute(mgr.vtbl(5));
        let mut enum_raw: *mut c_void = ptr::null_mut();
        if ge(mgr.0, &mut enum_raw) < 0 {
            return Ok(());
        }
        let Some(senum) = ComPtr::from_raw(enum_raw) else {
            return Ok(());
        };
        let gc: FnGetCount = std::mem::transmute(senum.vtbl(3));
        let gs: FnGetSession = std::mem::transmute(senum.vtbl(4));
        let mut count = 0i32;
        if gc(senum.0, &mut count) < 0 {
            return Ok(());
        }
        for i in 0..count {
            let mut sc_raw: *mut c_void = ptr::null_mut();
            if gs(senum.0, i, &mut sc_raw) < 0 {
                continue;
            }
            let Some(sc) = ComPtr::from_raw(sc_raw) else { continue };
            let Ok(sc2) = sc.query_interface(&IID_I_AUDIO_SESSION_CONTROL2) else {
                continue;
            };
            let Ok(sav) = sc.query_interface(&IID_I_SIMPLE_AUDIO_VOLUME) else {
                continue;
            };
            let mut state = 0i32;
            let gst: FnGetState = std::mem::transmute(sc.vtbl(3));
            let _ = gst(sc.0, &mut state);
            if state == 2 {
                continue;
            }
            // IAudioSessionControl2::GetSessionInstanceIdentifier is vtable index 13.
            let inst_id = if need_inst_id {
                let mut inst_raw: *mut u16 = ptr::null_mut();
                let gii: FnGetInstId = std::mem::transmute(sc2.vtbl(13));
                if gii(sc2.0, &mut inst_raw) >= 0 && !inst_raw.is_null() {
                    let s = wide_ptr_to_string(inst_raw);
                    CoTaskMemFree(inst_raw as *mut c_void);
                    s
                } else {
                    String::new()
                }
            } else {
                String::new()
            };
            let is_sys_fn: FnIsSys = std::mem::transmute(sc2.vtbl(15));
            let is_sys = is_sys_fn(sc2.0) == 0;
            let pid_fn: FnGetPid = std::mem::transmute(sc2.vtbl(14));
            let mut pid = 0u32;
            let _ = pid_fn(sc2.0, &mut pid);
            let exe = if is_sys {
                String::new()
            } else {
                process_exe_path(pid).unwrap_or_default()
            };
            let key = if is_sys {
                "__system_sounds__".to_string()
            } else if !exe.is_empty() {
                unicode_key(&exe)
            } else {
                format!("pid:{pid}")
            };
            cb(&key, &inst_id, is_sys, state, pid, &exe, &sav);
        }
    }
    Ok(())
}

fn with_session_controls<F>(dev_id_opt: Option<&str>, mut cb: F) -> Result<(), i32>
where
    F: FnMut(&str, bool, i32, u32, &str, &ComPtr),
{
    with_enumerator(|en| {
        let dev = unsafe {
            match dev_id_opt {
                Some(id) if !id.is_empty() => get_endpoint_by_id(en, id)?,
                _ => get_default_endpoint(en)?,
            }
        };
        enumerate_session_handles(&dev, false, &mut |key, _, is_sys, state, pid, exe, sav| {
            cb(key, is_sys, state, pid, exe, sav);
        })
    })
}

// =====================================================================
// Event-driven WASAPI COM notification clients (zero idle polling)
// =====================================================================

#[repr(C)]
struct AudioVolumeNotificationData {
    guid_event_context: Guid,
    b_muted: i32,
    f_master_volume: f32,
    n_channels: u32,
    af_channel_volumes: [f32; 1],
}

fn post_coalesced(hwnd: isize, msg: u32, mask: &AtomicU32, stopped: &AtomicBool, bits: u32) {
    if stopped.load(Ordering::Acquire) {
        return;
    }
    let prev = mask.fetch_or(bits, Ordering::AcqRel);
    if prev == 0 {
        unsafe {
            PostMessageW(hwnd as *mut c_void, msg, 0, 0);
        }
    }
}

#[repr(C)]
struct MMNotificationClientVtbl {
    query_interface: unsafe extern "system" fn(*mut MMNotificationClientCom, *const Guid, *mut *mut c_void) -> i32,
    add_ref: unsafe extern "system" fn(*mut MMNotificationClientCom) -> u32,
    release: unsafe extern "system" fn(*mut MMNotificationClientCom) -> u32,
    on_device_state_changed: unsafe extern "system" fn(*mut MMNotificationClientCom, *const u16, u32) -> i32,
    on_device_added: unsafe extern "system" fn(*mut MMNotificationClientCom, *const u16) -> i32,
    on_device_removed: unsafe extern "system" fn(*mut MMNotificationClientCom, *const u16) -> i32,
    on_default_device_changed: unsafe extern "system" fn(*mut MMNotificationClientCom, i32, i32, *const u16) -> i32,
    #[cfg(target_arch = "x86")]
    on_property_value_changed: unsafe extern "system" fn(*mut MMNotificationClientCom, *const u16, PropertyKey) -> i32,
    #[cfg(not(target_arch = "x86"))]
    on_property_value_changed: unsafe extern "system" fn(*mut MMNotificationClientCom, *const u16, *const PropertyKey) -> i32,
}

#[repr(C)]
struct MMNotificationClientCom {
    vtbl: *const MMNotificationClientVtbl,
    refs: AtomicU32,
    hwnd: isize,
    msg_event: u32,
    pending_mask: Arc<AtomicU32>,
    stopped: Arc<AtomicBool>,
}

static MM_NOTIFY_VTBL: MMNotificationClientVtbl = MMNotificationClientVtbl {
    query_interface: mm_qi,
    add_ref: mm_add_ref,
    release: mm_release,
    on_device_state_changed: mm_on_state_changed,
    on_device_added: mm_on_added_or_removed,
    on_device_removed: mm_on_added_or_removed,
    on_default_device_changed: mm_on_default_changed,
    on_property_value_changed: mm_on_prop_changed,
};

unsafe extern "system" fn mm_qi(this: *mut MMNotificationClientCom, iid: *const Guid, ppv: *mut *mut c_void) -> i32 {
    if ppv.is_null() || iid.is_null() {
        return E_NOINTERFACE;
    }
    if *iid == IID_I_UNKNOWN || *iid == IID_IMM_NOTIFICATION_CLIENT {
        *ppv = this as *mut c_void;
        (*this).refs.fetch_add(1, Ordering::Relaxed);
        0
    } else {
        *ppv = ptr::null_mut();
        E_NOINTERFACE
    }
}

unsafe extern "system" fn mm_add_ref(this: *mut MMNotificationClientCom) -> u32 {
    (*this).refs.fetch_add(1, Ordering::Relaxed) + 1
}

unsafe extern "system" fn mm_release(this: *mut MMNotificationClientCom) -> u32 {
    let prev = (*this).refs.fetch_sub(1, Ordering::Release);
    if prev == 1 {
        fence(Ordering::Acquire);
        drop(Box::from_raw(this));
    }
    prev - 1
}

unsafe extern "system" fn mm_on_state_changed(this: *mut MMNotificationClientCom, _id: *const u16, _state: u32) -> i32 {
    let o = &*this;
    post_coalesced(o.hwnd, o.msg_event, &o.pending_mask, &o.stopped, AUDIO_EV_DEVICES);
    0
}

unsafe extern "system" fn mm_on_added_or_removed(this: *mut MMNotificationClientCom, _id: *const u16) -> i32 {
    let o = &*this;
    post_coalesced(o.hwnd, o.msg_event, &o.pending_mask, &o.stopped, AUDIO_EV_DEVICES);
    0
}

unsafe extern "system" fn mm_on_default_changed(this: *mut MMNotificationClientCom, flow: i32, role: i32, _id: *const u16) -> i32 {
    if flow == E_RENDER && role == 0 {
        let o = &*this;
        post_coalesced(o.hwnd, o.msg_event, &o.pending_mask, &o.stopped, AUDIO_EV_DEFAULT);
    }
    0
}

#[cfg(target_arch = "x86")]
unsafe extern "system" fn mm_on_prop_changed(this: *mut MMNotificationClientCom, _id: *const u16, key: PropertyKey) -> i32 {
    if key == PKEY_DEVICE_FRIENDLY_NAME
        || key == PKEY_DEVICE_CLASS_ICON_PATH
        || key == PKEY_AUDIO_ENDPOINT_FORM_FACTOR
    {
        let o = &*this;
        post_coalesced(o.hwnd, o.msg_event, &o.pending_mask, &o.stopped, AUDIO_EV_DEVICES);
    }
    0
}

#[cfg(not(target_arch = "x86"))]
unsafe extern "system" fn mm_on_prop_changed(this: *mut MMNotificationClientCom, _id: *const u16, key: *const PropertyKey) -> i32 {
    if !key.is_null() {
        let k = *key;
        if k == PKEY_DEVICE_FRIENDLY_NAME
            || k == PKEY_DEVICE_CLASS_ICON_PATH
            || k == PKEY_AUDIO_ENDPOINT_FORM_FACTOR
        {
            let o = &*this;
            post_coalesced(o.hwnd, o.msg_event, &o.pending_mask, &o.stopped, AUDIO_EV_DEVICES);
        }
    }
    0
}

#[repr(C)]
struct EndpointVolCallbackVtbl {
    query_interface: unsafe extern "system" fn(*mut EndpointVolCallbackCom, *const Guid, *mut *mut c_void) -> i32,
    add_ref: unsafe extern "system" fn(*mut EndpointVolCallbackCom) -> u32,
    release: unsafe extern "system" fn(*mut EndpointVolCallbackCom) -> u32,
    on_notify: unsafe extern "system" fn(*mut EndpointVolCallbackCom, *const AudioVolumeNotificationData) -> i32,
}

#[repr(C)]
struct EndpointVolCallbackCom {
    vtbl: *const EndpointVolCallbackVtbl,
    refs: AtomicU32,
    hwnd: isize,
    msg_vol: u32,
    stopped: Arc<AtomicBool>,
}

static EP_VOL_CB_VTBL: EndpointVolCallbackVtbl = EndpointVolCallbackVtbl {
    query_interface: ep_qi,
    add_ref: ep_add_ref,
    release: ep_release,
    on_notify: ep_on_notify,
};

unsafe extern "system" fn ep_qi(this: *mut EndpointVolCallbackCom, iid: *const Guid, ppv: *mut *mut c_void) -> i32 {
    if ppv.is_null() || iid.is_null() {
        return E_NOINTERFACE;
    }
    if *iid == IID_I_UNKNOWN || *iid == IID_I_AUDIO_ENDPOINT_VOLUME_CALLBACK {
        *ppv = this as *mut c_void;
        (*this).refs.fetch_add(1, Ordering::Relaxed);
        0
    } else {
        *ppv = ptr::null_mut();
        E_NOINTERFACE
    }
}

unsafe extern "system" fn ep_add_ref(this: *mut EndpointVolCallbackCom) -> u32 {
    (*this).refs.fetch_add(1, Ordering::Relaxed) + 1
}

unsafe extern "system" fn ep_release(this: *mut EndpointVolCallbackCom) -> u32 {
    let prev = (*this).refs.fetch_sub(1, Ordering::Release);
    if prev == 1 {
        fence(Ordering::Acquire);
        drop(Box::from_raw(this));
    }
    prev - 1
}

unsafe extern "system" fn ep_on_notify(this: *mut EndpointVolCallbackCom, data: *const AudioVolumeNotificationData) -> i32 {
    if data.is_null() {
        return 0;
    }
    let o = &*this;
    if o.stopped.load(Ordering::Acquire) {
        return 0;
    }
    let d = &*data;
    let vol = (d.f_master_volume.clamp(0.0, 1.0) * 100.0).round() as usize;
    let muted = (d.b_muted != 0) as usize;
    let is_self = (d.guid_event_context == OUR_EVENT_CONTEXT) as isize;
    PostMessageW(o.hwnd as *mut c_void, o.msg_vol, (vol << 1) | muted, is_self);
    0
}

#[repr(C)]
struct SessionNotifyVtbl {
    query_interface: unsafe extern "system" fn(*mut SessionNotifyCom, *const Guid, *mut *mut c_void) -> i32,
    add_ref: unsafe extern "system" fn(*mut SessionNotifyCom) -> u32,
    release: unsafe extern "system" fn(*mut SessionNotifyCom) -> u32,
    on_session_created: unsafe extern "system" fn(*mut SessionNotifyCom, *mut c_void) -> i32,
}

#[repr(C)]
struct SessionNotifyCom {
    vtbl: *const SessionNotifyVtbl,
    refs: AtomicU32,
    hwnd: isize,
    msg_event: u32,
    pending_mask: Arc<AtomicU32>,
    stopped: Arc<AtomicBool>,
}

static SESS_NOTIFY_VTBL: SessionNotifyVtbl = SessionNotifyVtbl {
    query_interface: sn_qi,
    add_ref: sn_add_ref,
    release: sn_release,
    on_session_created: sn_on_created,
};

unsafe extern "system" fn sn_qi(this: *mut SessionNotifyCom, iid: *const Guid, ppv: *mut *mut c_void) -> i32 {
    if ppv.is_null() || iid.is_null() {
        return E_NOINTERFACE;
    }
    if *iid == IID_I_UNKNOWN || *iid == IID_I_AUDIO_SESSION_NOTIFICATION {
        *ppv = this as *mut c_void;
        (*this).refs.fetch_add(1, Ordering::Relaxed);
        0
    } else {
        *ppv = ptr::null_mut();
        E_NOINTERFACE
    }
}

unsafe extern "system" fn sn_add_ref(this: *mut SessionNotifyCom) -> u32 {
    (*this).refs.fetch_add(1, Ordering::Relaxed) + 1
}

unsafe extern "system" fn sn_release(this: *mut SessionNotifyCom) -> u32 {
    let prev = (*this).refs.fetch_sub(1, Ordering::Release);
    if prev == 1 {
        fence(Ordering::Acquire);
        drop(Box::from_raw(this));
    }
    prev - 1
}

unsafe extern "system" fn sn_on_created(this: *mut SessionNotifyCom, _new_session: *mut c_void) -> i32 {
    let o = &*this;
    post_coalesced(o.hwnd, o.msg_event, &o.pending_mask, &o.stopped, AUDIO_EV_SESSIONS);
    0
}

pub struct AudioWatcher {
    stopped: Arc<AtomicBool>,
    enumerator: Option<ComPtr>,
    mm_client: *mut MMNotificationClientCom,
    ep_vol: Option<ComPtr>,
    ep_cb: *mut EndpointVolCallbackCom,
    session_mgr: Option<ComPtr>,
    sess_cb: *mut SessionNotifyCom,
}

impl AudioWatcher {
    pub fn new(
        tray_hwnd: *mut c_void,
        msg_event: u32,
        msg_vol: u32,
        pending_mask: Arc<AtomicU32>,
    ) -> Result<Self, i32> {
        let stopped = Arc::new(AtomicBool::new(false));
        let en = create_enumerator()?;
        let mm_client = Box::into_raw(Box::new(MMNotificationClientCom {
            vtbl: &MM_NOTIFY_VTBL,
            refs: AtomicU32::new(1),
            hwnd: tray_hwnd as isize,
            msg_event,
            pending_mask: Arc::clone(&pending_mask),
            stopped: Arc::clone(&stopped),
        }));
        let ep_cb = Box::into_raw(Box::new(EndpointVolCallbackCom {
            vtbl: &EP_VOL_CB_VTBL,
            refs: AtomicU32::new(1),
            hwnd: tray_hwnd as isize,
            msg_vol,
            stopped: Arc::clone(&stopped),
        }));
        let sess_cb = Box::into_raw(Box::new(SessionNotifyCom {
            vtbl: &SESS_NOTIFY_VTBL,
            refs: AtomicU32::new(1),
            hwnd: tray_hwnd as isize,
            msg_event,
            pending_mask,
            stopped: Arc::clone(&stopped),
        }));

        unsafe {
            type FnReg = unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32;
            let reg: FnReg = std::mem::transmute(en.vtbl(6));
            let hr = reg(en.0, mm_client as *mut c_void);
            if hr < 0 {
                mm_release(mm_client);
                ep_release(ep_cb);
                sn_release(sess_cb);
                return Err(hr);
            }
        }
        let mut w = Self {
            stopped,
            enumerator: Some(en),
            mm_client,
            ep_vol: None,
            ep_cb,
            session_mgr: None,
            sess_cb,
        };
        w.rebind_endpoint();
        Ok(w)
    }

    pub fn rebind_endpoint(&mut self) {
        unsafe {
            if let Some(old_ep) = self.ep_vol.take() {
                type FnUnreg = unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32;
                let unreg: FnUnreg = std::mem::transmute(old_ep.vtbl(4));
                let _ = unreg(old_ep.0, self.ep_cb as *mut c_void);
            }
            if let Some(ref en) = self.enumerator {
                if let Ok(dev) = get_default_endpoint(en) {
                    if let Ok(ep) = activate_endpoint_volume(&dev) {
                        type FnReg = unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32;
                        let reg: FnReg = std::mem::transmute(ep.vtbl(3));
                        if reg(ep.0, self.ep_cb as *mut c_void) >= 0 {
                            self.ep_vol = Some(ep);
                        }
                    }
                }
            }
        }
    }

    pub fn rebind_sessions(&mut self, dev_id_opt: Option<&str>) {
        self.unbind_sessions();
        unsafe {
            let Some(ref en) = self.enumerator else {
                return;
            };
            let dev_res = match dev_id_opt {
                Some(id) if !id.is_empty() => get_endpoint_by_id(en, id),
                _ => get_default_endpoint(en),
            };
            let Ok(dev) = dev_res else { return };
            type FnActivate = unsafe extern "system" fn(
                *mut c_void,
                *const Guid,
                u32,
                *mut c_void,
                *mut *mut c_void,
            ) -> i32;
            let act: FnActivate = std::mem::transmute(dev.vtbl(3));
            let mut mgr_raw: *mut c_void = ptr::null_mut();
            if act(dev.0, &IID_I_AUDIO_SESSION_MANAGER2, CLSCTX_ALL, ptr::null_mut(), &mut mgr_raw) < 0 {
                return;
            }
            let Some(mgr) = ComPtr::from_raw(mgr_raw) else { return };
            type FnRegSess = unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32;
            let reg: FnRegSess = std::mem::transmute(mgr.vtbl(6));
            if reg(mgr.0, self.sess_cb as *mut c_void) >= 0 {
                // WASAPI requires calling GetSessionEnumerator once so OnSessionCreated notifications fire.
                type FnGetEnum = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32;
                let ge: FnGetEnum = std::mem::transmute(mgr.vtbl(5));
                let mut enum_raw: *mut c_void = ptr::null_mut();
                if ge(mgr.0, &mut enum_raw) >= 0 {
                    let _ = ComPtr::from_raw(enum_raw);
                }
                self.session_mgr = Some(mgr);
            }
        }
    }

    pub fn unbind_sessions(&mut self) {
        if let Some(old_mgr) = self.session_mgr.take() {
            unsafe {
                type FnUnreg = unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32;
                let unreg: FnUnreg = std::mem::transmute(old_mgr.vtbl(7));
                let _ = unreg(old_mgr.0, self.sess_cb as *mut c_void);
            }
        }
    }

    pub fn stop(&mut self) {
        self.stopped.store(true, Ordering::Release);
        self.unbind_sessions();
        unsafe {
            if let Some(old_ep) = self.ep_vol.take() {
                type FnUnreg = unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32;
                let unreg: FnUnreg = std::mem::transmute(old_ep.vtbl(4));
                let _ = unreg(old_ep.0, self.ep_cb as *mut c_void);
            }
            if let Some(en) = self.enumerator.take() {
                type FnUnreg = unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32;
                let unreg: FnUnreg = std::mem::transmute(en.vtbl(7));
                let _ = unreg(en.0, self.mm_client as *mut c_void);
            }
        }
    }
}

impl Drop for AudioWatcher {
    fn drop(&mut self) {
        self.stop();
        unsafe {
            if !self.mm_client.is_null() {
                mm_release(self.mm_client);
                self.mm_client = ptr::null_mut();
            }
            if !self.ep_cb.is_null() {
                ep_release(self.ep_cb);
                self.ep_cb = ptr::null_mut();
            }
            if !self.sess_cb.is_null() {
                sn_release(self.sess_cb);
                self.sess_cb = ptr::null_mut();
            }
        }
    }
}

pub fn list_sessions(dev_id_opt: Option<&str>, cfg: &AppConfig) -> Result<Vec<AudioSession>, i32> {
    let mut map: BTreeMap<String, AudioSession> = BTreeMap::new();
    with_session_controls(dev_id_opt, |key, is_sys, state, pid, exe, sav| {
        let (vol, muted) = unsafe { sav_get_vol_mute(sav) };
        let active = state == 1;
        if let Some(existing) = map.get_mut(key) {
            let take_vals =
                (active && !existing.active) || (active == existing.active && vol > existing.volume);
            existing.active |= active;
            if take_vals {
                existing.volume = vol;
                existing.muted = muted;
            }
        } else {
            map.insert(
                key.to_string(),
                AudioSession {
                    key: key.to_string(),
                    display_name: friendly_app_name(is_sys, exe, pid, cfg),
                    exe_path: exe.to_string(),
                    is_system_sounds: is_sys,
                    is_music: !is_sys && is_music_app_match(key, exe, &cfg.music_app_name),
                    active,
                    volume: vol,
                    muted,
                },
            );
        }
    })?;
    let mut items: Vec<AudioSession> = map.into_values().collect();
    sort_sessions_for_display(&mut items);
    Ok(items)
}

pub(crate) fn session_matches_target(key: &str, exe: &str, target: &str) -> bool {
    let tk = unicode_key(target.trim());
    if tk.is_empty() {
        return false;
    }
    key == tk
        || unicode_key(exe).contains(&tk)
        || std::path::Path::new(exe)
            .file_name()
            .and_then(|n| n.to_str())
            .map(|f| unicode_key(f) == tk)
            .unwrap_or(false)
}

#[cfg(test)]
fn plan_sync_volume_targets(sessions: &[(&str, &str)], target_key: &str, sync_all: bool) -> Option<Vec<usize>> {
    let mut matched = Vec::new();
    let mut others = Vec::new();
    for (idx, (key, exe)) in sessions.iter().enumerate() {
        if session_matches_target(key, exe, target_key) {
            matched.push(idx);
        } else if sync_all {
            others.push(idx);
        }
    }
    if matched.is_empty() {
        return None;
    }
    matched.extend(others);
    Some(matched)
}

pub fn set_session_volume(dev_id_opt: Option<&str>, target_key: &str, vol_0_100: u32, cfg: &AppConfig) -> Result<(), i32> {
    let clamped = crate::config::clamp_volume_with_limit(vol_0_100, cfg);
    let mut ok_count = 0usize;
    let mut first_err = None;
    let mut others: Vec<ComPtr> = Vec::new();
    with_session_controls(dev_id_opt, |key, _, _, _, exe, sav| {
        if session_matches_target(key, exe, target_key) {
            if let Err(e) = unsafe { preserve_and_set_sav_vol(sav, clamped, cfg.prevent_balance_reset) } {
                if first_err.is_none() {
                    first_err = Some(e);
                }
            } else {
                ok_count += 1;
            }
        } else if cfg.sync_app_volume {
            others.push(unsafe { sav.clone_ref() });
        }
    })?;
    eval_multi_handle_write_result(ok_count, first_err)?;
    if let Some(e) = first_err {
        crate::config::append_log(&format!(
            "[WARN] set_session_volume({target_key}): partial handle error 0x{e:08X} (ok={ok_count})"
        ));
    }
    if cfg.sync_app_volume {
        for sav in &others {
            let _ = unsafe { preserve_and_set_sav_vol(sav, clamped, cfg.prevent_balance_reset) };
        }
    }
    Ok(())
}

pub(crate) fn pick_authoritative_session_vol(candidates: &[(bool, u32)]) -> Option<u32> {
    let mut best: Option<(bool, u32)> = None;
    for &(active, vol) in candidates {
        let better = match best {
            None => true,
            Some((ba, bv)) => (active && !ba) || (active == ba && vol > bv),
        };
        if better {
            best = Some((active, vol));
        }
    }
    best.map(|(_, v)| v)
}

pub fn step_session_volume(dev_id_opt: Option<&str>, target_key: &str, delta: i32, cfg: &AppConfig) -> Result<Option<(String, u32)>, i32> {
    let mut candidates: Vec<(bool, u32)> = Vec::new();
    let mut matched: Vec<(ComPtr, bool, u32, String)> = Vec::new();
    let mut others: Vec<ComPtr> = Vec::new();
    with_session_controls(dev_id_opt, |key, is_sys, state, pid, exe, sav| {
        if session_matches_target(key, exe, target_key) {
            let (cur, _) = unsafe { sav_get_vol_mute(sav) };
            candidates.push((state == 1, cur));
            matched.push((unsafe { sav.clone_ref() }, is_sys, pid, exe.to_string()));
        } else if cfg.sync_app_volume {
            others.push(unsafe { sav.clone_ref() });
        }
    })?;
    let Some(base_vol) = pick_authoritative_session_vol(&candidates) else {
        return Ok(None);
    };
    let raw = (base_vol as i32 + delta).clamp(0, 100) as u32;
    let next = crate::config::clamp_volume_with_limit(raw, cfg);

    let mut result: Option<(String, u32)> = None;
    let mut ok_count = 0usize;
    let mut first_err: Option<i32> = None;
    for (sav, is_sys, pid, exe) in &matched {
        if let Err(e) = unsafe { preserve_and_set_sav_vol(sav, next, cfg.prevent_balance_reset) } {
            if first_err.is_none() {
                first_err = Some(e);
            }
        } else {
            ok_count += 1;
            if result.is_none() {
                result = Some((friendly_app_name(*is_sys, exe, *pid, cfg), next));
            }
        }
    }
    if ok_count == 0 {
        return match first_err {
            Some(e) => Err(e),
            None => Ok(None),
        };
    }
    if let Some(e) = first_err {
        crate::config::append_log(&format!(
            "[WARN] step_session_volume({target_key}): partial handle error 0x{e:08X} (ok={ok_count})"
        ));
    }
    if cfg.sync_app_volume {
        for sav in &others {
            let _ = unsafe { preserve_and_set_sav_vol(sav, next, cfg.prevent_balance_reset) };
        }
    }
    Ok(result)
}

pub(crate) fn pick_authoritative_session_mute(candidates: &[(bool, u32, bool)]) -> Option<bool> {
    let mut best: Option<(bool, u32, bool)> = None;
    for &(active, vol, muted) in candidates {
        let better = match best {
            None => true,
            Some((ba, bv, _)) => (active && !ba) || (active == ba && vol > bv),
        };
        if better {
            best = Some((active, vol, muted));
        }
    }
    best.map(|(_, _, m)| m)
}

pub fn toggle_session_mute(dev_id_opt: Option<&str>, target_key: &str) -> Result<bool, i32> {
    let mut candidates: Vec<(bool, u32, bool)> = Vec::new();
    let mut matched: Vec<ComPtr> = Vec::new();
    with_session_controls(dev_id_opt, |key, _, state, _, exe, sav| {
        if session_matches_target(key, exe, target_key) {
            let (vol, muted) = unsafe { sav_get_vol_mute(sav) };
            candidates.push((state == 1, vol, muted));
            matched.push(unsafe { sav.clone_ref() });
        }
    })?;
    let Some(cur_muted) = pick_authoritative_session_mute(&candidates) else {
        return Err(E_NOTFOUND);
    };
    let next = !cur_muted;
    let mut ok_count = 0usize;
    let mut first_err = None;
    for sav in &matched {
        if let Err(e) = unsafe { sav_set_mute(sav, next) } {
            if first_err.is_none() {
                first_err = Some(e);
            }
        } else {
            ok_count += 1;
        }
    }
    eval_multi_handle_write_result(ok_count, first_err)?;
    if let Some(e) = first_err {
        crate::config::append_log(&format!(
            "[WARN] toggle_session_mute({target_key}): partial handle error 0x{e:08X} (ok={ok_count})"
        ));
    }
    Ok(next)
}

pub fn step_foreground_volume(delta: i32, cfg: &AppConfig) -> Result<Option<(String, u32)>, i32> {
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.is_null() {
        return Ok(None);
    }
    let mut fg_pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, &mut fg_pid) };
    if fg_pid == 0 {
        return Ok(None);
    }
    let fg_key = process_exe_path(fg_pid)
        .map(|p| unicode_key(&p))
        .unwrap_or_else(|| format!("pid:{fg_pid}"));
    let mut candidates: Vec<(bool, u32)> = Vec::new();
    let mut matched: Vec<(ComPtr, bool, u32, String)> = Vec::new();
    let mut others: Vec<ComPtr> = Vec::new();
    with_session_controls(None, |key, is_sys, state, pid, exe, sav| {
        if key == fg_key || (!is_sys && pid == fg_pid) {
            let (cur, _) = unsafe { sav_get_vol_mute(sav) };
            candidates.push((state == 1, cur));
            matched.push((unsafe { sav.clone_ref() }, is_sys, pid, exe.to_string()));
        } else if cfg.sync_app_volume {
            others.push(unsafe { sav.clone_ref() });
        }
    })?;
    let Some(base_vol) = pick_authoritative_session_vol(&candidates) else {
        return Ok(None);
    };
    let raw = (base_vol as i32 + delta).clamp(0, 100) as u32;
    let next = crate::config::clamp_volume_with_limit(raw, cfg);

    let mut result: Option<(String, u32)> = None;
    let mut ok_count = 0usize;
    let mut first_err: Option<i32> = None;
    for (sav, is_sys, pid, exe) in &matched {
        if let Err(e) = unsafe { preserve_and_set_sav_vol(sav, next, cfg.prevent_balance_reset) } {
            if first_err.is_none() {
                first_err = Some(e);
            }
        } else {
            ok_count += 1;
            if result.is_none() {
                result = Some((friendly_app_name(*is_sys, exe, *pid, cfg), next));
            }
        }
    }
    if ok_count == 0 {
        return match first_err {
            Some(e) => Err(e),
            None => Ok(None),
        };
    }
    if let Some(e) = first_err {
        crate::config::append_log(&format!(
            "[WARN] step_foreground_volume: partial handle error 0x{e:08X} (ok={ok_count})"
        ));
    }
    if cfg.sync_app_volume {
        for sav in &others {
            let _ = unsafe { preserve_and_set_sav_vol(sav, next, cfg.prevent_balance_reset) };
        }
    }
    Ok(result)
}

pub fn toggle_foreground_mute(cfg: &AppConfig) -> Result<Option<(String, bool)>, i32> {
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.is_null() {
        return Ok(None);
    }
    let mut fg_pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, &mut fg_pid) };
    if fg_pid == 0 {
        return Ok(None);
    }
    let fg_key = process_exe_path(fg_pid)
        .map(|p| unicode_key(&p))
        .unwrap_or_else(|| format!("pid:{fg_pid}"));
    let mut candidates: Vec<(bool, u32, bool)> = Vec::new();
    let mut matched: Vec<ComPtr> = Vec::new();
    let mut app_name: Option<String> = None;
    with_session_controls(None, |key, is_sys, state, pid, exe, sav| {
        if key == fg_key || (!is_sys && pid == fg_pid) {
            let (vol, muted) = unsafe { sav_get_vol_mute(sav) };
            candidates.push((state == 1, vol, muted));
            matched.push(unsafe { sav.clone_ref() });
            if app_name.is_none() {
                app_name = Some(friendly_app_name(is_sys, exe, pid, cfg));
            }
        }
    })?;
    let Some(cur_muted) = pick_authoritative_session_mute(&candidates) else {
        return Ok(None);
    };
    let next = !cur_muted;
    let mut ok_count = 0usize;
    let mut first_err: Option<i32> = None;
    for sav in &matched {
        if let Err(e) = unsafe { sav_set_mute(sav, next) } {
            if first_err.is_none() {
                first_err = Some(e);
            }
        } else {
            ok_count += 1;
        }
    }
    if ok_count == 0 {
        return match first_err {
            Some(e) => Err(e),
            None => Ok(None),
        };
    }
    if let Some(e) = first_err {
        crate::config::append_log(&format!(
            "[WARN] toggle_foreground_mute: partial handle error 0x{e:08X} (ok={ok_count})"
        ));
    }
    Ok(app_name.map(|name| (name, next)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cyrillic_device_and_exe_match() {
        assert!(match_device_name("Станция Алиса (Станция Мини 3 Stereo)", "станция алиса"));
        assert!(match_device_name("ДИНАМИКИ (Realtek(R) Audio)", "динамики"));
        assert!(!match_device_name("Динамики", "наушники"));
        assert!(session_matches_target(
            &unicode_key(r"M:\Игры\Game.exe"),
            r"M:\Игры\Game.exe",
            "game.exe"
        ));
    }

    #[test]
    fn balance_preserve_keeps_ratio() {
        let out = apply_channel_balance_preserve(&[1.0, 0.5], 0.6);
        assert!((out[0] - 0.6).abs() < 0.001);
        assert!((out[1] - 0.3).abs() < 0.001);
        let no_amp = apply_channel_balance_preserve(&[0.5, 0.25], 0.5);
        assert!((no_amp[0] - 0.5).abs() < 0.001);
        assert!((no_amp[1] - 0.25).abs() < 0.001);
        let zero = apply_channel_balance_preserve(&[0.0, 0.0], 0.5);
        assert_eq!(zero, vec![0.5, 0.5]);
    }

    #[test]
    fn device_glyph_classification() {
        assert_eq!(classify_device_glyph("Наушники HyperX"), 0xE7F6);
        assert_eq!(classify_device_glyph("Станция Алиса Stereo"), 0xE702);
        assert_eq!(classify_device_glyph("NVIDIA HDMI Display"), 0xE7F4);
        assert_eq!(classify_device_glyph("Динамики Realtek"), 0xE7F5);
        assert_eq!(
            classify_device_glyph_ex("Динамики (MCHOSE V9 Pro 2)", 5, r"%windir%\system32\mmres.dll,-3015"),
            0xE7F6
        );
        assert_eq!(
            classify_device_glyph_ex("Динамики (USB Audio)", 1, r"%windir%\system32\mmres.dll,-3011"),
            0xE7F6
        );
        assert_eq!(
            classify_device_glyph_ex("AG275QXN", 9, r"%windir%\system32\mmres.dll,-3017"),
            0xE7F4
        );
    }

    #[test]
    fn music_app_matches_and_sorts_first_among_apps() {
        let mut items = vec![
            AudioSession {
                key: "c:/a/alpha.exe".to_string(),
                display_name: "Alpha".to_string(),
                exe_path: r"C:\a\alpha.exe".to_string(),
                is_system_sounds: false,
                is_music: false,
                active: false,
                volume: 50,
                muted: false,
            },
            AudioSession {
                key: "__system_sounds__".to_string(),
                display_name: "System Sounds".to_string(),
                exe_path: String::new(),
                is_system_sounds: true,
                is_music: false,
                active: false,
                volume: 50,
                muted: false,
            },
            AudioSession {
                key: "c:/m/spotify.exe".to_string(),
                display_name: "Spotify".to_string(),
                exe_path: r"C:\m\spotify.exe".to_string(),
                is_system_sounds: false,
                is_music: is_music_app_match("c:/m/spotify.exe", r"C:\m\spotify.exe", "spotify.exe"),
                active: false,
                volume: 80,
                muted: false,
            },
        ];
        assert!(items[2].is_music);
        sort_sessions_for_display(&mut items);
        assert_eq!(items[0].display_name, "Spotify");
        assert_eq!(items[1].display_name, "Alpha");
        assert_eq!(items[2].display_name, "System Sounds");
    }

    #[test]
    fn delayed_factor_selects_expired_entry_without_overwriting_with_newer() {
        let t0 = Instant::now();
        let latency = Duration::from_millis(50);
        let mut hist = VecDeque::new();
        hist.push_back((t0, 0.25));
        hist.push_back((t0 + Duration::from_millis(30), 0.75));
        hist.push_back((t0 + Duration::from_millis(55), 0.90));
        let picked = select_delayed_factor(&mut hist, t0 + Duration::from_millis(55), latency, 1.0);
        assert!((picked - 0.25).abs() < 0.001, "expected expired factor 0.25, got {picked}");
        let picked2 = select_delayed_factor(&mut hist, t0 + Duration::from_millis(85), latency, 1.0);
        assert!((picked2 - 0.75).abs() < 0.001, "expected next expired factor 0.75, got {picked2}");
    }

    #[test]
    fn session_matches_target_rejects_empty_and_whitespace() {
        assert!(!session_matches_target("c:/app.exe", r"C:\app.exe", ""));
        assert!(!session_matches_target("c:/app.exe", r"C:\app.exe", "   "));
        assert!(session_matches_target("c:/app.exe", r"C:\app.exe", "app.exe"));
    }

    #[test]
    fn plan_sync_volume_targets_does_not_mutate_on_missing_target() {
        let sessions = [
            ("c:/a/alpha.exe", r"C:\a\alpha.exe"),
            ("c:/b/beta.exe", r"C:\b\beta.exe"),
            ("__system_sounds__", ""),
        ];
        assert_eq!(plan_sync_volume_targets(&sessions, "missing.exe", true), None);
        assert_eq!(plan_sync_volume_targets(&sessions, "alpha.exe", false), Some(vec![0]));
        assert_eq!(plan_sync_volume_targets(&sessions, "alpha.exe", true), Some(vec![0, 1, 2]));
    }

    #[test]
    fn session_sort_is_stable_when_active_toggles() {
        let mk = |ag_active: bool, ff_active: bool| -> Vec<AudioSession> {
            let mut v = vec![
                AudioSession {
                    key: "__system_sounds__".to_string(),
                    display_name: "Системные звуки".to_string(),
                    exe_path: String::new(),
                    is_system_sounds: true,
                    is_music: false,
                    active: true,
                    volume: 30,
                    muted: false,
                },
                AudioSession {
                    key: "firefox.exe".to_string(),
                    display_name: "Firefox".to_string(),
                    exe_path: String::new(),
                    is_system_sounds: false,
                    is_music: false,
                    active: ff_active,
                    volume: 100,
                    muted: false,
                },
                AudioSession {
                    key: "antigravity.exe".to_string(),
                    display_name: "Antigravity".to_string(),
                    exe_path: String::new(),
                    is_system_sounds: false,
                    is_music: false,
                    active: ag_active,
                    volume: 100,
                    muted: false,
                },
            ];
            sort_sessions_for_display(&mut v);
            v
        };
        let s1: Vec<String> = mk(false, true).into_iter().map(|s| s.display_name).collect();
        let s2: Vec<String> = mk(true, false).into_iter().map(|s| s.display_name).collect();
        let s3: Vec<String> = mk(true, true).into_iter().map(|s| s.display_name).collect();
        assert_eq!(s1, vec!["Antigravity", "Firefox", "Системные звуки"]);
        assert_eq!(s2, s1);
        assert_eq!(s3, s1);
    }

    #[test]
    fn agc_handle_reads_valid_db_range_and_applies_vol_ok() {
        init_com().expect("COM init");
        let Ok(h) = AgcHandle::open_default() else {
            return; // No active audio device (e.g., headless CI)
        };
        assert!(h.min_db <= -10.0, "unexpected min_db={}", h.min_db);
        assert!(h.max_db >= -1.0 && h.max_db <= 24.0, "unexpected max_db={}", h.max_db);
        assert!((h.max_db - h.min_db) >= 10.0, "range too small: {}..{}", h.min_db, h.max_db);
        let (db, sc, muted) = h.get_vol_db_scalar_mute().expect("get_vol_db_scalar_mute");
        assert!(db >= h.min_db - 0.1 && db <= h.max_db + 0.1, "db={db} outside {}..{}", h.min_db, h.max_db);
        assert!((0.0..=1.0).contains(&sc), "scalar={sc} out of range");
        println!("[COM OK] range=[{:.2}..{:.2}] dB cur_db={:.2} scalar={:.3} muted={muted}", h.min_db, h.max_db, db, sc);
        h.set_vol_db(db).expect("SetMasterVolumeLevel must return S_OK");
    }

    #[test]
    fn wave_format_struct_sizes_and_loudness_eq_parser() {
        assert_eq!(std::mem::size_of::<WaveFormatEx>(), 18);
        assert_eq!(std::mem::size_of::<WaveFormatExtensible>(), 40);
        assert_eq!(
            extract_endpoint_guid("{0.0.0.00000000}.{3cef4116-1533-40e9-9c5b-737906d0e4fe}"),
            Some("{3cef4116-1533-40e9-9c5b-737906d0e4fe}")
        );
        assert_eq!(extract_endpoint_guid("invalid"), None);
        let on_bytes = [0x0B, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0x00, 0x00];
        let off_bytes = [0x0B, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
        assert!(parse_loudness_eq_prop_bytes(&on_bytes));
        assert!(!parse_loudness_eq_prop_bytes(&off_bytes));
        assert!(!parse_loudness_eq_prop_bytes(&[0x0B, 0x00]));
    }

    #[test]
    fn loopback_meter_opens_and_reads_on_default_device() {
        init_com().expect("COM init");
        let Ok(h) = AgcHandle::open_default() else {
            return;
        };
        let win_eq = detect_windows_loudness_eq(&h.device_id);
        let factor = Arc::new(AtomicU32::new(1.0f32.to_bits()));
        let mut lm = LoopbackMeter::start(h.device_id.clone(), factor);
        let mut started = false;
        for _ in 0..50 {
            if lm.is_running() || lm.is_failed() {
                started = lm.is_running();
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(started, "LoopbackMeter failed to reach RUNNING state");
        thread::sleep(Duration::from_millis(60));
        let (rms, peak) = lm.read_rms_peak();
        assert!(rms.is_finite() && (0.0..=1.0).contains(&rms), "rms={rms}");
        assert!(peak.is_finite() && (0.0..=1.0).contains(&peak), "peak={peak}");
        assert!(!lm.is_invalidated(), "unexpected device invalidation");
        println!("[LOOPBACK OK] rms={rms:.5} peak={peak:.5} win_loudness_eq={win_eq}");
        lm.stop_and_join();
    }

    #[test]
    fn multi_session_handles_do_not_crush_active_volume() {
        let mut bases = [0.0f32, 1.0f32];
        let actuals = [0.0f32, 0.5f32];
        let max_b = compute_multi_handle_update(&mut bases, &actuals, 0.5, 0.25);
        assert_eq!(bases[0], 0.0);
        assert_eq!(bases[1], 1.0);
        assert_eq!(max_b, 1.0);
    }

    #[test]
    fn session_leveler_detects_manual_edit_at_deep_attenuation() {
        // At factor = 0.015, manual Windows Volume Mixer drop from 100% (0.015) to 50% (0.0075)
        // must recover base = 0.50 instead of being swallowed by a fixed 0.03 threshold.
        let mut bases = [1.0f32];
        let actuals = [0.0075f32];
        let max_b = compute_multi_handle_update(&mut bases, &actuals, 0.015, 0.015);
        assert!((bases[0] - 0.50).abs() < 0.01, "expected 0.50, got {}", bases[0]);
        assert!((max_b - 0.50).abs() < 0.01, "expected 0.50, got {max_b}");

        // Tiny COM jitter (0.0003) below floor threshold (0.0005) keeps base untouched.
        let mut jitter_bases = [1.0f32];
        let jitter_actuals = [0.0147f32];
        let _ = compute_multi_handle_update(&mut jitter_bases, &jitter_actuals, 0.015, 0.015);
        assert_eq!(jitter_bases[0], 1.0);

        // At -40 dB (factor = 0.01), a 10% manual drop (0.01 -> 0.009) must be detected.
        let mut deep_bases = [1.0f32];
        let deep_actuals = [0.009f32];
        let deep_max = compute_multi_handle_update(&mut deep_bases, &deep_actuals, 0.01, 0.01);
        assert!((deep_bases[0] - 0.90).abs() < 0.01, "expected 0.90, got {}", deep_bases[0]);
        assert!((deep_max - 0.90).abs() < 0.01, "expected 0.90, got {deep_max}");
    }

    #[test]
    fn loopback_latency_adapts_for_realtek_and_bluetooth_a2dp() {
        assert_eq!(compute_loopback_latency_ms(10, 10), 40);
        assert_eq!(compute_loopback_latency_ms(0, 5), 35);
        assert_eq!(compute_loopback_latency_ms(180, 20), 220);
        assert_eq!(compute_loopback_latency_ms(500, 50), 300);
    }

    #[test]
    fn multi_handle_write_result_handles_partial_stale_handles() {
        assert_eq!(eval_multi_handle_write_result(1, Some(-2147467259)), Ok(()));
        assert_eq!(eval_multi_handle_write_result(2, None), Ok(()));
        assert_eq!(eval_multi_handle_write_result(0, Some(-2147024891)), Err(-2147024891));
        assert_eq!(eval_multi_handle_write_result(0, None), Err(E_NOTFOUND));
    }

    #[test]
    fn next_applied_factor_prevents_open_loop_feedback() {
        assert_eq!(next_applied_factor(0.5, 0.25, 0, 0, 0), 1.0);
        assert_eq!(next_applied_factor(0.5, 0.25, 2, 2, 0), 0.5);
        assert_eq!(next_applied_factor(0.5, 0.25, 2, 2, 1), 0.25);
        assert_eq!(next_applied_factor(0.5, 0.25, 2, 0, 0), 0.25);
        assert_eq!(next_applied_factor(0.0, 0.0, 1, 1, 1), crate::agc::MIN_ATTEN_FACTOR);
    }

    #[test]
    fn cycle_device_selection_starts_at_pool_zero_and_avoids_id_name_collision() {
        let mk = |id: &str, name: &str, def: bool| AudioDevice {
            id: id.to_string(),
            name: name.to_string(),
            is_default: def,
            volume: 50,
            muted: false,
            glyph: 0xE767,
            form_factor: 1,
            icon_path: String::new(),
        };
        let active = vec![
            mk("{id-usb}", "Динамики (USB Headset)", false),
            mk("{id-sp}", "Динамики (Realtek)", false),
            mk("{id-bt}", "Bluetooth Speaker", true),
        ];
        // Current default is outside configured pool -> must pick pool[0], NOT pool[1].
        let configured = vec![
            CycleDeviceEntry { id: "{ID-USB}".to_string(), name: "Динамики".to_string() },
            CycleDeviceEntry { id: "{ID-SP}".to_string(), name: "Realtek".to_string() },
        ];
        let picked = select_next_cycle_device(&active, &configured).unwrap();
        assert_eq!(picked.id, "{id-usb}");

        // Offline device with non-empty id must NOT hijack an active device via substring name.
        let active2 = vec![
            mk("{id-usb}", "Динамики (USB Headset)", true),
            mk("{id-hdmi}", "HDMI Monitor", false),
        ];
        let configured2 = vec![
            CycleDeviceEntry { id: "{id-offline}".to_string(), name: "Динамики".to_string() },
            CycleDeviceEntry { id: "{id-hdmi}".to_string(), name: "HDMI".to_string() },
        ];
        // Only 1 configured match -> falls back to active list and steps from usb to hdmi.
        let picked2 = select_next_cycle_device(&active2, &configured2).unwrap();
        assert_eq!(picked2.id, "{id-hdmi}");
    }

    #[test]
    fn pick_authoritative_session_vol_prefers_active_and_max() {
        assert_eq!(pick_authoritative_session_vol(&[]), None);
        assert_eq!(pick_authoritative_session_vol(&[(false, 0), (true, 100)]), Some(100));
        assert_eq!(pick_authoritative_session_vol(&[(false, 80), (true, 40)]), Some(40));
        assert_eq!(pick_authoritative_session_vol(&[(true, 20), (true, 75)]), Some(75));
        assert_eq!(pick_authoritative_session_vol(&[(false, 10), (false, 50)]), Some(50));
    }

    #[test]
    fn pick_authoritative_session_mute_prefers_active_and_max_vol() {
        assert_eq!(pick_authoritative_session_mute(&[]), None);
        assert_eq!(
            pick_authoritative_session_mute(&[(false, 100, true), (true, 20, false)]),
            Some(false)
        );
        assert_eq!(
            pick_authoritative_session_mute(&[(true, 30, true), (true, 80, false)]),
            Some(false)
        );
        assert_eq!(
            pick_authoritative_session_mute(&[(false, 20, false), (false, 70, true)]),
            Some(true)
        );
    }

    #[test]
    fn plan_linked_mic_switch_handles_active_already_default_offline_and_unbound() {
        let cap = AudioDevice {
            id: "{mic-usb}".to_string(),
            name: "USB Mic".to_string(),
            volume: 80,
            muted: false,
            is_default: false,
            glyph: 0xE720,
            icon_path: String::new(),
            form_factor: 0,
        };
        let links = vec![
            DeviceMicLink {
                output_id: "{out-hs}".to_string(),
                output_name: "Headset".to_string(),
                mic_id: "{MIC-USB}".to_string(),
                mic_name: "Saved USB Mic".to_string(),
            },
            DeviceMicLink {
                output_id: "{out-off}".to_string(),
                output_name: "Speakers".to_string(),
                mic_id: "{mic-gone}".to_string(),
                mic_name: "Old Mic".to_string(),
            },
        ];
        assert_eq!(
            plan_linked_mic_switch("{out-other}", &links, &[cap.clone()], None, None, None),
            MicSwitchPlan::NotLinked
        );
        assert_eq!(
            plan_linked_mic_switch("{OUT-HS}", &links, &[cap.clone()], Some("{mic-other}"), Some("{mic-usb}"), Some("{mic-usb}")),
            MicSwitchPlan::Switch {
                mic_id: "{mic-usb}".to_string(),
                mic_name: "USB Mic".to_string(),
            }
        );
        assert_eq!(
            plan_linked_mic_switch("{out-hs}", &links, &[cap.clone()], Some("{mic-usb}"), Some("{mic-other}"), Some("{mic-usb}")),
            MicSwitchPlan::Switch {
                mic_id: "{mic-usb}".to_string(),
                mic_name: "USB Mic".to_string(),
            }
        );
        assert_eq!(
            plan_linked_mic_switch("{out-hs}", &links, &[cap.clone()], Some("{MIC-USB}"), Some("{mic-usb}"), Some("{mic-usb}")),
            MicSwitchPlan::AlreadyDefault("USB Mic".to_string())
        );
        assert_eq!(
            plan_linked_mic_switch("{out-off}", &links, &[cap], None, None, None),
            MicSwitchPlan::Offline("Old Mic".to_string())
        );
    }

    #[test]
    fn process_loopback_raw_supports_pcm24_packed_and_fuzzes_all_formats() {
        let mut kw = KWeightFilter::new(48_000);
        // 2 channels, 24-bit packed: +0.5 (0x400000) and -0.5 (0xC00000) in LE 3-byte frames.
        let mut pcm24 = Vec::new();
        for _ in 0..8 {
            pcm24.extend_from_slice(&[0x00, 0x00, 0x40, 0x00, 0x00, 0xC0]);
        }
        let mut peak = 0.0f32;
        let sum_sq = process_loopback_raw(&pcm24, 6, 2, SampleFmt::Pcm24Packed, 1.0, &mut kw, &mut peak);
        assert!(sum_sq.is_finite() && sum_sq > 0.0, "pcm24 sum_sq={sum_sq}");
        assert!((peak - 0.5).abs() < 0.01, "pcm24 peak={peak}");

        // Guard zero frame_bytes / ch_cnt.
        assert_eq!(process_loopback_raw(&pcm24, 0, 2, SampleFmt::Float32, 1.0, &mut kw, &mut peak), 0.0);
        assert_eq!(process_loopback_raw(&pcm24, 8, 0, SampleFmt::Float32, 1.0, &mut kw, &mut peak), 0.0);

        // NaN / Inf Float32 must not poison energy or peak.
        let mut bad_f32 = Vec::new();
        for v in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.25] {
            bad_f32.extend_from_slice(&v.to_le_bytes());
        }
        let mut p_bad = 0.0f32;
        let e_bad = process_loopback_raw(&bad_f32, 8, 2, SampleFmt::Float32, 1.0, &mut kw, &mut p_bad);
        assert!(e_bad.is_finite() && p_bad.is_finite() && p_bad <= 1.0);

        // Random-seed fuzz over all 5 formats, odd/truncated lengths, and channel counts 1..=16.
        let fmts = [
            (SampleFmt::Float32, 4usize),
            (SampleFmt::Pcm16, 2usize),
            (SampleFmt::Pcm24Packed, 3usize),
            (SampleFmt::Pcm24In32, 4usize),
            (SampleFmt::Pcm32, 4usize),
        ];
        let mut seed: u64 = 0xDECA_FBAD_2027_0102;
        for _ in 0..150 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let (fmt, bps) = fmts[((seed >> 40) as usize) % fmts.len()];
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let ch = (((seed >> 40) as usize) % 16) + 1;
            let frame_b = ch * bps;
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let len = ((seed >> 32) as usize) % (frame_b * 5 + 7);
            let mut raw = vec![0u8; len];
            for b in &mut raw {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                *b = (seed >> 48) as u8;
            }
            let mut pk = 0.0f32;
            let e = process_loopback_raw(&raw, frame_b, ch, fmt, 1.5, &mut kw, &mut pk);
            assert!(e.is_finite() && e >= 0.0 && pk.is_finite() && pk >= 0.0);
        }
    }

    #[test]
    fn should_record_factor_throttles_unchanged_and_keeps_changes() {
        let t0 = Instant::now();
        let mut h = VecDeque::new();
        assert!(should_record_factor(&h, t0, 1.0));
        h.push_back((t0, 1.0));
        assert!(!should_record_factor(&h, t0 + Duration::from_millis(2), 1.0));
        assert!(should_record_factor(&h, t0 + Duration::from_millis(2), 0.8));
        assert!(should_record_factor(&h, t0 + Duration::from_millis(5), 1.0));
    }

    #[test]
    fn resolve_refresh_session_base_prevents_full_scale_spike_on_com_error() {
        assert_eq!(resolve_refresh_session_base(Some(0.15), None, 0.5), Some((0.15, false)));
        assert_eq!(resolve_refresh_session_base(None, None, 0.5), None);
        assert_eq!(resolve_refresh_session_base(Some(0.20), Some(0.10), 0.5), Some((0.20, false)));
        assert_eq!(resolve_refresh_session_base(Some(0.20), Some(0.30), 0.5), Some((0.60, false)));
        assert_eq!(resolve_refresh_session_base(Some(0.20), Some(0.80), 0.5), Some((1.0, false)));
        assert_eq!(resolve_refresh_session_base(None, Some(0.25), 0.5), Some((0.25, true)));
        assert_eq!(resolve_refresh_session_base(None, Some(0.25), 1.0), Some((0.25, false)));
    }
}
