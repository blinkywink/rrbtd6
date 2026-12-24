//! The table in docs/dev/CONTROLLER.md, and what must never get worse: every job is done nearly every time,
//! without a wrong press or a dead end, except those still to be fixed.
use super::{Score, Setting, Try, rounds, screens, settings};

/// Not good enough yet. A job comes off this list with the change that fixes it.
const TO_FIX: [&str; 0] = [];

/// How many times each job is done: a few as a test, many for the table.
fn count() -> usize { if std::env::var_os("RRBTD6_CONTROLLER_REPORT").is_some() { 480 } else { 20 } }

fn measure(name: &str, play: impl Fn(Setting) -> (Try, usize, f64)) -> Option<String> {
    // (One job alone: RRBTD6_CONTROLLER_JOB=<a part of its name>.)
    if std::env::var("RRBTD6_CONTROLLER_JOB").is_ok_and(|j| !name.contains(&j)) { return None; }
    let mut s = Score::default();
    for set in settings(count()) { let (t, presses, seconds) = play(set); s.add(t, presses, seconds, || format!("{set:?} {t:?}")); }
    println!("{}", s.line(name));
    if std::env::var_os("RRBTD6_CONTROLLER_NOTES").is_some() { for n in &s.notes { println!("    {n}"); } }
    let (n, bad) = (s.tries as f32, s.tries - s.done);
    let good = bad as f32 <= n * 0.03 && s.wrong as f32 <= n * 0.05 && s.stuck as f32 <= n * 0.05;
    (good == TO_FIX.contains(&name)).then(|| if good { format!("{name}: fixed, take it off the list") } else { format!("{name}: {} of {} done, {:?}", s.done, s.tries, s.notes) })
}

/// The jobs side by side, four at a time: they have nothing in common.
fn all(jobs: usize, one: impl Fn(usize) -> Option<String> + Sync) -> Vec<String> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let work = || std::iter::from_fn(|| Some(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)).filter(|i| *i < jobs)).filter_map(&one).collect::<Vec<_>>();
    std::thread::scope(|s| (0..4).map(|_| s.spawn(work)).collect::<Vec<_>>().into_iter().flat_map(|t| t.join().unwrap()).collect())
}

#[test]
fn the_menus_can_be_played() {
    let bad = all(screens::JOBS.len(), |i| measure(screens::JOBS[i].name, |set| screens::play(&screens::JOBS[i], set)));
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn a_match_can_be_played() {
    let bad = all(rounds::JOBS.len(), |i| measure(rounds::JOBS[i].name, |set| rounds::play(&rounds::JOBS[i], set)));
    assert!(bad.is_empty(), "{bad:#?}");
}
