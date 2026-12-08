//! Telling you, outside the app, that a chat needs you: when a chat asks
//! for a permission or a choice while KodAct isn't in front (another app is,
//! or the window is in the tray), the system shows a notification (a
//! Windows toast, an XDG notification on Linux) and the taskbar button
//! flashes. Clicking the notification brings KodAct forward on that chat.
//! Once the ask is answered, here or anywhere, its notification is taken
//! back. Settings > General turns it off.
//!
//! This module decides what to say and when; `ui/workspace.rs` posts it.

use std::collections::HashSet;

use gpui::{SharedString, SystemNotification};

use crate::state::{AskKind, InboxAsk};

/// The process's identity for Windows (its AppUserModelID): toasts carry
/// KodAct's name and icon, and the taskbar groups its windows.
pub const APP_ID: &str = "KodAct.Desktop";
pub const APP_NAME: &str = "KodAct";

/// One ask: the chat, the message and the block it waits in.
pub type Key = (usize, usize, usize);

pub fn key(a: &InboxAsk) -> Key {
    (a.chat, a.msg, a.block)
}

/// The notification's tag, which carries the ask back when it is clicked.
pub fn tag(k: Key) -> String {
    format!("kodact-ask-{}-{}-{}", k.0, k.1, k.2)
}

/// The ask a tag names; None for a tag that isn't an ask's.
pub fn parse_tag(tag: &str) -> Option<Key> {
    let mut it = tag.strip_prefix("kodact-ask-")?.split('-').map(|p| p.parse().ok());
    let k = (it.next()??, it.next()??, it.next()??);
    it.next().is_none().then_some(k)
}

/// The asks already seen, so each is told once.
#[derive(Default)]
pub struct Watch {
    seen: HashSet<Key>,
}

/// What changed since the last look.
#[derive(Debug, Default, PartialEq)]
pub struct Change {
    /// Asks that weren't there before, oldest first.
    pub new: Vec<InboxAsk>,
    /// Asks that are gone (answered, stopped): their notifications go too.
    pub gone: Vec<Key>,
}

impl Watch {
    pub fn look(&mut self, asks: &[InboxAsk]) -> Change {
        let now: HashSet<Key> = asks.iter().map(key).collect();
        let mut gone: Vec<Key> = self.seen.difference(&now).copied().collect();
        gone.sort();
        let new = asks.iter().filter(|a| !self.seen.contains(&key(a))).cloned().collect();
        self.seen = now;
        Change { new, gone }
    }
}

/// The raised hand (U+270B) that marks a chat waiting on you.
pub const HAND: &str = "\u{270B}";

/// The notification for an ask: the chat's name over what it asks, in the
/// words the inbox uses ("Run cargo test", "Which database?").
pub fn notification(a: &InboxAsk) -> SystemNotification {
    // The hand leads, as in the chat and the sidebar: GPUI's notification
    // takes no image, so it is the character, which toasts draw in colour.
    let title = match a.kind {
        AskKind::Permission => format!("{HAND} {} needs your OK", a.title),
        AskKind::Choice(_) | AskKind::Open => format!("{HAND} {} has a question", a.title),
    };
    let mut body = a.text.to_string();
    if let Some(code) = a.code.as_ref().filter(|c| !body.contains(c.as_ref())) {
        body = if body.is_empty() { code.to_string() } else { format!("{body}: {code}") };
    }
    let body = clip(&body, 140);
    SystemNotification {
        tag: tag(key(a)).into(),
        title: clip(&title, 80).into(),
        body: SharedString::from(body),
        actions: vec![],
    }
}

/// The tooltip a tray icon shows: KodAct, and what waits on you.
pub fn tray_tip(waiting: usize) -> String {
    match waiting {
        0 => APP_NAME.into(),
        1 => format!("{APP_NAME}: 1 chat needs you"),
        n => format!("{APP_NAME}: {n} chats need you"),
    }
}

fn clip(s: &str, max: usize) -> String {
    let one = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() <= max {
        one
    } else {
        format!("{}…", one.chars().take(max - 1).collect::<String>().trim_end())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(chat: usize, block: usize, kind: AskKind) -> InboxAsk {
        InboxAsk {
            chat,
            title: "Release checklist".into(),
            msg: 4,
            block,
            since: None,
            text: "Run".into(),
            code: Some("cargo test".into()),
            kind,
        }
    }

    #[test]
    fn each_ask_is_told_once_and_taken_back_when_gone() {
        let mut w = Watch::default();
        let a = ask(1, 2, AskKind::Permission);
        let b = ask(3, 0, AskKind::Open);
        let c = w.look(std::slice::from_ref(&a));
        assert_eq!((c.new.len(), c.gone.len()), (1, 0));
        let c = w.look(&[a.clone(), b.clone()]);
        assert_eq!(c.new, vec![b.clone()]);
        assert!(c.gone.is_empty());
        let c = w.look(std::slice::from_ref(&b));
        assert!(c.new.is_empty());
        assert_eq!(c.gone, vec![key(&a)]);
    }

    #[test]
    fn tags_round_trip() {
        assert_eq!(parse_tag(&tag((12, 3, 0))), Some((12, 3, 0)));
        assert_eq!(parse_tag("kodact-ask-1-2"), None);
        assert_eq!(parse_tag("kodact-ask-1-2-3-4"), None);
        assert_eq!(parse_tag("kodact-tray"), None);
    }

    #[test]
    fn it_says_what_is_asked() {
        let n = notification(&ask(1, 2, AskKind::Permission));
        assert_eq!(n.title.as_ref(), "\u{270B} Release checklist needs your OK");
        assert_eq!(n.body.as_ref(), "Run: cargo test");
        let q = notification(&ask(1, 2, AskKind::Choice(vec!["a".into()])));
        assert_eq!(q.title.as_ref(), "\u{270B} Release checklist has a question");
        let long = InboxAsk { text: "x ".repeat(200).into(), code: None, ..ask(1, 1, AskKind::Open) };
        assert!(notification(&long).body.chars().count() <= 140);
    }

    #[test]
    fn the_tray_counts_what_waits() {
        assert_eq!(tray_tip(0), "KodAct");
        assert_eq!(tray_tip(1), "KodAct: 1 chat needs you");
        assert_eq!(tray_tip(3), "KodAct: 3 chats need you");
    }
}
