//! Minimal step state memory (`Node`, `landed`) shared with `ui/wiring.rs`.
//! Step rows in the transcript are rendered via `ui/step_state.rs` and `ui/work_group.rs`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

use gpui::Hsla;

use crate::state::ToolStatus;
use crate::theme::Theme;

/// A step's state for summary indicators.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Node {
    Working,
    /// Running, but held on a permission or a question for you.
    Waiting,
    Done,
    Failed,
    Stopped,
}

#[allow(dead_code)]
impl Node {
    pub fn of(status: ToolStatus) -> Node {
        match status {
            ToolStatus::Running => Node::Working,
            ToolStatus::Failed | ToolStatus::Declined => Node::Failed,
            ToolStatus::Interrupted => Node::Stopped,
            _ => Node::Done,
        }
    }

    /// The shared status colour.
    pub fn color(self, t: &Theme) -> Hsla {
        match self {
            Node::Working => t.heat(),
            Node::Waiting => t.extra.waits,
            Node::Done => t.colors.text_muted,
            Node::Failed => t.extra.danger,
            Node::Stopped => t.extra.warning,
        }
    }
}

thread_local! {
    static SEEN: RefCell<HashMap<String, (Node, Option<Instant>)>> = RefCell::new(HashMap::new());
}

/// Note `key` drawn as `node` now; returns the transition timestamp while cooling.
pub fn landed(key: &str, node: Node, t: &Theme) -> Option<Instant> {
    let cool = Duration::from_millis(super::motion::played(t.size.cool_ms));
    let now = Instant::now();
    SEEN.with(|seen| {
        let mut seen = seen.borrow_mut();
        let entry = seen.entry(key.to_string()).or_insert((node, None));
        if entry.0 == Node::Working && node == Node::Done {
            entry.1 = Some(now);
        } else if node != Node::Done {
            entry.1 = None;
        }
        entry.0 = node;
        entry.1.filter(|at| now.duration_since(*at) < cool)
    })
}

#[cfg(test)]
mod tests {
    use super::Node;
    use crate::state::ToolStatus;

    #[test]
    fn each_status_has_its_place_on_the_rail() {
        assert_eq!(Node::of(ToolStatus::Running), Node::Working);
        assert_eq!(Node::of(ToolStatus::Done), Node::Done);
        assert_eq!(Node::of(ToolStatus::Failed), Node::Failed);
        assert_eq!(Node::of(ToolStatus::Interrupted), Node::Stopped);
    }

    #[test]
    fn a_step_cools_once_when_it_lands_and_not_when_first_seen_done() {
        let t = crate::theme::Theme::of(crate::theme::Look::Calm, true);
        assert!(super::landed("t-old", Node::Done, &t).is_none());
        assert!(super::landed("t-new", Node::Working, &t).is_none());
        assert!(super::landed("t-new", Node::Done, &t).is_some());
        assert!(super::landed("t-new", Node::Done, &t).is_some());
    }
}
