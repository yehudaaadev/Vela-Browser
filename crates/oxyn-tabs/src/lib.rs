//! Tab lifecycle, idle tracking, and sleeping-tab subsystem for Oxyn.
//!
//! Pure state machine independent of Win32/CEF so sleep eligibility, pinning,
//! audio guards, and wake-state restoration are deterministic and unit-tested.

use std::time::{Duration, Instant};

pub const DEFAULT_SLEEP_TIMEOUT_SECS: u64 = 600;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TabId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabSleepState {
    Awake,
    Slept,
}

#[derive(Debug, Clone)]
pub struct TabRecord {
    pub id: TabId,
    pub title: String,
    pub url: String,
    pub favicon_url: Option<String>,
    pub scroll_y: u32,
    pub pinned: bool,
    pub muted: bool,
    pub is_audible: bool,
    pub sleep_state: TabSleepState,
    pub last_active: Instant,
    pub blocked_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WakeInfo {
    pub url: String,
    pub scroll_y: u32,
}

pub struct TabManager {
    tabs: Vec<TabRecord>,
    active_tab: Option<TabId>,
    next_tab_id: u32,
    sleep_timeout: Duration,
}

impl TabManager {
    pub fn new(sleep_timeout: Duration) -> Self {
        Self {
            tabs: Vec::new(),
            active_tab: None,
            next_tab_id: 1,
            sleep_timeout,
        }
    }

    pub fn sleep_timeout(&self) -> Duration {
        self.sleep_timeout
    }

    pub fn set_sleep_timeout(&mut self, timeout: Duration) {
        self.sleep_timeout = timeout;
    }

    pub fn tabs(&self) -> &[TabRecord] {
        &self.tabs
    }

    pub fn is_empty(&self) -> bool {
        self.tabs.is_empty()
    }

    pub fn active_tab(&self) -> Option<TabId> {
        self.active_tab
    }

    pub fn move_tab(&mut self, id: TabId, delta: isize) -> bool {
        let Some(pos) = self.tabs.iter().position(|t| t.id == id) else {
            return false;
        };
        let target = (pos as isize + delta).clamp(0, self.tabs.len().saturating_sub(1) as isize) as usize;
        if target == pos {
            return false;
        }
        let item = self.tabs.remove(pos);
        self.tabs.insert(target, item);
        true
    }

    pub fn get(&self, id: TabId) -> Option<&TabRecord> {
        self.tabs.iter().find(|t| t.id == id)
    }

    pub fn get_mut(&mut self, id: TabId) -> Option<&mut TabRecord> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    pub fn open_tab(&mut self, url: String, title: String, now: Instant) -> TabId {
        if let Some(prev) = self.active_tab
            && let Some(tab) = self.get_mut(prev)
        {
            tab.last_active = now;
        }

        let id = TabId(self.next_tab_id);
        self.next_tab_id += 1;
        self.tabs.push(TabRecord {
            id,
            title,
            url,
            favicon_url: None,
            scroll_y: 0,
            pinned: false,
            muted: false,
            is_audible: false,
            sleep_state: TabSleepState::Awake,
            last_active: now,
            blocked_count: 0,
        });
        self.active_tab = Some(id);
        id
    }

    /// Activates `id`.
    ///
    /// Returns:
    /// - `None` if `id` does not exist or is already active.
    /// - `Some(None)` if `id` was already awake.
    /// - `Some(Some(WakeInfo))` if `id` was slept and must have its browser recreated.
    pub fn activate_tab(&mut self, id: TabId, now: Instant) -> Option<Option<WakeInfo>> {
        if self.active_tab == Some(id) || !self.tabs.iter().any(|t| t.id == id) {
            return None;
        }

        if let Some(prev) = self.active_tab
            && let Some(prev_tab) = self.get_mut(prev)
        {
            prev_tab.last_active = now;
        }

        self.active_tab = Some(id);
        let tab = self.get_mut(id)?;
        tab.last_active = now;

        if tab.sleep_state == TabSleepState::Slept {
            tab.sleep_state = TabSleepState::Awake;
            tab.blocked_count = 0;
            Some(Some(WakeInfo {
                url: tab.url.clone(),
                scroll_y: tab.scroll_y,
            }))
        } else {
            Some(None)
        }
    }

    /// Removes `id` and returns the newly active tab if the closed tab was active.
    pub fn close_tab(&mut self, id: TabId, now: Instant) -> Option<TabId> {
        let pos = self.tabs.iter().position(|t| t.id == id)?;
        let was_active = self.active_tab == Some(id);
        self.tabs.remove(pos);

        if self.tabs.is_empty() {
            self.active_tab = None;
            return None;
        }

        if was_active {
            let next_idx = pos.min(self.tabs.len() - 1);
            let next_id = self.tabs[next_idx].id;
            self.active_tab = Some(next_id);
            self.tabs[next_idx].last_active = now;
            return Some(next_id);
        }

        None
    }

    pub fn toggle_pin(&mut self, id: TabId) -> Option<bool> {
        let tab = self.get_mut(id)?;
        tab.pinned = !tab.pinned;
        Some(tab.pinned)
    }

    pub fn set_audio_playing(&mut self, id: TabId, playing: bool) {
        if let Some(tab) = self.get_mut(id) {
            tab.is_audible = playing;
        }
    }

    pub fn set_favicon(&mut self, id: TabId, favicon: Option<String>) {
        if let Some(tab) = self.get_mut(id) {
            tab.favicon_url = favicon;
        }
    }

    pub fn set_scroll_y(&mut self, id: TabId, scroll_y: u32) {
        if let Some(tab) = self.get_mut(id) {
            tab.scroll_y = scroll_y;
        }
    }

    pub fn increment_blocked(&mut self, id: TabId) -> Option<u32> {
        let tab = self.get_mut(id)?;
        tab.blocked_count = tab.blocked_count.saturating_add(1);
        Some(tab.blocked_count)
    }

    pub fn reset_blocked(&mut self, id: TabId) {
        if let Some(tab) = self.get_mut(id) {
            tab.blocked_count = 0;
        }
    }

    /// Returns awake tabs that have been idle for at least `sleep_timeout`.
    ///
    /// Never includes the active tab, pinned tabs, or tabs currently playing audio.
    /// A zero `sleep_timeout` disables sleeping entirely.
    pub fn tabs_eligible_for_sleep(&self, now: Instant) -> Vec<TabId> {
        if self.sleep_timeout.is_zero() {
            return Vec::new();
        }
        self.tabs
            .iter()
            .filter(|t| {
                t.sleep_state == TabSleepState::Awake
                    && self.active_tab != Some(t.id)
                    && !t.pinned
                    && !t.is_audible
                    && now.saturating_duration_since(t.last_active) >= self.sleep_timeout
            })
            .map(|t| t.id)
            .collect()
    }

    /// Under memory pressure, returns awake background tabs idle for at least `min_idle`,
    /// ordered oldest-inactive first. Preserves all never-sleep rules (active, pinned, audible).
    pub fn tabs_eligible_for_pressure_sleep(
        &self,
        now: Instant,
        min_idle: Duration,
    ) -> Vec<TabId> {
        if self.sleep_timeout.is_zero() {
            return Vec::new();
        }
        let mut candidates: Vec<(Instant, TabId)> = self
            .tabs
            .iter()
            .filter(|t| {
                t.sleep_state == TabSleepState::Awake
                    && self.active_tab != Some(t.id)
                    && !t.pinned
                    && !t.is_audible
                    && now.saturating_duration_since(t.last_active) >= min_idle
            })
            .map(|t| (t.last_active, t.id))
            .collect();
        candidates.sort_by_key(|(last_active, _)| *last_active);
        candidates.into_iter().map(|(_, id)| id).collect()
    }

    /// Transitions an eligible tab to `Slept`, saving its latest `scroll_y`.
    pub fn mark_slept(&mut self, id: TabId, scroll_y: u32) -> bool {
        if self.active_tab == Some(id) {
            return false;
        }
        let Some(tab) = self.get_mut(id) else {
            return false;
        };
        if tab.pinned || tab.is_audible || tab.sleep_state == TabSleepState::Slept {
            return false;
        }
        tab.scroll_y = scroll_y;
        tab.sleep_state = TabSleepState::Slept;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_background_tab_sleeps_and_wakes_with_saved_metadata() {
        let t0 = Instant::now();
        let mut mgr = TabManager::new(Duration::from_secs(600));

        let tab1 = mgr.open_tab("https://example.com".into(), "Example".into(), t0);
        mgr.set_favicon(tab1, Some("https://example.com/favicon.ico".into()));
        let tab2 = mgr.open_tab("https://rust-lang.org".into(), "Rust".into(), t0);

        // Before timeout: nothing eligible.
        assert!(mgr.tabs_eligible_for_sleep(t0 + Duration::from_secs(599)).is_empty());

        // At timeout: tab1 is eligible; active tab2 is not.
        assert_eq!(
            mgr.tabs_eligible_for_sleep(t0 + Duration::from_secs(600)),
            vec![tab1]
        );
        assert!(mgr.mark_slept(tab1, 420));
        assert_eq!(mgr.get(tab1).unwrap().sleep_state, TabSleepState::Slept);
        assert_eq!(
            mgr.get(tab1).unwrap().favicon_url.as_deref(),
            Some("https://example.com/favicon.ico")
        );

        // Active tab cannot be slept.
        assert!(!mgr.mark_slept(tab2, 0));

        // Clicking slept tab1 wakes it and returns saved URL and scroll_y.
        let wake = mgr.activate_tab(tab1, t0 + Duration::from_secs(610));
        assert_eq!(
            wake,
            Some(Some(WakeInfo {
                url: "https://example.com".into(),
                scroll_y: 420,
            }))
        );
        assert_eq!(mgr.get(tab1).unwrap().sleep_state, TabSleepState::Awake);
    }

    #[test]
    fn pinned_and_audible_tabs_never_sleep() {
        let t0 = Instant::now();
        let mut mgr = TabManager::new(Duration::from_secs(60));

        let pinned_tab = mgr.open_tab("https://a.example".into(), "A".into(), t0);
        let audio_tab = mgr.open_tab("https://b.example".into(), "B".into(), t0);
        let normal_tab = mgr.open_tab("https://c.example".into(), "C".into(), t0);
        let _active_tab = mgr.open_tab("https://d.example".into(), "D".into(), t0);

        assert_eq!(mgr.toggle_pin(pinned_tab), Some(true));
        mgr.set_audio_playing(audio_tab, true);

        let eligible = mgr.tabs_eligible_for_sleep(t0 + Duration::from_secs(120));
        assert_eq!(eligible, vec![normal_tab]);
        assert!(!mgr.mark_slept(pinned_tab, 0));
        assert!(!mgr.mark_slept(audio_tab, 0));

        // Once audio stops, audio_tab becomes eligible.
        mgr.set_audio_playing(audio_tab, false);
        assert_eq!(
            mgr.tabs_eligible_for_sleep(t0 + Duration::from_secs(120)),
            vec![audio_tab, normal_tab]
        );
    }

    #[test]
    fn zero_timeout_disables_sleeping() {
        let t0 = Instant::now();
        let mut mgr = TabManager::new(Duration::ZERO);
        let _t1 = mgr.open_tab("https://a.example".into(), "A".into(), t0);
        let _t2 = mgr.open_tab("https://b.example".into(), "B".into(), t0);
        assert!(mgr.tabs_eligible_for_sleep(t0 + Duration::from_secs(9999)).is_empty());
        assert!(mgr
            .tabs_eligible_for_pressure_sleep(t0 + Duration::from_secs(9999), Duration::ZERO)
            .is_empty());
    }

    #[test]
    fn pressure_sleep_orders_oldest_first_and_preserves_never_sleep_rules() {
        let t0 = Instant::now();
        let mut mgr = TabManager::new(Duration::from_secs(600));
        let oldest = mgr.open_tab("https://a.example".into(), "A".into(), t0);
        let pinned = mgr.open_tab("https://p.example".into(), "P".into(), t0 + Duration::from_secs(5));
        mgr.toggle_pin(pinned);
        let audible = mgr.open_tab("https://m.example".into(), "M".into(), t0 + Duration::from_secs(10));
        mgr.set_audio_playing(audible, true);
        let newer = mgr.open_tab("https://b.example".into(), "B".into(), t0 + Duration::from_secs(20));
        let active = mgr.open_tab("https://c.example".into(), "C".into(), t0 + Duration::from_secs(40));
        assert_eq!(mgr.active_tab(), Some(active));

        // Even before the 600s idle timeout, pressure sleep picks oldest non-protected tabs
        // idle for at least 30s (newer was deactivated when active opened at t0+40s).
        let eligible = mgr.tabs_eligible_for_pressure_sleep(
            t0 + Duration::from_secs(75),
            Duration::from_secs(30),
        );
        assert_eq!(eligible, vec![oldest, newer]);
    }
}
