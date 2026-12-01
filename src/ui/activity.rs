//! What KodAct is doing right now, as the working line under a reply shows
//! it: the working mark, then the step in words ("Reading src/main.rs",
//! "Running cargo test"), how long, and how much it has written.
//!
//! The mark is KodAct's own `./<`, in depth (`activity3d.rs`): the dot
//! orbits the slash in ember, heating as it passes in front, and the angle
//! pushes ahead at the end of each orbit. One mark for every kind of work;
//! the words say which. Reduced motion: the mark at rest, in ember.

use gpui::{AnyElement, ElementId, Hsla};

/// The kinds of work the working line names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activity {
    Waiting,
    Thinking,
    Reading,
    Editing,
    WritingCode,
    WritingDoc,
    Running,
    Searching,
    SearchingWeb,
    Fetching,
    Agent,
    Agents,
    Tool,
    Replying,
    AwaitingYou,
    Compacting,
}

/// `a` moved `k` (0..1) of the way to `b`.
pub fn blend(a: Hsla, b: Hsla, k: f32) -> Hsla {
    mix(a, b, k)
}

fn mix(a: Hsla, b: Hsla, k: f32) -> Hsla {
    let (a, b) = (a.to_rgb(), b.to_rgb());
    let l = |x: f32, y: f32| x + (y - x) * k;
    gpui::Rgba {
        r: l(a.r, b.r),
        g: l(a.g, b.g),
        b: l(a.b, b.b),
        a: l(a.a, b.a),
    }
    .into()
}

/// The working mark in the theme's heat, `size` px square: the one mark for
/// work in progress (the working line, a chat in the sidebar, a task, an
/// agent, a running step).
///
/// Drawn as KodAct's mark in depth (`activity3d.rs`): the dot orbiting the
/// slash, the angle pushing ahead.
pub fn heat(t: &crate::theme::Theme, size: f32, id: impl Into<ElementId>) -> AnyElement {
    super::activity3d::working(t, size, id)
}

/// The working mark cooled: the mark at rest in muted ink, for work that was
/// under way when the turn ended (it says where it stopped, not that it runs).
pub fn cooled(t: &crate::theme::Theme, size: f32) -> AnyElement {
    super::activity3d::cooled(t, size)
}

/// The mark waiting on you: the slow sway, in the mark's colour
/// (`activity3d::waiting`).
pub fn waiting(t: &crate::theme::Theme, size: f32) -> AnyElement {
    super::activity3d::waiting(t, size, ("waiting-mark", size as u64))
}
