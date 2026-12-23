//! Moving pictures the pages do not make themselves: the screen behind a glass notch, and the glow
//! along its bottom while music plays. Each is made on a thread of its own, which exists only while
//! something on show wants its pictures.
use crate::post::{Mailbox, Post};
use crate::win::{Kind, Win};
use blobi_ui::geom::{rect, Rect};
use blobi_ui::gfx::{Image, Pixels};
use blobi_views::views::notch::{ambient::GLOW, backdrop::BEHIND};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::{w, Result};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::{LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::UI::Shell::SHCreateMemStream;

/// The screen behind is seen through a strong blur: a quarter of its size and 15 pictures a second
/// are as good as all of it.
const SHRINK: i32 = 4;
const BEHIND_EVERY: Duration = Duration::from_millis(66);
/// Between leaving and coming back within this time the glow keeps playing.
const LINGER: f64 = 1.0;

/// `archive/renderer/public/video/loopbg.mp4` at half the size and rate: it is shown faint, stretched and out
/// of focus, and reading it at full size took some 130 MB more. Made with:
/// `ffmpeg -i loopbg.mp4 -an -vf scale=960:540:flags=area,fps=30000/1001 -c:v libx264 -preset slow
/// -crf 20 -profile:v main -pix_fmt yuv420p -refs 1 -bf 0 -g 60 -movflags +faststart glow.mp4`
static VIDEO: &[u8] = include_bytes!("../assets/glow.mp4");

/// A thread making pictures, told to end when this is dropped.
struct Reel {
    on: Arc<AtomicBool>,
    /// The last picture has been looked at: there is room for another.
    room: Arc<AtomicBool>,
}
impl Reel {
    fn start(name: &str, work: impl FnOnce(&AtomicBool, &AtomicBool) + Send + 'static) -> Reel {
        let r = Reel { on: Arc::new(AtomicBool::new(true)), room: Arc::new(AtomicBool::new(true)) };
        let (on, room) = (r.on.clone(), r.room.clone());
        if let Err(e) = std::thread::Builder::new().name(name.into()).spawn(move || work(&on, &room)) {
            eprintln!("[app] {name}: {e}");
        }
        r
    }
}
impl Drop for Reel {
    fn drop(&mut self) {
        self.on.store(false, Ordering::Release);
    }
}

#[derive(Default)]
pub struct Films {
    behind: HashMap<String, (Reel, [i32; 4])>,
    glow: Option<Reel>,
    unwatched: Option<f64>,
    /// Windows whose screen is now watched, or no longer: while it is, they must not be in the picture.
    pub news: Vec<(String, bool)>,
}

fn place(w: &Win) -> [i32; 4] {
    [w.at.0, w.at.1, w.size.0, w.size.1]
}

impl Films {
    /// Starts what is wanted and stops what is not. Answers when to look again. `clear`: Windows wants
    /// see-through things; without, glass stays the plain colour it has with nothing behind it.
    pub fn turn(&mut self, wins: &mut [Win], mail: &Mailbox, awake: bool, clear: bool, now: f64) -> Option<f64> {
        let watching = |w: &Win, film| awake && w.visible && w.page.watching(film);
        for w in wins.iter_mut() {
            let wanted = clear && watching(w, BEHIND) && !matches!(w.kind, Kind::Settings);
            let at = place(w);
            match self.behind.get(&w.label) {
                Some(b) if !wanted || b.1 != at => {
                    self.behind.remove(&w.label);
                    if !wanted {
                        self.news.push((w.label.clone(), false));
                    }
                    // The last picture is not true any more, except of a window merely out of sight.
                    if w.visible && awake {
                        w.page.project(BEHIND, None);
                        w.dirty = true;
                    }
                }
                None if wanted => {
                    let (mail, window) = (mail.clone(), w.label.clone());
                    let reel = Reel::start("behind", move |on, room| watch_screen(at, on, room, |picture| mail.put(Post::Behind { window: window.clone(), picture })));
                    self.behind.insert(w.label.clone(), (reel, at));
                    self.news.push((w.label.clone(), true));
                }
                _ => {}
            }
        }
        self.behind.retain(|l, _| wins.iter().any(|w| w.label == *l));

        if wins.iter().any(|w| watching(w, GLOW)) {
            self.unwatched = None;
            if self.glow.is_none() {
                let mail = mail.clone();
                self.glow = Some(Reel::start("glow", move |on, room| {
                    if let Err(e) = play(on, room, |p| mail.put(Post::Glow(p))) {
                        eprintln!("[app] the glow: {e}");
                    }
                }));
            }
        } else if self.glow.is_some() {
            let since = *self.unwatched.get_or_insert(now);
            if now < since + LINGER {
                return Some(since + LINGER);
            }
            self.glow = None;
            self.unwatched = None;
            wins.iter_mut().for_each(|w| w.page.project(GLOW, None));
        }
        None
    }

    pub fn behind(&mut self, wins: &mut [Win], window: &str, picture: Pixels) {
        let Some((reel, _)) = self.behind.get(window) else { return };
        if let Some(w) = wins.iter_mut().find(|w| w.label == window) {
            let (cx, cy) = (picture.width as i32 * SHRINK, picture.height as i32 * SHRINK);
            let to = rect(0.0, 0.0, cx as f32 / w.scale, cy as f32 / w.scale);
            w.page.project(BEHIND, Some((Image::new(picture), to)));
            w.filmed();
        }
        reel.room.store(true, Ordering::Release);
    }
    pub fn glow(&mut self, wins: &mut [Win], picture: Pixels) {
        let Some(reel) = &self.glow else { return };
        let image = Image::new(picture);
        for w in wins.iter_mut().filter(|w| w.page.watching(GLOW)) {
            w.page.project(GLOW, Some((image.clone(), Rect::default())));
            w.filmed();
        }
        reel.room.store(true, Ordering::Release);
    }
}

/// Pictures of a part of the screen, whenever it has changed.
fn watch_screen([x, y, w, h]: [i32; 4], on: &AtomicBool, room: &AtomicBool, send: impl Fn(Pixels)) {
    let (sw, sh) = ((w / SHRINK).max(1), (h / SHRINK).max(1));
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: sw, biHeight: -sh, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
        ..Default::default()
    };
    let bytes = (sw * sh * 4) as usize;
    let mut last = Vec::new();
    // SAFETY: the bitmap's bits are read within its size, after GDI has finished with it, and every
    // handle is let go of once.
    unsafe {
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let mut bits = std::ptr::null_mut();
        if let Ok(bitmap) = CreateDIBSection(Some(screen), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
            let old = SelectObject(dc, bitmap.into());
            // Averages what it leaves out, so that fine detail does not flicker.
            SetStretchBltMode(dc, HALFTONE);
            while on.load(Ordering::Acquire) {
                let began = Instant::now();
                if room.load(Ordering::Acquire) && StretchBlt(dc, 0, 0, sw, sh, Some(screen), x, y, sw * SHRINK, sh * SHRINK, SRCCOPY).as_bool() {
                    let _ = GdiFlush();
                    let now = std::slice::from_raw_parts(bits as *const u8, bytes);
                    if now != last.as_slice() {
                        last = now.to_vec();
                        let mut data = last.clone();
                        data.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p[3] = 255);
                        room.store(false, Ordering::Release);
                        send(Pixels { width: sw as u32, height: sh as u32, data });
                    }
                }
                std::thread::sleep(BEHIND_EVERY.saturating_sub(began.elapsed()));
            }
            SelectObject(dc, old);
            let _ = DeleteObject(bitmap.into());
        }
        let _ = DeleteDC(dc);
        ReleaseDC(None::<HWND>, screen);
    }
}

/// Plays the video round and round at its own pace.
fn play(on: &AtomicBool, room: &AtomicBool, send: impl Fn(Pixels)) -> Result<()> {
    // SAFETY: COM and Media Foundation are started and ended on this thread, with everything made in
    // between let go of first; a buffer is read within its length while it is locked.
    unsafe {
        // Linked to be loaded on first use, which would end the program where they are missing.
        for dll in [w!("mfplat.dll"), w!("mfreadwrite.dll")] {
            LoadLibraryExW(dll, None, LOAD_LIBRARY_SEARCH_SYSTEM32)?;
        }
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let done = MFStartup(MF_VERSION, MFSTARTUP_LITE).and_then(|()| {
            let done = roll(on, room, send);
            let _ = MFShutdown();
            done
        });
        CoUninitialize();
        done
    }
}

unsafe fn roll(on: &AtomicBool, room: &AtomicBool, send: impl Fn(Pixels)) -> Result<()> {
    const FIRST: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
    let stream = SHCreateMemStream(Some(VIDEO)).ok_or_else(windows::core::Error::from_thread)?;
    let bytes = MFCreateMFByteStreamOnStream(&stream)?;
    let mut how = None;
    MFCreateAttributes(&mut how, 1)?;
    let how = how.unwrap();
    how.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)?;
    let reader = MFCreateSourceReaderFromByteStream(&bytes, &how)?;
    let kind = MFCreateMediaType()?;
    kind.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
    kind.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
    reader.SetCurrentMediaType(FIRST, None, &kind)?;
    let kind = reader.GetCurrentMediaType(FIRST)?;
    let size = kind.GetUINT64(&MF_MT_FRAME_SIZE)?;
    let (w, h) = ((size >> 32) as usize, (size & 0xffff_ffff) as usize);
    // Negative when the rows are stored from the bottom up.
    let pitch = kind.GetUINT32(&MF_MT_DEFAULT_STRIDE).map_or(w as isize * 4, |p| p as i32 as isize);

    let mut start = Instant::now();
    while on.load(Ordering::Acquire) {
        let (mut flags, mut time, mut sample) = (0u32, 0i64, None);
        reader.ReadSample(FIRST, 0, None, Some(&mut flags), Some(&mut time), Some(&mut sample))?;
        if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
            reader.SetCurrentPosition(&windows::core::GUID::zeroed(), &0i64.into())?;
            start = Instant::now();
            continue;
        }
        let Some(sample) = sample else { continue };
        let wait = Duration::from_nanos(time.max(0) as u64 * 100).saturating_sub(start.elapsed());
        std::thread::sleep(wait);
        // One that nobody has room for is skipped, as a player does that cannot keep up.
        if !room.swap(false, Ordering::AcqRel) {
            continue;
        }
        let buffer = sample.ConvertToContiguousBuffer()?;
        let mut data = vec![255u8; w * h * 4];
        let (mut bits, mut len) = (std::ptr::null_mut(), 0u32);
        buffer.Lock(&mut bits, None, Some(&mut len))?;
        let whole = pitch.unsigned_abs() >= w * 4 && len as usize >= pitch.unsigned_abs() * h;
        for y in 0..if whole { h } else { 0 } {
            let from = if pitch < 0 { h - 1 - y } else { y };
            let row = std::slice::from_raw_parts(bits.add(from * pitch.unsigned_abs()), w * 4);
            for (to, px) in data[y * w * 4..][..w * 4].as_chunks_mut::<4>().0.iter_mut().zip(row.as_chunks::<4>().0) {
                to[..3].copy_from_slice(&px[..3]);
            }
        }
        buffer.Unlock()?;
        send(Pixels { width: w as u32, height: h as u32, data });
    }
    Ok(())
}
