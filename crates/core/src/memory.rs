//! Tab sleeping policy. The app owns webviews; this module only decides which
//! live tabs should release theirs.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use crate::tab::TabId;

/// Never drop below this many live tabs, even when the cap says otherwise.
pub const MIN_LIVE_TABS: usize = 2;

#[derive(Debug, Clone, Copy)]
pub struct LiveTab {
    pub id: TabId,
    pub last_active: Instant,
}

/// Tabs to put to sleep now: every background tab idle for `idle_after` and,
/// if the live count is still above `max_live`, the least recently used
/// background tabs until it fits. The active tab is never returned.
pub fn tabs_to_sleep(
    live: &[LiveTab],
    active: Option<TabId>,
    max_live: usize,
    idle_after: Duration,
    now: Instant,
) -> Vec<TabId> {
    let max_live = max_live.max(MIN_LIVE_TABS);
    let mut sleeping = HashSet::new();

    if !idle_after.is_zero() {
        for tab in live {
            if Some(tab.id) != active
                && now.saturating_duration_since(tab.last_active) >= idle_after
            {
                sleeping.insert(tab.id);
            }
        }
    }

    let mut candidates: Vec<&LiveTab> = live.iter().filter(|tab| Some(tab.id) != active).collect();
    candidates.sort_by_key(|tab| tab.last_active);

    for tab in candidates {
        if live.len() - sleeping.len() <= max_live {
            break;
        }
        sleeping.insert(tab.id);
    }

    sleeping.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tab(id: TabId, age: u64, now: Instant) -> LiveTab {
        LiveTab {
            id,
            last_active: now - Duration::from_secs(age),
        }
    }

    #[test]
    fn idle_background_tabs_sleep() {
        let now = Instant::now();
        let live = [tab(1, 600, now), tab(2, 5, now), tab(3, 0, now)];
        let sleep = tabs_to_sleep(&live, Some(3), 10, Duration::from_secs(300), now);
        assert_eq!(sleep, vec![1]);
    }

    #[test]
    fn active_tab_never_sleeps() {
        let now = Instant::now();
        let live = [tab(1, 0, now), tab(2, 900, now)];
        let sleep = tabs_to_sleep(&live, Some(2), 10, Duration::from_secs(300), now);
        assert_eq!(sleep, vec![1]);
    }

    #[test]
    fn cap_sleeps_oldest_first() {
        let now = Instant::now();
        let live = [
            tab(1, 90, now),
            tab(2, 60, now),
            tab(3, 30, now),
            tab(4, 10, now),
        ];
        let sleep = tabs_to_sleep(&live, Some(4), 2, Duration::ZERO, now);
        assert_eq!(sleep.len(), 2);
        assert!(sleep.contains(&1) && sleep.contains(&2));
    }

    #[test]
    fn cap_has_a_floor() {
        let now = Instant::now();
        let live = [tab(1, 90, now), tab(2, 60, now), tab(3, 30, now)];
        let sleep = tabs_to_sleep(&live, Some(3), 0, Duration::ZERO, now);
        assert_eq!(sleep.len(), 1);
    }

    #[test]
    fn zero_idle_after_disables_idle_sleep() {
        let now = Instant::now();
        let live = [tab(1, 10_000, now), tab(2, 0, now)];
        let sleep = tabs_to_sleep(&live, Some(2), 10, Duration::ZERO, now);
        assert!(sleep.is_empty());
    }
}
