//! The companion: the Nifri mark on screen, flying to where Nifri acts, with
//! a pill that says what it is doing. A layered, click-through, topmost
//! window that never takes focus and is left out of screen capture, so the
//! model never sees it.

use std::time::{Duration, Instant};

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

use super::paint::{Kit, Palette, Pen, pt, rect, rgb};

/// What the companion shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Hidden,
    Thinking,
    Working,
    Waiting,
    Done,
    Error,
}

/// The window is W x H DIPs; the tip sits at (TIP, TIP) inside it.
const W: f32 = 380.0;
const H: f32 = 110.0;
const TIP: f32 = 40.0;
/// Where the companion rests next to the pointer while it has nowhere to go.
const REST: (f64, f64) = (24.0, 20.0);

struct Flight {
    from: (f64, f64),
    to: (f64, f64),
    start: Instant,
    dur: f64,
}

pub struct Companion {
    hwnd: HWND,
    rt: ID2D1DCRenderTarget,
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    scale: f32,
    look: Look,
    label: String,
    pos: (f64, f64),
    flight: Option<Flight>,
    trail: Vec<((f64, f64), Instant)>,
    born: Instant,
    /// When Done or Error was shown: the companion hides a moment later.
    settled: Option<Instant>,
    /// Flew somewhere at least once this task (else it rests by the pointer).
    placed: bool,
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: default handling for a window that has nothing of its own.
    unsafe { DefWindowProcW(hwnd, msg, w, l) }
}

impl Companion {
    pub fn new(kit: &Kit, hidden_from_capture: bool) -> windows::core::Result<Companion> {
        // SAFETY: plain Win32 window and GDI object creation; every handle is
        // kept in the struct and released in Drop.
        unsafe {
            let instance = GetModuleHandleW(None)?;
            let class = w!("NifriCompanion");
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(proc),
                hInstance: instance.into(),
                lpszClassName: class,
                ..Default::default()
            };
            RegisterClassExW(&wc);
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                class,
                w!("Nifri companion"),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                Some(instance.into()),
                None,
            )?;
            // Never in the frames sent to the model (Windows 10 2004 and later).
            if hidden_from_capture {
                let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
            }
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                usage: D2D1_RENDER_TARGET_USAGE_GDI_COMPATIBLE,
                minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
            };
            let rt = kit.d2d.CreateDCRenderTarget(&props)?;
            let dc = CreateCompatibleDC(None);
            let mut c = Companion {
                hwnd,
                rt,
                dc,
                bitmap: HBITMAP::default(),
                old: HGDIOBJ::default(),
                scale: 0.0,
                look: Look::Hidden,
                label: String::new(),
                pos: (0.0, 0.0),
                flight: None,
                trail: Vec::new(),
                born: Instant::now(),
                settled: None,
                placed: false,
            };
            c.resize(1.0);
            Ok(c)
        }
    }

    fn resize(&mut self, scale: f32) {
        if (scale - self.scale).abs() < 0.01 {
            return;
        }
        self.scale = scale;
        let (w, h) = ((W * scale).ceil() as i32, (H * scale).ceil() as i32);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        // SAFETY: a DIB selected into our own memory DC; the previous one is
        // put back and deleted.
        unsafe {
            let mut bits = std::ptr::null_mut();
            let Ok(bitmap) = CreateDIBSection(Some(self.dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
                return;
            };
            let old = SelectObject(self.dc, bitmap.into());
            if self.bitmap.is_invalid() {
                self.old = old;
            } else {
                let _ = DeleteObject(self.bitmap.into());
            }
            self.bitmap = bitmap;
            let r = RECT {
                left: 0,
                top: 0,
                right: w,
                bottom: h,
            };
            let _ = self.rt.BindDC(self.dc, &r);
            self.rt.SetDpi(96.0 * scale, 96.0 * scale);
        }
    }

    pub fn look(&self) -> Look {
        self.look
    }

    /// Show a state. Done and Error hide by themselves after a moment.
    pub fn set(&mut self, look: Look, label: &str) {
        if self.look == Look::Hidden && look != Look::Hidden {
            self.placed = false;
            self.flight = None;
            self.pos = self.rest();
            self.born = Instant::now();
        }
        self.look = look;
        self.label = label.to_string();
        self.settled = matches!(look, Look::Done | Look::Error).then(Instant::now);
        if look == Look::Hidden {
            // SAFETY: hiding our own window.
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
        }
    }

    /// Fly the tip to (x, y), global physical pixels.
    pub fn fly_to(&mut self, x: f64, y: f64) {
        let from = self.pos;
        let dist = ((x - from.0).powi(2) + (y - from.1).powi(2)).sqrt();
        self.flight = Some(Flight {
            from,
            to: (x, y),
            start: Instant::now(),
            dur: (dist / 2200.0).clamp(0.22, 0.6),
        });
        self.placed = true;
    }

    /// By the pointer, kept inside the work area of the pointer's monitor so
    /// the label never runs off the screen.
    fn rest(&self) -> (f64, f64) {
        let mut p = POINT::default();
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: out parameters, and a monitor handle from the same call.
        let work = unsafe {
            let _ = GetCursorPos(&mut p);
            let m = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
            GetMonitorInfoW(m, &mut info).as_bool().then_some(info.rcWork)
        };
        let (mut x, mut y) = (p.x as f64 + REST.0, p.y as f64 + REST.1);
        if let Some(r) = work {
            let s = self.scale as f64;
            x = x
                .min(r.right as f64 - (W - TIP) as f64 * s)
                .max(r.left as f64 + TIP as f64 * s);
            y = y
                .min(r.bottom as f64 - (H - TIP) as f64 * s)
                .max(r.top as f64 + TIP as f64 * s);
        }
        (x, y)
    }

    /// Move and redraw; call about 60 times a second.
    pub fn tick(&mut self, kit: &Kit, palette: &Palette) {
        if self.look == Look::Hidden {
            return;
        }
        if let Some(t) = self.settled
            && t.elapsed() > Duration::from_millis(2200)
        {
            self.set(Look::Hidden, "");
            return;
        }
        let now = Instant::now();
        if let Some(f) = &self.flight {
            let t = (now - f.start).as_secs_f64() / f.dur;
            let e = if t >= 1.0 { 1.0 } else { ease(t) };
            self.pos = (f.from.0 + (f.to.0 - f.from.0) * e, f.from.1 + (f.to.1 - f.from.1) * e);
            self.trail.push((self.pos, now));
            if t >= 1.0 {
                self.flight = None;
            }
        } else if !self.placed {
            // Nowhere to go yet: rest by the pointer, gently.
            let r = self.rest();
            self.pos = (
                self.pos.0 + (r.0 - self.pos.0) * 0.25,
                self.pos.1 + (r.1 - self.pos.1) * 0.25,
            );
        }
        self.trail.retain(|(_, t)| now - *t < Duration::from_millis(220));
        // SAFETY: monitor queries with values from this call.
        let scale = unsafe {
            let m = windows::Win32::Graphics::Gdi::MonitorFromPoint(
                POINT {
                    x: self.pos.0 as i32,
                    y: self.pos.1 as i32,
                },
                MONITOR_DEFAULTTONEAREST,
            );
            let (mut dx, mut dy) = (96u32, 96u32);
            let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
            dx as f32 / 96.0
        };
        self.resize(scale);
        self.draw(kit, palette);
        self.present();
    }

    fn present(&self) {
        let (w, h) = ((W * self.scale).ceil() as i32, (H * self.scale).ceil() as i32);
        let dst = POINT {
            x: (self.pos.0 - (TIP * self.scale) as f64).round() as i32,
            y: (self.pos.1 - (TIP * self.scale) as f64).round() as i32,
        };
        let size = SIZE { cx: w, cy: h };
        let src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        // SAFETY: our layered window, our memory DC with a 32-bit premultiplied DIB.
        unsafe {
            let screen = GetDC(None);
            let _ = UpdateLayeredWindow(
                self.hwnd,
                Some(screen),
                Some(&dst),
                Some(&size),
                Some(self.dc),
                Some(&src),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            ReleaseDC(None, screen);
            if !IsWindowVisible(self.hwnd).as_bool() {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
            let _ = SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }

    fn colors(&self, p: &Palette) -> ([u32; 3], u32) {
        match self.look {
            Look::Waiting => ([0xFFC94D, p.hold, 0xD48A00], p.hold),
            Look::Error => ([0xFF7A93, p.cutaway, 0xC42548], p.cutaway),
            _ => ([p.brand_hi, p.brand, p.brand_deep], p.brand),
        }
    }

    fn draw(&self, kit: &Kit, p: &Palette) {
        let rt: ID2D1RenderTarget = windows::core::Interface::cast(&self.rt).expect("render target");
        let pen = Pen { rt: &rt, kit };
        let t = self.born.elapsed().as_secs_f32();
        let (colors, glow) = self.colors(p);
        let (ox, oy) = (TIP - 3.0, TIP - 3.0);
        // SAFETY: one frame on our DC render target.
        unsafe {
            rt.BeginDraw();
            rt.Clear(Some(&rgb(0, 0.0)));
        }
        // The trail: fading dots where it just was.
        let now = Instant::now();
        for (pos, at) in &self.trail {
            let age = (now - *at).as_secs_f32() / 0.22;
            let dx = (pos.0 - self.pos.0) as f32 / self.scale;
            let dy = (pos.1 - self.pos.1) as f32 / self.scale;
            if dx.abs() < TIP && dy.abs() < TIP {
                pen.fill_circle(
                    TIP + 12.0 + dx,
                    TIP + 12.0 + dy,
                    3.0 * (1.0 - age),
                    glow,
                    0.35 * (1.0 - age),
                );
            }
        }
        // Glow: soft rings behind the tile, breathing.
        let breath = 0.5 + 0.5 * (t * std::f32::consts::TAU / 3.6).sin();
        let strength = if self.look == Look::Working { 0.22 } else { 0.14 };
        for (r, a) in [(26.0, 0.25), (21.0, 0.5), (17.0, 0.8)] {
            pen.fill_circle(ox + 15.0, oy + 16.0, r, glow, strength * a * (0.8 + 0.2 * breath));
        }
        pen.mark(ox, oy, 28.0, colors, true, false);
        // The glyph inside.
        match self.look {
            Look::Waiting => {
                pen.fill_round(rect(ox + 11.6, oy + 11.5, 2.4, 8.0), 0.9, 0xFFFFFF, 1.0);
                pen.fill_round(rect(ox + 16.0, oy + 11.5, 2.4, 8.0), 0.9, 0xFFFFFF, 1.0);
            }
            Look::Error => {
                pen.fill_round(rect(ox + 14.2, oy + 9.5, 2.6, 7.5), 1.2, 0xFFFFFF, 1.0);
                pen.fill_circle(ox + 15.5, oy + 20.0, 1.5, 0xFFFFFF, 1.0);
            }
            Look::Done => pen.line(
                &[
                    pt(ox + 10.5, oy + 15.5),
                    pt(ox + 14.0, oy + 19.0),
                    pt(ox + 20.5, oy + 11.5),
                ],
                0xFFFFFF,
                1.0,
                2.4,
            ),
            Look::Thinking | Look::Working => {
                // The voice bars, moving: it is busy.
                let k = 1.0;
                for (i, (cx, h)) in [(13.04f32, 7.38f32), (16.5, 12.0), (19.96, 8.77)].iter().enumerate() {
                    let wave = (t * 7.0 + i as f32 * 1.3).sin() * 0.22 + 0.9;
                    let hh = h * wave * k;
                    pen.fill_round(
                        rect(ox + cx - 1.385, oy + 16.4 - hh / 2.0, 2.77, hh),
                        1.385,
                        0xFFFFFF,
                        1.0,
                    );
                }
            }
            Look::Hidden => {}
        }
        // The pill: what Nifri is doing.
        if !self.label.is_empty() {
            let font = &kit.fonts.label;
            let tw = kit.text_width(&self.label, font).min(W - 120.0);
            let (px, py, ph) = (ox + 34.0, oy + 22.0, 28.0);
            let pw = tw + 42.0;
            let (bg, ink) = if p.dark {
                (0x24272F, 0xF3F4F7)
            } else {
                (0xFFFFFF, 0x15171C)
            };
            pen.fill_round(rect(px, py + 1.5, pw, ph), ph / 2.0, 0x000000, 0.10);
            pen.fill_round(rect(px, py, pw, ph), ph / 2.0, bg, 0.97);
            pen.stroke_round(rect(px, py, pw, ph), ph / 2.0, p.hairline.0, p.hairline.1 + 0.04, 1.0);
            let dot = match self.look {
                Look::Done => p.landed,
                _ => glow,
            };
            pen.fill_circle(px + 15.0, py + ph / 2.0, 3.5, dot, 1.0);
            pen.text_fit(&self.label, font, rect(px + 25.0, py + 6.0, tw + 2.0, 20.0), (ink, 1.0));
        }
        // SAFETY: ends the frame begun above.
        unsafe {
            let _ = rt.EndDraw(None, None);
        }
    }
}

/// Ease in and out (cubic).
fn ease(t: f64) -> f64 {
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

/// The companion's look for the brain's label.
pub fn look_for(label: &str) -> Look {
    match label {
        "Paused" | "Waiting" | "Waiting for you" => Look::Waiting,
        "Thinking" | "Listening" | "Planning" => Look::Thinking,
        _ => Look::Working,
    }
}

impl Drop for Companion {
    fn drop(&mut self) {
        // SAFETY: releasing the handles this struct created.
        unsafe {
            if !self.old.is_invalid() {
                SelectObject(self.dc, self.old);
            }
            if !self.bitmap.is_invalid() {
                let _ = DeleteObject(self.bitmap.into());
            }
            let _ = DeleteDC(self.dc);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}
