//! Drawing: Direct2D for shapes and effects, DirectWrite for text.
//!
//! `Gfx` holds what lasts as long as the process and needs no graphics device: factories, fonts,
//! measured text and path geometry. `Device` is the graphics device, made when something has to be
//! painted and dropped when everything is closed, because it is by far the largest thing in memory.
mod canvas;
mod device;
mod glyphs;
mod image;
mod path;
mod text;

pub use canvas::{Canvas, Matrix, Paint, Shape, Stroke};
pub use device::{Composer, Device, Driver, Driving, Mount, Offscreen, Target};
pub use image::{Image, Pixels};
pub use path::Path;
pub use text::{ParaOptions, Paragraph, Run};

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use windows::core::{Interface, Result};
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;

pub struct Gfx {
    pub(crate) d2d: ID2D1Factory1,
    pub(crate) dwrite: IDWriteFactory6,
    pub(crate) fonts: text::Fonts,
    paths: RefCell<HashMap<String, Rc<Path>>>,
    letters: RefCell<glyphs::Letters>,
    tables: RefCell<HashMap<u8, Rc<[u8; 256]>>>,
    /// Text on the move was drawn as a picture: one more frame is needed to draw it properly.
    pub(crate) unsettled: Cell<bool>,
    pub(crate) strokes: RefCell<Vec<(canvas::StrokeKey, ID2D1StrokeStyle)>>,
}

impl Gfx {
    pub fn new() -> Result<Rc<Gfx>> {
        // SAFETY: plain COM factory creation; the single-threaded factory stays on this thread because Gfx is not Send.
        let (d2d, dwrite) = unsafe {
            let d2d: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            (d2d, dwrite.cast::<IDWriteFactory6>()?)
        };
        let fonts = text::Fonts::load(&dwrite)?;
        Ok(Rc::new(Gfx { d2d, dwrite, fonts, paths: RefCell::default(), letters: RefCell::default(), tables: RefCell::default(), unsettled: Cell::new(false), strokes: RefCell::default() }))
    }

    /// An SVG path's `d`, parsed once.
    pub fn path(&self, d: &str) -> Rc<Path> {
        if let Some(p) = self.paths.borrow().get(d) {
            return p.clone();
        }
        let p = Rc::new(Path::parse(&self.d2d, d));
        let mut all = self.paths.borrow_mut();
        // Charts and waves make a new path every time they change; icons are few.
        if all.len() > 400 {
            all.clear();
        }
        all.insert(d.to_string(), p.clone());
        p
    }
}
