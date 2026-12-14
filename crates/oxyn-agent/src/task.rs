//! Agent task sessions, scoped domains, action previews, loop protection, and Pause/Stop (Stage 5, Parts 6.1–6.4).

use std::collections::VecDeque;

use serde::Serialize;

pub const DEFAULT_TASK_MAX_STEPS: usize = 50;
pub const MAX_TASK_STEPS_LIMIT: usize = 500;
const LOOP_WINDOW: usize = 6;
const LOOP_REPEAT_THRESHOLD: usize = 4;
const RECENT_PREVIEW_LIMIT: usize = 20;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct TaskStatusInfo {
    pub id: u64,
    pub goal: String,
    pub allowed_domains: Vec<String>,
    pub steps_taken: usize,
    pub max_steps: usize,
    pub paused: bool,
    pub stopped: bool,
    pub recent_actions: Vec<String>,
}

#[derive(Debug, Clone)]
struct ActiveTask {
    id: u64,
    goal: String,
    allowed_domains: Vec<String>,
    steps_taken: usize,
    max_steps: usize,
    paused: bool,
    stopped: bool,
    recent_fingerprints: VecDeque<String>,
    recent_actions: VecDeque<String>,
}

#[derive(Debug, Default)]
pub struct TaskManager {
    next_id: u64,
    active: Option<ActiveTask>,
}

impl TaskManager {
    pub fn start_task(
        &mut self,
        goal: String,
        allowed_domains: Vec<String>,
        max_steps: Option<usize>,
    ) -> TaskStatusInfo {
        self.next_id = self.next_id.saturating_add(1);
        let normalized_domains: Vec<String> = allowed_domains
            .into_iter()
            .map(|d| d.trim().to_ascii_lowercase())
            .filter(|d| !d.is_empty())
            .collect();
        let max_steps = max_steps
            .unwrap_or(DEFAULT_TASK_MAX_STEPS)
            .clamp(1, MAX_TASK_STEPS_LIMIT);
        let goal_clean: String = goal.chars().take(240).collect();
        let task = ActiveTask {
            id: self.next_id,
            goal: goal_clean,
            allowed_domains: normalized_domains,
            steps_taken: 0,
            max_steps,
            paused: false,
            stopped: false,
            recent_fingerprints: VecDeque::with_capacity(LOOP_WINDOW),
            recent_actions: VecDeque::with_capacity(RECENT_PREVIEW_LIMIT),
        };
        let info = task.to_info();
        self.active = Some(task);
        info
    }

    pub fn end_task(&mut self) -> bool {
        self.active.take().is_some()
    }

    pub fn pause(&mut self) -> bool {
        if let Some(t) = self.active.as_mut() {
            t.paused = true;
            true
        } else {
            false
        }
    }

    pub fn resume(&mut self) -> bool {
        if let Some(t) = self.active.as_mut()
            && !t.stopped
        {
            t.paused = false;
            return true;
        }
        false
    }

    pub fn stop(&mut self) -> bool {
        if let Some(t) = self.active.as_mut() {
            t.stopped = true;
            t.paused = false;
            true
        } else {
            false
        }
    }

    pub fn status(&self) -> Option<TaskStatusInfo> {
        self.active.as_ref().map(ActiveTask::to_info)
    }

    /// Enforces Pause/Stop, per-task domain scope, step budget, and loop protection
    /// at tool entry. When no task is active, only global policies apply.
    pub fn check_and_record_action(
        &mut self,
        tool: &str,
        domain: &str,
        target_key: &str,
        preview: &str,
    ) -> Result<(), String> {
        let Some(task) = self.active.as_mut() else {
            return Ok(());
        };
        if task.stopped {
            return Err("Agent task was stopped by the user.".to_string());
        }
        if task.paused {
            return Err("Agent task is paused by the user; resume to continue.".to_string());
        }
        if task.steps_taken >= task.max_steps {
            return Err(format!(
                "Agent task step limit reached ({}/{}).",
                task.steps_taken, task.max_steps
            ));
        }
        if !task.allowed_domains.is_empty() && !domain.is_empty() {
            let d = domain.to_ascii_lowercase();
            let allowed = task
                .allowed_domains
                .iter()
                .any(|scope| d == *scope || d.ends_with(&format!(".{scope}")));
            if !allowed {
                return Err(format!(
                    "Domain '{d}' is outside the active task's scoped domains ({:?}).",
                    task.allowed_domains
                ));
            }
        }

        let fp = format!("{tool}:{domain}:{target_key}");
        let repeats = task
            .recent_fingerprints
            .iter()
            .filter(|prev| *prev == &fp)
            .count();
        if repeats + 1 >= LOOP_REPEAT_THRESHOLD {
            return Err(format!(
                "Loop protection triggered: '{tool}' repeated {LOOP_REPEAT_THRESHOLD} times on the same target in the last {LOOP_WINDOW} steps."
            ));
        }
        if task.recent_fingerprints.len() >= LOOP_WINDOW {
            task.recent_fingerprints.pop_front();
        }
        task.recent_fingerprints.push_back(fp);

        task.steps_taken += 1;
        if task.recent_actions.len() >= RECENT_PREVIEW_LIMIT {
            task.recent_actions.pop_front();
        }
        task.recent_actions.push_back(preview.to_string());
        Ok(())
    }
}

impl ActiveTask {
    fn to_info(&self) -> TaskStatusInfo {
        TaskStatusInfo {
            id: self.id,
            goal: self.goal.clone(),
            allowed_domains: self.allowed_domains.clone(),
            steps_taken: self.steps_taken,
            max_steps: self.max_steps,
            paused: self.paused,
            stopped: self.stopped,
            recent_actions: self.recent_actions.iter().cloned().collect(),
        }
    }
}

/// Builds a concise, control-char-free action preview string for logs and confirmation prompts.
pub fn format_action_preview(tool: &str, domain: &str, detail: &str) -> String {
    let clean: String = detail
        .chars()
        .filter(|c| !c.is_control())
        .take(120)
        .collect();
    if domain.is_empty() {
        format!("{tool}: {clean}")
    } else if clean.is_empty() {
        format!("{tool} on {domain}")
    } else {
        format!("{tool} on {domain}: {clean}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scoped_domains_block_out_of_scope_hosts() {
        let mut mgr = TaskManager::default();
        mgr.start_task(
            "Read Wikipedia".into(),
            vec!["wikipedia.org".into()],
            Some(10),
        );
        assert!(
            mgr.check_and_record_action("tabs.open", "en.wikipedia.org", "u1", "open")
                .is_ok()
        );
        let err = mgr
            .check_and_record_action("tabs.open", "evil.example", "u2", "open")
            .unwrap_err();
        assert!(err.contains("outside the active task's scoped domains"));
    }

    #[test]
    fn loop_protection_blocks_repeated_identical_actions() {
        let mut mgr = TaskManager::default();
        mgr.start_task("Click loop".into(), vec![], Some(20));
        for _ in 0..3 {
            assert!(
                mgr.check_and_record_action("page.click", "example.com", "e1", "click e1")
                    .is_ok()
            );
        }
        let err = mgr
            .check_and_record_action("page.click", "example.com", "e1", "click e1")
            .unwrap_err();
        assert!(err.contains("Loop protection triggered"));
    }

    #[test]
    fn pause_resume_and_stop_control_execution() {
        let mut mgr = TaskManager::default();
        mgr.start_task("Task".into(), vec![], Some(5));
        assert!(mgr.pause());
        assert!(
            mgr.check_and_record_action("page.scroll", "example.com", "down", "scroll")
                .unwrap_err()
                .contains("paused")
        );
        assert!(mgr.resume());
        assert!(
            mgr.check_and_record_action("page.scroll", "example.com", "down", "scroll")
                .is_ok()
        );
        assert!(mgr.stop());
        assert!(
            mgr.check_and_record_action("page.scroll", "example.com", "down2", "scroll")
                .unwrap_err()
                .contains("stopped")
        );
        // Once stopped, resume cannot restart the stopped task.
        assert!(!mgr.resume());
    }
}
