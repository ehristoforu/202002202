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
    pub pinned: bool,
    pub private: bool,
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
        self.add_full(url, title, false, false)
    }

    pub fn add_full(
        &mut self,
        url: impl Into<String>,
        title: impl Into<String>,
        private: bool,
        pinned: bool,
    ) -> TabId {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        let tab = TabMeta {
            id,
            url: url.into(),
            title: title.into(),
            loading: false,
            can_go_back: false,
            can_go_forward: false,
            muted: false,
            pinned,
            private,
        };
        if pinned {
            let index = self.tabs.iter().take_while(|tab| tab.pinned).count();
            self.tabs.insert(index, tab);
        } else {
            self.tabs.push(tab);
        }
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

    /// Pin or unpin a tab, keeping pinned tabs first.
    pub fn set_pinned(&mut self, id: TabId, pinned: bool) -> bool {
        let Some(index) = self.tabs.iter().position(|tab| tab.id == id) else {
            return false;
        };
        let mut tab = self.tabs.remove(index);
        if tab.pinned == pinned {
            self.tabs.insert(index, tab);
            return true;
        }
        tab.pinned = pinned;
        let target = self.tabs.iter().take_while(|tab| tab.pinned).count();
        self.tabs.insert(target, tab);
        true
    }

    /// Move a tab to a zero-based position, keeping pinned tabs first.
    pub fn move_to(&mut self, id: TabId, index: usize) -> bool {
        let Some(from) = self.tabs.iter().position(|tab| tab.id == id) else {
            return false;
        };
        let tab = self.tabs.remove(from);
        let pinned = tab.pinned;
        let pinned_count = self.tabs.iter().take_while(|tab| tab.pinned).count();
        let target = if pinned {
            index.min(pinned_count)
        } else {
            index.max(pinned_count).min(self.tabs.len())
        };
        self.tabs.insert(target, tab);
        true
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

    pub fn ids(&self) -> Vec<TabId> {
        self.tabs.iter().map(|tab| tab.id).collect()
    }

    pub fn len(&self) -> usize {
        self.tabs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tabs.is_empty()
    }

    pub fn regular_len(&self) -> usize {
        self.tabs.iter().filter(|tab| !tab.private).count()
    }

    /// Session state never stores private tabs.
    pub fn session(&self) -> Session {
        let active = self
            .active
            .filter(|id| self.get(*id).is_some_and(|tab| !tab.private));
        Session {
            tabs: self
                .tabs
                .iter()
                .filter(|tab| !tab.private)
                .map(|tab| SessionTab {
                    id: tab.id,
                    url: tab.url.clone(),
                    title: tab.title.clone(),
                    muted: tab.muted,
                    pinned: tab.pinned,
                    zoom: 1.0,
                })
                .collect(),
            active,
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
                pinned: tab.pinned,
                private: false,
            });
        }

        tabs.tabs.sort_by_key(|tab| !tab.pinned);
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
    pub muted: bool,
    pub pinned: bool,
    #[serde(default = "default_zoom")]
    pub zoom: f64,
}

fn default_zoom() -> f64 {
    1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session_tab(id: TabId, url: &str, title: &str) -> SessionTab {
        SessionTab {
            id,
            url: url.into(),
            title: title.into(),
            muted: false,
            pinned: false,
            zoom: 1.0,
        }
    }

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
                session_tab(4, "https://a.example/", "A"),
                session_tab(7, "https://b.example/", "B"),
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
                session_tab(0, "https://zero.example/", ""),
                session_tab(2, "https://a.example/", "A"),
                session_tab(2, "https://dup.example/", "Dup"),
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

    #[test]
    fn private_tabs_are_not_persisted() {
        let mut tabs = Tabs::new();
        tabs.add("https://a.example/", "A");
        tabs.add_full("https://secret.example/", "Secret", true, false);
        assert_eq!(tabs.len(), 2);
        assert_eq!(tabs.session().tabs.len(), 1);
    }

    #[test]
    fn move_keeps_pinned_tabs_first() {
        let mut tabs = Tabs::new();
        let first = tabs.add("https://a.example/", "A");
        let second = tabs.add("https://b.example/", "B");
        assert!(tabs.set_pinned(second, true));
        assert!(tabs.move_to(first, 0));
        let order: Vec<TabId> = tabs.iter().map(|tab| tab.id).collect();
        assert_eq!(order, vec![second, first]);
    }

    #[test]
    fn pinned_tabs_sort_first() {
        let mut tabs = Tabs::new();
        let first = tabs.add("https://a.example/", "A");
        tabs.add("https://b.example/", "B");
        assert!(tabs.set_pinned(first, true));
        let order: Vec<TabId> = tabs.iter().map(|tab| tab.id).collect();
        assert_eq!(order, vec![first, 2]);
        assert!(tabs.set_pinned(first, false));
        let order: Vec<TabId> = tabs.iter().map(|tab| tab.id).collect();
        assert_eq!(order, vec![first, 2]);
    }
}
