//! Boxes to pixels. Taffy does flex, grid and block; this adds what a browser puts between them:
//! text and inline elements gathered into paragraphs, and lines that mix text with small boxes.
use crate::css::style::{resolve_calc, Style as Css, Text};
use crate::css::Wrap;
use crate::geom::{rect, Rect};
use crate::gfx::{Gfx, ParaOptions, Paragraph, Run};
use std::borrow::Cow;
use std::cell::Cell;
use std::rc::Rc;
use taffy::prelude::*;
use taffy::{
    compute_block_layout, compute_cached_layout, compute_flexbox_layout, compute_grid_layout, compute_hidden_layout, compute_leaf_layout, compute_oof_layout, compute_root_layout, BlockContext, Cache, CacheTree,
    DetailedGridInfo, DetailedLayoutInfo, LayoutBlockContainer, LayoutContainingBlock, LayoutFlexboxContainer, LayoutGridContainer, LayoutInput, LayoutOutput, LayoutPartialTree, RunMode, Style, TraversePartialTree,
};

/// A stretch of a paragraph and the element it came from.
#[derive(Clone)]
pub(crate) struct Piece {
    pub text: Rc<str>,
    pub style: Rc<Text>,
    pub underline: bool,
    pub strike: bool,
    pub room: (f32, f32),
    pub drop: f32,
    /// The innermost element holding it.
    pub from: usize,
}

/// Text of one element, laid out as a block.
pub(crate) struct Para {
    pub pieces: Vec<Piece>,
    pub base: Rc<Text>,
    pub ellipsis: bool,
    pub clamp: Option<u16>,
    /// A small box follows on the same line.
    pub goes_on: bool,
    /// Its own for as long as the same letters land in the same places.
    serial: u64,
    natural: Option<Rc<Paragraph>>,
    fitted: Option<(f32, Rc<Paragraph>)>,
    /// Within its element's border box.
    pub rect: Rect,
    /// Elements in it that have a look of their own, such as a word on a grey ground: whose, and
    /// the box on each line it runs over, within the paragraph.
    pub chips: Vec<(usize, Vec<Rect>)>,
}

impl Para {
    pub fn new(pieces: Vec<Piece>, css: &Css) -> Para {
        thread_local! {
            static LAST: Cell<u64> = const { Cell::new(0) };
        }
        let serial = LAST.get() + 1;
        LAST.set(serial);
        Para { serial, pieces, base: css.text.clone(), ellipsis: css.ellipsis, clamp: css.line_clamp, goes_on: false, natural: None, fitted: None, rect: Rect::default(), chips: Vec::new() }
    }
    /// Whether the same letters land in the same places. Colours are put on when painting.
    pub fn same(&self, o: &Para) -> bool {
        self.ellipsis == o.ellipsis
            && self.clamp == o.clamp
            && self.goes_on == o.goes_on
            && self.base.sets_like(&o.base)
            && self.pieces.len() == o.pieces.len()
            && self
                .pieces
                .iter()
                .zip(&o.pieces)
                .all(|(a, b)| (a.underline, a.strike, a.room, a.drop) == (b.underline, b.strike, b.room, b.drop) && (Rc::ptr_eq(&a.text, &b.text) || a.text == b.text) && a.style.sets_like(&b.style))
    }
    /// The text as the last layout left it.
    pub fn shown(&self) -> Option<Rc<Paragraph>> {
        match &self.fitted {
            Some((w, p)) if (w - self.rect.w).abs() < 0.005 => Some(p.clone()),
            _ => self.natural.clone(),
        }
    }
    /// Whether an ellipsis may stand for some of it.
    pub fn cut(&self) -> bool {
        (self.ellipsis || self.clamp.is_some()) && self.natural.as_ref().is_some_and(|n| n.width > self.rect.w + 0.5)
    }
    /// Boxes of a stretch of its text, within the paragraph.
    pub fn spans(&mut self, gfx: &Gfx, width: f32, from: u32, to: u32) -> Vec<Rect> {
        self.at(gfx, width).map_or(Vec::new(), |p| p.letter_boxes(from, to))
    }

    fn make(&self, gfx: &Gfx, width: Option<f32>) -> Option<Rc<Paragraph>> {
        let runs: Vec<Run> = self.pieces.iter().map(|p| Run { text: Cow::Borrowed(&*p.text), style: &p.style, underline: p.underline, strike: p.strike, room: p.room, drop: p.drop }).collect();
        let cut = width.is_some();
        gfx.paragraph(&runs, &self.base, ParaOptions { width, ellipsis: self.ellipsis && cut, clamp: self.clamp.filter(|_| cut), goes_on: self.goes_on }).ok().map(Rc::new)
    }
    fn natural(&mut self, gfx: &Gfx) -> Option<Rc<Paragraph>> {
        if self.natural.is_none() {
            self.natural = self.make(gfx, None);
        }
        self.natural.clone()
    }
    /// Laid out for a box this wide.
    pub fn at(&mut self, gfx: &Gfx, width: f32) -> Option<Rc<Paragraph>> {
        let natural = self.natural(gfx)?;
        // Room enough, and nothing to line up on the right or in the middle: no need for another.
        if natural.width <= width + 0.02 && self.base.align == crate::css::Align::Left {
            return Some(natural);
        }
        if let Some((w, p)) = &self.fitted {
            if (w - width).abs() < 0.005 {
                return Some(p.clone());
            }
        }
        let p = self.make(gfx, Some(width.max(natural.width.min(width + 0.02))))?;
        self.fitted = Some((width, p.clone()));
        Some(p)
    }

    fn measure(&mut self, gfx: &Gfx, known: Size<Option<f32>>, space: Size<AvailableSpace>) -> Size<f32> {
        let Some(natural) = self.natural(gfx) else { return Size::ZERO };
        // Text that may not wrap has one width, as in a browser: squeezed, its line would run out of
        // its box (a dock label's pill, say). Only `truncate` gives way, to show its ellipsis.
        let fixed = matches!(self.base.wrap, Wrap::NoWrap | Wrap::Pre) && !self.ellipsis;
        let width = known.width.unwrap_or_else(|| match space.width {
            AvailableSpace::Definite(_) if fixed => natural.width,
            // Never narrower than its longest word: that sticks out.
            AvailableSpace::Definite(w) if w < natural.width => natural.width.min(w.max(natural.min_width())),
            AvailableSpace::Definite(_) => natural.width,
            AvailableSpace::MaxContent => natural.width,
            // Text that may not wrap cannot be made any narrower.
            AvailableSpace::MinContent if matches!(self.base.wrap, Wrap::NoWrap | Wrap::Pre) => natural.width,
            AvailableSpace::MinContent => natural.min_width().min(natural.width),
        });
        let height = self.at(gfx, width).map_or(natural.height, |p| p.height);
        Size { width, height }
    }
    fn baseline(&mut self, gfx: &Gfx) -> f32 {
        self.natural(gfx).map_or(0.0, |p| p.baseline)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum What {
    /// An element, by instance.
    Element(usize),
    /// Text: whose, and which of its paragraphs.
    Para(usize, usize),
    /// A line holding text and small boxes together.
    Line,
    /// What gives a line its least height; how far down its baseline is.
    Strut(f32),
}

pub(crate) struct Slot {
    pub what: What,
    pub style: Style,
    pub kids: Vec<NodeId>,
    hoisted: Vec<NodeId>,
    cache: Cache,
    pub out: Layout,
    grid: DetailedLayoutInfo,
    /// The border box in the root's coordinates, before any scrolling or transform.
    pub at: Rect,
    /// A leaf that sizes itself: width over height, and the size it would like.
    pub wants: Option<Size<f32>>,
    /// Which text it holds; 0 for none.
    serial: u64,
    /// Nothing about it or in it is new since the last layout.
    kept: bool,
}

/// One layout. Its boxes stay until the next one, which works out only what differs from it.
pub(crate) struct Arena<'a> {
    pub gfx: &'a Gfx,
    pub slots: Vec<Slot>,
    pub paras: Vec<Para>,
    /// The slots of the layout before.
    last: Vec<Slot>,
    /// How many slots have been compared with those.
    compared: usize,
}

pub(crate) type Ids<'a> = std::iter::Copied<std::slice::Iter<'a, NodeId>>;

fn ix(id: NodeId) -> usize {
    usize::from(id)
}

impl<'a> Arena<'a> {
    pub fn new(gfx: &'a Gfx, last: Vec<Slot>) -> Arena<'a> {
        Arena { gfx, slots: Vec::with_capacity(last.len().max(256)), paras: Vec::new(), last, compared: 0 }
    }

    /// Hands what the last layout found out to every slot that is the same now, with all in it. Boxes
    /// are named by their number, so only one with the same number will do. What is in a box comes
    /// before it, so one pass is enough.
    fn recall(&mut self) {
        for i in self.compared..self.slots.len() {
            let (before, rest) = self.slots.split_at_mut(i);
            let new = &mut rest[0];
            if let What::Para(_, p) = new.what {
                new.serial = self.paras[p].serial;
            }
            let Some(old) = self.last.get_mut(i) else { continue };
            let what = match (new.what, old.what) {
                (What::Para(a, _), What::Para(b, _)) => a == b,
                (a, b) => a == b,
            };
            if what && new.serial == old.serial && new.kids == old.kids && new.kids.iter().all(|k| before[ix(*k)].kept) && new.wants == old.wants && new.style == old.style {
                new.kept = true;
                new.hoisted = std::mem::take(&mut old.hoisted);
                new.cache = std::mem::take(&mut old.cache);
                new.grid = std::mem::replace(&mut old.grid, DetailedLayoutInfo::None);
                new.out = old.out;
            }
        }
        self.compared = self.slots.len();
    }

    /// The same layout from nothing must put everything in the same place.
    #[cfg(test)]
    fn check(&mut self, root: NodeId, width: f32, height: f32) {
        let fresh = self
            .slots
            .iter()
            .map(|s| Slot {
                what: s.what,
                style: s.style.clone(),
                kids: s.kids.clone(),
                hoisted: vec![],
                cache: Cache::new(),
                out: Layout::new(),
                grid: DetailedLayoutInfo::None,
                at: Rect::default(),
                wants: s.wants,
                serial: s.serial,
                kept: false,
            })
            .collect();
        let kept = std::mem::replace(&mut self.slots, fresh);
        compute_root_layout(self, root, Size { width: AvailableSpace::Definite(width), height: AvailableSpace::Definite(height) });
        self.place(root, 0.0, 0.0);
        let fresh = std::mem::replace(&mut self.slots, kept);
        self.same_in(root, &fresh);
    }
    #[cfg(test)]
    fn same_in(&self, id: NodeId, fresh: &[Slot]) {
        let (a, b) = (&self.slots[ix(id)], &fresh[ix(id)]);
        assert_eq!((a.at, a.out.scrollable_overflow_rect), (b.at, b.out.scrollable_overflow_rect), "a box kept from the last layout");
        a.kids.iter().for_each(|k| self.same_in(*k, fresh));
    }

    /// How far down and to the right a box scrolls. Its padding comes after the boxes in it, but what
    /// sticks out of those reaches into it, where the layout adds the padding to that as well.
    pub fn reach(&self, s: &Slot) -> (f32, f32) {
        let (pad, over) = (s.out.padding, s.out.scrollable_overflow_rect);
        let (left, top) = (s.at.x + s.out.border.left, s.at.y + s.out.border.top);
        let (mut own, mut deep) = ((0.0f32, 0.0f32), (0.0f32, 0.0f32));
        for k in s.kids.iter().map(|k| &self.slots[usize::from(*k)]).filter(|k| k.style.position != Position::Absolute) {
            let (x, y) = (k.at.x - left, k.at.y - top);
            own = (own.0.max(x + k.at.w + k.out.margin.right), own.1.max(y + k.at.h + k.out.margin.bottom));
            let (o, within) = (k.style.overflow, k.out.scrollable_overflow_rect);
            deep.0 = deep.0.max(x + if o.x == taffy::Overflow::Visible { k.at.w.max(within.right) } else { k.at.w });
            deep.1 = deep.1.max(y + if o.y == taffy::Overflow::Visible { k.at.h.max(within.bottom) } else { k.at.h });
        }
        let end = |over: f32, pad: f32, own: f32, deep: f32| if (over - deep - pad).abs() < 0.1 { deep.max(own + pad).min(over) } else { over };
        (end(over.right, pad.right, own.0, deep.0), end(over.bottom, pad.bottom, own.1, deep.1))
    }

    pub fn add(&mut self, what: What, style: Style, kids: Vec<NodeId>) -> NodeId {
        self.slots.push(Slot { what, style, kids, hoisted: Vec::new(), cache: Cache::new(), out: Layout::new(), grid: DetailedLayoutInfo::None, at: Rect::default(), wants: None, serial: 0, kept: false });
        NodeId::from(self.slots.len() - 1)
    }

    pub fn strut(&mut self, text: &Text) -> NodeId {
        let line = self.gfx.line(text);
        let style = Style { size: Size { width: Dimension::length(0.0), height: Dimension::length(line.0) }, flex_shrink: 0.0, ..Default::default() };
        self.add(What::Strut(line.1), style, Vec::new())
    }

    pub fn run(&mut self, root: NodeId, width: f32, height: f32) {
        self.recall();
        compute_root_layout(self, root, Size { width: AvailableSpace::Definite(width), height: AvailableSpace::Definite(height) });
        self.place(root, 0.0, 0.0);
        #[cfg(test)]
        self.check(root, width, height);
    }

    fn place(&mut self, id: NodeId, x: f32, y: f32) {
        let s = &mut self.slots[ix(id)];
        let (x, y) = (x + s.out.location.x, y + s.out.location.y);
        s.at = rect(x, y, s.out.size.width, s.out.size.height);
        for i in 0..self.slots[ix(id)].kids.len() {
            let kid = self.slots[ix(id)].kids[i];
            if !self.slots[ix(kid)].style.position.is_out_of_flow() {
                self.place(kid, x, y);
            }
        }
        for i in 0..self.slots[ix(id)].hoisted.len() {
            let kid = self.slots[ix(id)].hoisted[i];
            self.place(kid, x, y);
        }
    }

    fn child(&mut self, id: NodeId, inputs: LayoutInput, block: Option<&mut BlockContext<'_>>) -> LayoutOutput {
        if inputs.run_mode == RunMode::PerformHiddenLayout {
            return compute_hidden_layout(self, id);
        }
        compute_cached_layout(self, id, inputs, |tree, id, inputs| {
            let slot = &tree.slots[ix(id)];
            let mut out = match (slot.style.display, slot.kids.is_empty()) {
                (Display::None, _) => compute_hidden_layout(tree, id),
                (_, true) => tree.leaf(id, inputs),
                (Display::Block, _) => compute_block_layout(tree, id, inputs, block),
                (Display::Flex, _) => compute_flexbox_layout(tree, id, inputs),
                (Display::Grid, _) => compute_grid_layout(tree, id, inputs),
                _ => compute_block_layout(tree, id, inputs, None),
            };
            if inputs.run_mode == RunMode::PerformLayout {
                compute_oof_layout(tree, id, &mut out);
            }
            out
        })
    }

    fn leaf(&mut self, id: NodeId, inputs: LayoutInput) -> LayoutOutput {
        let Arena { gfx, slots, paras, .. } = self;
        let slot = &slots[ix(id)];
        match slot.what {
            What::Para(_, p) => {
                let mut out = compute_leaf_layout(inputs, &&slot.style, resolve_calc, |known, space| paras[p].measure(gfx, known, space));
                out.baselines.first = Some(paras[p].baseline(gfx));
                out
            }
            What::Strut(base) => {
                let mut out = compute_leaf_layout(inputs, &&slot.style, resolve_calc, |_, _| Size::ZERO);
                out.baselines.first = Some(base);
                out
            }
            _ => {
                let mut out = compute_leaf_layout(inputs, &&slot.style, resolve_calc, |known, _| {
                    let want = slot.wants.unwrap_or(Size::ZERO);
                    Size { width: known.width.unwrap_or(want.width), height: known.height.unwrap_or(want.height) }
                });
                // A picture made smaller than it wants to be does not reach outside its box.
                out.scrollable_overflow_rect = taffy::Rect { left: 0.0, right: out.size.width, top: 0.0, bottom: out.size.height };
                out
            }
        }
    }
}

impl TraversePartialTree for Arena<'_> {
    type ChildIter<'a>
        = Ids<'a>
    where
        Self: 'a;
    fn child_ids(&self, id: NodeId) -> Ids<'_> {
        self.slots[ix(id)].kids.iter().copied()
    }
    fn child_count(&self, id: NodeId) -> usize {
        self.slots[ix(id)].kids.len()
    }
    fn get_child_id(&self, id: NodeId, i: usize) -> NodeId {
        self.slots[ix(id)].kids[i]
    }
}

impl LayoutPartialTree for Arena<'_> {
    type CoreContainerStyle<'a>
        = &'a Style
    where
        Self: 'a;
    type CustomIdent = String;
    fn get_core_container_style(&self, id: NodeId) -> &Style {
        &self.slots[ix(id)].style
    }
    fn resolve_calc_value(&self, val: *const (), basis: f32) -> f32 {
        resolve_calc(val, basis)
    }
    fn set_unrounded_layout(&mut self, id: NodeId, layout: &Layout) {
        self.slots[ix(id)].out = *layout;
    }
    fn compute_child_layout(&mut self, id: NodeId, inputs: LayoutInput) -> LayoutOutput {
        self.child(id, inputs, None)
    }
}

impl LayoutContainingBlock for Arena<'_> {
    type OofItemStyle<'a>
        = &'a Style
    where
        Self: 'a;
    fn get_oof_item_style(&self, id: NodeId) -> &Style {
        &self.slots[ix(id)].style
    }
    fn clear_hoisted_children(&mut self, id: NodeId) {
        self.slots[ix(id)].hoisted.clear();
    }
    fn add_hoisted_children(&mut self, id: NodeId, hoisted: &[NodeId]) {
        self.slots[ix(id)].hoisted.extend_from_slice(hoisted);
    }
    fn get_detailed_layout_info(&self, id: NodeId) -> &DetailedLayoutInfo {
        &self.slots[ix(id)].grid
    }
}

impl CacheTree for Arena<'_> {
    fn cache_get(&mut self, id: NodeId, input: &LayoutInput) -> Option<LayoutOutput> {
        self.slots[ix(id)].cache.get(input)
    }
    fn cache_store(&mut self, id: NodeId, input: &LayoutInput, out: LayoutOutput) {
        self.slots[ix(id)].cache.store(input, out)
    }
    fn cache_clear(&mut self, id: NodeId) {
        self.slots[ix(id)].cache.clear();
    }
}

impl LayoutBlockContainer for Arena<'_> {
    type BlockContainerStyle<'a>
        = &'a Style
    where
        Self: 'a;
    type BlockItemStyle<'a>
        = &'a Style
    where
        Self: 'a;
    fn get_block_container_style(&self, id: NodeId) -> &Style {
        &self.slots[ix(id)].style
    }
    fn get_block_child_style(&self, id: NodeId) -> &Style {
        &self.slots[ix(id)].style
    }
    fn compute_block_child_layout(&mut self, id: NodeId, inputs: LayoutInput, block: Option<&mut BlockContext<'_>>) -> LayoutOutput {
        self.child(id, inputs, block)
    }
}

impl LayoutFlexboxContainer for Arena<'_> {
    type FlexboxContainerStyle<'a>
        = &'a Style
    where
        Self: 'a;
    type FlexboxItemStyle<'a>
        = &'a Style
    where
        Self: 'a;
    fn get_flexbox_container_style(&self, id: NodeId) -> &Style {
        &self.slots[ix(id)].style
    }
    fn get_flexbox_child_style(&self, id: NodeId) -> &Style {
        &self.slots[ix(id)].style
    }
}

impl LayoutGridContainer for Arena<'_> {
    type GridContainerStyle<'a>
        = &'a Style
    where
        Self: 'a;
    type GridItemStyle<'a>
        = &'a Style
    where
        Self: 'a;
    fn get_grid_container_style(&self, id: NodeId) -> &Style {
        &self.slots[ix(id)].style
    }
    fn get_grid_child_style(&self, id: NodeId) -> &Style {
        &self.slots[ix(id)].style
    }
    fn set_detailed_grid_info(&mut self, id: NodeId, info: DetailedGridInfo) {
        self.slots[ix(id)].grid = DetailedLayoutInfo::Grid(Box::new(info));
    }
}
