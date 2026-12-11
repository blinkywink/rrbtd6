//! predict-walk's presentation module (this machine only, every rendered frame). Each frame's
//! walk (time, held W A S D, yaw) becomes a segment; segments go to the sim about every 1/60 s as
//! one message. The eye is the published (confirmed) position plus every segment the sim has not
//! applied yet, in order, with the same `advance` the sim runs: the sim reaches exactly what was
//! shown, whatever the input delay, so confirming never moves the eye.
#![no_std]
use predict_walk_shared::{self as walk, Segment, MAX_SEGMENTS};
use rtd6_mod::{input, present::frame};

/// Messages sent and not yet applied (seq, segments), oldest first.
const PENDING: usize = 64;
struct State {
    started: bool,
    next: u32,
    pending: [(u32, [Segment; MAX_SEGMENTS], usize); PENDING],
    pending_len: usize,
    unsent: [Segment; MAX_SEGMENTS],
    unsent_len: usize,
    unsent_time: f32,
}
static mut STATE: State = State { started: false, next: 1, pending: [(0, [Segment { dt: 0.0, held: 0, yaw: 0.0 }; MAX_SEGMENTS], 0); PENDING],
    pending_len: 0, unsent: [Segment { dt: 0.0, held: 0, yaw: 0.0 }; MAX_SEGMENTS], unsent_len: 0, unsent_time: 0.0 };

fn bit(code: u32) -> u8 {
    match code { input::KEY_W => walk::W, input::KEY_A => walk::A, input::KEY_S => walk::S, input::KEY_D => walk::D, _ => 0 }
}

#[unsafe(no_mangle)]
pub extern "C" fn on_frame(dt: f64) {
    let st = unsafe { &mut *core::ptr::addr_of_mut!(STATE) };
    let mut buf = [0u8; walk::PUBLISHED];
    if frame::published(&mut buf) != Some(buf.len()) { return; }
    let (base, applied) = walk::player(&buf, frame::slot() as usize % walk::PLAYERS);
    // (First frame, or after a rejoin: continue after what the sim has applied.)
    if !st.started { st.next = applied + 1; st.started = true; }
    // Applied messages leave the log.
    let keep = st.pending[..st.pending_len].iter().position(|m| m.0 > applied).unwrap_or(st.pending_len);
    st.pending.copy_within(keep..st.pending_len, 0);
    st.pending_len -= keep;
    // This frame's segment (merged into the last one when nothing changed).
    let held = [input::KEY_W, input::KEY_A, input::KEY_S, input::KEY_D].iter().filter(|k| frame::key_held(**k)).fold(0, |m, k| m | bit(*k));
    let yaw = frame::look().map_or(0.0, |l| l.0) as f32;
    let dt = (dt as f32).clamp(0.0, walk::MAX_DT);
    // (Standing still is not sent: it moves nothing, and costs no budget.)
    if dt > 0.0 && walk::moves(held) {
        let last = st.unsent_len.checked_sub(1).map(|k| &mut st.unsent[k]);
        match last {
            Some(s) if s.held == held && s.yaw == yaw && s.dt + dt <= walk::MAX_DT => s.dt += dt,
            // (A full message that cannot go yet: this frame's walk is neither shown nor sent.)
            _ if st.unsent_len == MAX_SEGMENTS => {}
            _ => { st.unsent[st.unsent_len] = Segment { dt, held, yaw }; st.unsent_len += 1; }
        }
    }
    st.unsent_time += dt;
    // About one message per 1/60 s (16 fit a 0.1 s batch at any frame rate).
    if st.unsent_len > 0 && (st.unsent_time >= 1.0 / 60.0 || st.unsent_len == MAX_SEGMENTS) && st.pending_len < PENDING {
        let mut msg = [0u8; walk::MESSAGE];
        let n = walk::encode(st.next, &st.unsent[..st.unsent_len], &mut msg);
        // (FULL: the batch is full; kept and tried next frame.)
        if frame::send(&msg[..n]) == frame::OK {
            st.pending[st.pending_len] = (st.next, st.unsent, st.unsent_len);
            st.pending_len += 1;
            st.next += 1;
            (st.unsent_len, st.unsent_time) = (0, 0.0);
        }
    }
    let mut at = base;
    for (_, segments, n) in &st.pending[..st.pending_len] {
        for s in &segments[..*n] { at = walk::advance(at, s, s.dt as f64); }
    }
    for s in &st.unsent[..st.unsent_len] { at = walk::advance(at, s, s.dt as f64); }
    frame::eye(at[0], walk::EYE, at[1]);
}
