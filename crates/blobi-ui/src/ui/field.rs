//! Text boxes: what is typed, where the caret is, what is selected.
use super::input::Mods;
use super::node::Field;
use crate::css::{Style, Text};
use crate::geom::{rect, Color, Point, Rect};
use crate::gfx::{Canvas, Gfx, ParaOptions, Paragraph, Run, Shape};
use std::cell::RefCell;
use std::rc::Rc;

/// What a key did.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Did {
    /// Not a key a text box uses.
    Nothing,
    /// The caret moved, or the key was taken and changed nothing.
    Moved,
    Changed,
    Copy(String),
    /// Copy this; the text changed too.
    Cut(String),
    /// Whoever has the clipboard should call `insert`.
    Paste,
}

/// A text box as it is being used. Places are UTF-16 units, as Windows counts them.
#[derive(Default)]
pub(crate) struct Edit {
    text: Vec<u16>,
    /// The other end of the selection from the caret.
    anchor: u32,
    caret: u32,
    /// Text a one-line box has slid to the left to keep the caret in view.
    slide: f32,
    /// How tall its text is.
    pub tall: f32,
    /// When the caret last moved: it blinks from there.
    pub since: f64,
    /// Text an input method is still working on, shown at the caret.
    pub composing: Vec<u16>,
    past: Vec<(Vec<u16>, u32)>,
    future: Vec<(Vec<u16>, u32)>,
    /// The last change was typing, so more of it belongs to the same undo.
    typing: bool,
    /// Where up and down aim for.
    column: Option<f32>,
    laid: RefCell<Option<Laid>>,
}

struct Laid {
    text: Vec<u16>,
    style: Rc<Text>,
    width: Option<f32>,
    para: Rc<Paragraph>,
}

/// Padding and border: left, and both vertical ones together.
pub(crate) fn pad(css: &Style, width: f32) -> (f32, f32, f32) {
    let l = |v: taffy::LengthPercentage| crate::css::style::length_of(v, width);
    let (p, b) = (&css.layout.padding, &css.border);
    (l(p.left) + b[3].width, l(p.top) + l(p.bottom), l(p.top) + b[0].width)
}

/// The text's own box within the border box.
pub(crate) fn inner(css: &Style, w: f32, h: f32) -> Rect {
    let l = |v: taffy::LengthPercentage| crate::css::style::length_of(v, w);
    let (p, b) = (&css.layout.padding, &css.border);
    let (x, y) = (l(p.left) + b[3].width, l(p.top) + b[0].width);
    rect(x, y, (w - x - l(p.right) - b[1].width).max(0.0), (h - y - l(p.bottom) - b[2].width).max(0.0))
}

fn utf(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
fn word(u: u16) -> bool {
    char::from_u32(u as u32).is_none_or(|c| c.is_alphanumeric() || c == '_')
}

impl Edit {
    pub fn value(&self) -> String {
        String::from_utf16_lossy(&self.text)
    }
    /// The view says what the text is. Its own echo changes nothing.
    pub fn follow(&mut self, value: &str) {
        let new = utf(value);
        if new != self.text {
            // Typed at the end and tidied by the view: the caret stays at the end.
            let end = self.caret as usize == self.text.len();
            self.text = new;
            let n = self.text.len() as u32;
            self.caret = if end { n } else { self.caret.min(n) };
            self.anchor = self.caret;
            (self.past, self.future) = (Vec::new(), Vec::new());
        }
    }
    pub fn select_all(&mut self) {
        (self.anchor, self.caret) = (0, self.text.len() as u32);
    }
    fn range(&self) -> (usize, usize) {
        (self.anchor.min(self.caret) as usize, self.anchor.max(self.caret) as usize)
    }
    pub fn selected(&self) -> String {
        let (a, b) = self.range();
        String::from_utf16_lossy(&self.text[a..b])
    }

    fn remember(&mut self, typing: bool) {
        if !(typing && self.typing) {
            self.past.push((self.text.clone(), self.caret));
            if self.past.len() > 200 {
                self.past.remove(0);
            }
        }
        self.future.clear();
        self.typing = typing;
    }

    /// Puts text where the selection is.
    pub fn insert(&mut self, s: &str, f: &Field) -> bool {
        let clean: String = s.replace("\r\n", "\n").chars().filter(|c| if *c == '\n' { f.multiline } else { !c.is_control() || *c == '\t' }).collect();
        let mut new = utf(&clean);
        let (a, b) = self.range();
        if let Some(max) = f.max {
            let room = max.saturating_sub(self.text.len() - (b - a));
            new.truncate(room);
            if new.last().is_some_and(|u| (0xd800..0xdc00).contains(u)) {
                new.pop();
            }
        }
        if new.is_empty() && a == b {
            return false;
        }
        self.remember(new.len() == 1 && a == b && new[0] != b' ' as u16);
        let at = (a + new.len()) as u32;
        self.text.splice(a..b, new);
        (self.anchor, self.caret, self.column) = (at, at, None);
        true
    }
    fn delete(&mut self, a: u32, b: u32) -> Did {
        if a >= b {
            return Did::Moved;
        }
        self.remember(false);
        self.text.drain(a as usize..b as usize);
        (self.anchor, self.caret, self.column) = (a, a, None);
        Did::Changed
    }

    fn before(&self, p: &Paragraph) -> u32 {
        if self.caret == 0 {
            0
        } else {
            p.letter(self.caret - 1).0
        }
    }
    fn after(&self, p: &Paragraph) -> u32 {
        if self.caret as usize >= self.text.len() {
            self.caret
        } else {
            p.letter(self.caret).1
        }
    }
    fn word_before(&self) -> u32 {
        let mut i = self.caret as usize;
        while i > 0 && !word(self.text[i - 1]) {
            i -= 1;
        }
        while i > 0 && word(self.text[i - 1]) {
            i -= 1;
        }
        i as u32
    }
    fn word_after(&self) -> u32 {
        let (mut i, n) = (self.caret as usize, self.text.len());
        while i < n && word(self.text[i]) {
            i += 1;
        }
        while i < n && !word(self.text[i]) {
            i += 1;
        }
        i as u32
    }

    /// A key press, for a box this wide.
    pub fn key(&mut self, gfx: &Gfx, f: &Field, css: &Style, w: f32, h: f32, key: &str, mods: Mods) -> Did {
        let Some(p) = self.para(gfx, f, css, w) else { return Did::Nothing };
        let to = |s: &mut Edit, at: u32| {
            s.caret = at;
            if !mods.shift {
                s.anchor = at;
            }
            s.typing = false;
            Did::Moved
        };
        let some = self.anchor != self.caret;
        let (a, b) = self.range();
        let n = self.text.len() as u32;
        let line = css.text.line_height(css.text.size * 1.3).max(1.0);
        if !matches!(key, "ArrowUp" | "ArrowDown") {
            self.column = None;
        }
        match key {
            "ArrowLeft" => {
                let at = if some && !mods.shift {
                    a as u32
                } else if mods.ctrl {
                    self.word_before()
                } else {
                    self.before(&p)
                };
                to(self, at)
            }
            "ArrowRight" => {
                let at = if some && !mods.shift {
                    b as u32
                } else if mods.ctrl {
                    self.word_after()
                } else {
                    self.after(&p)
                };
                to(self, at)
            }
            "Home" | "End" => {
                let end = key == "End";
                let at = if mods.ctrl || !f.multiline {
                    if end {
                        n
                    } else {
                        0
                    }
                } else {
                    let (_, y) = p.caret(self.caret);
                    p.hit(if end { 1.0e6 } else { 0.0 }, y + line / 2.0)
                };
                to(self, at)
            }
            "ArrowUp" | "ArrowDown" if f.multiline => {
                let (x, y) = p.caret(self.caret);
                let x = *self.column.get_or_insert(x);
                let y = if key == "ArrowUp" { y - line / 2.0 } else { y + line * 1.5 };
                let at = if y < 0.0 {
                    0
                } else if y > p.height {
                    n
                } else {
                    p.hit(x, y)
                };
                to(self, at)
            }
            "Backspace" | "Delete" if some => self.delete(a as u32, b as u32),
            "Backspace" => {
                let from = if mods.ctrl { self.word_before() } else { self.before(&p) };
                self.delete(from, self.caret)
            }
            "Delete" => {
                let end = if mods.ctrl { self.word_after() } else { self.after(&p) };
                self.delete(self.caret, end)
            }
            "Enter" if f.multiline && !mods.ctrl && !mods.alt => {
                self.insert("\n", f);
                Did::Changed
            }
            _ if !mods.ctrl || mods.alt => Did::Nothing,
            "a" | "A" => {
                self.select_all();
                Did::Moved
            }
            "c" | "C" | "Insert" if some && !f.password => Did::Copy(self.selected()),
            "x" | "X" if some && !f.password => {
                let s = self.selected();
                self.delete(a as u32, b as u32);
                Did::Cut(s)
            }
            "v" | "V" => Did::Paste,
            "z" | "Z" | "y" | "Y" => {
                let redo = matches!(key, "y" | "Y") || mods.shift;
                let (from, onto) = if redo { (&mut self.future, &mut self.past) } else { (&mut self.past, &mut self.future) };
                let Some((text, caret)) = from.pop() else { return Did::Moved };
                onto.push((std::mem::replace(&mut self.text, text), self.caret));
                (self.caret, self.anchor, self.typing) = (caret, caret, false);
                Did::Changed
            }
            _ => {
                let _ = h;
                Did::Nothing
            }
        }
    }

    /// Puts the caret at a point of the border box.
    pub fn point(&mut self, gfx: &Gfx, f: &Field, css: &Style, (w, h): (f32, f32), at: Point, scroll: f32, extend: bool) {
        let Some(p) = self.para(gfx, f, css, w) else { return };
        let r = inner(css, w, h);
        let up = if f.multiline { r.y - scroll } else { Self::top(gfx, css, r, &p) };
        self.caret = p.hit(at.x - r.x + self.slide - self.shift(&p, css, r.w), (at.y - up).clamp(0.0, (p.height - 0.5).max(0.0)));
        if !extend {
            self.anchor = self.caret;
        }
        (self.typing, self.column) = (false, None);
    }
    pub fn pick_word(&mut self) {
        let i = self.caret as usize;
        let same = |a: u16, b: u16| word(a) == word(b);
        let Some(&here) = self.text.get(i).or(self.text.last()) else { return };
        let from = self.text[..i].iter().rposition(|u| !same(*u, here)).map_or(0, |p| p + 1);
        let to = self.text[i..].iter().position(|u| !same(*u, here)).map_or(self.text.len(), |p| i + p);
        (self.anchor, self.caret) = (from as u32, to as u32);
    }

    /// Text shorter than its box, set to the right or in the middle.
    fn shift(&self, p: &Paragraph, css: &Style, width: f32) -> f32 {
        let _ = (p, css, width);
        0.0
    }

    fn shown(&self, f: &Field) -> Vec<u16> {
        let mut t = self.text.clone();
        if !self.composing.is_empty() {
            let at = self.caret as usize;
            t.splice(at..at, self.composing.iter().copied());
        }
        if f.password {
            vec![0x2022; t.len()]
        } else {
            t
        }
    }

    pub fn para(&self, gfx: &Gfx, f: &Field, css: &Style, w: f32) -> Option<Rc<Paragraph>> {
        let text = self.shown(f);
        let width = Some(inner(css, w, 0.0).w).filter(|_| f.multiline || css.text.align != crate::css::Align::Left);
        if let Some(l) = &*self.laid.borrow() {
            if l.text == text && l.width == width && l.style.sets_like(&css.text) {
                return Some(l.para.clone());
            }
        }
        let mut style = (*css.text).clone();
        style.wrap = if f.multiline { crate::css::Wrap::PreWrap } else { crate::css::Wrap::Pre };
        style.break_word = true;
        let s = String::from_utf16_lossy(&text);
        let run = Run::new(&*s, &style);
        let para = Rc::new(gfx.paragraph(&[run], &style, ParaOptions { width, ..Default::default() }).ok()?);
        *self.laid.borrow_mut() = Some(Laid { text, style: css.text.clone(), width, para: para.clone() });
        Some(para)
    }
    pub fn height(&self, gfx: &Gfx, f: &Field, css: &Style, w: f32) -> f32 {
        self.para(gfx, f, css, w).map_or(0.0, |p| p.height)
    }

    /// Where the text of a one-line box begins: Chrome puts its letters in the middle whatever the
    /// line height, to half a pixel.
    fn top(gfx: &Gfx, css: &Style, r: Rect, p: &Paragraph) -> f32 {
        let (up, down) = gfx.letters(&css.text);
        r.y + (r.h - up - down) / 2.0 + up - p.baseline
    }

    /// Where the caret stands in the border box, before any scrolling. Slides a one-line box to show it.
    pub fn caret_box(&mut self, gfx: &Gfx, f: &Field, css: &Style, w: f32, h: f32) -> Rect {
        let r = inner(css, w, h);
        let Some(p) = self.para(gfx, f, css, w) else { return r };
        let (x, y) = p.caret(self.caret + self.composing.len() as u32);
        let line = p.height / p.lines.max(1) as f32;
        if !f.multiline {
            let most = (p.width + 1.0 - r.w).max(0.0);
            self.slide = self.slide.clamp((x + 1.0 - r.w).max(0.0), x.max(0.0)).min(most);
            return rect(r.x + x - self.slide, Self::top(gfx, css, r, &p), 1.0, line);
        }
        rect(r.x + x, r.y + y, 1.0, line)
    }

    /// Draws the text, and the caret and selection when it has the keyboard.
    pub fn draw(&self, c: &mut Canvas, f: &Field, css: &Style, to: Rect, scroll: f32, focus: Option<f64>) {
        let gfx = c.gfx();
        let r = inner(css, to.w, to.h).offset(to.x, to.y);
        if r.is_empty() {
            return;
        }
        let empty = self.text.is_empty() && self.composing.is_empty();
        let Some(p) = self.para(gfx, f, css, to.w) else { return };
        let y = if f.multiline { r.y - scroll } else { Self::top(gfx, css, r, &p) };
        // Letters may lean out of the box sideways as far as the padding goes, never above or below.
        let clip = if f.multiline { rect(to.x, to.y, to.w, to.h) } else { rect(r.x, to.y, r.w, to.h) };
        c.clip(&Shape::Rect(clip), |c| {
            if empty && !f.placeholder.is_empty() {
                let mut style = css.placeholder.as_deref().cloned().unwrap_or_else(|| Text { color: css.text.color.fade(0.5), ..(*css.text).clone() });
                style.wrap = if f.multiline { crate::css::Wrap::PreWrap } else { crate::css::Wrap::Pre };
                let run = Run::new(&*f.placeholder, &style);
                let width = Some(r.w).filter(|_| f.multiline || style.align != crate::css::Align::Left);
                if let Ok(p) = gfx.paragraph(&[run], &style, ParaOptions { width, ..Default::default() }) {
                    // Unlike what is typed, it is set like any other line. In a size of its own it stands on the
                    // same baseline as the typing would.
                    let (tall, deep) = gfx.line(&css.text);
                    let y = if f.multiline { y } else { r.y + (r.h - tall) / 2.0 + deep - gfx.line(&style).1 };
                    c.text(&p, Point { x: r.x, y }, style.color);
                }
            }
            let x = r.x - self.slide;
            let (a, b) = self.range();
            if a != b && focus.is_some() {
                // As the original shows it on a dark field.
                for s in p.boxes(a as u32, b as u32) {
                    c.fill(&Shape::Rect(s.offset(x, y)), Color::hex(0x0041c5).alpha(0.8));
                }
            }
            c.text(&p, Point { x, y }, css.text.color);
            if !self.composing.is_empty() {
                for s in p.boxes(self.caret, self.caret + self.composing.len() as u32) {
                    c.fill(&Shape::Rect(rect(x + s.x, y + s.bottom() - 2.0, s.w, 1.0)), css.text.color);
                }
            }
            let on = focus.is_some_and(|now| (now - self.since) % 1.0 < 0.5);
            if on && a == b {
                let (cx, cy) = p.caret(self.caret + self.composing.len() as u32);
                let line = p.height / p.lines.max(1) as f32;
                let tall = (css.text.size * 1.3).round().min(line);
                c.fill(&Shape::Rect(rect((x + cx).round(), y + cy + ((line - tall) / 2.0).floor(), 1.0, tall)), css.caret.unwrap_or(css.text.color));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Box_(Edit, Field, Style, Rc<Gfx>);
    impl Box_ {
        fn new(text: &str, multiline: bool) -> Box_ {
            let mut e = Edit::default();
            e.follow(text);
            Box_(e, Field { multiline, ..Default::default() }, Style::initial(Rc::new(Text::default())), Gfx::new().unwrap())
        }
        fn press(&mut self, keys: &str) -> Did {
            let mut last = Did::Nothing;
            for k in keys.split(' ') {
                let mut mods = Mods::default();
                let mut k = k;
                while let Some((m, rest)) = k.split_once('+') {
                    match m {
                        "ctrl" => mods.ctrl = true,
                        _ => mods.shift = true,
                    }
                    k = rest;
                }
                last = self.0.key(&self.3, &self.1, &self.2, 200.0, 20.0, k, mods);
            }
            last
        }
    }

    /// (size, line height, height) of an input, and the first row under its letters in Chrome.
    #[test]
    fn letters_stand_where_they_do_in_chrome() {
        for (size, times, h, row) in
            [(13.0, 1.5, 32.0, 21.0), (13.0, 1.5, 24.0, 17.0), (12.0, 1.5, 24.0, 16.0), (14.0, 1.5, 28.0, 19.0), (12.5, 1.5, 25.0, 17.0), (13.0, 1.4, 28.0, 19.0), (12.5, 1.5, 28.0, 19.0), (15.0, 1.5, 30.0, 21.0)]
        {
            let mut b = Box_::new("HHH", false);
            b.2.text = Rc::new(Text { size, leading: crate::css::style::Leading::Times(times), ..Text::default() });
            let p = b.0.para(&b.3, &b.1, &b.2, 50.0).unwrap();
            assert_eq!((Edit::top(&b.3, &b.2, rect(0.0, 0.0, 50.0, h), &p) + p.baseline).round(), row, "{size} {times} {h}");
        }
    }

    #[test]
    fn letters_words_and_selections_go() {
        let mut b = Box_::new("one two three", false);
        b.press("End ctrl+Backspace");
        assert_eq!(b.0.value(), "one two ");
        b.press("Home ctrl+ArrowRight Delete");
        assert_eq!(b.0.value(), "one wo ");
        b.press("Home shift+ArrowRight shift+ArrowRight");
        assert_eq!(b.press("ctrl+x"), Did::Cut("on".into()));
        assert_eq!(b.0.value(), "e wo ");
        b.press("ctrl+z ctrl+z");
        assert_eq!(b.0.value(), "one two ");
        b.press("ctrl+y");
        assert_eq!(b.0.value(), "one wo ");
    }

    #[test]
    fn a_letter_of_two_units_is_one_step() {
        let mut b = Box_::new("a😀", false);
        b.press("End Backspace");
        assert_eq!(b.0.value(), "a");
    }

    #[test]
    fn lengths_and_line_breaks_are_kept_in_bounds() {
        let mut b = Box_::new("ab", false);
        b.1.max = Some(4);
        b.press("End");
        assert!(b.0.insert("c\nde", &b.1));
        assert_eq!(b.0.value(), "abcd");
        assert!(!b.0.insert("x", &b.1));
    }

    #[test]
    fn up_and_down_keep_their_column() {
        let mut b = Box_::new("long line\na\nlong line", true);
        b.press("ctrl+Home ArrowRight ArrowRight ArrowRight ArrowDown ArrowDown");
        b.0.insert("|", &b.1);
        assert_eq!(b.0.value(), "long line\na\nlon|g line");
    }
}
