//! What a screen reader says without being asked: a polite live region
//! (nothing on screen) that speaks when a chat starts needing you, when a
//! reply finishes or ends on an error, and every toast, which is otherwise
//! only seen. The system notification covers KodAct not being in front;
//! this covers being in it, somewhere else.

use std::collections::HashMap;

use gpui::{div, prelude::*, Context, Entity, IntoElement, Render, SharedString, Subscription};

use crate::state::{AppState, ChatStatus};

pub struct Announcer {
    /// Each chat's state at the last look; empty until the first look, which
    /// says nothing (launching isn't news).
    seen: Option<HashMap<usize, ChatStatus>>,
    toast: Option<SharedString>,
    /// The latest thing said, and a count so saying it twice is still new.
    said: Option<(u64, String)>,
    _sub: Subscription,
}

impl Announcer {
    pub fn new(state: Entity<AppState>, cx: &mut Context<Self>) -> Self {
        let sub = cx.observe(&state, |this: &mut Self, state, cx| {
            let s = state.read(cx);
            let now: HashMap<usize, ChatStatus> =
                s.chats.iter().map(|c| (c.id, s.status(c))).collect();
            let titles: HashMap<usize, String> =
                s.chats.iter().map(|c| (c.id, c.title.to_string())).collect();
            let mut lines = match &this.seen {
                Some(before) => news(before, &now, &titles, s.current),
                None => vec![],
            };
            if s.toast != this.toast {
                if let Some(t) = &s.toast {
                    lines.push(t.to_string());
                }
                this.toast = s.toast.clone();
            }
            this.seen = Some(now);
            if !lines.is_empty() {
                let n = this.said.as_ref().map_or(0, |(n, _)| n + 1);
                this.said = Some((n, lines.join(". ")));
                cx.notify();
            }
        });
        Self {
            seen: None,
            toast: None,
            said: None,
            _sub: sub,
        }
    }
}

/// What changed that a person would want said, in words. The news comes
/// first: titles are often cut short.
pub fn news(
    before: &HashMap<usize, ChatStatus>,
    now: &HashMap<usize, ChatStatus>,
    titles: &HashMap<usize, String>,
    current: Option<usize>,
) -> Vec<String> {
    let mut ids: Vec<&usize> = now.keys().collect();
    ids.sort();
    let mut out = vec![];
    for id in ids {
        let (was, is) = (before.get(id).copied(), now[id]);
        if was == Some(is) || was.is_none() {
            continue;
        }
        let title = titles.get(id).map(String::as_str).unwrap_or("A chat");
        let here = current == Some(*id);
        match is {
            ChatStatus::NeedsYou => out.push(format!("Needs you: {title}")),
            ChatStatus::Error => out.push(format!("Ended on an error: {title}")),
            ChatStatus::Unread => out.push(format!("Reply finished: {title}")),
            ChatStatus::Idle if was == Some(ChatStatus::Working) && here => {
                out.push("Reply finished".into())
            }
            _ => {}
        }
    }
    out
}

impl Render for Announcer {
    fn render(&mut self, _: &mut gpui::Window, _: &mut Context<Self>) -> impl IntoElement {
        let said = self.said.clone();
        div()
            .id("announcer")
            .role(gpui::accesskit::Role::Status)
            .absolute()
            .size_0()
            .overflow_hidden()
            .a11y_synthetic_children(move |b| {
                b.parent_node().set_live(gpui::accesskit::Live::Polite);
                if let Some((n, text)) = said {
                    // A new node for each thing said, so it is read even when
                    // the words repeat.
                    // Platforms read a label node's words from its value.
                    let mut line = gpui::accesskit::Node::new(gpui::accesskit::Role::Label);
                    line.set_value(text);
                    let id = b.synthetic_node_id(n);
                    b.push_child(id, line);
                }
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ChatStatus::*;

    #[test]
    fn changes_are_said_once_and_launch_says_nothing() {
        let titles: HashMap<usize, String> =
            [(1, "Fonts".to_string()), (2, "Lists".to_string())].into();
        let before: HashMap<usize, ChatStatus> = [(1, Working), (2, Working)].into();
        let now: HashMap<usize, ChatStatus> = [(1, NeedsYou), (2, Unread)].into();
        assert_eq!(
            news(&before, &now, &titles, None),
            vec!["Needs you: Fonts", "Reply finished: Lists"]
        );
        // The open chat finishing reads as "Reply finished"; nothing else.
        let now: HashMap<usize, ChatStatus> = [(1, Working), (2, Idle)].into();
        assert_eq!(news(&before, &now, &titles, Some(2)), vec!["Reply finished"]);
        assert!(news(&before, &before, &titles, Some(2)).is_empty());
        // A chat that wasn't there before (new) isn't news.
        assert!(news(&HashMap::new(), &now, &titles, None).is_empty());
    }
}
