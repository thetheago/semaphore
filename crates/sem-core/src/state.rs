use std::collections::HashMap;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

pub const AWAITING_INPUT_REASON: &str = "awaiting-input";
/// Reason sent when an agent session ends; removes it from the active set.
pub const SESSION_END_REASON: &str = "session-end";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LightState {
    Green = 0,
    Yellow = 1,
    Red = 2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateSnapshot {
    pub state: LightState,
    pub awaiting_input: bool,
}

impl Default for StateSnapshot {
    fn default() -> Self {
        Self {
            state: LightState::Green,
            awaiting_input: false,
        }
    }
}

pub fn is_awaiting_input_reason(reason: &str) -> bool {
    reason == AWAITING_INPUT_REASON || reason == "awaiting_input"
}

pub fn is_session_end_reason(reason: &str) -> bool {
    reason == SESSION_END_REASON || reason == "session_end"
}

/// Public view of a single agent session, used for per-agent lights.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionView {
    pub id: String,
    pub source: String,
    pub label: String,
    pub state: LightState,
    pub reason: String,
    pub awaiting_input: bool,
}

impl LightState {
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "green" => Some(Self::Green),
            "yellow" => Some(Self::Yellow),
            "red" => Some(Self::Red),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
struct SessionEntry {
    state: LightState,
    source: String,
    label: String,
    reason: String,
    /// Insertion order, so per-agent lights keep a stable position.
    seq: u64,
    updated_at: Instant,
}

#[derive(Debug, Clone)]
pub struct StateMachine {
    sessions: HashMap<String, SessionEntry>,
    idle_timeout: Duration,
    next_seq: u64,
}

impl Default for StateMachine {
    fn default() -> Self {
        Self::new(Duration::from_secs(300))
    }
}

impl StateMachine {
    pub fn new(idle_timeout: Duration) -> Self {
        Self {
            sessions: HashMap::new(),
            idle_timeout,
            next_seq: 0,
        }
    }

    pub fn set_session(
        &mut self,
        session_id: &str,
        state: LightState,
        source: &str,
        reason: &str,
    ) -> StateSnapshot {
        self.set_session_labeled(session_id, state, source, reason, "")
    }

    /// Update a session. Green sessions stay tracked (as idle) so per-agent
    /// lights don't vanish between turns; they are removed on `session-end`
    /// or once they go stale.
    pub fn set_session_labeled(
        &mut self,
        session_id: &str,
        state: LightState,
        source: &str,
        reason: &str,
        label: &str,
    ) -> StateSnapshot {
        if is_session_end_reason(reason) {
            self.sessions.remove(session_id);
            return self.snapshot();
        }

        let now = Instant::now();
        match self.sessions.get_mut(session_id) {
            Some(entry) => {
                entry.state = state;
                entry.reason = reason.to_string();
                entry.updated_at = now;
                if !source.is_empty() {
                    entry.source = source.to_string();
                }
                if !label.is_empty() {
                    entry.label = label.to_string();
                }
            }
            None => {
                let seq = self.next_seq;
                self.next_seq += 1;
                self.sessions.insert(
                    session_id.to_string(),
                    SessionEntry {
                        state,
                        source: source.to_string(),
                        label: label.to_string(),
                        reason: reason.to_string(),
                        seq,
                        updated_at: now,
                    },
                );
            }
        }
        self.snapshot()
    }

    pub fn prune_stale(&mut self) -> StateSnapshot {
        let timeout = self.idle_timeout;
        self.sessions
            .retain(|_, entry| entry.updated_at.elapsed() < timeout);
        self.snapshot()
    }

    pub fn aggregated(&self) -> LightState {
        self.sessions
            .values()
            .map(|entry| entry.state)
            .max()
            .unwrap_or(LightState::Green)
    }

    pub fn awaiting_input(&self) -> bool {
        self.aggregated() == LightState::Green
            && self
                .sessions
                .values()
                .any(|entry| is_awaiting_input_reason(&entry.reason))
    }

    pub fn snapshot(&self) -> StateSnapshot {
        StateSnapshot {
            state: self.aggregated(),
            awaiting_input: self.awaiting_input(),
        }
    }

    pub fn session_count(&self) -> usize {
        self.sessions.len()
    }

    /// All tracked sessions, oldest first.
    pub fn sessions(&self) -> Vec<SessionView> {
        let mut entries: Vec<(&String, &SessionEntry)> = self.sessions.iter().collect();
        entries.sort_by_key(|(_, entry)| entry.seq);
        entries
            .into_iter()
            .map(|(id, entry)| SessionView {
                id: id.clone(),
                source: entry.source.clone(),
                label: entry.label.clone(),
                state: entry.state,
                reason: entry.reason.clone(),
                awaiting_input: entry.state == LightState::Green
                    && is_awaiting_input_reason(&entry.reason),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn red_wins_over_yellow() {
        let mut sm = StateMachine::default();
        sm.set_session("a", LightState::Yellow, "cursor", "thinking");
        sm.set_session("b", LightState::Red, "cursor", "writing");
        assert_eq!(sm.aggregated(), LightState::Red);
    }

    #[test]
    fn green_session_stays_tracked_as_idle() {
        let mut sm = StateMachine::default();
        sm.set_session("a", LightState::Red, "cursor", "writing");
        sm.set_session("a", LightState::Green, "cursor", "idle");
        assert_eq!(sm.aggregated(), LightState::Green);
        assert!(!sm.awaiting_input());
        assert_eq!(sm.session_count(), 1);
        assert_eq!(sm.sessions()[0].state, LightState::Green);
    }

    #[test]
    fn session_end_removes_entry() {
        let mut sm = StateMachine::default();
        sm.set_session("a", LightState::Red, "cursor", "writing");
        sm.set_session("a", LightState::Green, "cursor", SESSION_END_REASON);
        assert_eq!(sm.session_count(), 0);
        assert_eq!(sm.aggregated(), LightState::Green);
    }

    #[test]
    fn sessions_are_listed_in_first_seen_order_with_labels() {
        let mut sm = StateMachine::default();
        sm.set_session_labeled("b", LightState::Yellow, "claude-code", "thinking", "api");
        sm.set_session_labeled("a", LightState::Red, "cursor", "writing", "web");
        sm.set_session("b", LightState::Green, "claude-code", "awaiting-input");
        let sessions = sm.sessions();
        assert_eq!(sessions.len(), 2);
        assert_eq!(sessions[0].id, "b");
        assert_eq!(sessions[0].label, "api");
        assert!(sessions[0].awaiting_input);
        assert_eq!(sessions[1].id, "a");
        assert_eq!(sessions[1].state, LightState::Red);
        assert!(!sessions[1].awaiting_input);
    }

    #[test]
    fn awaiting_input_keeps_session_and_flags_snapshot() {
        let mut sm = StateMachine::default();
        sm.set_session("a", LightState::Yellow, "cursor", "thinking");
        let snapshot = sm.set_session("a", LightState::Green, "cursor", "awaiting-input");
        assert_eq!(snapshot.state, LightState::Green);
        assert!(snapshot.awaiting_input);
        assert_eq!(sm.session_count(), 1);
    }

    #[test]
    fn awaiting_input_clears_when_user_submits_prompt() {
        let mut sm = StateMachine::default();
        sm.set_session("a", LightState::Green, "cursor", "awaiting-input");
        let snapshot = sm.set_session("a", LightState::Yellow, "cursor", "thinking");
        assert_eq!(snapshot.state, LightState::Yellow);
        assert!(!snapshot.awaiting_input);
    }

    #[test]
    fn yellow_wins_over_awaiting_green() {
        let mut sm = StateMachine::default();
        sm.set_session("a", LightState::Green, "cursor", "awaiting-input");
        sm.set_session("b", LightState::Yellow, "cursor", "thinking");
        assert_eq!(sm.aggregated(), LightState::Yellow);
        assert!(!sm.awaiting_input());
    }
}
