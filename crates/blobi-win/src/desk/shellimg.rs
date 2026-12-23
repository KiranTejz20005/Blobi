//! Shell icons and thumbnails as PNG data URLs, through `IShellItemImageFactory`
//! (what Explorer itself uses). No GDI+, no child process.
use super::winutil::{pcwstr, wide};
use base64::Engine;
use std::ffi::c_void;
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{
    DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER,
    DIB_RGB_COLORS, HBITMAP, HGDIOBJ,
};
use windows::Win32::UI::Shell::{
    IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF, SIIGBF_ICONONLY,
    SIIGBF_THUMBNAILONLY,
};

/// Straight RGBA from premultiplied BGRA. An all-zero alpha channel (a bitmap that
/// carries none) is treated as opaque.
pub fn bgra_premul_to_rgba(buf: &mut [u8]) {
    let any_alpha = buf.as_chunks::<4>().0.iter().any(|p| p[3] != 0);
    for p in buf.as_chunks_mut::<4>().0 {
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
    if GetObjectW(
        HGDIOBJ(h.0),
        std::mem::size_of::<BITMAP>() as i32,
        Some(&mut bm as *mut _ as *mut c_void),
    ) == 0
    {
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
    let rows = GetDIBits(
        dc,
        h,
        0,
        hh as u32,
        Some(buf.as_mut_ptr() as *mut c_void),
        &mut bi,
        DIB_RGB_COLORS,
    );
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
    let bmp = bitmap(&factory(parsing)?, size, flags)?;
    // SAFETY: the bitmap is alive until `bmp` is dropped.
    data_url(&unsafe { hbitmap_png(bmp.0) }?)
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
/// The shorter side of a picture is [`THUMB`], as in Electron, so it fills a square tile sharply;
/// anything else fits inside that square.
pub fn thumbnail(path: &str) -> Option<String> {
    let bmp = thumbnail_bitmap(path, THUMB, |w, h| {
        if is_picture(path) {
            covering_box(THUMB, w, h)
        } else {
            None
        }
    })?;
    // SAFETY: the bitmap is alive until `bmp` is dropped.
    data_url(&unsafe { hbitmap_png(bmp.0) }?)
}

const THUMB: i32 = 128;
const E_PENDING: windows::core::HRESULT = windows::core::HRESULT(0x8000_000A_u32 as i32);

fn is_picture(path: &str) -> bool {
    let ext = std::path::Path::new(path)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase());
    ext.is_some_and(|e| ["png", "jpg", "jpeg", "bmp", "gif", "ico", "webp"].contains(&e.as_str()))
}

/// The square to ask the shell for so that the shorter side comes out as `side`, given what
/// it made of a square of `side`. `None` when that is already right (or the file has no more).
fn covering_box(side: i32, w: i32, h: i32) -> Option<i32> {
    let (short, long) = (w.min(h), w.max(h));
    if short <= 0 || short >= side || long < side {
        return None;
    }
    Some((side * long + short - 1) / short).map(|b| b.min(side * 8))
}

/// A picture for the pointer while a file is dragged: its thumbnail, 64 wide.
pub fn drag_bitmap(path: &str) -> Option<Bitmap> {
    // Only a portrait comes out narrower than the square it was asked in.
    thumbnail_bitmap(
        path,
        64,
        |w, h| if w < h { covering_box(64, w, h) } else { None },
    )
}

/// A GDI bitmap, deleted with it.
pub struct Bitmap(HBITMAP);

impl Bitmap {
    pub fn handle(&self) -> HBITMAP {
        self.0
    }

    /// Gives the bitmap away; whoever takes the handle deletes it.
    pub fn into_handle(self) -> HBITMAP {
        std::mem::ManuallyDrop::new(self).0
    }

    pub fn size(&self) -> Option<(i32, i32)> {
        let mut bm = BITMAP::default();
        // SAFETY: the handle is a live bitmap and the buffer is a BITMAP of the size given.
        let got = unsafe {
            GetObjectW(
                HGDIOBJ(self.0 .0),
                std::mem::size_of::<BITMAP>() as i32,
                Some(&mut bm as *mut _ as *mut c_void),
            )
        };
        (got != 0).then(|| (bm.bmWidth, bm.bmHeight.abs()))
    }
}

impl Drop for Bitmap {
    fn drop(&mut self) {
        // SAFETY: owned by `self` and not deleted anywhere else.
        let _ = unsafe { DeleteObject(HGDIOBJ(self.0 .0)) };
    }
}

/// The shell's thumbnail in a square of `side`, asked again in the square `bigger` names for its size.
fn thumbnail_bitmap(
    path: &str,
    side: i32,
    bigger: impl Fn(i32, i32) -> Option<i32>,
) -> Option<Bitmap> {
    let factory = factory(path)?;
    let first = bitmap(&factory, side, SIIGBF_THUMBNAILONLY)?;
    let (w, h) = first.size()?;
    Some(
        bigger(w, h)
            .and_then(|s| bitmap(&factory, s, SIIGBF_THUMBNAILONLY))
            .unwrap_or(first),
    )
}

fn factory(parsing: &str) -> Option<IShellItemImageFactory> {
    let name = wide(parsing);
    // SAFETY: `name` is terminated and outlives the call; COM is initialised by the caller.
    unsafe { SHCreateItemFromParsingName(pcwstr(&name), None) }.ok()
}

fn bitmap(factory: &IShellItemImageFactory, size: i32, flags: SIIGBF) -> Option<Bitmap> {
    // "Not yet" is what the shell says while another thread is fetching the same picture.
    for _ in 0..50 {
        // SAFETY: a COM call; the bitmap it returns is ours to delete.
        match unsafe { factory.GetImage(SIZE { cx: size, cy: size }, flags) } {
            Ok(h) => return Some(Bitmap(h)),
            Err(e) if e.code() == E_PENDING => {
                std::thread::sleep(std::time::Duration::from_millis(20))
            }
            Err(_) => return None,
        }
    }
    None
}

fn data_url(png: &[u8]) -> Option<String> {
    Some(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(png)
    ))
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
    fn pictures_cover_the_tile() {
        assert_eq!(covering_box(128, 128, 72), Some(228)); // 228 x 128
        assert_eq!(covering_box(128, 64, 128), Some(256));
        assert_eq!(covering_box(128, 128, 128), None);
        assert_eq!(covering_box(128, 100, 50), None); // the file itself is that small
        assert_eq!(covering_box(128, 128, 1), Some(1024));
        assert_eq!(covering_box(128, 0, 0), None);
        assert!(
            is_picture("C:\\a.b\\X.JPG") && !is_picture("C:\\a.png\\x.mp4") && !is_picture("x")
        );
    }

    #[test]
    fn icon_of_a_real_exe() {
        let _c = super::super::winutil::Com::init();
        let url = file_icon("C:\\Windows\\System32\\notepad.exe").expect("icon");
        assert!(url.starts_with("data:image/png;base64,iVBOR"));
    }
}
