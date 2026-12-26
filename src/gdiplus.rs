use std::ffi::c_void;
use std::ptr;
use std::sync::OnceLock;

#[repr(C)]
struct GdiplusStartupInput {
    gdiplus_version: u32,
    debug_event_callback: usize,
    suppress_background_thread: i32,
    suppress_external_codecs: i32,
}

type FnStartup = unsafe extern "system" fn(*mut usize, *const GdiplusStartupInput, *mut c_void) -> i32;
type FnCreateFromHdc = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32;
type FnDeleteGraphics = unsafe extern "system" fn(*mut c_void) -> i32;
type FnSetSmoothing = unsafe extern "system" fn(*mut c_void, i32) -> i32;
type FnCreateSolidFill = unsafe extern "system" fn(u32, *mut *mut c_void) -> i32;
type FnDeleteBrush = unsafe extern "system" fn(*mut c_void) -> i32;
type FnCreatePen1 = unsafe extern "system" fn(u32, f32, i32, *mut *mut c_void) -> i32;
type FnDeletePen = unsafe extern "system" fn(*mut c_void) -> i32;
type FnCreatePath = unsafe extern "system" fn(i32, *mut *mut c_void) -> i32;
type FnDeletePath = unsafe extern "system" fn(*mut c_void) -> i32;
type FnAddPathArc = unsafe extern "system" fn(*mut c_void, f32, f32, f32, f32, f32, f32) -> i32;
type FnAddPathRectangle = unsafe extern "system" fn(*mut c_void, f32, f32, f32, f32) -> i32;
type FnClosePathFigure = unsafe extern "system" fn(*mut c_void) -> i32;
type FnFillPath = unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void) -> i32;
type FnDrawPath = unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void) -> i32;
type FnFillEllipse = unsafe extern "system" fn(*mut c_void, *mut c_void, f32, f32, f32, f32) -> i32;
type FnDrawEllipse = unsafe extern "system" fn(*mut c_void, *mut c_void, f32, f32, f32, f32) -> i32;
type FnFillRect = unsafe extern "system" fn(*mut c_void, *mut c_void, f32, f32, f32, f32) -> i32;
type FnDrawLine = unsafe extern "system" fn(*mut c_void, *mut c_void, f32, f32, f32, f32) -> i32;

struct GpApi {
    create_from_hdc: FnCreateFromHdc,
    delete_graphics: FnDeleteGraphics,
    set_smoothing: FnSetSmoothing,
    create_solid_fill: FnCreateSolidFill,
    delete_brush: FnDeleteBrush,
    create_pen1: FnCreatePen1,
    delete_pen: FnDeletePen,
    create_path: FnCreatePath,
    delete_path: FnDeletePath,
    add_path_arc: FnAddPathArc,
    add_path_rectangle: FnAddPathRectangle,
    close_path_figure: FnClosePathFigure,
    fill_path: FnFillPath,
    draw_path: FnDrawPath,
    fill_ellipse: FnFillEllipse,
    draw_ellipse: FnDrawEllipse,
    fill_rect: FnFillRect,
    draw_line: FnDrawLine,
}

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryW(name: *const u16) -> *mut c_void;
    fn GetProcAddress(hmod: *mut c_void, name: *const u8) -> *mut c_void;
}

unsafe fn sym<T: Copy>(h: *mut c_void, name: &[u8]) -> Option<T> {
    let p = GetProcAddress(h, name.as_ptr());
    if p.is_null() {
        None
    } else {
        Some(std::mem::transmute_copy(&p))
    }
}

fn api() -> Option<&'static GpApi> {
    static API: OnceLock<Option<GpApi>> = OnceLock::new();
    API.get_or_init(|| unsafe {
        let name: Vec<u16> = "gdiplus.dll".encode_utf16().chain(std::iter::once(0)).collect();
        let h = LoadLibraryW(name.as_ptr());
        if h.is_null() {
            return None;
        }
        let startup: FnStartup = sym(h, b"GdiplusStartup\0")?;
        let input = GdiplusStartupInput {
            gdiplus_version: 1,
            debug_event_callback: 0,
            suppress_background_thread: 0,
            suppress_external_codecs: 0,
        };
        let mut token: usize = 0;
        if startup(&mut token, &input, ptr::null_mut()) != 0 {
            return None;
        }
        Some(GpApi {
            create_from_hdc: sym(h, b"GdipCreateFromHDC\0")?,
            delete_graphics: sym(h, b"GdipDeleteGraphics\0")?,
            set_smoothing: sym(h, b"GdipSetSmoothingMode\0")?,
            create_solid_fill: sym(h, b"GdipCreateSolidFill\0")?,
            delete_brush: sym(h, b"GdipDeleteBrush\0")?,
            create_pen1: sym(h, b"GdipCreatePen1\0")?,
            delete_pen: sym(h, b"GdipDeletePen\0")?,
            create_path: sym(h, b"GdipCreatePath\0")?,
            delete_path: sym(h, b"GdipDeletePath\0")?,
            add_path_arc: sym(h, b"GdipAddPathArc\0")?,
            add_path_rectangle: sym(h, b"GdipAddPathRectangle\0")?,
            close_path_figure: sym(h, b"GdipClosePathFigure\0")?,
            fill_path: sym(h, b"GdipFillPath\0")?,
            draw_path: sym(h, b"GdipDrawPath\0")?,
            fill_ellipse: sym(h, b"GdipFillEllipse\0")?,
            draw_ellipse: sym(h, b"GdipDrawEllipse\0")?,
            fill_rect: sym(h, b"GdipFillRectangle\0")?,
            draw_line: sym(h, b"GdipDrawLine\0")?,
        })
    })
    .as_ref()
}

pub struct GpCanvas {
    api: &'static GpApi,
    g: *mut c_void,
}

impl GpCanvas {
    pub fn from_hdc(hdc: *mut c_void) -> Option<Self> {
        let a = api()?;
        let mut g: *mut c_void = ptr::null_mut();
        let st = unsafe { (a.create_from_hdc)(hdc, &mut g) };
        if st != 0 || g.is_null() {
            return None;
        }
        unsafe {
            // SmoothingModeAntiAlias = 4
            let _ = (a.set_smoothing)(g, 4);
        }
        Some(Self { api: a, g })
    }

    unsafe fn make_round_path(&self, x: f32, y: f32, w: f32, h: f32, r: f32) -> *mut c_void {
        let rad = r.min(w * 0.5).min(h * 0.5).max(0.0);
        let d = rad * 2.0;
        let mut path: *mut c_void = ptr::null_mut();
        if (self.api.create_path)(0, &mut path) != 0 || path.is_null() {
            return ptr::null_mut();
        }
        if d <= 0.5 {
            let _ = (self.api.add_path_rectangle)(path, x, y, w, h);
            return path;
        }
        let _ = (self.api.add_path_arc)(path, x, y, d, d, 180.0, 90.0);
        let _ = (self.api.add_path_arc)(path, x + w - d, y, d, d, 270.0, 90.0);
        let _ = (self.api.add_path_arc)(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
        let _ = (self.api.add_path_arc)(path, x, y + h - d, d, d, 90.0, 90.0);
        let _ = (self.api.close_path_figure)(path);
        path
    }

    pub fn fill_rect(&self, x: f32, y: f32, w: f32, h: f32, argb: u32) {
        unsafe {
            let mut br: *mut c_void = ptr::null_mut();
            if (self.api.create_solid_fill)(argb, &mut br) == 0 && !br.is_null() {
                let _ = (self.api.fill_rect)(self.g, br, x, y, w, h);
                let _ = (self.api.delete_brush)(br);
            }
        }
    }

    pub fn fill_round_rect(&self, x: f32, y: f32, w: f32, h: f32, r: f32, argb: u32) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        unsafe {
            let path = self.make_round_path(x, y, w, h, r);
            if path.is_null() {
                return;
            }
            let mut br: *mut c_void = ptr::null_mut();
            if (self.api.create_solid_fill)(argb, &mut br) == 0 && !br.is_null() {
                let _ = (self.api.fill_path)(self.g, br, path);
                let _ = (self.api.delete_brush)(br);
            }
            let _ = (self.api.delete_path)(path);
        }
    }

    pub fn stroke_round_rect(&self, x: f32, y: f32, w: f32, h: f32, r: f32, width: f32, argb: u32) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        unsafe {
            let path = self.make_round_path(x, y, w, h, r);
            if path.is_null() {
                return;
            }
            let mut pen: *mut c_void = ptr::null_mut();
            // UnitPixel = 2
            if (self.api.create_pen1)(argb, width, 2, &mut pen) == 0 && !pen.is_null() {
                let _ = (self.api.draw_path)(self.g, pen, path);
                let _ = (self.api.delete_pen)(pen);
            }
            let _ = (self.api.delete_path)(path);
        }
    }

    pub fn fill_circle(&self, cx: f32, cy: f32, r: f32, argb: u32) {
        unsafe {
            let mut br: *mut c_void = ptr::null_mut();
            if (self.api.create_solid_fill)(argb, &mut br) == 0 && !br.is_null() {
                let _ = (self.api.fill_ellipse)(self.g, br, cx - r, cy - r, r * 2.0, r * 2.0);
                let _ = (self.api.delete_brush)(br);
            }
        }
    }

    pub fn stroke_circle(&self, cx: f32, cy: f32, r: f32, width: f32, argb: u32) {
        unsafe {
            let mut pen: *mut c_void = ptr::null_mut();
            if (self.api.create_pen1)(argb, width, 2, &mut pen) == 0 && !pen.is_null() {
                let _ = (self.api.draw_ellipse)(self.g, pen, cx - r, cy - r, r * 2.0, r * 2.0);
                let _ = (self.api.delete_pen)(pen);
            }
        }
    }

    pub fn stroke_line(&self, x1: f32, y1: f32, x2: f32, y2: f32, width: f32, argb: u32) {
        unsafe {
            let mut pen: *mut c_void = ptr::null_mut();
            if (self.api.create_pen1)(argb, width, 2, &mut pen) == 0 && !pen.is_null() {
                let _ = (self.api.draw_line)(self.g, pen, x1, y1, x2, y2);
                let _ = (self.api.delete_pen)(pen);
            }
        }
    }
}

impl Drop for GpCanvas {
    fn drop(&mut self) {
        if !self.g.is_null() {
            unsafe {
                let _ = (self.api.delete_graphics)(self.g);
            }
            self.g = ptr::null_mut();
        }
    }
}
