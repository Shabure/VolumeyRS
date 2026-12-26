use crate::config::{AppConfig, CycleDeviceEntry};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{fence, AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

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
const RPC_E_CHANGED_MODE: i32 = 0x8001_0106u32 as i32;
const E_RENDER: i32 = 0;
const DEVICE_STATE_ACTIVE: u32 = 1;
const STGM_READ: u32 = 0;
const VT_UI4: u16 = 19;
const VT_LPWSTR: u16 = 31;
const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
const E_NOTFOUND: i32 = 0x8007_0490u32 as i32;
const E_NOINTERFACE: i32 = 0x8000_4002u32 as i32;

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
    } else if low.contains("bluetooth") || low.contains("stereo") || low.contains("станци") || low.contains("bt-speaker") || low.contains("jbl") {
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
    static PID_EXE_CACHE: RefCell<HashMap<u32, String>> = RefCell::new(HashMap::new());
}

fn with_enumerator<T, F>(mut f: F) -> Result<T, i32>
where
    F: FnMut(&ComPtr) -> Result<T, i32>,
{
    let first = CACHED_ENUM.with(|cell| {
        let mut opt = cell.borrow_mut();
        if opt.is_none() {
            *opt = Some(create_enumerator()?);
        }
        let en = opt.as_ref().unwrap();
        f(en)
    });
    if first.is_ok() {
        return first;
    }
    // Retry once with a fresh enumerator in case the audio service restarted.
    let fresh = create_enumerator()?;
    let res = f(&fresh);
    if res.is_ok() {
        CACHED_ENUM.with(|cell| {
            *cell.borrow_mut() = Some(fresh);
        });
    }
    res
}

pub fn clear_pid_exe_cache() {
    PID_EXE_CACHE.with(|cell| cell.borrow_mut().clear());
}

unsafe fn get_default_endpoint(en: &ComPtr) -> Result<ComPtr, i32> {
    type FnGetDef = unsafe extern "system" fn(*mut c_void, i32, i32, *mut *mut c_void) -> i32;
    let func: FnGetDef = std::mem::transmute(en.vtbl(4));
    let mut raw: *mut c_void = ptr::null_mut();
    let hr = func(en.0, E_RENDER, 0, &mut raw);
    if hr < 0 {
        return Err(hr);
    }
    ComPtr::from_raw(raw).ok_or(-1)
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

unsafe fn preserve_and_set_sav_vol(sav: &ComPtr, vol_0_100: u32, preserve_balance: bool) -> Result<(), i32> {
    let target = (vol_0_100.min(100) as f32) / 100.0;
    let mut restore_levels: Option<(ComPtr, Vec<f32>)> = None;
    if preserve_balance {
        if let Ok(cav) = sav.query_interface(&IID_I_CHANNEL_AUDIO_VOLUME) {
            type FnGetCount = unsafe extern "system" fn(*mut c_void, *mut u32) -> i32;
            type FnGetChan = unsafe extern "system" fn(*mut c_void, u32, *mut f32) -> i32;
            let gc: FnGetCount = std::mem::transmute(cav.vtbl(3));
            let mut n = 0u32;
            if gc(cav.0, &mut n) >= 0 && n > 1 && n <= 16 {
                let gch: FnGetChan = std::mem::transmute(cav.vtbl(5));
                let mut levels = vec![1.0f32; n as usize];
                let mut ok = true;
                for i in 0..n {
                    if gch(cav.0, i, &mut levels[i as usize]) < 0 {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    let min_l = levels.iter().copied().fold(f32::MAX, f32::min);
                    let max_l = levels.iter().copied().fold(0.0f32, f32::max);
                    // Only restore exact captured per-channel levels when an intentional imbalance exists.
                    if (max_l - min_l) > 0.02 {
                        restore_levels = Some((cav, levels));
                    }
                }
            }
        }
    }
    // Apply master session scalar FIRST; do not mutate channels if SetMasterVolume fails.
    sav_set_vol_raw(sav, target)?;
    if let Some((cav, levels)) = restore_levels {
        type FnSetAll = unsafe extern "system" fn(*mut c_void, u32, *const f32, *const Guid) -> i32;
        let sa: FnSetAll = std::mem::transmute(cav.vtbl(6));
        let _ = sa(cav.0, levels.len() as u32, levels.as_ptr(), ptr::null());
    }
    Ok(())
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
    let hr = sv(sav.0, lvl.clamp(0.0, 1.0), ptr::null());
    if hr < 0 { Err(hr) } else { Ok(()) }
}

unsafe fn sav_set_mute(sav: &ComPtr, muted: bool) -> Result<(), i32> {
    type FnSetM = unsafe extern "system" fn(*mut c_void, i32, *const Guid) -> i32;
    let sm: FnSetM = std::mem::transmute(sav.vtbl(5));
    let hr = sm(sav.0, if muted { 1 } else { 0 }, ptr::null());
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
                let _ = enumerate_session_handles(&dev, &mut |key, _, _, _, _, sav| {
                    if let Ok(dup) = unsafe { sav.query_interface(&IID_I_SIMPLE_AUDIO_VOLUME) } {
                        session_savs.entry(key.to_string()).or_default().push(dup);
                    }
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
        for sav in list {
            if let Err(e) = unsafe { preserve_and_set_sav_vol(sav, clamped, cfg.prevent_balance_reset) } {
                if first_err.is_none() {
                    first_err = Some(e);
                }
            }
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
        match first_err {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }
}

pub fn list_playback_devices() -> Result<Vec<AudioDevice>, i32> {
    with_enumerator(|en| {
        let def_id = unsafe { get_default_endpoint(en).and_then(|d| device_id(&d)).unwrap_or_default() };
        type FnEnum = unsafe extern "system" fn(*mut c_void, i32, u32, *mut *mut c_void) -> i32;
        type FnCount = unsafe extern "system" fn(*mut c_void, *mut u32) -> i32;
        type FnItem = unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32;

        let mut out = Vec::new();
        unsafe {
            let enum_fn: FnEnum = std::mem::transmute(en.vtbl(3));
            let mut col_raw: *mut c_void = ptr::null_mut();
            let hr = enum_fn(en.0, E_RENDER, DEVICE_STATE_ACTIVE, &mut col_raw);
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
                let glyph = classify_device_glyph_ex(&name, form_factor, &icon_path);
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

pub fn cycle_device(configured: &[CycleDeviceEntry]) -> Result<AudioDevice, String> {
    let active = list_playback_devices().map_err(|e| format!("list devices HRESULT=0x{e:08X}"))?;
    if active.len() < 2 {
        return active
            .into_iter()
            .next()
            .ok_or_else(|| "no active playback devices".to_string());
    }

    let mut ordered: Vec<&AudioDevice> = Vec::new();
    for entry in configured {
        let hit = active.iter().find(|d| {
            (!entry.id.is_empty() && d.id.eq_ignore_ascii_case(&entry.id))
                || match_device_name(&d.name, &entry.name)
        });
        if let Some(dev) = hit {
            if !ordered.iter().any(|x| x.id == dev.id) {
                ordered.push(dev);
            }
        }
    }
    let pool: Vec<&AudioDevice> = if ordered.len() >= 2 {
        ordered
    } else {
        active.iter().collect()
    };

    let cur_idx = pool.iter().position(|d| d.is_default).unwrap_or(0);
    let next = pool[(cur_idx + 1) % pool.len()].clone();
    set_default_device(&next.id)
        .map_err(|e| format!("SetDefaultEndpoint failed HRESULT=0x{e:08X}"))?;
    Ok(next)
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
    if let Some(hit) = PID_EXE_CACHE.with(|c| c.borrow().get(&pid).cloned()) {
        return Some(hit);
    }
    let resolved = unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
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
    };
    if let Some(ref p) = resolved {
        PID_EXE_CACHE.with(|c| {
            let mut m = c.borrow_mut();
            if m.len() >= 128 {
                m.clear();
            }
            m.insert(pid, p.clone());
        });
    }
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

fn enumerate_session_handles<F>(dev: &ComPtr, cb: &mut F) -> Result<(), i32>
where
    F: FnMut(&str, bool, i32, u32, &str, &ComPtr),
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
            cb(&key, is_sys, state, pid, &exe, &sav);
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
        enumerate_session_handles(&dev, &mut cb)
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
        post_coalesced(o.hwnd, o.msg_event, &o.pending_mask, &o.stopped, AUDIO_EV_DEFAULT | AUDIO_EV_DEVICES);
    }
    0
}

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
            existing.active |= active;
            if active {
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

fn session_matches_target(key: &str, exe: &str, target: &str) -> bool {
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
    let mut matched = false;
    let mut first_err = None;
    with_session_controls(dev_id_opt, |key, _, _, _, exe, sav| {
        if session_matches_target(key, exe, target_key) {
            matched = true;
            if let Err(e) = unsafe { preserve_and_set_sav_vol(sav, clamped, cfg.prevent_balance_reset) } {
                if first_err.is_none() {
                    first_err = Some(e);
                }
            }
        }
    })?;
    if let Some(e) = first_err {
        return Err(e);
    }
    if !matched {
        return Err(E_NOTFOUND);
    }
    if cfg.sync_app_volume {
        with_session_controls(dev_id_opt, |key, _, _, _, exe, sav| {
            if !session_matches_target(key, exe, target_key) {
                let _ = unsafe { preserve_and_set_sav_vol(sav, clamped, cfg.prevent_balance_reset) };
            }
        })?;
    }
    Ok(())
}

pub fn step_session_volume(dev_id_opt: Option<&str>, target_key: &str, delta: i32, cfg: &AppConfig) -> Result<Option<(String, u32)>, i32> {
    let mut target_level: Option<u32> = None;
    let mut result: Option<(String, u32)> = None;
    let mut first_err: Option<i32> = None;
    with_session_controls(dev_id_opt, |key, is_sys, _, pid, exe, sav| {
        if session_matches_target(key, exe, target_key) {
            let next = match target_level {
                Some(v) => v,
                None => {
                    let (cur, _) = unsafe { sav_get_vol_mute(sav) };
                    let raw = (cur as i32 + delta).clamp(0, 100) as u32;
                    let c = crate::config::clamp_volume_with_limit(raw, cfg);
                    target_level = Some(c);
                    c
                }
            };
            if let Err(e) = unsafe { preserve_and_set_sav_vol(sav, next, cfg.prevent_balance_reset) } {
                if first_err.is_none() {
                    first_err = Some(e);
                }
            }
            result = Some((friendly_app_name(is_sys, exe, pid, cfg), next));
        }
    })?;
    if cfg.sync_app_volume {
        if let Some(sync_v) = target_level {
            with_session_controls(dev_id_opt, |key, _, _, _, exe, sav| {
                if !session_matches_target(key, exe, target_key) {
                    if let Err(e) = unsafe { preserve_and_set_sav_vol(sav, sync_v, cfg.prevent_balance_reset) } {
                        if first_err.is_none() {
                            first_err = Some(e);
                        }
                    }
                }
            })?;
        }
    }
    if let Some(e) = first_err {
        return Err(e);
    }
    Ok(result)
}

pub fn toggle_session_mute(dev_id_opt: Option<&str>, target_key: &str) -> Result<bool, i32> {
    let mut target_state: Option<bool> = None;
    let mut first_err = None;
    with_session_controls(dev_id_opt, |key, _, _, _, exe, sav| {
        if session_matches_target(key, exe, target_key) {
            let next = match target_state {
                Some(s) => s,
                None => {
                    let (_, muted) = unsafe { sav_get_vol_mute(sav) };
                    target_state = Some(!muted);
                    !muted
                }
            };
            if let Err(e) = unsafe { sav_set_mute(sav, next) } {
                if first_err.is_none() {
                    first_err = Some(e);
                }
            }
        }
    })?;
    if let Some(e) = first_err {
        return Err(e);
    }
    target_state.ok_or(E_NOTFOUND)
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
    let mut shared_next: Option<u32> = None;
    let mut result: Option<(String, u32)> = None;
    let mut first_err: Option<i32> = None;
    with_session_controls(None, |key, is_sys, _, pid, exe, sav| {
        if key == fg_key || (!is_sys && pid == fg_pid) {
            let next = match shared_next {
                Some(v) => v,
                None => {
                    let (cur, _) = unsafe { sav_get_vol_mute(sav) };
                    let raw = (cur as i32 + delta).clamp(0, 100) as u32;
                    let c = crate::config::clamp_volume_with_limit(raw, cfg);
                    shared_next = Some(c);
                    c
                }
            };
            if let Err(e) = unsafe { preserve_and_set_sav_vol(sav, next, cfg.prevent_balance_reset) } {
                if first_err.is_none() {
                    first_err = Some(e);
                }
            }
            if result.is_none() {
                result = Some((friendly_app_name(is_sys, exe, pid, cfg), next));
            }
        }
    })?;
    if cfg.sync_app_volume {
        if let Some(sync_v) = shared_next {
            with_session_controls(None, |key, is_sys, _, pid, _, sav| {
                if !(key == fg_key || (!is_sys && pid == fg_pid)) {
                    if let Err(e) = unsafe { preserve_and_set_sav_vol(sav, sync_v, cfg.prevent_balance_reset) } {
                        if first_err.is_none() {
                            first_err = Some(e);
                        }
                    }
                }
            })?;
        }
    }
    if let Some(e) = first_err {
        return Err(e);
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
    let mut target_state: Option<bool> = None;
    let mut app_name: Option<String> = None;
    let mut first_err: Option<i32> = None;
    with_session_controls(None, |key, is_sys, _, pid, exe, sav| {
        if key == fg_key || (!is_sys && pid == fg_pid) {
            let next = match target_state {
                Some(v) => v,
                None => {
                    let (_, muted) = unsafe { sav_get_vol_mute(sav) };
                    target_state = Some(!muted);
                    !muted
                }
            };
            if let Err(e) = unsafe { sav_set_mute(sav, next) } {
                if first_err.is_none() {
                    first_err = Some(e);
                }
            }
            if app_name.is_none() {
                app_name = Some(friendly_app_name(is_sys, exe, pid, cfg));
            }
        }
    })?;
    if let Some(e) = first_err {
        return Err(e);
    }
    Ok(match (app_name, target_state) {
        (Some(name), Some(m)) => Some((name, m)),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cyrillic_device_and_exe_match() {
        assert!(match_device_name("Колонка BT (Mini Stereo)", "колонка bt"));
        assert!(match_device_name("ДИНАМИКИ (HD Audio)", "динамики"));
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
        assert_eq!(classify_device_glyph("Колонка BT Stereo"), 0xE702);
        assert_eq!(classify_device_glyph("NVIDIA HDMI Display"), 0xE7F4);
        assert_eq!(classify_device_glyph("Динамики HD Audio"), 0xE7F5);
        assert_eq!(
            classify_device_glyph_ex("Динамики (Gaming Headset)", 5, r"%windir%\system32\mmres.dll,-3015"),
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
}
