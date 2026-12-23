//! Pictures that arrive as text.
use blobi_ui::gfx::Image;
use blobi_ui::ui::Cx;
use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

/// The most pictures kept once nobody shows them.
const KEEP: usize = 48;

/// `<img src={url}>` for a data URL: decoded once and shared by everyone who shows it. None when
/// it is not a picture.
pub fn picture(cx: &Cx, url: &str) -> Option<Rc<Image>> {
    type Shelf = Rc<RefCell<Vec<(u64, usize, Option<Rc<Image>>)>>>;
    let shelf: Shelf = cx.store("pictures", Shelf::default).get();
    let mut h = DefaultHasher::new();
    url.hash(&mut h);
    let key = (h.finish(), url.len());
    let mut shelf = shelf.borrow_mut();
    // The latest used are at the end.
    if let Some(i) = shelf.iter().position(|p| (p.0, p.1) == key) {
        let p = shelf.remove(i);
        shelf.push(p.clone());
        return p.2;
    }
    let made = Image::from_data_url(url);
    shelf.push((key.0, key.1, made.clone()));
    let extra = shelf.len().saturating_sub(KEEP);
    let mut n = 0;
    shelf.retain(|p| {
        let idle = p.2.as_ref().is_none_or(|i| Rc::strong_count(i) == 1);
        let drop = n < extra && idle;
        n += drop as usize;
        !drop
    });
    made
}
