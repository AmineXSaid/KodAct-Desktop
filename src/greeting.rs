//! The line that greets you on a new chat. It changes: each new chat
//! picks another, every few minutes while it's showing it moves on, and
//! the time of day has its own lines.

/// The part of the day an hour (0..24, local) falls in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DayPart {
    Morning,
    Afternoon,
    Evening,
    Night,
}

pub fn day_part(hour: u32) -> DayPart {
    match hour {
        5..=11 => DayPart::Morning,
        12..=16 => DayPart::Afternoon,
        17..=21 => DayPart::Evening,
        _ => DayPart::Night,
    }
}

/// Lines for any time. `{}` is your name.
#[cfg_attr(not(test), allow(dead_code))]
const ANYTIME: &[&str] = &[
    "Welcome back, {}",
    "{} returns",
    "What are we building, {}?",
    "Back at it, {}",
    "Ready to ship, {}?",
    "Ready when you are, {}",
    "Let's build something, {}",
    "Good to see you, {}",
];

#[cfg_attr(not(test), allow(dead_code))]
fn of_day(part: DayPart) -> &'static [&'static str] {
    match part {
        DayPart::Morning => &[
            "Good morning, {}",
            "Morning, {}. Fresh start?",
            "Early start, {}",
        ],
        DayPart::Afternoon => &["Good afternoon, {}", "Afternoon, {}. What's next?"],
        DayPart::Evening => &["Good evening, {}", "Evening shift, {}"],
        DayPart::Night => &[
            "Burning the midnight oil, {}?",
            "Late session, {}",
            "Quiet hours, {}",
        ],
    }
}

/// Conversational two-part lines for the welcome hero at any hour.
const WELCOME_ANYTIME: &[&str] = &[
    "Welcome back, {}. Where should we pick up?",
    "Welcome back, {}. What should we build?",
    "Good to see you, {}. Where should we start?",
    "Ready when you are, {}. What's on the list?",
    "Back at it, {}. Where should we pick up?",
];

fn welcome_of_day(part: DayPart) -> &'static [&'static str] {
    match part {
        DayPart::Morning => &[
            "Good morning, {}. What should we build?",
            "Morning, {}. Where should we start?",
        ],
        DayPart::Afternoon => &[
            "Good afternoon, {}. Where should we pick up?",
            "Afternoon, {}. What are we working on?",
        ],
        DayPart::Evening => &[
            "Good evening, {}. Where should we pick up?",
            "Evening, {}. What should we build?",
        ],
        DayPart::Night => &[
            "Quiet hours, {}. Where should we pick up?",
            "Late session, {}. What are we working on?",
        ],
    }
}

/// A small deterministic mix, so a seed always picks the same line.
fn mix(x: u64) -> u64 {
    let mut x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// The greeting for `name` at `hour`, picked by `seed` from the time of
/// day's lines and the ones for any time.
#[cfg_attr(not(test), allow(dead_code))]
pub fn pick(name: &str, hour: u32, seed: u64) -> String {
    let name = name.trim();
    if name.is_empty() {
        return "Welcome to KodAct".into();
    }
    let day = of_day(day_part(hour));
    let all = day.len() + ANYTIME.len();
    let i = (mix(seed) % all as u64) as usize;
    let line = if i < day.len() {
        day[i]
    } else {
        ANYTIME[i - day.len()]
    };
    line.replace("{}", name)
}

/// Conversational two-part welcome prompt for `name` at `hour`, picked
/// deterministically from `seed`.
pub fn welcome(name: &str, hour: u32, seed: u64) -> String {
    let name = name.trim();
    if name.is_empty() {
        return "Welcome to KodAct. Where should we start?".into();
    }
    let day = welcome_of_day(day_part(hour));
    let all = day.len() + WELCOME_ANYTIME.len();
    let i = (mix(seed) % all as u64) as usize;
    let line = if i < day.len() {
        day[i]
    } else {
        WELCOME_ANYTIME[i - day.len()]
    };
    line.replace("{}", name)
}

/// The local hour now.
pub fn hour_now() -> u32 {
    use chrono::Timelike;
    chrono::Local::now().hour()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_day_is_split_in_four() {
        assert_eq!(
            (
                day_part(5),
                day_part(11),
                day_part(12),
                day_part(17),
                day_part(22),
                day_part(3)
            ),
            (
                DayPart::Morning,
                DayPart::Morning,
                DayPart::Afternoon,
                DayPart::Evening,
                DayPart::Night,
                DayPart::Night
            )
        );
    }

    #[test]
    fn it_varies_and_always_names_you() {
        let lines: std::collections::HashSet<String> =
            (0..64).map(|s| pick("Amine", 9, s)).collect();
        assert!(lines.len() >= 6, "{lines:?}");
        assert!(lines.iter().all(|l| l.contains("Amine")));
        // Night lines never show in the morning.
        assert!(!lines.iter().any(|l| l.contains("midnight")));
        assert_eq!(pick("Amine", 9, 7), pick("Amine", 9, 7));
        assert_eq!(pick("  ", 9, 1), "Welcome to KodAct");
    }

    #[test]
    fn welcome_sets_a_warm_two_part_conversational_line() {
        for hour in [8, 14, 19, 23] {
            let lines: std::collections::HashSet<String> =
                (0..64).map(|s| welcome("Mohamed", hour, s)).collect();
            assert!(lines.len() >= 5, "{lines:?}");
            assert!(lines
                .iter()
                .all(|l| l.contains("Mohamed.") && l.ends_with('?')));
        }
        assert_eq!(welcome("Mohamed", 19, 4), welcome("Mohamed", 19, 4));
        assert_eq!(
            welcome("   ", 19, 4),
            "Welcome to KodAct. Where should we start?"
        );
    }
}
