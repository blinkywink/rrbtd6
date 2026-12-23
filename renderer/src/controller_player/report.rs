//! The table in docs/dev/CONTROLLER.md, and what must never get worse: every job is done nearly every time,
//! without a wrong press or a dead end, except those still to be fixed.
use super::{Score, Setting, Try, rounds, screens, settings};

/// Not good enough yet. A job comes off this list with the change that fixes it.
const TO_FIX: [&str; 6] = [
    "Settings: an option in another section", "One ability, while the bar changes under the hand", "Sandbox: a bloon far down its menu",
    "A Power with the stick, as the sheet says", "A question over the match (temple, Paragon): yes or no", "Ten quick presses, ten upgrades",
];

/// How many times each job is done: a few as a test, many for the table.
fn count() -> usize { if std::env::var_os("RRBTD6_CONTROLLER_REPORT").is_some() { 480 } else { 20 } }

fn measure(name: &str, play: impl Fn(Setting) -> (Try, usize, f64)) -> Option<String> {
    let mut s = Score::default();
    for set in settings(count()) { let (t, presses, seconds) = play(set); s.add(t, presses, seconds, || format!("{set:?} {t:?}")); }
    println!("{}", s.line(name));
    if std::env::var_os("RRBTD6_CONTROLLER_NOTES").is_some() { for n in &s.notes { println!("    {n}"); } }
    let (n, bad) = (s.tries as f32, s.tries - s.done);
    let good = bad as f32 <= n * 0.03 && s.wrong as f32 <= n * 0.05 && s.stuck as f32 <= n * 0.05;
    (good == TO_FIX.contains(&name)).then(|| if good { format!("{name}: fixed, take it off the list") } else { format!("{name}: {} of {} done, {:?}", s.done, s.tries, s.notes) })
}

#[test]
fn the_menus_can_be_played() {
    let bad: Vec<String> = screens::JOBS.iter().filter_map(|job| measure(job.name, |set| screens::play(job, set))).collect();
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn a_match_can_be_played() {
    let bad: Vec<String> = rounds::JOBS.iter().filter_map(|job| measure(job.name, |set| rounds::play(job, set))).collect();
    assert!(bad.is_empty(), "{bad:#?}");
}
