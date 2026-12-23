//! Letters drawn the way Chrome (Skia) draws them on Windows when a window has transparency.
//!
//! Skia asks DirectWrite for ClearType coverage, three samples to a pixel, averages the three to
//! grey, starts each letter on a quarter pixel, puts baselines on whole pixels, and corrects the
//! result with a table picked by how light the text is. Direct2D's own greyscale text is thinner
//! and crisper, which shows as a lighter weight, so the masks are made here instead.
use super::{Gfx, Paragraph};
use crate::geom::Color;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use windows::core::{implement, IUnknown, IUnknownImpl, Interface, Ref, Result, BOOL};
use windows::Win32::Foundation::{E_POINTER, RECT};
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::Graphics::DirectWrite::*;

/// A letter's coverage, and where it goes from the whole pixel its origin falls on.
pub(crate) struct Mask {
    pub left: i32,
    pub top: i32,
    pub w: usize,
    pub h: usize,
    pub alpha: Vec<u8>,
}

#[derive(Clone, Copy)]
pub(crate) struct Letter {
    pub id: u16,
    /// Where its origin is, from the paragraph's top left.
    pub x: f32,
    pub y: f32,
}

pub(crate) struct Stretch {
    pub face: IDWriteFontFace,
    pub size: f32,
    pub letters: Vec<Letter>,
    /// Which of the paragraph's colours it takes.
    pub span: usize,
    /// An emoji, with colours of its own.
    pub colored: bool,
}

/// An underline or a line through: left, top, width, thickness, and which colour.
pub(crate) type Rule = (f32, f32, f32, f32, usize);

#[derive(Default)]
pub(crate) struct Laid {
    pub stretches: Vec<Stretch>,
    pub rules: Vec<Rule>,
}

/// A paragraph drawn once for one place and size, ready to be put on the screen.
pub(crate) struct Sheet {
    pub device: u64,
    pub scale: f32,
    /// How far past a whole pixel it starts, in 64ths.
    pub phase: i32,
    /// How far its first baseline is from the whole pixel it is put on, in 64ths, when there are
    /// more lines: each goes to the pixel nearest to its own place.
    pub rise: i32,
    pub tones: Vec<u8>,
    /// From the whole pixel it starts on, and from the first line's baseline.
    pub left: i32,
    pub top: i32,
    pub w: u32,
    pub h: u32,
    /// One for each colour in use, with its number.
    pub parts: Vec<(usize, ID2D1Bitmap1)>,
}

#[derive(Default)]
pub(crate) struct Drawn {
    pub laid: RefCell<Option<Rc<Laid>>>,
    pub sheet: RefCell<Option<Rc<Sheet>>>,
    /// Where it was drawn the last time, to tell moving text from text at rest.
    pub last: Cell<[f32; 3]>,
}

/// Faces met so far, and for each size of one its letters by (glyph, quarter).
#[derive(Default)]
pub(crate) struct Letters {
    faces: Vec<IDWriteFontFace>,
    masks: HashMap<(usize, u32), HashMap<(u16, u8), Rc<Mask>>>,
    count: usize,
}

impl Letters {
    fn face(&mut self, face: &IDWriteFontFace) -> usize {
        let same = |f: &IDWriteFontFace| {
            f == face || {
                match (f.cast::<IDWriteFontFace5>(), face.cast::<IDWriteFontFace5>()) {
                    // SAFETY: both are live faces.
                    (Ok(a), Ok(b)) => unsafe { a.Equals(&b) }.as_bool(),
                    _ => false,
                }
            }
        };
        self.faces.iter().position(same).unwrap_or_else(|| {
            self.faces.push(face.clone());
            self.faces.len() - 1
        })
    }
}

/// Listens to a layout being drawn and writes down which glyphs go where.
#[implement(IDWriteTextRenderer)]
struct Listener {
    out: Rc<RefCell<Laid>>,
    /// First unit and length of each colour's text.
    spans: Vec<(u32, u32)>,
    drops: Vec<f32>,
    ascent: f32,
}

impl Listener {
    fn span(&self, at: u32) -> usize {
        self.spans.iter().rposition(|(start, _)| *start <= at).unwrap_or(0)
    }
}

impl IDWritePixelSnapping_Impl for Listener_Impl {
    fn IsPixelSnappingDisabled(&self, _: *const core::ffi::c_void) -> Result<BOOL> {
        Ok(BOOL(1))
    }
    fn GetCurrentTransform(&self, _: *const core::ffi::c_void, m: *mut DWRITE_MATRIX) -> Result<()> {
        if m.is_null() {
            return Err(E_POINTER.into());
        }
        // SAFETY: DirectWrite passes room for one matrix; checked for null above.
        unsafe { *m = DWRITE_MATRIX { m11: 1.0, m22: 1.0, ..Default::default() } };
        Ok(())
    }
    fn GetPixelsPerDip(&self, _: *const core::ffi::c_void) -> Result<f32> {
        Ok(1.0)
    }
}

impl IDWriteTextRenderer_Impl for Listener_Impl {
    fn DrawGlyphRun(&self, _: *const core::ffi::c_void, x: f32, y: f32, _: DWRITE_MEASURING_MODE, run: *const DWRITE_GLYPH_RUN, about: *const DWRITE_GLYPH_RUN_DESCRIPTION, _: Ref<IUnknown>) -> Result<()> {
        // SAFETY: DirectWrite passes a run whose arrays hold `glyphCount` entries, or null where the
        // documentation allows it; everything is copied before returning.
        unsafe {
            let Some(run) = run.as_ref() else { return Ok(()) };
            let (Some(face), n) = (run.fontFace.as_ref(), run.glyphCount as usize) else { return Ok(()) };
            if n == 0 || run.glyphIndices.is_null() {
                return Ok(());
            }
            let ids = std::slice::from_raw_parts(run.glyphIndices, n);
            let steps = if run.glyphAdvances.is_null() { &[][..] } else { std::slice::from_raw_parts(run.glyphAdvances, n) };
            let shifts = if run.glyphOffsets.is_null() { &[][..] } else { std::slice::from_raw_parts(run.glyphOffsets, n) };
            let leftward = run.bidiLevel % 2 == 1;
            let mut pen = x;
            let mut letters = Vec::with_capacity(n);
            for (i, id) in ids.iter().enumerate() {
                let step = steps.get(i).copied().unwrap_or_default();
                let shift = shifts.get(i).copied().unwrap_or_default();
                if leftward {
                    pen -= step;
                    letters.push(Letter { id: *id, x: pen - shift.advanceOffset, y: y - shift.ascenderOffset });
                } else {
                    letters.push(Letter { id: *id, x: pen + shift.advanceOffset, y: y - shift.ascenderOffset });
                    pen += step;
                }
            }
            let mut out = self.out.borrow_mut();
            // The sign for text cut short has no description and takes the colour before it.
            let span = about.as_ref().filter(|a| !a.string.is_null()).map(|a| self.span(a.textPosition)).or(out.stretches.last().map(|s| s.span)).unwrap_or(0);
            let colored = face.cast::<IDWriteFontFace2>().is_ok_and(|f| f.IsColorFont().as_bool());
            out.stretches.push(Stretch { face: face.clone(), size: run.fontEmSize, letters, span, colored });
        }
        Ok(())
    }
    fn DrawUnderline(&self, _: *const core::ffi::c_void, x: f32, y: f32, line: *const DWRITE_UNDERLINE, _: Ref<IUnknown>) -> Result<()> {
        // SAFETY: valid for the call when not null.
        if let Some(line) = unsafe { line.as_ref() } {
            let mut out = self.out.borrow_mut();
            let (size, span) = out.stretches.last().map_or((line.runHeight, 0), |s| (s.size, s.span));
            // Chrome: a tenth of the size but at least a pixel, below the baseline by half of that rounded up.
            let thick = (size / 10.0).max(1.0);
            let drop = self.drops.get(span).copied().filter(|d| *d != 0.0).unwrap_or((thick / 2.0).ceil().max(1.0));
            out.rules.push((x, y + drop, line.width, thick, span));
        }
        Ok(())
    }
    fn DrawStrikethrough(&self, _: *const core::ffi::c_void, x: f32, y: f32, line: *const DWRITE_STRIKETHROUGH, _: Ref<IUnknown>) -> Result<()> {
        // SAFETY: valid for the call when not null.
        if let Some(line) = unsafe { line.as_ref() } {
            let mut out = self.out.borrow_mut();
            let (size, span) = out.stretches.last().map_or((self.ascent, 0), |s| (s.size, s.span));
            let thick = (size / 10.0).max(1.0);
            out.rules.push((x, y - self.ascent / 3.0 - thick / 2.0, line.width, thick, span));
        }
        Ok(())
    }
    fn DrawInlineObject(&self, context: *const core::ffi::c_void, x: f32, y: f32, object: Ref<IDWriteInlineObject>, sideways: BOOL, leftward: BOOL, effect: Ref<IUnknown>) -> Result<()> {
        let to: IDWriteTextRenderer = self.to_interface();
        match object.as_ref() {
            // SAFETY: the object draws itself back into this listener during the call.
            Some(o) => unsafe { o.Draw(Some(context), &to, x, y, sideways.as_bool(), leftward.as_bool(), effect.as_ref()) },
            None => Ok(()),
        }
    }
}

impl Paragraph {
    /// Which glyphs it is made of, found out once.
    pub(crate) fn laid(&self) -> Rc<Laid> {
        if let Some(l) = &*self.drawn.laid.borrow() {
            return l.clone();
        }
        let out = Rc::new(RefCell::new(Laid::default()));
        let listener: IDWriteTextRenderer = Listener { out: out.clone(), spans: self.spans.iter().map(|s| (s.0, s.1)).collect(), drops: self.drops.clone(), ascent: self.ascent }.into();
        // SAFETY: the listener lives through the call and keeps no pointers.
        let _ = unsafe { self.layout.Draw(None, &listener, 0.0, 0.0) };
        let laid = Rc::new(out.take());
        *self.drawn.laid.borrow_mut() = Some(laid.clone());
        laid
    }
}

/// How light a colour counts as for the correction: its luminance in the top three bits, repeated.
pub(crate) fn tone(c: Color) -> u8 {
    let lin = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    let y = 0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b);
    let l = if y <= 0.0031308 { y * 12.92 } else { 1.055 * y.powf(1.0 / 2.4) - 0.055 };
    let top = (l.clamp(0.0, 1.0) * 255.0).round() as u8 >> 5;
    top << 5 | top << 2 | top >> 1
}

/// Skia's correction of coverage for text of one lightness (SkMaskGamma), with the values Chrome
/// was measured to use: sRGB curves and full contrast, which fades out as the text gets lighter.
fn table(tone: u8) -> [u8; 256] {
    let to = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    let from = |v: f32| if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
    let src = tone as f32 / 255.0;
    let dst = 1.0 - src;
    let (lin_src, lin_dst) = (to(src), to(dst));
    std::array::from_fn(|i| {
        let raw = i as f32 / 255.0;
        let a = raw + (1.0 - raw) * lin_dst * raw;
        let out = if (dst - src).abs() < 1.0 / 256.0 { a } else { (from(lin_src * a + (1.0 - a) * lin_dst) - dst) / (src - dst) };
        (out * 255.0).round().clamp(0.0, 255.0) as u8
    })
}

/// Coverage of several stretches in one picture.
pub(crate) struct Sheeted {
    pub left: i32,
    pub top: i32,
    pub w: usize,
    pub h: usize,
    pub parts: Vec<(usize, Vec<u8>)>,
}

impl Gfx {
    fn mask(&self, face: &IDWriteFontFace, which: usize, size: f32, id: u16, quarter: u8) -> Rc<Mask> {
        let mut all = self.letters.borrow_mut();
        if let Some(m) = all.masks.get(&(which, size.to_bits())).and_then(|m| m.get(&(id, quarter))) {
            return m.clone();
        }
        let mask = Rc::new(self.rasterize(face, size, id, quarter).unwrap_or(Mask { left: 0, top: 0, w: 0, h: 0, alpha: vec![] }));
        // Sizes come and go while something zooms; what is on screen fits many times over.
        if all.count > 3000 {
            all.masks.clear();
            all.count = 0;
        }
        all.count += 1;
        all.masks.entry((which, size.to_bits())).or_default().insert((id, quarter), mask.clone());
        mask
    }

    fn rasterize(&self, face: &IDWriteFontFace, size: f32, id: u16, quarter: u8) -> Result<Mask> {
        let (ids, steps, shifts) = ([id], [0.0f32], [DWRITE_GLYPH_OFFSET::default()]);
        let run = DWRITE_GLYPH_RUN {
            fontFace: std::mem::ManuallyDrop::new(Some(face.clone())),
            fontEmSize: size,
            glyphCount: 1,
            glyphIndices: ids.as_ptr(),
            glyphAdvances: steps.as_ptr(),
            glyphOffsets: shifts.as_ptr(),
            isSideways: BOOL(0),
            bidiLevel: 0,
        };
        // SAFETY: the run's arrays are locals that outlive the call, the buffer is exactly as large
        // as the bounds ask for, and the face reference is released once afterwards.
        unsafe {
            let made = self.dwrite.CreateGlyphRunAnalysis(
                &run,
                None,
                DWRITE_RENDERING_MODE1_NATURAL_SYMMETRIC,
                DWRITE_MEASURING_MODE_NATURAL,
                DWRITE_GRID_FIT_MODE_DISABLED,
                DWRITE_TEXT_ANTIALIAS_MODE_CLEARTYPE,
                quarter as f32 / 4.0,
                0.0,
            );
            drop(std::mem::ManuallyDrop::into_inner(run.fontFace));
            let made = made?;
            let r: RECT = made.GetAlphaTextureBounds(DWRITE_TEXTURE_CLEARTYPE_3x1)?;
            let (w, h) = ((r.right - r.left).max(0) as usize, (r.bottom - r.top).max(0) as usize);
            let mut rgb = vec![0u8; w * h * 3];
            if !rgb.is_empty() {
                made.CreateAlphaTexture(DWRITE_TEXTURE_CLEARTYPE_3x1, &r, &mut rgb)?;
            }
            let alpha = rgb.as_chunks::<3>().0.iter().map(|p| ((p[0] as u32 + p[1] as u32 + p[2] as u32) / 3) as u8).collect();
            Ok(Mask { left: r.left, top: r.top, w, h, alpha })
        }
    }

    /// Puts a paragraph's letters together at `scale`, starting `phase` 64ths past a whole pixel.
    /// Rows are counted from the first baseline. `tones` has the lightness of each colour.
    pub(crate) fn sheet(&self, laid: &Laid, scale: f32, phase: i32, rise: i32, baseline: f32, tones: &[u8]) -> Option<Sheeted> {
        let (from, rise) = (phase as f32 / 64.0, rise as f32 / 64.0);
        let mut placed: Vec<(usize, i32, i32, Rc<Mask>)> = Vec::new();
        for s in laid.stretches.iter().filter(|s| !s.colored) {
            let which = self.letters.borrow_mut().face(&s.face);
            for l in &s.letters {
                // Skia: a quarter pixel across, nearest; whole pixels down.
                let x = from + l.x * scale + 0.125;
                let quarter = ((x - x.floor()) * 4.0) as u8;
                let m = self.mask(&s.face, which, s.size * scale, l.id, quarter.min(3));
                if m.w > 0 {
                    placed.push((s.span, x.floor() as i32 + m.left, ((l.y - baseline) * scale + rise + 0.5).floor() as i32 + m.top, m));
                }
            }
        }
        // One clear pixel all round, so that it can be moved by part of a pixel.
        let left = placed.iter().map(|p| p.1).min()? - 1;
        let top = placed.iter().map(|p| p.2).min()? - 1;
        let right = placed.iter().map(|p| p.1 + p.3.w as i32).max()? + 1;
        let bottom = placed.iter().map(|p| p.2 + p.3.h as i32).max()? + 1;
        let (w, h) = ((right - left) as usize, (bottom - top) as usize);
        if w > 8192 || h > 8192 {
            return None;
        }
        let mut parts: Vec<(usize, Vec<u8>)> = Vec::new();
        for (span, x, y, m) in &placed {
            let part = match parts.iter().position(|p| p.0 == *span) {
                Some(i) => &mut parts[i].1,
                None => {
                    parts.push((*span, vec![0; w * h]));
                    &mut parts.last_mut()?.1
                }
            };
            let fix = self.table(*tones.get(*span).or(tones.last())?);
            for row in 0..m.h {
                let at = (y - top) as usize * w + row * w + (x - left) as usize;
                for (to, a) in part[at..at + m.w].iter_mut().zip(&m.alpha[row * m.w..]) {
                    let a = fix[*a as usize] as u32;
                    // Letters that touch are drawn one over the other.
                    *to = (*to as u32 + a - (*to as u32 * a + 127) / 255) as u8;
                }
            }
        }
        Some(Sheeted { left, top, w, h, parts })
    }

    fn table(&self, tone: u8) -> Rc<[u8; 256]> {
        self.tables.borrow_mut().entry(tone).or_insert_with(|| Rc::new(table(tone))).clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Read from the React app in Chrome: coverage, and what Chrome made of it.
    #[test]
    fn text_is_as_heavy_as_in_chrome() {
        let (white, black) = (table(255), table(0));
        // (pixel with our raw coverage, pixel in Chrome), white on 26 and black on 255.
        for (raw, chrome) in [(39, 85), (51, 110), (102, 166), (141, 195), (204, 231), (242, 250)] {
            let a = white[((raw - 26) as f32 / 229.0 * 255.0).round() as usize] as f32 / 255.0;
            let got = 26.0 + 229.0 * a;
            assert!((got - chrome as f32).abs() <= 1.5, "white {raw}: {got}, Chrome {chrome}");
        }
        for (raw, chrome) in [(14, 10), (29, 30), (57, 63), (92, 101), (128, 137), (198, 204), (227, 230)] {
            let got = 255 - black[255 - raw] as i32;
            assert!((got - chrome).abs() <= 1, "black {raw}: {got}, Chrome {chrome}");
        }
    }
}
