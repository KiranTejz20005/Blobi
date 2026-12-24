//! With a notch on several displays, a moment that wants the user's attention (a reminder coming
//! due, a focus session ending) opens on one of them, not on all at once: the display the pointer
//! is on, else the primary one (after CatNotch's multi-display coordinator, MIT).

/// A notch window: its label, its display's bounds (x, y, width, height) and whether that is the
/// primary display.
pub struct Spot<'a> {
    pub window: &'a str,
    pub bounds: (i32, i32, i32, i32),
    pub primary: bool,
}

/// The window that speaks up: the one on the pointer's display, else the primary display's, else
/// the first.
pub fn active<'a>(spots: &[Spot<'a>], cursor: Option<(i32, i32)>) -> Option<&'a str> {
    let under = cursor.and_then(|(x, y)| {
        spots.iter().find(|s| {
            let (sx, sy, w, h) = s.bounds;
            x >= sx && x < sx + w && y >= sy && y < sy + h
        })
    });
    under
        .or_else(|| spots.iter().find(|s| s.primary))
        .or(spots.first())
        .map(|s| s.window)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pointers_display_else_the_primary() {
        let spots = [
            Spot {
                window: "notch-1",
                bounds: (0, 0, 1920, 1080),
                primary: true,
            },
            Spot {
                window: "notch-2",
                bounds: (1920, 0, 2560, 1440),
                primary: false,
            },
        ];
        assert_eq!(active(&spots, Some((2000, 500))), Some("notch-2"));
        assert_eq!(active(&spots, Some((10, 10))), Some("notch-1"));
        // On a display with no notch, or the screen locked: the primary.
        assert_eq!(active(&spots, Some((-1000, 10))), Some("notch-1"));
        assert_eq!(active(&spots, None), Some("notch-1"));
        let no_primary = [Spot {
            window: "notch-3",
            bounds: (0, 0, 10, 10),
            primary: false,
        }];
        assert_eq!(active(&no_primary, None), Some("notch-3"));
        assert_eq!(active(&[], Some((0, 0))), None);
    }
}
