//! Shell icons and thumbnails as PNG data URLs, through `IShellItemImageFactory`
//! (what Explorer itself uses). No GDI+, no child process.
use super::winutil::{pcwstr, wide};
use base64::Engine;
use std::ffi::c_void;
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{
    DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, HBITMAP, HGDIOBJ,
};
use windows::Win32::UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF, SIIGBF_ICONONLY, SIIGBF_THUMBNAILONLY};

/// Straight RGBA from premultiplied BGRA. An all-zero alpha channel (a bitmap that
/// carries none) is treated as opaque.
pub fn bgra_premul_to_rgba(buf: &mut [u8]) {
    let any_alpha = buf.chunks_exact(4).any(|p| p[3] != 0);
    for p in buf.chunks_exact_mut(4) {
        let (b, g, r, a) = (p[0] as u32, p[1] as u32, p[2] as u32, p[3] as u32);
        let a = if any_alpha { a } else { 255 };
        let un = |c: u32| -> u8 {
            if a == 0 || a == 255 {
                c as u8
            } else {
                ((c * 255 + a / 2) / a).min(255) as u8
            }
        };
        p[0] = un(r);
        p[1] = un(g);
        p[2] = un(b);
        p[3] = a as u8;
    }
}

fn encode_png(rgba: &[u8], w: u32, h: u32) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().ok()?.write_image_data(rgba).ok()?;
    Some(out)
}

unsafe fn hbitmap_png(h: HBITMAP) -> Option<Vec<u8>> {
    let mut bm = BITMAP::default();
    if GetObjectW(HGDIOBJ(h.0), std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as *mut c_void)) == 0 {
        return None;
    }
    let (w, hh) = (bm.bmWidth, bm.bmHeight.abs());
    if w <= 0 || hh <= 0 {
        return None;
    }
    let mut bi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -hh, // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: 0, // BI_RGB
            ..Default::default()
        },
        ..Default::default()
    };
    let mut buf = vec![0u8; (w * hh * 4) as usize];
    let dc = GetDC(None);
    let rows = GetDIBits(dc, h, 0, hh as u32, Some(buf.as_mut_ptr() as *mut c_void), &mut bi, DIB_RGB_COLORS);
    ReleaseDC(None, dc);
    if rows == 0 {
        return None;
    }
    bgra_premul_to_rgba(&mut buf);
    encode_png(&buf, w as u32, hh as u32)
}

/// `data:image/png;base64,...` for a shell parsing name (a path, or `shell:AppsFolder\<id>`).
/// COM must be initialised on the calling thread.
pub fn image(parsing: &str, size: i32, flags: SIIGBF) -> Option<String> {
    unsafe {
        let name = wide(parsing);
        let factory: IShellItemImageFactory = SHCreateItemFromParsingName(pcwstr(&name), None).ok()?;
        let h = factory.GetImage(SIZE { cx: size, cy: size }, flags).ok()?;
        let png = hbitmap_png(h);
        let _ = DeleteObject(HGDIOBJ(h.0));
        Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png?)))
    }
}

/// The icon Windows shows for a path (32 px, "normal").
pub fn file_icon(path: &str) -> Option<String> {
    image(path, 32, SIIGBF_ICONONLY)
}

/// An app's icon at 48 px (a path or `shell:AppsFolder\<AppUserModelID>`).
pub fn app_icon(parsing: &str) -> Option<String> {
    image(parsing, 48, SIIGBF_ICONONLY)
}

/// Windows' own thumbnail (picture, video frame, PDF page); `None` where there is none.
pub fn thumbnail(path: &str) -> Option<String> {
    image(path, 128, SIIGBF_THUMBNAILONLY)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpremultiply() {
        // 50% alpha, premultiplied (128,0,0) -> straight ~ (255,0,0)
        let mut px = [0u8, 0, 128, 128];
        bgra_premul_to_rgba(&mut px);
        assert_eq!(px, [255, 0, 0, 128]);
        // opaque unchanged (swapped to RGBA)
        let mut px = [1u8, 2, 3, 255];
        bgra_premul_to_rgba(&mut px);
        assert_eq!(px, [3, 2, 1, 255]);
        // no alpha anywhere: made opaque
        let mut px = [1u8, 2, 3, 0];
        bgra_premul_to_rgba(&mut px);
        assert_eq!(px, [3, 2, 1, 255]);
    }

    #[test]
    fn icon_of_a_real_exe() {
        let _c = super::super::winutil::Com::init();
        let url = file_icon("C:\\Windows\\System32\\notepad.exe").expect("icon");
        assert!(url.starts_with("data:image/png;base64,iVBOR"));
    }
}
