//! What KodAct is doing right now, as the working line under a reply shows
//! it: the working mark, then the step in words ("Reading src/main.rs",
//! "Running cargo test"), how long, and how much it has written.
//!
//! The mark is the garnet gyro (`moons.rs`), and it moves its own way for
//! each kind of work ([`mark`]): rocking while it waits, a slow precession
//! while it thinks, a globe sweep while it reads or searches, racing beads
//! with trails while it writes, a fast gyro while it runs something, four
//! beads for agents, a double beat when it waits on you, and rings drawn in
//! while it compacts. Reduced motion: a still pose.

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
/// Drawn as a garnet ball inside two thin rings that turn in 3D, a bead on
/// each (`moons.rs`).
pub fn heat(t: &crate::theme::Theme, size: f32, id: impl Into<ElementId>) -> AnyElement {
    super::moons::moons(t, super::moons::Orbit::Working, size, id)
}

/// The mark for `activity`: the gyro moving the way that kind of work does.
pub fn mark(t: &crate::theme::Theme, activity: Activity, size: f32, id: impl Into<ElementId>) -> AnyElement {
    super::moons::moons(t, orbit_for(activity), size, id)
}

/// Which motion each kind of work gets.
pub fn orbit_for(activity: Activity) -> super::moons::Orbit {
    use super::moons::Orbit;
    match activity {
        Activity::Waiting => Orbit::Waiting,
        Activity::Thinking => Orbit::Thinking,
        Activity::Reading | Activity::Searching | Activity::SearchingWeb | Activity::Fetching => Orbit::Reading,
        Activity::Editing | Activity::WritingCode | Activity::WritingDoc | Activity::Replying => Orbit::Writing,
        Activity::Running | Activity::Tool => Orbit::Working,
        Activity::Agent | Activity::Agents => Orbit::Agents,
        Activity::AwaitingYou => Orbit::AwaitingYou,
        Activity::Compacting => Orbit::Compacting,
    }
}

/// Thinking: the same gyro, slower, with one bead.
pub fn thinking(t: &crate::theme::Theme, size: f32, id: impl Into<ElementId>) -> AnyElement {
    super::moons::moons(t, super::moons::Orbit::Thinking, size, id)
}

/// The mark waiting on you: the slow sway, in the mark's colour
/// (`activity3d::waiting`).
pub fn waiting(t: &crate::theme::Theme, size: f32) -> AnyElement {
    super::activity3d::waiting(t, size, ("waiting-mark", size as u64))
}
