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

/// A small deterministic mix, so a seed always picks the same line.
fn mix(x: u64) -> u64 {
    let mut x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// The greeting as the home screen sets it: a short lead ("Welcome back,")
/// over your name, which the burgundy dot ends. Only the lines that end in
/// your name take this shape, so they're the ones it picks from; with no
/// name it's "Welcome to" over KodAct.
pub fn parts(name: &str, hour: u32, seed: u64) -> (String, String) {
    let name = name.trim();
    if name.is_empty() {
        return ("Welcome to".into(), "KodAct".into());
    }
    let leads: Vec<&str> = of_day(day_part(hour))
        .iter()
        .chain(ANYTIME)
        .filter_map(|l| l.strip_suffix(" {}"))
        .collect();
    let lead = leads[(mix(seed) % leads.len() as u64) as usize];
    (lead.to_string(), name.to_string())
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
    fn it_varies_and_keeps_to_the_time_of_day() {
        let leads: std::collections::HashSet<String> =
            (0..64).map(|s| parts("Amine", 9, s).0).collect();
        assert!(leads.len() >= 6, "{leads:?}");
        // Night lines never show in the morning.
        assert!(!leads.iter().any(|l| l.contains("Late") || l.contains("Quiet")));
    }

    #[test]
    fn the_home_screen_splits_a_lead_from_your_name() {
        for hour in [3, 9, 14, 19] {
            let leads: std::collections::HashSet<String> = (0..64)
                .map(|s| {
                    let (lead, name) = parts(" Amine ", hour, s);
                    assert_eq!(name, "Amine");
                    lead
                })
                .collect();
            assert!(leads.len() >= 3, "{hour}: {leads:?}");
            // Each lead reads on into the name: no name of its own, no
            // question left hanging before it.
            assert!(leads.iter().all(|l| !l.contains("{}") && !l.ends_with('?')), "{leads:?}");
        }
        assert_eq!(parts("Amine", 19, 7), parts("Amine", 19, 7));
        assert_eq!(parts("", 9, 1), ("Welcome to".to_string(), "KodAct".to_string()));
    }
}
