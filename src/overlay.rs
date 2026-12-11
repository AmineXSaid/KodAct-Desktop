//! The window's floating layers (the command palette, the "Needs you"
//! inbox, Tasks, the project switcher, the shortcuts sheet, the context
//! window, a chat's or the title bar's menu, the model menu): one shows at a
//! time. Opening one closes the others, so the palette and the inbox never
//! stack on each other, and Esc closes the newest one only.
//!
//! Each layer keeps its own flag on `AppState` (`palette_open`,
//! `approvals_open`, …); this is the order they opened in and the paint
//! layers they share.

/// Paint priority of a menu or dropdown hung from a bar (`gpui::deferred`).
pub const MENU_LAYER: usize = 2;
/// Paint priority of the command palette: over any menu.
pub const PALETTE_LAYER: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overlay {
    Palette,
    Approvals,
    Tasks,
    Switcher,
    Shortcuts,
    Context,
    ChatMenu,
    TitleMenu,
    Models,
}

impl Overlay {
    pub const ALL: [Overlay; 9] = [
        Overlay::Palette,
        Overlay::Approvals,
        Overlay::Tasks,
        Overlay::Switcher,
        Overlay::Shortcuts,
        Overlay::Context,
        Overlay::ChatMenu,
        Overlay::TitleMenu,
        Overlay::Models,
    ];
}

/// The layers in the order they opened, newest last.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stack(Vec<Overlay>);

impl Stack {
    pub fn opened(&mut self, o: Overlay) {
        self.0.retain(|x| *x != o);
        self.0.push(o);
    }

    pub fn closed(&mut self, o: Overlay) {
        self.0.retain(|x| *x != o);
    }

    /// The newest layer still open; a layer opened without going through
    /// the stack (an older code path) is found in `Overlay::ALL`'s order.
    pub fn top(&self, is_open: impl Fn(Overlay) -> bool) -> Option<Overlay> {
        self.0
            .iter()
            .rev()
            .copied()
            .find(|o| is_open(*o))
            .or_else(|| Overlay::ALL.into_iter().find(|o| is_open(*o)))
    }
}

/// The flags `AppState` keeps for each layer, apart so the rules can be
/// tested without a window.
pub trait Layers {
    fn is_open(&self, o: Overlay) -> bool;
    /// Close `o` (opening is the layer's own business: it carries data).
    fn shut(&mut self, o: Overlay);
    fn stack(&mut self) -> &mut Stack;

    /// `o` is opening: every other layer closes.
    fn opening(&mut self, o: Overlay) {
        for other in Overlay::ALL {
            if other != o && self.is_open(other) {
                self.shut(other);
                self.stack().closed(other);
            }
        }
        self.stack().opened(o);
    }

    /// Esc: close the newest open layer only. Which one closed, if any.
    fn close_top(&mut self) -> Option<Overlay> {
        let top = {
            let stack = std::mem::take(self.stack());
            let top = stack.top(|o| self.is_open(o));
            *self.stack() = stack;
            top
        }?;
        self.shut(top);
        self.stack().closed(top);
        Some(top)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[derive(Default)]
    struct Fake {
        open: HashSet<&'static str>,
        stack: Stack,
    }

    fn name(o: Overlay) -> &'static str {
        match o {
            Overlay::Palette => "palette",
            Overlay::Approvals => "approvals",
            Overlay::Tasks => "tasks",
            Overlay::Switcher => "switcher",
            Overlay::Shortcuts => "shortcuts",
            Overlay::Context => "context",
            Overlay::ChatMenu => "chat",
            Overlay::TitleMenu => "title",
            Overlay::Models => "models",
        }
    }

    impl Layers for Fake {
        fn is_open(&self, o: Overlay) -> bool {
            self.open.contains(name(o))
        }
        fn shut(&mut self, o: Overlay) {
            self.open.remove(name(o));
        }
        fn stack(&mut self) -> &mut Stack {
            &mut self.stack
        }
    }

    impl Fake {
        fn open(&mut self, o: Overlay) {
            self.opening(o);
            self.open.insert(name(o));
        }
    }

    #[test]
    fn the_palette_and_the_inbox_close_each_other() {
        let mut f = Fake::default();
        f.open(Overlay::Approvals);
        f.open(Overlay::Palette);
        assert!(f.is_open(Overlay::Palette) && !f.is_open(Overlay::Approvals));
        f.open(Overlay::Approvals);
        assert!(f.is_open(Overlay::Approvals) && !f.is_open(Overlay::Palette));
        assert_eq!(f.open.len(), 1);
    }

    #[test]
    fn esc_closes_only_the_newest_layer() {
        let mut f = Fake::default();
        // Two open at once (one opened by a path that skips `opening`):
        f.open(Overlay::Tasks);
        f.open.insert("context");
        f.stack.opened(Overlay::Context);
        assert_eq!(f.close_top(), Some(Overlay::Context));
        assert!(f.is_open(Overlay::Tasks));
        assert_eq!(f.close_top(), Some(Overlay::Tasks));
        assert_eq!(f.close_top(), None);
    }

    #[test]
    fn a_layer_opened_outside_the_stack_is_still_closed_by_esc() {
        let mut f = Fake::default();
        f.open.insert("shortcuts");
        assert_eq!(f.close_top(), Some(Overlay::Shortcuts));
        assert!(f.open.is_empty());
    }
}
