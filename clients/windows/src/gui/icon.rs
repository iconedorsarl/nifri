//! The window and taskbar icon, drawn from the mark at run time (no
//! resource file needed).

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, HICON, ICONINFO};

use super::paint::{Kit, Palette, Pen, rgb};

/// An icon `px` pixels square: the indigo mark with its voice bars.
pub fn make(kit: &Kit, px: i32) -> windows::core::Result<HICON> {
    let p = Palette::new(false);
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: px,
            biHeight: -px,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    // SAFETY: a DIB drawn into once, turned into an icon; the GDI objects
    // are deleted before returning (the icon keeps its own copies).
    unsafe {
        let dc = CreateCompatibleDC(None);
        let mut bits = std::ptr::null_mut();
        let color = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
        let old = SelectObject(dc, color.into());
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
        rt.BindDC(
            dc,
            &RECT {
                left: 0,
                top: 0,
                right: px,
                bottom: px,
            },
        )?;
        let base: ID2D1RenderTarget = windows::core::Interface::cast(&rt)?;
        base.BeginDraw();
        base.Clear(Some(&rgb(0, 0.0)));
        // The tile spans 3..27 of 28: scale it to fill the icon.
        let size = px as f32 * 28.0 / 24.5;
        let off = -size * 3.0 / 28.0 + px as f32 * 0.02;
        let pen = Pen { rt: &base, kit };
        pen.mark(off, off, size, [p.brand_hi, p.brand, p.brand_deep], false, true);
        base.EndDraw(None, None)?;
        SelectObject(dc, old);
        let mask = CreateBitmap(px, px, 1, 1, None);
        let icon = CreateIconIndirect(&ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: color,
        });
        let _ = DeleteObject(mask.into());
        let _ = DeleteObject(color.into());
        let _ = DeleteDC(dc);
        icon
    }
}
