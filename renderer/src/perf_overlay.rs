//! Advanced > UI > Show Performance Stats (ours, not in BTD6; see DEVIATIONS.md): a panel under
//! the lives and cash with the frame rate (now, average, high, 1% and 0.1% lows), frame time
//! (min / avg / max), the main thread's and the simulation's time per frame, the process's CPU
//! use and memory, the bloon / projectile / tower counts, and a rolling frame-time graph.
//!
//! Cheap by design: every frame only stores its time in fixed ring buffers; the numbers and
//! their text are worked out 4 times a second (CPU and memory read from the OS then), and the
//! graph is drawn from fixed 25 ms bins. Nothing allocates after the first sample.

use macroquad::prelude::*;
use std::fmt::Write;

/// Frame times kept for the stats (10 s at 400 FPS).
const HIST: usize = 4096;
/// The stats' window (seconds).
const WINDOW: f64 = 5.0;
/// The graph: GRAPH_BINS bins of BIN seconds each (3 s).
const BIN: f64 = 0.025;
const GRAPH_BINS: usize = 120;
/// Seconds between recomputing the numbers and reading the OS counters.
const SAMPLE: f64 = 0.25;
/// Text lines.
const LINES: usize = 6;

pub struct PerfOverlay {
    /// In co-op: the last measured round trip to the other players (ms), shown under the graph.
    pub ping: Option<u32>,
    /// Frame time (ms), the wall time the frame ended (s) and its sim time (ms), a ring.
    ms: Box<[f32; HIST]>,
    at: Box<[f64; HIST]>,
    head: usize,
    len: usize,
    /// Graph bins: the slowest frame and the most sim time in each, and the bin's absolute index.
    bin_ms: [f32; GRAPH_BINS],
    bin_sim: [f32; GRAPH_BINS],
    bin_id: [i64; GRAPH_BINS],
    last: Option<f64>,
    /// Since the last sample: frames, main-thread ms and sim ms summed.
    acc_frames: u32,
    acc_main: f64,
    acc_sim: f64,
    /// The 4 Hz frame rates of the last WINDOW seconds (the "high").
    rates: [f32; 20],
    rates_n: usize,
    next_sample: f64,
    last_sample: f64,
    scratch: Vec<f32>,
    cpu: CpuClock,
    lines: [String; LINES],
    colors: [Color; LINES],
    /// The graph's top (ms).
    scale_ms: f32,
}

/// Process CPU time against wall time between samples.
struct CpuClock {
    prev: Option<(f64, f64)>,
    cores: f64,
    percent: Option<f32>,
}

const WHITE_TXT: Color = Color::new(1.0, 1.0, 1.0, 1.0);
const GOOD: Color = Color::new(0.45, 1.0, 0.35, 1.0);
const OK: Color = Color::new(1.0, 0.86, 0.2, 1.0);
const BAD: Color = Color::new(1.0, 0.35, 0.3, 1.0);
const SIM_COL: Color = Color::new(0.35, 0.75, 1.0, 0.9);

impl Default for PerfOverlay {
    fn default() -> Self {
        Self {
            ms: Box::new([0.0; HIST]),
            at: Box::new([0.0; HIST]),
            ping: None,
            head: 0,
            len: 0,
            bin_ms: [0.0; GRAPH_BINS],
            bin_sim: [0.0; GRAPH_BINS],
            bin_id: [i64::MIN; GRAPH_BINS],
            last: None,
            acc_frames: 0,
            acc_main: 0.0,
            acc_sim: 0.0,
            rates: [0.0; 20],
            rates_n: 0,
            next_sample: 0.0,
            last_sample: 0.0,
            scratch: Vec::with_capacity(HIST),
            cpu: CpuClock {
                prev: None,
                cores: std::thread::available_parallelism().map(|n| n.get() as f64).unwrap_or(1.0),
                percent: None,
            },
            lines: std::array::from_fn(|_| String::with_capacity(64)),
            colors: [WHITE_TXT; LINES],
            scale_ms: 33.3,
        }
    }
}

thread_local! {
    /// The system's monospace font (Consolas, Menlo, DejaVu Sans Mono), loaded once; None:
    /// macroquad's built-in ProggyClean (also monospace).
    static MONO: std::cell::OnceCell<Option<Font>> = const { std::cell::OnceCell::new() };
}

fn mono_font() -> Option<Font> {
    MONO.with(|f| f.get_or_init(|| {
        let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
        [format!("{windir}\\Fonts\\consola.ttf"), "/System/Library/Fonts/Menlo.ttc".into(),
            "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf".into(), "/usr/share/fonts/TTF/DejaVuSansMono.ttf".into(),
            "/usr/share/fonts/dejavu/DejaVuSansMono.ttf".into(), "/usr/share/fonts/liberation-mono/LiberationMono-Regular.ttf".into()]
            .iter().find_map(|p| std::fs::read(p).ok()).and_then(|b| load_ttf_font_from_bytes(&b).ok())
    }).clone())
}

/// Seconds on a monotonic clock.
fn now() -> f64 {
    static T0: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    T0.get_or_init(std::time::Instant::now).elapsed().as_secs_f64()
}

impl PerfOverlay {
    /// Forget the history (the overlay was off, or a new game began), so a gap doesn't show as
    /// one huge frame.
    pub fn reset(&mut self) {
        self.last = None;
        self.len = 0;
        self.rates_n = 0;
        self.bin_id = [i64::MIN; GRAPH_BINS];
        self.acc_frames = 0;
        self.acc_main = 0.0;
        self.acc_sim = 0.0;
    }

    /// One frame ended: `main_ms` the main thread's work in it (before pacing), `sim_ms` the
    /// simulation steps' time it collected; `counts` bloons, projectiles, towers; `target` the
    /// frame rate the colours are judged against.
    pub fn frame(&mut self, main_ms: f64, sim_ms: f64, counts: (usize, usize, usize), target: f32) {
        let t = now();
        let Some(prev) = self.last.replace(t) else { return };
        // Over a second since the last game frame (a menu outside the game loop): start over.
        if t - prev > 1.0 {
            self.reset();
            self.last = Some(t);
            return;
        }
        let ms = ((t - prev) * 1000.0) as f32;
        self.ms[self.head] = ms;
        self.at[self.head] = t;
        self.head = (self.head + 1) % HIST;
        self.len = (self.len + 1).min(HIST);
        let id = (t / BIN).floor() as i64;
        let b = id.rem_euclid(GRAPH_BINS as i64) as usize;
        if self.bin_id[b] != id {
            self.bin_id[b] = id;
            self.bin_ms[b] = 0.0;
            self.bin_sim[b] = 0.0;
        }
        self.bin_ms[b] = self.bin_ms[b].max(ms);
        self.bin_sim[b] = self.bin_sim[b].max(sim_ms as f32);
        self.acc_frames += 1;
        self.acc_main += main_ms;
        self.acc_sim += sim_ms;
        if t >= self.next_sample {
            self.sample(t, counts, target);
        }
    }

    fn sample(&mut self, t: f64, counts: (usize, usize, usize), target: f32) {
        let span = (t - self.last_sample).max(1e-6);
        let first = self.last_sample == 0.0;
        self.last_sample = t;
        self.next_sample = t + SAMPLE;
        let frames = self.acc_frames.max(1) as f64;
        let now_fps = self.acc_frames as f64 / span;
        let (main, sim) = (self.acc_main / frames, self.acc_sim / frames);
        self.acc_frames = 0;
        self.acc_main = 0.0;
        self.acc_sim = 0.0;
        if !first {
            self.rates.rotate_right(1);
            self.rates[0] = now_fps as f32;
            self.rates_n = (self.rates_n + 1).min(self.rates.len());
        }
        // The frames of the window.
        self.scratch.clear();
        let mut sum = 0.0f64;
        let mut oldest = t;
        for k in 0..self.len {
            let i = (self.head + HIST - 1 - k) % HIST;
            if t - self.at[i] > WINDOW {
                break;
            }
            self.scratch.push(self.ms[i]);
            sum += self.ms[i] as f64;
            oldest = self.at[i] - self.ms[i] as f64 / 1000.0;
        }
        let n = self.scratch.len();
        let (avg_fps, avg_ms, min_ms, max_ms, low1, low01) = if n > 0 {
            let min = self.scratch.iter().copied().fold(f32::MAX, f32::min);
            let max = self.scratch.iter().copied().fold(0.0, f32::max);
            // 1% / 0.1% lows: the frame rate of the 99th / 99.9th percentile frame time.
            let mut pct = |p: f64| {
                let k = ((n as f64 * p).ceil() as usize).clamp(1, n) - 1;
                *self.scratch.select_nth_unstable_by(k, |a, b| a.total_cmp(b)).1
            };
            let (p99, p999) = (pct(0.99), pct(0.999));
            (n as f64 / (t - oldest).max(1e-6), sum / n as f64, min, max, 1000.0 / p99, 1000.0 / p999)
        } else {
            (0.0, 0.0, 0.0, 0.0, 0.0, 0.0)
        };
        let high = self.rates[..self.rates_n].iter().copied().fold(now_fps as f32, f32::max);
        // The graph's top: 16.7, 33.3, 50, 66.7, ... ms, whichever first holds the slowest frame.
        let tall = self.bin_ms.iter().copied().fold(0.0, f32::max);
        self.scale_ms = (16.666f32 * ((tall / 16.666).ceil()).max(2.0)).min(250.0);
        self.cpu.sample(t);
        let rss = rss_mb();

        let judge = |fps: f32| {
            if fps >= target * 0.95 { GOOD } else if fps >= target * 0.75 { OK } else { BAD }
        };
        // Fixed columns (a monospace font): three "label value" cells a line, label 5 wide
        // left, value 6 wide right, so the digits stay put as they change.
        let [l0, l1, l2, l3, l4, l5] = &mut self.lines;
        for l in [&mut *l0, &mut *l1, &mut *l2, &mut *l3, &mut *l4, &mut *l5] {
            l.clear();
        }
        let _ = write!(l0, "{:<5}{:>6.0}  {:<5}{:>6.0}  {:<5}{:>6.0}", "FPS", now_fps, "avg", avg_fps, "high", high);
        self.colors[0] = judge(avg_fps as f32);
        let _ = write!(l1, "{:<5}{:>6.0}  {:<5}{:>6.0}", "1%lo", low1, ".1%lo", low01);
        self.colors[1] = judge(low1);
        let _ = write!(l2, "{:<5}{:>6.1}  {:<5}{:>6.1}  {:<5}{:>6.1}", "ms", avg_ms, "min", min_ms, "max", max_ms);
        self.colors[2] = WHITE_TXT;
        let _ = write!(l3, "{:<5}{:>6.1}  {:<5}{:>6.1}", "main", main, "sim", sim);
        self.colors[3] = WHITE_TXT;
        let _ = match self.cpu.percent {
            Some(p) => write!(l4, "{:<5}{:>5.0}%", "CPU", p),
            None => write!(l4, "{:<5}{:>6}", "CPU", "-"),
        };
        let _ = write!(l4, "  {:<5}{:>6}", "cores", self.cpu.cores as u32);
        let _ = match rss {
            Some(mb) if mb >= 1024.0 => write!(l4, "  {:<5}{:>5.2}G", "RAM", mb / 1024.0),
            Some(mb) => write!(l4, "  {:<5}{:>5.0}M", "RAM", mb),
            None => Ok(()),
        };
        self.colors[4] = WHITE_TXT;
        let _ = write!(l5, "{:<5}{:>6}  {:<5}{:>6}  {:<5}{:>6}", "bloon", counts.0, "proj", counts.1, "tower", counts.2);
        self.colors[5] = WHITE_TXT;
    }

    /// Draws the panel with its top-left corner at `at` (screen px), `s` screen px per canvas
    /// unit, in a plain monospace font (`mono_font`).
    pub fn draw(&self, at: Vec2, s: f32) {
        let font = mono_font();
        let size = (40.0 * s).round().max(11.0) as u16;
        let px = size as f32;
        let char_w = measure_text("0", font.as_ref(), size, 1.0).width;
        let pad = (16.0 * s).max(5.0);
        let line_h = (px * 1.2).round();
        let graph_h = 110.0 * s;
        // (The widest line: three cells.)
        let w = pad * 2.0 + char_w * 37.0;
        let ping_h = if self.ping.is_some() { line_h + 10.0 * s } else { 0.0 };
        let h = pad * 2.0 + line_h * LINES as f32 + 10.0 * s + graph_h + ping_h;
        draw_rectangle(at.x, at.y, w, h, Color::new(0.0, 0.0, 0.0, 0.55));
        draw_rectangle_lines(at.x, at.y, w, h, (2.0 * s).max(1.0), Color::new(1.0, 1.0, 1.0, 0.2));
        for (i, (line, c)) in self.lines.iter().zip(self.colors).enumerate() {
            let base = (at.y + pad + line_h * i as f32 + px * 0.8).round();
            draw_text_ex(line, (at.x + pad).round(), base, TextParams { font: font.as_ref(), font_size: size, color: c, ..Default::default() });
        }
        // The graph: one column per 25 ms, the slowest frame's time (white) with the sim's share
        // (blue) under it; lines at 60 FPS (16.7 ms) and 30 FPS (33.3 ms).
        let gx = at.x + pad;
        let gy = at.y + pad + line_h * LINES as f32 + 10.0 * s;
        let gw = w - pad * 2.0;
        draw_rectangle(gx, gy, gw, graph_h, Color::new(0.0, 0.0, 0.0, 0.35));
        let col_w = gw / GRAPH_BINS as f32;
        let cur = (now() / BIN).floor() as i64;
        let y_of = |ms: f32| gy + graph_h - (ms / self.scale_ms).min(1.0) * graph_h;
        for k in 0..GRAPH_BINS {
            let id = cur - (GRAPH_BINS as i64 - 1) + k as i64;
            let b = id.rem_euclid(GRAPH_BINS as i64) as usize;
            if self.bin_id[b] != id {
                continue;
            }
            let x = gx + k as f32 * col_w;
            let ms = self.bin_ms[b];
            let c = if ms <= 17.5 { GOOD } else if ms <= 34.0 { OK } else { BAD };
            let top = y_of(ms);
            draw_rectangle(x, top, col_w.max(1.0), gy + graph_h - top, Color::new(c.r, c.g, c.b, 0.85));
            let st = y_of(self.bin_sim[b]);
            draw_rectangle(x, st, col_w.max(1.0), gy + graph_h - st, SIM_COL);
        }
        for ms in [16.666f32, 33.333] {
            if ms < self.scale_ms {
                let y = y_of(ms);
                draw_line(gx, y, gx + gw, y, (2.0 * s).max(1.0), Color::new(1.0, 1.0, 1.0, 0.35));
            }
        }
        if let Some(ms) = self.ping {
            let c = if ms <= 80 { GOOD } else if ms <= 160 { OK } else { BAD };
            let base = (gy + graph_h + 10.0 * s + px * 0.8).round();
            draw_text_ex(&format!("Ping {ms} ms"), (at.x + pad).round(), base, TextParams { font: font.as_ref(), font_size: size, color: c, ..Default::default() });
        }
    }
}

impl CpuClock {
    fn sample(&mut self, wall: f64) {
        let Some(cpu) = process_cpu_seconds() else { return };
        if let Some((w0, c0)) = self.prev {
            let dw = wall - w0;
            if dw > 0.0 {
                self.percent = Some(((cpu - c0) / dw / self.cores * 100.0).clamp(0.0, 100.0) as f32);
            }
        }
        self.prev = Some((wall, cpu));
    }
}

/// The process's user + kernel CPU seconds so far.
#[cfg(windows)]
pub(crate) fn process_cpu_seconds() -> Option<f64> {
    // (Declared as frame_pacer's benchmark does.)
    #[repr(C)]
    #[derive(Default)]
    struct FileTime { low: u32, high: u32 }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetProcessTimes(process: isize, creation: *mut FileTime, exit: *mut FileTime, kernel: *mut FileTime, user: *mut FileTime) -> i32;
    }
    let (mut a, mut b, mut k, mut u) = (FileTime::default(), FileTime::default(), FileTime::default(), FileTime::default());
    // FILETIMEs: 100 ns units.
    let ticks = |t: FileTime| ((t.high as u64) << 32) | t.low as u64;
    (unsafe { GetProcessTimes(CURRENT_PROCESS, &mut a, &mut b, &mut k, &mut u) } != 0).then(|| (ticks(k) + ticks(u)) as f64 * 1e-7)
}

/// GetCurrentProcess's pseudo-handle (-1), without redeclaring it (mem_guard and frame_pacer do,
/// differently).
#[cfg(windows)]
const CURRENT_PROCESS: isize = -1;

#[cfg(unix)]
#[repr(C)]
struct Timeval {
    sec: i64,
    #[cfg(target_vendor = "apple")]
    usec: i32,
    #[cfg(not(target_vendor = "apple"))]
    usec: std::ffi::c_long,
}

/// struct rusage: the two times, then 14 longs (ru_maxrss first).
#[cfg(unix)]
#[repr(C)]
struct Rusage {
    utime: Timeval,
    stime: Timeval,
    rest: [std::ffi::c_long; 14],
}

#[cfg(unix)]
fn rusage() -> Option<Rusage> {
    unsafe extern "C" {
        fn getrusage(who: i32, usage: *mut Rusage) -> i32;
    }
    let mut r = std::mem::MaybeUninit::<Rusage>::zeroed();
    // RUSAGE_SELF = 0.
    (unsafe { getrusage(0, r.as_mut_ptr()) } == 0).then(|| unsafe { r.assume_init() })
}

#[cfg(unix)]
pub(crate) fn process_cpu_seconds() -> Option<f64> {
    let r = rusage()?;
    let t = |v: &Timeval| v.sec as f64 + v.usec as f64 * 1e-6;
    Some(t(&r.utime) + t(&r.stime))
}

#[cfg(not(any(windows, unix)))]
pub(crate) fn process_cpu_seconds() -> Option<f64> {
    None
}

/// The process's resident memory (MB): the working set on Windows, /proc/self/statm on Linux,
/// the peak resident size elsewhere (getrusage's ru_maxrss: bytes on Apple systems).
#[cfg(windows)]
unsafe fn process_memory_info(c: *mut std::ffi::c_void, size: u32) -> bool {
    // (psapi's name for it: mem_guard declares kernel32's K32 one with its own struct.)
    #[link(name = "psapi")]
    unsafe extern "system" {
        fn GetProcessMemoryInfo(p: isize, c: *mut std::ffi::c_void, size: u32) -> i32;
    }
    unsafe { GetProcessMemoryInfo(CURRENT_PROCESS, c, size) != 0 }
}

#[cfg(windows)]
pub(crate) fn rss_mb() -> Option<f64> {
    #[repr(C)]
    #[derive(Default)]
    struct Counters {
        cb: u32,
        page_faults: u32,
        peak_working_set: usize,
        working_set: usize,
        rest: [usize; 6],
    }
    let mut c = Counters { cb: std::mem::size_of::<Counters>() as u32, ..Default::default() };
    unsafe { process_memory_info(&mut c as *mut Counters as *mut std::ffi::c_void, c.cb) }
        .then(|| c.working_set as f64 / 1048576.0)
}

/// The process's private memory (MB): Windows' PrivateUsage (what SimRecorder's perf mode logs for
/// the real game); elsewhere the resident size.
#[cfg(windows)]
pub(crate) fn private_mb() -> Option<f64> {
    // PROCESS_MEMORY_COUNTERS_EX.
    #[repr(C)]
    #[derive(Default)]
    struct CountersEx {
        cb: u32,
        page_faults: u32,
        rest: [usize; 8],
        private_usage: usize,
    }
    let mut c = CountersEx { cb: std::mem::size_of::<CountersEx>() as u32, ..Default::default() };
    unsafe { process_memory_info(&mut c as *mut CountersEx as *mut std::ffi::c_void, c.cb) }
        .then(|| c.private_usage as f64 / 1048576.0)
}

/// Installed physical memory (MB), where the OS says.
#[cfg(windows)]
pub(crate) fn total_ram_mb() -> Option<u64> {
    crate::mem_guard::total_ram_mb()
}

#[cfg(not(windows))]
pub(crate) fn total_ram_mb() -> Option<u64> {
    None
}

#[cfg(not(windows))]
pub(crate) fn private_mb() -> Option<f64> {
    rss_mb()
}

#[cfg(target_os = "linux")]
pub(crate) fn rss_mb() -> Option<f64> {
    use std::io::Read;
    // Read into a stack buffer: no allocation.
    let mut buf = [0u8; 128];
    let n = std::fs::File::open("/proc/self/statm").ok()?.read(&mut buf).ok()?;
    let pages: f64 = std::str::from_utf8(&buf[..n]).ok()?.split_whitespace().nth(1)?.parse().ok()?;
    Some(pages * 4096.0 / 1048576.0)
}

#[cfg(all(unix, not(target_os = "linux")))]
pub(crate) fn rss_mb() -> Option<f64> {
    rusage().map(|r| r.rest[0] as f64 / 1048576.0)
}

#[cfg(not(any(windows, unix)))]
pub(crate) fn rss_mb() -> Option<f64> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn os_counters_read() {
        assert!(process_cpu_seconds().is_some_and(|s| s >= 0.0));
        assert!(rss_mb().is_some_and(|m| m > 0.0 && m < 1e6));
    }

    #[test]
    fn stats_from_frames() {
        let mut p = PerfOverlay::default();
        for i in 0..50 {
            p.frame(1.0, 0.5, (3, 4, 5), 60.0);
            if i == 25 {
                p.next_sample = 0.0;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        p.sample(now(), (3, 4, 5), 60.0);
        assert!(p.lines[0].contains("FPS"), "{}", p.lines[0]);
        assert_eq!(p.lines[5], "bloon     3  proj      4  tower     5");
        // Fixed columns: every three-cell line is as wide.
        assert_eq!(p.lines[0].len(), p.lines[2].len());
        assert!(p.scratch.capacity() == HIST);
    }
}
