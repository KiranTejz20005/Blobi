//! Which cards Home shows and in what order (the middle of `pages/home.tsx`).
use crate::data::settings::MAX_CARDS;
use crate::kit::widgets::{dims_for, WidgetSizes};
use crate::kit::TILE_GAP;

/// A card by name and width. Names: `companion`, `media`, `time`, `tasks`, `stack`, `status`, a
/// widget's id, or `ai:` and a tool.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub key: String,
    pub width: f32,
}
/// One place in the row: a card, or two bars sharing it.
pub type Place = Vec<Card>;

/// The user's order laid over the default one; what they never placed goes last. Two bars of one
/// width share a card, since a bar is half a card tall, except while editing, when each can be
/// dragged by itself.
pub fn arrange(cards: &[Card], saved: &[String], sizes: Option<&WidgetSizes>, editing: bool) -> Vec<Place> {
    let mut cards = cards.to_vec();
    cards.sort_by_key(|c| saved.iter().position(|k| *k == c.key).unwrap_or(usize::MAX));
    let bar = |c: &Card| crate::kit::widgets::def(&c.key).is_some() && dims_for(&c.key, sizes).1 == 1;
    let mut out: Vec<Place> = Vec::new();
    for c in cards {
        match out.last_mut() {
            Some(p) if !editing && p.len() == 1 && bar(&p[0]) && bar(&c) && p[0].width == c.width => p.push(c),
            _ => out.push(vec![c]),
        }
    }
    out
}

/// The AI cards come last by default, and only as many as fit after the rest.
pub fn with_ai(cards: Vec<Card>, ai: Vec<Card>, saved: &[String], sizes: Option<&WidgetSizes>, editing: bool) -> Vec<Place> {
    let room = MAX_CARDS.saturating_sub(arrange(&cards, saved, sizes, editing).len());
    let all: Vec<Card> = cards.into_iter().chain(ai.into_iter().take(room)).collect();
    arrange(&all, saved, sizes, editing)
}

/// How wide the row is, without the notch's padding.
pub fn row_width(places: &[Place]) -> f32 {
    places.iter().map(|p| p[0].width).sum::<f32>() + (places.len() as f32 - 1.0) * TILE_GAP
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cards(list: &[(&str, f32)]) -> Vec<Card> {
        list.iter().map(|(k, w)| Card { key: k.to_string(), width: *w }).collect()
    }
    fn names(p: &[Place]) -> Vec<String> {
        p.iter().map(|p| p.iter().map(|c| c.key.as_str()).collect::<Vec<_>>().join("+")).collect()
    }

    #[test]
    fn bars_share_a_card_and_the_saved_order_wins() {
        let c = cards(&[("companion", 236.0), ("wind", 282.0), ("volume", 282.0), ("clock", 136.0)]);
        assert_eq!(names(&arrange(&c, &[], None, false)), ["companion", "wind+volume", "clock"]);
        assert_eq!(names(&arrange(&c, &[], None, true)), ["companion", "wind", "volume", "clock"]);
        assert_eq!(names(&arrange(&c, &["clock".into(), "volume".into()], None, false)), ["clock", "volume", "companion", "wind"]);
    }

    #[test]
    fn ai_cards_take_the_room_that_is_left() {
        let ai = cards(&[("ai:Claude", 168.0), ("ai:Codex", 168.0)]);
        let c = cards(&[("companion", 236.0), ("media", 328.0), ("tasks", 200.0)]);
        let row = with_ai(c, ai, &[], None, false);
        assert_eq!(names(&row), ["companion", "media", "tasks", "ai:Claude"]);
        assert_eq!(row_width(&row), 236.0 + 328.0 + 200.0 + 168.0 + 30.0);
    }
}
