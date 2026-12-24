//! When Blobi next looks for an update (after CatNotch's update scheduler, MIT).
//!
//! As often as chosen in Settings (hourly, daily, weekly or never), counted from the last check
//! that got an answer, which is kept, so a restart does not look again at once. A check that
//! failed is tried again sooner, after 5, 15, then 60 minutes, never later than the chosen gap.

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
const RETRY: [i64; 3] = [5 * MINUTE, 15 * MINUTE, 60 * MINUTE];
/// Not at launch, with everything else starting.
pub const FIRST_WAIT: i64 = MINUTE;

/// How often to look, from the setting. None: never on its own.
pub fn every(setting: &str) -> Option<i64> {
    match setting {
        "hourly" => Some(HOUR),
        "weekly" => Some(7 * 24 * HOUR),
        "never" => None,
        _ => Some(24 * HOUR),
    }
}

/// When the next check is due, in ms since the epoch. `last`: the last check that got an answer;
/// `failed`: when the latest check failed, and how many in a row, if it failed. None: never.
pub fn due(
    setting: &str,
    last: Option<i64>,
    failed: Option<(i64, usize)>,
    started: i64,
) -> Option<i64> {
    let gap = every(setting)?;
    let earliest = started + FIRST_WAIT;
    let at = match failed {
        Some((at, n)) if n > 0 => at + RETRY[(n - 1).min(RETRY.len() - 1)].min(gap),
        _ => last.map_or(earliest, |l| l + gap),
    };
    Some(at.max(earliest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_come_as_often_as_chosen() {
        let start = 1_000_000_000;
        assert_eq!(due("daily", None, None, start), Some(start + FIRST_WAIT));
        // Checked an hour before this start: a day after that, not at once.
        assert_eq!(
            due("daily", Some(start - HOUR), None, start),
            Some(start + 23 * HOUR)
        );
        assert_eq!(due("hourly", Some(start), None, start), Some(start + HOUR));
        assert_eq!(
            due("weekly", Some(start), None, start),
            Some(start + 7 * 24 * HOUR)
        );
        assert_eq!(due("never", Some(start), None, start), None);
        // Long overdue: shortly after starting, not before.
        assert_eq!(due("daily", Some(0), None, start), Some(start + FIRST_WAIT));
        assert_eq!(every("anything else"), Some(24 * HOUR));
    }

    #[test]
    fn a_failed_check_is_tried_again_sooner() {
        let start = 1_000_000_000;
        let failed = start + 2 * HOUR;
        assert_eq!(
            due("daily", Some(start), Some((failed, 1)), start),
            Some(failed + 5 * MINUTE)
        );
        assert_eq!(
            due("daily", Some(start), Some((failed, 2)), start),
            Some(failed + 15 * MINUTE)
        );
        assert_eq!(
            due("daily", Some(start), Some((failed, 9)), start),
            Some(failed + HOUR)
        );
        // Never later than the chosen gap.
        assert_eq!(
            due("hourly", None, Some((failed, 9)), start),
            Some(failed + HOUR)
        );
        // Failed before this start: shortly after starting.
        assert_eq!(
            due("daily", None, Some((0, 1)), start),
            Some(start + FIRST_WAIT)
        );
    }
}
