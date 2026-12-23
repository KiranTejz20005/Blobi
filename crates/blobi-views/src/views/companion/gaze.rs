//! What the companions of a window look at: the pointer, or what a card shows them.
use blobi_ui::geom::Point;
use blobi_ui::ui::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Look {
    At(Point),
    /// Nothing in particular any more.
    Away,
}

type Ear = Rc<dyn Fn(Look)>;

/// While a card holds the gaze, the pointer does not have it.
#[derive(Default)]
struct Gaze {
    held: Cell<bool>,
    ears: RefCell<Vec<(u64, Ear)>>,
    next: Cell<u64>,
}

fn shared(cx: &Cx) -> Rc<Gaze> {
    cx.store("companions' gaze", Rc::<Gaze>::default).with(Rc::clone)
}

/// Hears where to look for as long as this part is on screen.
pub fn on_gaze(cx: &Cx, f: impl Fn(Look) + 'static) {
    let cx = &cx.scope("gaze");
    let gaze = shared(cx);
    let f: Ear = Rc::new(f);
    // Kept fresh, so it knows what the latest build knew.
    let latest = cx.state(|| f.clone());
    latest.quiet(|l| *l = f.clone());
    cx.effect((), {
        let gaze = gaze.clone();
        move || {
            let id = gaze.next.replace(gaze.next.get() + 1);
            gaze.ears.borrow_mut().push((
                id,
                Rc::new(move |to| {
                    let f = latest.with(Rc::clone);
                    f(to)
                }),
            ));
            move || gaze.ears.borrow_mut().retain(|e| e.0 != id)
        }
    });
    cx.on_pointer(move |at| {
        if !gaze.held.get() {
            f(at.map_or(Look::Away, Look::At));
        }
    });
}

/// Takes the companions' eyes from the pointer until it is let go.
#[derive(Clone)]
pub struct Hold(Rc<Gaze>);

impl Hold {
    pub fn take(cx: &Cx) -> Hold {
        Hold(shared(cx))
    }
    pub fn at(&self, p: Point) {
        self.0.held.set(true);
        self.tell(Look::At(p));
    }
    pub fn release(&self) {
        self.0.held.set(false);
        self.tell(Look::Away);
    }
    fn tell(&self, to: Look) {
        let ears: Vec<Ear> = self.0.ears.borrow().iter().map(|e| e.1.clone()).collect();
        ears.iter().for_each(|f| f(to));
    }
}
