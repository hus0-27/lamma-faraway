//! Numbers about how the app is running: how evenly the film reaches the screen, what a frame
//! costs and how much memory is in use. Shown by the hidden diagnostics panel, printed by the
//! room check. Nothing here is about what is being watched, or with whom.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// How far back the numbers look.
const WINDOW: Duration = Duration::from_secs(5);

/// How often something happened lately, and how long it took.
#[derive(Default)]
pub struct Meter {
    recent: VecDeque<(Instant, f32)>,
}

impl Meter {
    /// Note one more, which took (or measured) this many milliseconds.
    pub fn add(&mut self, ms: f32) {
        let now = Instant::now();
        while self.recent.front().is_some_and(|(at, _)| now.duration_since(*at) > WINDOW) {
            self.recent.pop_front();
        }
        self.recent.push_back((now, ms));
    }

    fn fresh(&self) -> impl Iterator<Item = f32> + '_ {
        self.recent.iter().filter(|(at, _)| at.elapsed() <= WINDOW).map(|(_, ms)| *ms)
    }

    pub fn per_second(&self) -> f32 {
        self.fresh().count() as f32 / WINDOW.as_secs_f32()
    }

    pub fn average(&self) -> f32 {
        let (n, sum) = self.fresh().fold((0, 0.0), |(n, sum), ms| (n + 1, sum + ms));
        if n == 0 { 0.0 } else { sum / n as f32 }
    }

    pub fn worst(&self) -> f32 {
        self.fresh().fold(0.0, f32::max)
    }

    /// The middle value: what is usual, whatever the odd slow one does.
    pub fn usual(&self) -> f32 {
        let mut all: Vec<f32> = self.fresh().collect();
        all.sort_by(f32::total_cmp);
        all.get(all.len() / 2).copied().unwrap_or(0.0)
    }

    pub fn clear(&mut self) {
        self.recent.clear();
    }
}

/// The app's own measurements.
#[derive(Default)]
pub struct Diag {
    /// Time between one drawn window frame and the next.
    pub gap: Meter,
    /// Work done by our code for one window frame (the film and the blur included).
    pub work: Meter,
    /// mpv drawing one film frame into our texture.
    pub film: Meter,
    /// Time between film frames as they reach the screen.
    pub film_gap: Meter,
    /// The frosted-glass blur.
    pub blur: Meter,
    /// Questions asked of mpv in one window frame, and the time they took.
    pub asks: Meter,
    pub ask_count: u32,
    last_frame: Option<Instant>,
    last_film: Option<Instant>,
    /// Film frames drawn, and those that came noticeably early or late, since the film came on.
    pub film_frames: u64,
    pub uneven: u64,
}

impl Diag {
    pub fn frame_started(&mut self) {
        let now = Instant::now();
        if let Some(last) = self.last_frame.replace(now) {
            self.gap.add(now.duration_since(last).as_secs_f32() * 1000.0);
        }
    }

    pub fn frame_done(&mut self, asks: (u32, Duration)) {
        if let Some(started) = self.last_frame {
            self.work.add(started.elapsed().as_secs_f32() * 1000.0);
        }
        self.ask_count = asks.0;
        self.asks.add(asks.1.as_secs_f32() * 1000.0);
    }

    /// A film frame was drawn. `period`: the film's own time between frames, in milliseconds.
    pub fn film_drawn(&mut self, took: Duration, period: Option<f32>) {
        self.film.add(took.as_secs_f32() * 1000.0);
        let now = Instant::now();
        if let Some(last) = self.last_film.replace(now) {
            let gap = now.duration_since(last).as_secs_f32() * 1000.0;
            // Longer than this is a pause or a seek, not a late frame.
            if gap < 1000.0 {
                self.film_gap.add(gap);
                self.film_frames += 1;
                if period.is_some_and(|p| (gap - p).abs() > p * 0.6) {
                    self.uneven += 1;
                }
            }
        }
    }

    /// Start counting again: a film just came on screen.
    pub fn film_started(&mut self) {
        self.last_film = None;
        self.film_frames = 0;
        self.uneven = 0;
    }

    /// One line for the room check's report.
    pub fn line(&self) -> String {
        format!(
            "window {:.0}/s (work {:.1} ms, worst {:.1}) · film {:.1}/s (draw {:.1} ms, uneven {} of {}) · blur {:.0}/s ({:.1} ms) · mpv {} questions, {:.2} ms (worst {:.1})",
            self.gap.per_second(),
            self.work.average(),
            self.work.worst(),
            self.film.per_second(),
            self.film.average(),
            self.uneven,
            self.film_frames,
            self.blur.per_second(),
            self.blur.average(),
            self.ask_count,
            self.asks.average(),
            self.asks.worst(),
        )
    }
}

/// Memory this app is using, in megabytes: (in memory now, kept for itself alone).
/// The second one is what Task Manager and Activity Monitor show.
pub fn memory() -> Option<(u64, u64)> {
    memory_bytes().map(|(all, own)| (all / 1_048_576, own / 1_048_576))
}

#[cfg(any(target_os = "linux", target_os = "android"))]
fn memory_bytes() -> Option<(u64, u64)> {
    let text = std::fs::read_to_string("/proc/self/status").ok()?;
    let field = |name: &str| text.lines().find_map(|l| l.strip_prefix(name)?.trim().trim_end_matches("kB").trim().parse::<u64>().ok()).map(|kb| kb * 1024);
    Some((field("VmRSS:")?, field("RssAnon:")?))
}

#[cfg(windows)]
fn memory_bytes() -> Option<(u64, u64)> {
    use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let size = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    // SAFETY: a plain struct of numbers, and its true size is passed along with it.
    unsafe {
        let mut counters: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
        counters.cb = size;
        let ok = K32GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut counters).cast::<PROCESS_MEMORY_COUNTERS>(), size);
        (ok != 0).then_some((counters.WorkingSetSize as u64, counters.PrivateUsage as u64))
    }
}

#[cfg(target_os = "macos")]
fn memory_bytes() -> Option<(u64, u64)> {
    // rusage_info_v0 from <sys/resource.h>: a 16-byte id, then ten numbers.
    #[repr(C)]
    struct Usage {
        id: [u8; 16],
        numbers: [u64; 10],
    }
    unsafe extern "C" {
        fn proc_pid_rusage(pid: i32, flavor: i32, buffer: *mut Usage) -> i32;
    }
    let mut usage = Usage { id: [0; 16], numbers: [0; 10] };
    // SAFETY: flavour 0 fills exactly this struct.
    let status = unsafe { proc_pid_rusage(std::process::id() as i32, 0, &mut usage) };
    // The seventh number is the resident size, the eighth the "physical footprint".
    (status == 0).then_some((usage.numbers[6], usage.numbers[7]))
}

#[cfg(not(any(target_os = "linux", target_os = "android", windows, target_os = "macos")))]
fn memory_bytes() -> Option<(u64, u64)> {
    None
}

/// How many times a second the screen this window is on redraws, where the system says so.
#[cfg(windows)]
pub fn screen_rate() -> Option<u32> {
    use windows_sys::Win32::Graphics::Gdi::{DEVMODEW, ENUM_CURRENT_SETTINGS, EnumDisplaySettingsW, GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MONITORINFOEXW, MonitorFromWindow};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow;
    // SAFETY: plain structs of numbers, with their true sizes in them; no window means the main screen.
    unsafe {
        let screen = MonitorFromWindow(GetActiveWindow(), MONITOR_DEFAULTTOPRIMARY);
        let mut about: MONITORINFOEXW = std::mem::zeroed();
        about.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(screen, (&raw mut about).cast::<MONITORINFO>()) == 0 {
            return None;
        }
        let mut mode: DEVMODEW = std::mem::zeroed();
        mode.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
        // 0 and 1 mean "whatever the hardware does".
        (EnumDisplaySettingsW(about.szDevice.as_ptr(), ENUM_CURRENT_SETTINGS, &mut mode) != 0 && mode.dmDisplayFrequency > 1).then_some(mode.dmDisplayFrequency)
    }
}

#[cfg(not(windows))]
pub fn screen_rate() -> Option<u32> {
    None
}

/// Processor time this app has used so far, over all its threads.
#[cfg(any(target_os = "linux", target_os = "android"))]
pub fn processor_time() -> Duration {
    // Fields 14 and 15 of /proc/self/stat, in hundredths of a second, after the name in brackets.
    let ticks = std::fs::read_to_string("/proc/self/stat").ok().and_then(|text| {
        let rest = text.rsplit_once(')')?.1.split_whitespace().collect::<Vec<_>>();
        Some(rest.get(11)?.parse::<u64>().ok()? + rest.get(12)?.parse::<u64>().ok()?)
    });
    Duration::from_millis(ticks.unwrap_or(0) * 10)
}

#[cfg(windows)]
pub fn processor_time() -> Duration {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut made, mut ended, mut kernel, mut user) = (zero, zero, zero, zero);
    // SAFETY: four places to write to, all ours.
    unsafe { GetProcessTimes(GetCurrentProcess(), &mut made, &mut ended, &mut kernel, &mut user) };
    let of = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    Duration::from_nanos((of(kernel) + of(user)) * 100)
}

#[cfg(not(any(target_os = "linux", target_os = "android", windows)))]
pub fn processor_time() -> Duration {
    Duration::ZERO
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_meter_counts_averages_and_finds_the_worst() {
        let mut m = Meter::default();
        for ms in [1.0, 2.0, 9.0] {
            m.add(ms);
        }
        assert!((m.average() - 4.0).abs() < 0.001);
        assert_eq!((m.worst(), m.usual()), (9.0, 2.0));
        assert!((m.per_second() - 0.6).abs() < 0.001);
    }

    #[test]
    fn this_app_uses_some_memory() {
        if cfg!(any(windows, target_os = "linux", target_os = "macos")) {
            let (all, _) = memory().expect("memory is known here");
            assert!((1..100_000).contains(&all), "{all} MB");
        }
    }
}
