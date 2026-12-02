use serde::{Deserialize, Serialize};

pub type TabId = u64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabMeta {
    pub id: TabId,
    pub url: String,
    pub title: String,
    pub loading: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub muted: bool,
}

/// Ordered tab metadata. The app owns one webview per id; this is the single
/// source of truth for tab order, titles and the active tab.
#[derive(Debug)]
pub struct Tabs {
    tabs: Vec<TabMeta>,
    active: Option<TabId>,
    next_id: TabId,
}

impl Default for Tabs {
    fn default() -> Self {
        Self::new()
    }
}

impl Tabs {
    pub fn new() -> Self {
        Self {
            tabs: Vec::new(),
            active: None,
            next_id: 1,
        }
    }

    pub fn add(&mut self, url: impl Into<String>, title: impl Into<String>) -> TabId {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        self.tabs.push(TabMeta {
            id,
            url: url.into(),
            title: title.into(),
            loading: false,
            can_go_back: false,
            can_go_forward: false,
            muted: false,
        });
        self.active = Some(id);
        id
    }

    /// Close a tab. Returns false when the id is unknown.
    pub fn close(&mut self, id: TabId) -> bool {
        let Some(index) = self.tabs.iter().position(|tab| tab.id == id) else {
            return false;
        };
        let was_active = self.active == Some(id);
        self.tabs.remove(index);
        if was_active {
            self.active = self
                .tabs
                .get(index)
                .or_else(|| self.tabs.last())
                .map(|tab| tab.id);
        }
        true
    }

    pub fn activate(&mut self, id: TabId) -> bool {
        if self.tabs.iter().any(|tab| tab.id == id) {
            self.active = Some(id);
            true
        } else {
            false
        }
    }

    pub fn active(&self) -> Option<TabId> {
        self.active
    }

    pub fn active_tab(&self) -> Option<&TabMeta> {
        self.active.and_then(|id| self.get(id))
    }

    pub fn get(&self, id: TabId) -> Option<&TabMeta> {
        self.tabs.iter().find(|tab| tab.id == id)
    }

    pub fn get_mut(&mut self, id: TabId) -> Option<&mut TabMeta> {
        self.tabs.iter_mut().find(|tab| tab.id == id)
    }

    pub fn iter(&self) -> impl Iterator<Item = &TabMeta> {
        self.tabs.iter()
    }

    pub fn len(&self) -> usize {
        self.tabs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tabs.is_empty()
    }

    pub fn session(&self) -> Session {
        Session {
            tabs: self
                .tabs
                .iter()
                .map(|tab| SessionTab {
                    id: tab.id,
                    url: tab.url.clone(),
                    title: tab.title.clone(),
                    muted: tab.muted,
                })
                .collect(),
            active: self.active,
        }
    }

    /// Rebuild from persisted metadata. Duplicate ids and ids below 1 are
    /// dropped; an unknown active id falls back to the first tab.
    pub fn restore(session: Session) -> Self {
        let mut tabs = Self::new();
        let mut max_id = 0;

        for tab in session.tabs {
            if tab.id == 0 || tabs.tabs.iter().any(|existing| existing.id == tab.id) {
                continue;
            }
            max_id = max_id.max(tab.id);
            tabs.tabs.push(TabMeta {
                id: tab.id,
                url: tab.url,
                title: tab.title,
                loading: false,
                can_go_back: false,
                can_go_forward: false,
                muted: tab.muted,
            });
        }

        tabs.next_id = max_id.saturating_add(1).max(1);
        tabs.active = session
            .active
            .filter(|id| tabs.tabs.iter().any(|tab| tab.id == *id))
            .or_else(|| tabs.tabs.first().map(|tab| tab.id));
        tabs
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Session {
    pub tabs: Vec<SessionTab>,
    pub active: Option<TabId>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SessionTab {
    pub id: TabId,
    pub url: String,
    pub title: String,
    #[serde(default)]
    pub muted: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_activates_new_tab_and_increments_id() {
        let mut tabs = Tabs::new();
        let first = tabs.add("https://a.example/", "A");
        let second = tabs.add("", "New Tab");
        assert_eq!((first, second), (1, 2));
        assert_eq!(tabs.active(), Some(second));
        assert_eq!(tabs.len(), 2);
    }

    #[test]
    fn closing_active_tab_selects_the_right_neighbour() {
        let mut tabs = Tabs::new();
        let first = tabs.add("https://a.example/", "A");
        let second = tabs.add("https://b.example/", "B");
        let third = tabs.add("https://c.example/", "C");
        tabs.activate(second);

        assert!(tabs.close(second));
        assert_eq!(tabs.active(), Some(third));

        assert!(tabs.close(third));
        assert_eq!(tabs.active(), Some(first));
    }

    #[test]
    fn closing_background_tab_keeps_active() {
        let mut tabs = Tabs::new();
        let first = tabs.add("https://a.example/", "A");
        let second = tabs.add("https://b.example/", "B");
        tabs.activate(first);

        assert!(tabs.close(second));
        assert_eq!(tabs.active(), Some(first));
    }

    #[test]
    fn close_last_tab_leaves_no_active_tab() {
        let mut tabs = Tabs::new();
        let id = tabs.add("https://a.example/", "A");
        assert!(tabs.close(id));
        assert!(tabs.is_empty());
        assert_eq!(tabs.active(), None);
    }

    #[test]
    fn restore_keeps_order_and_valid_active() {
        let session = Session {
            tabs: vec![
                SessionTab {
                    id: 4,
                    url: "https://a.example/".into(),
                    title: "A".into(),
                    muted: false,
                },
                SessionTab {
                    id: 7,
                    url: "https://b.example/".into(),
                    title: "B".into(),
                    muted: false,
                },
            ],
            active: Some(4),
        };
        let mut tabs = Tabs::restore(session);
        assert_eq!(tabs.len(), 2);
        assert_eq!(tabs.active(), Some(4));
        assert_eq!(tabs.add("", "New"), 8);
    }

    #[test]
    fn restore_drops_duplicate_and_zero_ids() {
        let session = Session {
            tabs: vec![
                SessionTab {
                    id: 0,
                    url: "https://zero.example/".into(),
                    title: String::new(),
                    muted: false,
                },
                SessionTab {
                    id: 2,
                    url: "https://a.example/".into(),
                    title: "A".into(),
                    muted: false,
                },
                SessionTab {
                    id: 2,
                    url: "https://dup.example/".into(),
                    title: "Dup".into(),
                    muted: false,
                },
            ],
            active: Some(99),
        };
        let tabs = Tabs::restore(session);
        assert_eq!(tabs.len(), 1);
        assert_eq!(tabs.active(), Some(2));
    }

    #[test]
    fn session_round_trips_through_json() {
        let mut tabs = Tabs::new();
        tabs.add("https://a.example/", "A");
        let json = serde_json::to_string(&tabs.session());
        assert!(json.is_ok());
        let parsed = serde_json::from_str::<Session>(&json.unwrap_or_default());
        assert!(parsed.is_ok());
        let restored = Tabs::restore(parsed.unwrap_or_default());
        assert_eq!(restored.len(), 1);
    }
}
