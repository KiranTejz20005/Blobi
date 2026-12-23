//! Text, laid out the way Chrome lays it out: the same bundled fonts, rounded ascent and descent,
//! and the baseline placed by whole-pixel half-leading.
use super::Gfx;
use crate::css::style::{Case, Text};
use crate::css::{Align, Lines, Wrap};
use std::borrow::Cow;
use windows::core::{w, Interface, Result, BOOL, HSTRING, PCWSTR};
use windows::Win32::Graphics::DirectWrite::*;

pub(crate) struct Fonts {
    collection: IDWriteFontCollection2,
    /// Held because the collection reads the font bytes through it.
    _loader: IDWriteInMemoryFontFileLoader,
    sans: Metrics,
    mono: Metrics,
}

#[derive(Clone, Copy)]
struct Metrics {
    ascent: f32,
    descent: f32,
}

static GEIST: &[u8] = include_bytes!("../../assets/Geist-Variable.woff2");
static GEIST_MONO: &[u8] = include_bytes!("../../assets/GeistMono-Variable.woff2");

impl Fonts {
    pub fn load(dwrite: &IDWriteFactory6) -> Result<Fonts> {
        // SAFETY: every pointer passed lives through the call it is passed to; the in-memory loader copies the bytes it is given.
        unsafe {
            let loader = dwrite.CreateInMemoryFontFileLoader()?;
            dwrite.RegisterFontFileLoader(&loader)?;
            let builder = dwrite.CreateFontSetBuilder()?;
            for packed in [GEIST, GEIST_MONO] {
                let stream = dwrite.UnpackFontFile(DWRITE_CONTAINER_TYPE_WOFF2, packed.as_ptr().cast(), packed.len() as u32)?;
                let size = stream.GetFileSize()?;
                let (mut start, mut context) = (std::ptr::null_mut(), std::ptr::null_mut());
                stream.ReadFileFragment(&mut start, 0, size, &mut context)?;
                let file = loader.CreateInMemoryFontFileReference(dwrite, start, size as u32, None);
                stream.ReleaseFileFragment(context);
                IDWriteFontSetBuilder1::AddFontFile(&builder, &file?)?;
            }
            let collection = dwrite.CreateFontCollectionFromFontSet(&builder.CreateFontSet()?, DWRITE_FONT_FAMILY_MODEL_TYPOGRAPHIC)?;
            let read = |name: PCWSTR| -> Result<Metrics> {
                let (mut index, mut found) = (0, BOOL(0));
                collection.FindFamilyName(name, &mut index, &mut found)?;
                let family = collection.GetFontFamily(index)?;
                let font = family.GetFont(0)?;
                let mut m = DWRITE_FONT_METRICS::default();
                IDWriteFont::GetMetrics(&font, &mut m);
                let em = m.designUnitsPerEm as f32;
                Ok(Metrics { ascent: m.ascent as f32 / em, descent: m.descent as f32 / em })
            };
            let (sans, mono) = (read(w!("Geist"))?, read(w!("Geist Mono"))?);
            Ok(Fonts { collection, _loader: loader, sans, mono })
        }
    }

    /// Ascent and descent at `size`, each rounded to a whole pixel as Chrome does.
    fn heights(&self, style: &Text) -> (f32, f32) {
        let m = if style.mono { self.mono } else { self.sans };
        ((m.ascent * style.size).round(), (m.descent * style.size).round())
    }
}

/// A stretch of text in one style.
pub struct Run<'a> {
    pub text: Cow<'a, str>,
    pub style: &'a Text,
    pub underline: bool,
    pub strike: bool,
    /// Room kept before its first letter and after its last: the padding and border of an inline element.
    pub room: (f32, f32),
    /// How far below the baseline its underline is, when not where a browser would put it.
    pub drop: f32,
}

impl<'a> Run<'a> {
    pub fn new(text: impl Into<Cow<'a, str>>, style: &'a Text) -> Run<'a> {
        Run { text: text.into(), style, underline: false, strike: false, room: (0.0, 0.0), drop: 0.0 }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ParaOptions {
    /// Wrap (or cut) at this width; None is as wide as the text wants.
    pub width: Option<f32>,
    pub ellipsis: bool,
    pub clamp: Option<u16>,
    /// Something follows on the same line, so a space at the end counts.
    pub goes_on: bool,
}

pub struct Paragraph {
    pub(crate) layout: IDWriteTextLayout4,
    /// Where runs change colour: (first unit, count, run index).
    pub(crate) spans: Vec<(u32, u32, crate::geom::Color)>,
    /// How far below the baseline each run's underline is; 0 for the usual place.
    pub(crate) drops: Vec<f32>,
    pub width: f32,
    pub height: f32,
    /// From the top to the first line's baseline.
    pub baseline: f32,
    pub lines: u32,
    /// The text in UTF-16 units, for carets and selections.
    pub units: u32,
    /// Balanced lines are set narrower than their box: how far in they start.
    pub(crate) inset: f32,
    pub(crate) ascent: f32,
    /// Its glyphs and the picture made of them.
    pub(crate) drawn: super::glyphs::Drawn,
}

/// White space as HTML treats it: runs become one space, none at the ends.
pub fn collapse(s: &str) -> Cow<'_, str> {
    let plain = !s.contains(['\n', '\t', '\r']) && !s.contains("  ");
    if plain {
        return Cow::Borrowed(s);
    }
    let mut out = String::with_capacity(s.len());
    let mut space = false;
    for c in s.chars() {
        let is = matches!(c, ' ' | '\n' | '\t' | '\r');
        if !(is && space) {
            out.push(if is { ' ' } else { c });
        }
        space = is;
    }
    Cow::Owned(out)
}

fn cased<'a>(s: Cow<'a, str>, case: Case) -> Cow<'a, str> {
    match case {
        Case::AsIs => s,
        Case::Upper => Cow::Owned(s.to_uppercase()),
        Case::Lower => Cow::Owned(s.to_lowercase()),
        Case::Capital => {
            let mut start = true;
            Cow::Owned(
                s.chars()
                    .flat_map(|c| {
                        let up = start && c.is_alphabetic();
                        start = c.is_whitespace() || c == '-';
                        if up {
                            c.to_uppercase().collect::<Vec<_>>()
                        } else {
                            vec![c]
                        }
                    })
                    .collect(),
            )
        }
    }
}

const fn axis(tag: &[u8; 4]) -> DWRITE_FONT_AXIS_TAG {
    DWRITE_FONT_AXIS_TAG(u32::from_le_bytes(*tag))
}

const fn feature(tag: &[u8; 4], on: u32) -> DWRITE_FONT_FEATURE {
    DWRITE_FONT_FEATURE { nameTag: DWRITE_FONT_FEATURE_TAG(u32::from_le_bytes(*tag)), parameter: on }
}

/// The blank above a line's letters, in whole pixels. 1.33333 times 12 falls a hair short of 16.
fn above(spare: f32) -> f32 {
    (spare / 2.0 + 0.01).floor()
}

/// Signs Chrome draws as letters where Windows would give their coloured picture: dingbats and other symbols that
/// are not emoji unless a U+FE0F after them asks for it.
fn plain_sign(c: u16, next: Option<&u16>) -> bool {
    let emoji = matches!(c, 0x2614 | 0x2615 | 0x2648..=0x2653 | 0x267F | 0x2693 | 0x26A1 | 0x26AA | 0x26AB | 0x26BD | 0x26BE | 0x26C4 | 0x26C5 | 0x26CE | 0x26D4 | 0x26EA
        | 0x26F2 | 0x26F3 | 0x26F5 | 0x26FA | 0x26FD | 0x2705 | 0x270A | 0x270B | 0x2728 | 0x274C | 0x274E | 0x2753..=0x2755 | 0x2757 | 0x2795..=0x2797 | 0x27B0 | 0x27BF);
    (0x2600..=0x27BF).contains(&c) && !emoji && next != Some(&0xFE0F)
}

impl Gfx {
    /// How far this style's letters reach above and below the baseline, in whole pixels.
    pub fn letters(&self, style: &Text) -> (f32, f32) {
        self.fonts.heights(style)
    }
    /// The height of an empty line in this style, and how far down its baseline is.
    pub fn line(&self, style: &Text) -> (f32, f32) {
        let (a, d) = self.fonts.heights(style);
        let line = style.line_height(a + d);
        (line, above(line - (a + d)) + a)
    }

    pub fn paragraph(&self, runs: &[Run], base: &Text, options: ParaOptions) -> Result<Paragraph> {
        let keep = matches!(base.wrap, Wrap::Pre | Wrap::PreWrap);
        let mut wide: Vec<u16> = Vec::new();
        let mut spans = Vec::with_capacity(runs.len());
        for run in runs {
            let from = wide.len();
            let text = if keep { Cow::Borrowed(&*run.text) } else { collapse(&run.text) };
            wide.extend(cased(text, run.style.case).encode_utf16());
            spans.push((from as u32, (wide.len() - from) as u32, run.style.color));
        }
        let (ascent, descent) = self.fonts.heights(base);
        // A line is as tall as its tallest run asks for.
        let line = runs
            .iter()
            .map(|r| {
                let (a, d) = self.fonts.heights(r.style);
                r.style.line_height(a + d)
            })
            .fold(base.line_height(ascent + descent), f32::max);
        let baseline = above(line - (ascent + descent)) + ascent;

        // SAFETY: all pointers are to locals that outlive the calls; ranges are within the text.
        unsafe {
            let name = |mono: bool| if mono { w!("Geist Mono") } else { w!("Geist") };
            // Neither font has italics, and the app's stylesheet forbids slanting letters to stand in for them.
            let axes = |s: &Text| [DWRITE_FONT_AXIS_VALUE { axisTag: axis(b"wght"), value: s.weight }];
            let format = self.dwrite.CreateTextFormat(name(base.mono), &self.fonts.collection, &axes(base), base.size.max(0.1), w!("en-us"))?;
            let wraps = options.width.is_some() && matches!(base.wrap, Wrap::Normal | Wrap::PreWrap) && !(options.ellipsis && options.clamp.is_none() && base.wrap == Wrap::NoWrap);
            format.SetWordWrapping(match (wraps, base.break_word) {
                (false, _) => DWRITE_WORD_WRAPPING_NO_WRAP,
                _ if base.break_all => DWRITE_WORD_WRAPPING_CHARACTER,
                (true, true) => DWRITE_WORD_WRAPPING_EMERGENCY_BREAK,
                (true, false) => DWRITE_WORD_WRAPPING_WHOLE_WORD,
            })?;
            IDWriteTextFormat::SetLineSpacing(&format, DWRITE_LINE_SPACING_METHOD_UNIFORM, line.max(0.01), baseline)?;
            let limit = options.width.unwrap_or(100_000.0).max(0.0);
            let tall = options.clamp.map_or(1.0e6, |n| n as f32 * line + 0.5);
            let layout: IDWriteTextLayout4 = self.dwrite.CreateTextLayout(&wide, &format, limit, tall)?.cast()?;
            for (run, (start, len, _)) in runs.iter().zip(&spans) {
                let range = DWRITE_TEXT_RANGE { startPosition: *start, length: *len };
                let s = run.style;
                if s.mono != base.mono {
                    layout.SetFontFamilyName(name(s.mono), range)?;
                }
                if s.size != base.size {
                    layout.SetFontSize(s.size.max(0.1), range)?;
                }
                if s.weight != base.weight {
                    layout.SetFontAxisValues(&axes(s), range)?;
                }
                if s.tracking != 0.0 {
                    layout.SetCharacterSpacing(0.0, s.tracking, 0.0, range)?;
                }
                if run.room != (0.0, 0.0) && *len > 0 {
                    let units = |c: Option<char>| c.map_or(1, |c| c.len_utf16() as u32);
                    let text = String::from_utf16_lossy(&wide[*start as usize..(*start + *len) as usize]);
                    let (first, last) = (units(text.chars().next()), units(text.chars().next_back()));
                    let after = |all: bool| s.tracking + if all { run.room.1 } else { 0.0 };
                    layout.SetCharacterSpacing(0.0, after(true), 0.0, DWRITE_TEXT_RANGE { startPosition: start + len - last, length: last })?;
                    layout.SetCharacterSpacing(run.room.0, after(first >= *len), 0.0, DWRITE_TEXT_RANGE { startPosition: *start, length: first })?;
                }
                if run.underline {
                    layout.SetUnderline(true, range)?;
                }
                if run.strike {
                    layout.SetStrikethrough(true, range)?;
                }
                let features = self.dwrite.CreateTypography()?;
                // Naming any feature turns the usual ones off, kerning among them.
                for tag in [b"kern", b"calt", b"mark", b"mkmk", b"ccmp", b"locl", b"rlig"] {
                    features.AddFontFeature(feature(tag, 1))?;
                }
                features.AddFontFeature(feature(b"cv11", 1))?;
                features.AddFontFeature(feature(b"ss03", 1))?;
                if s.tabular {
                    features.AddFontFeature(feature(b"tnum", 1))?;
                }
                // Spaced-out letters are not joined, as in Chrome.
                let joined = (s.tracking == 0.0) as u32;
                features.AddFontFeature(feature(b"liga", joined))?;
                features.AddFontFeature(feature(b"clig", joined))?;
                layout.SetTypography(&features, range)?;
                if runs.len() > 1 {
                    // Only so that glyphs come run by run: each may have a colour of its own.
                    layout.SetDrawingEffect(&features, range)?;
                }
            }
            for (i, _) in wide.iter().enumerate().filter(|(i, c)| plain_sign(**c, wide.get(i + 1))) {
                let range = DWRITE_TEXT_RANGE { startPosition: i as u32, length: 1 };
                layout.SetFontCollection(None, range)?;
                layout.SetFontFamilyName(w!("Segoe UI Symbol"), range)?;
            }
            if options.ellipsis || options.clamp.is_some() {
                let sign = self.dwrite.CreateEllipsisTrimmingSign(&format)?;
                let trim = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 };
                layout.SetTrimming(&trim, &sign)?;
            }
            let mut m = DWRITE_TEXT_METRICS::default();
            IDWriteTextLayout::GetMetrics(&layout, &mut m)?;
            let mut inset = 0.0;
            // The same number of lines in a narrower box moves words down. Clamped lines are left alone.
            if wraps && base.lines != Lines::Full && options.clamp.is_none() && m.lineCount > 1 {
                // Whether the text fits in as many lines, and how many words its last line has.
                let set = |width: f32| -> Result<(bool, usize)> {
                    layout.SetMaxWidth(width)?;
                    let mut t = DWRITE_TEXT_METRICS::default();
                    IDWriteTextLayout::GetMetrics(&layout, &mut t)?;
                    let mut rows = vec![DWRITE_LINE_METRICS1::default(); t.lineCount as usize];
                    layout.GetLineMetrics(Some(rows.as_mut_slice()), &mut t.lineCount)?;
                    let last = &wide[wide.len() - rows.last().map_or(0, |r| r.Base.length as usize).min(wide.len())..];
                    Ok((t.lineCount <= m.lineCount && t.width <= width, last.split(|c| *c == 32).filter(|w| !w.is_empty()).count()))
                };
                let (mut lo, mut hi) = (0.0, limit);
                let even = base.lines == Lines::Even;
                // Chrome balances up to six lines.
                if even && m.lineCount <= 6 || !even && set(limit)?.1 == 1 {
                    while hi - lo > 0.25 {
                        let mid = (lo + hi) / 2.0;
                        let (fits, words) = set(mid)?;
                        if fits && (even || words == 1) {
                            hi = mid
                        } else {
                            lo = mid
                        }
                    }
                }
                // Even lines: the narrowest that fits. A word alone: the widest that gives it company.
                let width = if even {
                    hi
                } else if hi < limit && set(lo)?.0 {
                    lo
                } else {
                    limit
                };
                layout.SetMaxWidth(width)?;
                inset = (limit - width)
                    * match base.align {
                        Align::Left => 0.0,
                        Align::Center => 0.5,
                        Align::Right => 1.0,
                    };
            }
            // Chrome measures in 64ths of a pixel, rounded up.
            let width = ((if keep || options.goes_on { m.widthIncludingTrailingWhitespace } else { m.width }) * 64.0 - 0.01).ceil() / 64.0;
            // A line that is cut short begins at the left, wherever it would stand if it fitted.
            let mut one = [DWRITE_LINE_METRICS::default(); 1];
            let mut n = 0;
            let cut = options.ellipsis && m.lineCount == 1 && IDWriteTextLayout::GetLineMetrics(&layout, Some(&mut one), &mut n).is_ok() && one[0].isTrimmed.as_bool();
            if options.width.is_some() && base.align != Align::Left && !cut {
                layout.SetTextAlignment(if base.align == Align::Center { DWRITE_TEXT_ALIGNMENT_CENTER } else { DWRITE_TEXT_ALIGNMENT_TRAILING })?;
            }
            let lines = options.clamp.map_or(m.lineCount, |n| m.lineCount.min(n as u32)).max(1);
            Ok(Paragraph { layout, spans, drops: runs.iter().map(|r| r.drop).collect(), width, height: lines as f32 * line, baseline, lines, units: wide.len() as u32, inset, ascent, drawn: Default::default() })
        }
    }
}

impl Paragraph {
    /// The widest thing that cannot be broken.
    pub fn min_width(&self) -> f32 {
        // SAFETY: no pointers.
        unsafe { self.layout.DetermineMinWidth() }.unwrap_or(self.width)
    }

    /// Where the caret stands before unit `at`: x, and the top of its line.
    pub fn caret(&self, at: u32) -> (f32, f32) {
        let (mut x, mut y, mut m) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
        // SAFETY: out pointers are to locals.
        let _ = unsafe { self.layout.HitTestTextPosition(at, false, &mut x, &mut y, &mut m) };
        (x, m.top)
    }

    /// The whole letter that unit `at` is part of, accents and all: where it begins and ends.
    pub fn letter(&self, at: u32) -> (u32, u32) {
        let (mut x, mut y, mut m) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
        // SAFETY: out pointers are to locals.
        match unsafe { self.layout.HitTestTextPosition(at, false, &mut x, &mut y, &mut m) } {
            Ok(()) => (m.textPosition, (m.textPosition + m.length.max(1)).min(self.units)),
            Err(_) => (at, (at + 1).min(self.units)),
        }
    }

    /// The unit nearest a point.
    pub fn hit(&self, x: f32, y: f32) -> u32 {
        let (mut trailing, mut inside, mut m) = (BOOL(0), BOOL(0), DWRITE_HIT_TEST_METRICS::default());
        // SAFETY: out pointers are to locals.
        if unsafe { self.layout.HitTestPoint(x, y, &mut trailing, &mut inside, &mut m) }.is_err() {
            return 0;
        }
        (m.textPosition + if trailing.as_bool() { m.length } else { 0 }).min(self.units)
    }

    /// The boxes covering `from..to`, for a selection.
    pub fn boxes(&self, from: u32, to: u32) -> Vec<crate::geom::Rect> {
        let mut list = [DWRITE_HIT_TEST_METRICS::default(); 64];
        let mut n = 0;
        // SAFETY: the slice length is passed with it.
        if to <= from || unsafe { self.layout.HitTestTextRange(from, to - from, 0.0, 0.0, Some(&mut list), &mut n) }.is_err() {
            return Vec::new();
        }
        list[..(n as usize).min(64)].iter().map(|m| crate::geom::rect(m.left + self.inset, m.top, m.width, m.height)).collect()
    }

    /// The same without the space a line was broken at, which takes no room in a browser.
    pub fn letter_boxes(&self, from: u32, to: u32) -> Vec<crate::geom::Rect> {
        let mut all = vec![DWRITE_LINE_METRICS1::default(); self.lines.max(1) as usize + 1];
        let mut n = 0;
        // SAFETY: the slice length is passed with it.
        if unsafe { self.layout.GetLineMetrics(Some(&mut all), &mut n) }.is_err() || n < 2 {
            return self.boxes(from, to);
        }
        let mut start = 0;
        let mut out = Vec::new();
        for (i, l) in all[..n as usize].iter().enumerate() {
            let end = start + l.Base.length;
            let shown = if i + 1 < n as usize { end - l.Base.trailingWhitespaceLength } else { end };
            out.extend(self.boxes(from.max(start), to.min(shown)));
            start = end;
        }
        out
    }
}

/// `HSTRING` of a font family, for callers that draw with system fonts.
#[allow(dead_code)]
pub(crate) fn family(name: &str) -> HSTRING {
    HSTRING::from(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn width(size: f32, weight: f32, tracking: f32, s: &str) -> f32 {
        let gfx = Gfx::new().unwrap();
        let style = Text { size, weight, tracking, ..Text::default() };
        let run = Run::new(s, &style);
        gfx.paragraph(&[run], &style, ParaOptions::default()).unwrap().width
    }

    /// Widths read from the React app in Chrome (parity/ref/home.json).
    #[test]
    fn text_is_as_wide_as_in_chrome() {
        for (size, weight, tracking, s, chrome) in [
            (17.0, 600.0, -0.17, "Paper Lanterns", 121.69),
            (13.0, 400.0, -0.096, "The Sample Set", 92.09),
            (11.0, 600.0, -0.096, "Tue, Nov 17", 59.95),
            (11.0, 500.0, -0.275, "Tue, Nov 17, 10:09 AM", 109.09),
            (28.0, 600.0, -1.26, "10", 32.44),
            (11.0, 500.0, -0.096, "7h 51m left", 58.33),
        ] {
            let got = width(size, weight, tracking, s);
            assert!((got - chrome).abs() < 0.03, "{s:?} is {got}, Chrome has {chrome}");
        }
    }

    #[test]
    fn the_space_a_line_breaks_at_has_no_box() {
        let gfx = Gfx::new().unwrap();
        let style = Text { size: 12.0, ..Text::default() };
        let run = Run::new("one two", &style);
        let p = gfx.paragraph(&[run], &style, ParaOptions { width: Some(30.0), ..Default::default() }).unwrap();
        let one = width(12.0, style.weight, style.tracking, "one");
        let (all, tight) = (p.boxes(0, 7), p.letter_boxes(0, 7));
        assert_eq!((all.len(), tight.len()), (2, 2));
        assert!(all[0].w > one + 1.0 && (tight[0].w - one).abs() < 0.05, "{all:?} {tight:?}");
        assert_eq!(all[1], tight[1]);
    }

    #[test]
    fn white_space_collapses() {
        assert_eq!(collapse("a\n   b  c"), "a b c");
        assert_eq!(collapse("plain text"), "plain text");
    }
}
