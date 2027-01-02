use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::OnceLock;

#[repr(C)]
struct GdiplusStartupInput {
    gdiplus_version: u32,
    debug_event_callback: usize,
    suppress_background_thread: i32,
    suppress_external_codecs: i32,
}

#[repr(C)]
struct RectI {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

type FnStartup = unsafe extern "system" fn(*mut usize, *const GdiplusStartupInput, *mut c_void) -> i32;
type FnShutdown = unsafe extern "system" fn(usize);
type FnCreateFromHdc = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32;
type FnDeleteGraphics = unsafe extern "system" fn(*mut c_void) -> i32;
type FnSetSmoothing = unsafe extern "system" fn(*mut c_void, i32) -> i32;
type FnCreateSolidFill = unsafe extern "system" fn(u32, *mut *mut c_void) -> i32;
type FnSetSolidFillColor = unsafe extern "system" fn(*mut c_void, u32) -> i32;
type FnDeleteBrush = unsafe extern "system" fn(*mut c_void) -> i32;
type FnCreatePen1 = unsafe extern "system" fn(u32, f32, i32, *mut *mut c_void) -> i32;
type FnSetPenColor = unsafe extern "system" fn(*mut c_void, u32) -> i32;
type FnSetPenWidth = unsafe extern "system" fn(*mut c_void, f32) -> i32;
type FnDeletePen = unsafe extern "system" fn(*mut c_void) -> i32;
type FnCreatePath = unsafe extern "system" fn(i32, *mut *mut c_void) -> i32;
type FnResetPath = unsafe extern "system" fn(*mut c_void) -> i32;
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
type FnSetClipRectI = unsafe extern "system" fn(*mut c_void, i32, i32, i32, i32, i32) -> i32;
type FnResetClip = unsafe extern "system" fn(*mut c_void) -> i32;

struct GpApi {
    shutdown: FnShutdown,
    create_from_hdc: FnCreateFromHdc,
    delete_graphics: FnDeleteGraphics,
    set_smoothing: FnSetSmoothing,
    create_solid_fill: FnCreateSolidFill,
    set_solid_fill_color: FnSetSolidFillColor,
    delete_brush: FnDeleteBrush,
    create_pen1: FnCreatePen1,
    set_pen_color: FnSetPenColor,
    set_pen_width: FnSetPenWidth,
    delete_pen: FnDeletePen,
    create_path: FnCreatePath,
    reset_path: FnResetPath,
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
    set_clip_rect_i: FnSetClipRectI,
    reset_clip: FnResetClip,
}

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryW(name: *const u16) -> *mut c_void;
    fn GetProcAddress(hmod: *mut c_void, name: *const u8) -> *mut c_void;
}

#[link(name = "gdi32")]
extern "system" {
    fn SetBkColor(hdc: *mut c_void, color: u32) -> u32;
    fn ExtTextOutW(
        hdc: *mut c_void,
        x: i32,
        y: i32,
        options: u32,
        lprect: *const RectI,
        lpstring: *const u16,
        c: u32,
        lp_dx: *const i32,
    ) -> i32;
}

static GDIPLUS_TOKEN: AtomicUsize = AtomicUsize::new(0);
static GDIPLUS_SHUTDOWN: AtomicBool = AtomicBool::new(false);
static API: OnceLock<Option<GpApi>> = OnceLock::new();

unsafe fn sym<T: Copy>(h: *mut c_void, name: &[u8]) -> Option<T> {
    let p = GetProcAddress(h, name.as_ptr());
    if p.is_null() {
        None
    } else {
        Some(std::mem::transmute_copy(&p))
    }
}

fn api() -> Option<&'static GpApi> {
    if GDIPLUS_SHUTDOWN.load(Ordering::Acquire) {
        return None;
    }
    API.get_or_init(|| unsafe {
        let name: [u16; 12] = [
            b'g' as u16, b'd' as u16, b'i' as u16, b'p' as u16, b'l' as u16, b'u' as u16,
            b's' as u16, b'.' as u16, b'd' as u16, b'l' as u16, b'l' as u16, 0,
        ];
        let h = LoadLibraryW(name.as_ptr());
        if h.is_null() {
            return None;
        }
        let startup: FnStartup = sym(h, b"GdiplusStartup\0")?;
        let shutdown: FnShutdown = sym(h, b"GdiplusShutdown\0")?;
        let create_from_hdc: FnCreateFromHdc = sym(h, b"GdipCreateFromHDC\0")?;
        let delete_graphics: FnDeleteGraphics = sym(h, b"GdipDeleteGraphics\0")?;
        let set_smoothing: FnSetSmoothing = sym(h, b"GdipSetSmoothingMode\0")?;
        let create_solid_fill: FnCreateSolidFill = sym(h, b"GdipCreateSolidFill\0")?;
        let set_solid_fill_color: FnSetSolidFillColor = sym(h, b"GdipSetSolidFillColor\0")?;
        let delete_brush: FnDeleteBrush = sym(h, b"GdipDeleteBrush\0")?;
        let create_pen1: FnCreatePen1 = sym(h, b"GdipCreatePen1\0")?;
        let set_pen_color: FnSetPenColor = sym(h, b"GdipSetPenColor\0")?;
        let set_pen_width: FnSetPenWidth = sym(h, b"GdipSetPenWidth\0")?;
        let delete_pen: FnDeletePen = sym(h, b"GdipDeletePen\0")?;
        let create_path: FnCreatePath = sym(h, b"GdipCreatePath\0")?;
        let reset_path: FnResetPath = sym(h, b"GdipResetPath\0")?;
        let delete_path: FnDeletePath = sym(h, b"GdipDeletePath\0")?;
        let add_path_arc: FnAddPathArc = sym(h, b"GdipAddPathArc\0")?;
        let add_path_rectangle: FnAddPathRectangle = sym(h, b"GdipAddPathRectangle\0")?;
        let close_path_figure: FnClosePathFigure = sym(h, b"GdipClosePathFigure\0")?;
        let fill_path: FnFillPath = sym(h, b"GdipFillPath\0")?;
        let draw_path: FnDrawPath = sym(h, b"GdipDrawPath\0")?;
        let fill_ellipse: FnFillEllipse = sym(h, b"GdipFillEllipse\0")?;
        let draw_ellipse: FnDrawEllipse = sym(h, b"GdipDrawEllipse\0")?;
        let fill_rect: FnFillRect = sym(h, b"GdipFillRectangle\0")?;
        let draw_line: FnDrawLine = sym(h, b"GdipDrawLine\0")?;
        let set_clip_rect_i: FnSetClipRectI = sym(h, b"GdipSetClipRectI\0")?;
        let reset_clip: FnResetClip = sym(h, b"GdipResetClip\0")?;
        // Resolve every symbol before calling GdiplusStartup so a missing symbol never leaks a token.
        let input = GdiplusStartupInput {
            gdiplus_version: 1,
            debug_event_callback: 0,
            // Keep GDI+ background thread enabled: suppress_background_thread=1 requires a non-null
            // GdiplusStartupOutput hook struct, otherwise GdiplusStartup fails with InvalidParameter (2).
            // External image codecs stay suppressed (vector primitives only).
            suppress_background_thread: 0,
            suppress_external_codecs: 1,
        };
        let mut token: usize = 0;
        if startup(&mut token, &input, ptr::null_mut()) != 0 {
            return None;
        }
        GDIPLUS_TOKEN.store(token, Ordering::Release);
        Some(GpApi {
            shutdown,
            create_from_hdc,
            delete_graphics,
            set_smoothing,
            create_solid_fill,
            set_solid_fill_color,
            delete_brush,
            create_pen1,
            set_pen_color,
            set_pen_width,
            delete_pen,
            create_path,
            reset_path,
            delete_path,
            add_path_arc,
            add_path_rectangle,
            close_path_figure,
            fill_path,
            draw_path,
            fill_ellipse,
            draw_ellipse,
            fill_rect,
            draw_line,
            set_clip_rect_i,
            reset_clip,
        })
    })
    .as_ref()
}

pub fn fill_rect_opaque(hdc: *mut c_void, x: i32, y: i32, w: i32, h: i32, argb: u32) {
    if hdc.is_null() || w <= 0 || h <= 0 {
        return;
    }
    let r = (argb >> 16) & 0xFF;
    let g = (argb >> 8) & 0xFF;
    let b = argb & 0xFF;
    let cr = r | (g << 8) | (b << 16);
    let rc = RectI {
        left: x,
        top: y,
        right: x.saturating_add(w),
        bottom: y.saturating_add(h),
    };
    unsafe {
        let _ = SetBkColor(hdc, cr);
        // ETO_OPAQUE = 2
        let _ = ExtTextOutW(hdc, 0, 0, 2, &rc, ptr::null(), 0, ptr::null());
    }
}

pub fn shutdown_gdiplus() {
    GDIPLUS_SHUTDOWN.store(true, Ordering::Release);
    let token = GDIPLUS_TOKEN.swap(0, Ordering::AcqRel);
    if token != 0 {
        if let Some(Some(a)) = API.get() {
            unsafe { (a.shutdown)(token) };
        }
    }
}

pub struct GpCanvas {
    api: &'static GpApi,
    hdc: *mut c_void,
    g: *mut c_void,
    brush: *mut c_void,
    pen: *mut c_void,
    path: *mut c_void,
}

impl GpCanvas {
    pub fn from_hdc(hdc: *mut c_void) -> Option<Self> {
        let a = api()?;
        let mut g: *mut c_void = ptr::null_mut();
        let st = unsafe { (a.create_from_hdc)(hdc, &mut g) };
        if st != 0 || g.is_null() {
            return None;
        }
        let mut brush: *mut c_void = ptr::null_mut();
        let mut pen: *mut c_void = ptr::null_mut();
        let mut path: *mut c_void = ptr::null_mut();
        unsafe {
            // SmoothingModeAntiAlias = 4
            let _ = (a.set_smoothing)(g, 4);
            let _ = (a.create_solid_fill)(0xFF00_0000, &mut brush);
            // UnitPixel = 2
            let _ = (a.create_pen1)(0xFF00_0000, 1.0, 2, &mut pen);
            let _ = (a.create_path)(0, &mut path);
        }
        Some(Self {
            api: a,
            hdc,
            g,
            brush,
            pen,
            path,
        })
    }

    #[inline]
    unsafe fn solid_brush(&self, argb: u32) -> *mut c_void {
        if !self.brush.is_null() {
            let _ = (self.api.set_solid_fill_color)(self.brush, argb);
            self.brush
        } else {
            ptr::null_mut()
        }
    }

    #[inline]
    unsafe fn solid_pen(&self, argb: u32, width: f32) -> *mut c_void {
        if !self.pen.is_null() {
            let _ = (self.api.set_pen_color)(self.pen, argb);
            let _ = (self.api.set_pen_width)(self.pen, width);
            self.pen
        } else {
            ptr::null_mut()
        }
    }

    unsafe fn prepare_round_path(&self, x: f32, y: f32, w: f32, h: f32, r: f32) -> *mut c_void {
        if self.path.is_null() {
            return ptr::null_mut();
        }
        let _ = (self.api.reset_path)(self.path);
        let rad = r.min(w * 0.5).min(h * 0.5).max(0.0);
        let d = rad * 2.0;
        if d <= 0.5 {
            let _ = (self.api.add_path_rectangle)(self.path, x, y, w, h);
            return self.path;
        }
        let _ = (self.api.add_path_arc)(self.path, x, y, d, d, 180.0, 90.0);
        let _ = (self.api.add_path_arc)(self.path, x + w - d, y, d, d, 270.0, 90.0);
        let _ = (self.api.add_path_arc)(self.path, x + w - d, y + h - d, d, d, 0.0, 90.0);
        let _ = (self.api.add_path_arc)(self.path, x, y + h - d, d, d, 90.0, 90.0);
        let _ = (self.api.close_path_figure)(self.path);
        self.path
    }

    pub fn fill_rect(&self, x: f32, y: f32, w: f32, h: f32, argb: u32) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        if (argb >> 24) == 0xFF && !self.hdc.is_null() {
            let lx = x.round() as i32;
            let ty = y.round() as i32;
            let rx = (x + w).round() as i32;
            let by = (y + h).round() as i32;
            fill_rect_opaque(self.hdc, lx, ty, rx.saturating_sub(lx), by.saturating_sub(ty), argb);
            return;
        }
        unsafe {
            let br = self.solid_brush(argb);
            if !br.is_null() {
                let _ = (self.api.fill_rect)(self.g, br, x, y, w, h);
            }
        }
    }

    pub fn fill_round_rect(&self, x: f32, y: f32, w: f32, h: f32, r: f32, argb: u32) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        unsafe {
            let path = self.prepare_round_path(x, y, w, h, r);
            let br = self.solid_brush(argb);
            if !path.is_null() && !br.is_null() {
                let _ = (self.api.fill_path)(self.g, br, path);
            }
        }
    }

    pub fn stroke_round_rect(&self, x: f32, y: f32, w: f32, h: f32, r: f32, width: f32, argb: u32) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        unsafe {
            let path = self.prepare_round_path(x, y, w, h, r);
            let pen = self.solid_pen(argb, width);
            if !path.is_null() && !pen.is_null() {
                let _ = (self.api.draw_path)(self.g, pen, path);
            }
        }
    }

    pub fn fill_circle(&self, cx: f32, cy: f32, r: f32, argb: u32) {
        unsafe {
            let br = self.solid_brush(argb);
            if !br.is_null() {
                let _ = (self.api.fill_ellipse)(self.g, br, cx - r, cy - r, r * 2.0, r * 2.0);
            }
        }
    }

    pub fn stroke_circle(&self, cx: f32, cy: f32, r: f32, width: f32, argb: u32) {
        unsafe {
            let pen = self.solid_pen(argb, width);
            if !pen.is_null() {
                let _ = (self.api.draw_ellipse)(self.g, pen, cx - r, cy - r, r * 2.0, r * 2.0);
            }
        }
    }

    pub fn set_clip_rect(&self, x: i32, y: i32, w: i32, h: i32) {
        unsafe {
            // CombineModeReplace = 0
            let _ = (self.api.set_clip_rect_i)(self.g, x, y, w.max(0), h.max(0), 0);
        }
    }

    pub fn reset_clip(&self) {
        unsafe {
            let _ = (self.api.reset_clip)(self.g);
        }
    }

    pub fn stroke_line(&self, x1: f32, y1: f32, x2: f32, y2: f32, width: f32, argb: u32) {
        unsafe {
            let pen = self.solid_pen(argb, width);
            if !pen.is_null() {
                let _ = (self.api.draw_line)(self.g, pen, x1, y1, x2, y2);
            }
        }
    }
}

impl Drop for GpCanvas {
    fn drop(&mut self) {
        unsafe {
            if !self.path.is_null() {
                let _ = (self.api.delete_path)(self.path);
                self.path = ptr::null_mut();
            }
            if !self.pen.is_null() {
                let _ = (self.api.delete_pen)(self.pen);
                self.pen = ptr::null_mut();
            }
            if !self.brush.is_null() {
                let _ = (self.api.delete_brush)(self.brush);
                self.brush = ptr::null_mut();
            }
            if !self.g.is_null() {
                let _ = (self.api.delete_graphics)(self.g);
                self.g = ptr::null_mut();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[link(name = "gdi32")]
    extern "system" {
        fn CreateCompatibleDC(hdc: *mut c_void) -> *mut c_void;
        fn DeleteDC(hdc: *mut c_void) -> i32;
        fn CreateDIBSection(
            hdc: *mut c_void,
            bmi: *const BitmapInfo,
            usage: u32,
            bits: *mut *mut c_void,
            h_section: *mut c_void,
            offset: u32,
        ) -> *mut c_void;
        fn SelectObject(hdc: *mut c_void, obj: *mut c_void) -> *mut c_void;
        fn DeleteObject(obj: *mut c_void) -> i32;
        fn GdiFlush() -> i32;
    }

    #[test]
    fn gdiplus_canvas_renders_real_dib_pixels() {
        let w = 32i32;
        let h = 32i32;
        let bmi = BitmapInfo {
            bmi_header: BitmapInfoHeader {
                bi_size: std::mem::size_of::<BitmapInfoHeader>() as u32,
                bi_width: w,
                bi_height: -h,
                bi_planes: 1,
                bi_bit_count: 32,
                bi_compression: 0,
                bi_size_image: 0,
                bi_x_pels_per_meter: 0,
                bi_y_pels_per_meter: 0,
                bi_clr_used: 0,
                bi_clr_important: 0,
            },
            bmi_colors: [0],
        };
        unsafe {
            let hdc = CreateCompatibleDC(ptr::null_mut());
            assert!(!hdc.is_null(), "CreateCompatibleDC failed");
            let mut bits: *mut c_void = ptr::null_mut();
            let hbmp = CreateDIBSection(hdc, &bmi, 0, &mut bits, ptr::null_mut(), 0);
            assert!(!hbmp.is_null() && !bits.is_null(), "CreateDIBSection failed");
            let old = SelectObject(hdc, hbmp);
            let px = bits as *mut u32;

            {
                let gp = GpCanvas::from_hdc(hdc)
                    .expect("GpCanvas::from_hdc must succeed (GdiplusStartup status=0)");
                gp.fill_rect(0.0, 0.0, w as f32, h as f32, 0xFF12_3456);
                gp.fill_round_rect(6.0, 6.0, 20.0, 20.0, 4.0, 0xFFAB_CDEF);
            }
            let _ = GdiFlush();

            let corner = *px.add(0) & 0x00FF_FFFF;
            let center = *px.add((16 * w + 16) as usize) & 0x00FF_FFFF;
            assert_eq!(corner, 0x0012_3456, "background fill_rect pixel mismatch");
            assert_eq!(center, 0x00AB_CDEF, "foreground fill_round_rect pixel mismatch");

            fill_rect_opaque(hdc, 0, 0, 4, 4, 0xFF20_4060);
            let _ = GdiFlush();
            let fallback_px = *px.add(1) & 0x00FF_FFFF;
            assert_eq!(fallback_px, 0x0020_4060, "fill_rect_opaque fallback pixel mismatch");

            let _ = SelectObject(hdc, old);
            let _ = DeleteObject(hbmp);
            let _ = DeleteDC(hdc);
        }
    }
}
