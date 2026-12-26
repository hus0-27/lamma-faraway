//! A small log on this computer, so that when Lamma closes or gets stuck there is something to
//! send: `lamma-log.txt` in Lamma's data folder.
//!
//! It holds what the app did in general words ("in the film", "left the room"), the graphics
//! card's name, and where a crash happened. Never a film, a name, a message, a folder or an
//! invite code: notes are fixed words from the code, and a crash's own words are cleaned first.
//! It stays on this computer; nothing sends it anywhere.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

pub const FILE_NAME: &str = "lamma-log.txt";
/// The last words of a run that ended on purpose.
const CLOSED: &str = "closed";
/// Longer than this inside one frame is worth a line.
const STUCK: Duration = Duration::from_secs(5);

struct Log {
    file: File,
    path: PathBuf,
}

static LOG: Mutex<Option<Log>> = Mutex::new(None);

/// Start the log in `folder`. `build` says which Lamma this is.
pub fn start(folder: &Path, build: &str) {
    let path = folder.join(FILE_NAME);
    let _ = std::fs::create_dir_all(folder);
    // Another window on the same profile may be writing here too: both only ever add lines.
    let before = std::fs::read_to_string(&path).unwrap_or_default();
    if before.len() > 64 * 1024 {
        // Keep the newest half, from a whole line on.
        let from = before.len() - 32 * 1024;
        let from = (from..before.len()).find(|i| before.is_char_boundary(*i)).unwrap_or(0);
        let kept = before[from..].split_once('\n').map_or("", |(_, rest)| rest);
        let _ = std::fs::write(&path, kept);
    }
    let Ok(file) = OpenOptions::new().create(true).append(true).open(&path) else { return };
    #[cfg(windows)]
    native::watch(&file);
    *LOG.lock().unwrap_or_else(|e| e.into_inner()) = Some(Log { file, path });
    note("");
    if before.lines().rev().find(|l| !l.trim().is_empty()).is_some_and(|last| !last.ends_with(CLOSED)) {
        note("(the time before this ended without closing properly)");
    }
    note(&format!("Lamma {build} opened on {}", std::env::consts::OS));
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let words = info.payload().downcast_ref::<&str>().map(|s| (*s).to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_default();
        let place = info.location().map_or(String::new(), |l| format!("{}:{}", short_path(l.file()), l.line()));
        let thread = std::thread::current().name().unwrap_or("a helper").to_string();
        note(&format!("CRASH in {thread} at {place}: {}", clean(&words)));
        usual(info);
    }));
    std::thread::Builder::new().name("lamma-watch".into()).spawn(watch).ok();
}

/// Where the log is, once started.
pub fn path() -> Option<PathBuf> {
    LOG.lock().ok()?.as_ref().map(|l| l.path.clone())
}

/// Add a line. Only fixed words and numbers: never anything about the film or the people.
pub fn note(words: &str) {
    // `try_lock`: a crash while another line is being written must not wait for ever.
    let Ok(mut log) = LOG.try_lock() else { return };
    let Some(log) = log.as_mut() else { return };
    let line = if words.is_empty() { "\n".to_string() } else { format!("{}  {words}\n", chrono::Local::now().format("%Y-%m-%d %H:%M:%S")) };
    let _ = log.file.write_all(line.as_bytes());
}

/// The app is closing on purpose.
pub fn closed() {
    note(CLOSED);
}

/// An error's own words, without anything private: whatever it quotes is taken out, and so is
/// anything that looks like a folder.
pub fn clean(words: &str) -> String {
    let quote = |c: char| "\"'`“”‘’".contains(c);
    let words = match (words.find(quote), words.rfind(quote)) {
        (Some(a), Some(b)) if a < b => {
            let after = words[b..].chars().next().map_or(b, |c| b + c.len_utf8());
            format!("{}…{}", &words[..a], &words[after..])
        }
        _ => words.to_string(),
    };
    let words: Vec<&str> = words.split_whitespace().map(|w| if w.contains(['/', '\\']) { "…" } else { w }).collect();
    words.join(" ").chars().take(200).collect()
}

/// "C:\Users\x\.cargo\...\egui-0.31.1\src\context.rs" is only worth its last parts.
fn short_path(path: &str) -> String {
    let parts: Vec<&str> = path.split(['/', '\\']).collect();
    parts[parts.len().saturating_sub(3)..].join("/")
}

// ---------------------------------------------------------------------------
// Getting stuck

/// When the frame being drawn began (milliseconds since the start), or 0 between frames.
static BUSY_SINCE: AtomicU64 = AtomicU64::new(0);
/// A file window of the system's own is open: waiting is what it is for.
static WAITING: AtomicBool = AtomicBool::new(false);

fn now_ms() -> u64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64 + 1
}

/// The app began (true) or finished (false) working on a frame.
pub fn busy(on: bool) {
    BUSY_SINCE.store(if on { now_ms() } else { 0 }, Ordering::Relaxed);
}

/// Run something that waits for the person, such as choosing a file.
pub fn waiting<T>(ask: impl FnOnce() -> T) -> T {
    WAITING.store(true, Ordering::Relaxed);
    let answer = ask();
    WAITING.store(false, Ordering::Relaxed);
    if BUSY_SINCE.load(Ordering::Relaxed) != 0 {
        busy(true);
    }
    answer
}

fn watch() {
    let mut told = 0;
    loop {
        std::thread::sleep(Duration::from_secs(1));
        let since = BUSY_SINCE.load(Ordering::Relaxed);
        if since == 0 || WAITING.load(Ordering::Relaxed) {
            continue;
        }
        if since != told && now_ms().saturating_sub(since) > STUCK.as_millis() as u64 {
            told = since;
            note("STUCK: one frame has taken more than 5 seconds");
        }
    }
}

// ---------------------------------------------------------------------------
// Crashes outside our own code (the video player, the graphics driver)

#[cfg(windows)]
mod native {
    use std::fs::File;
    use std::io::Write;
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicBool, Ordering};
    use windows_sys::Win32::System::Diagnostics::Debug::{EXCEPTION_POINTERS, SetUnhandledExceptionFilter};
    use windows_sys::Win32::System::LibraryLoader::{GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, GetModuleFileNameW, GetModuleHandleExW};

    static FILE: OnceLock<File> = OnceLock::new();
    static ONCE: AtomicBool = AtomicBool::new(false);

    /// Have Windows tell us about a crash on its way out.
    pub fn watch(file: &File) {
        if let Ok(file) = file.try_clone() {
            if FILE.set(file).is_ok() {
                // SAFETY: the function lives as long as the program.
                unsafe { SetUnhandledExceptionFilter(Some(crashed)) };
            }
        }
    }

    /// Writes one line: what kind of crash, and in which file of the program. The app is broken
    /// at this point, so nothing here asks for memory or waits for a lock.
    unsafe extern "system" fn crashed(info: *const EXCEPTION_POINTERS) -> i32 {
        const GO_ON: i32 = 0; // let Windows end the app as it would have
        if ONCE.swap(true, Ordering::SeqCst) {
            return GO_ON;
        }
        // SAFETY: Windows hands over valid pointers here, and each one is checked before use.
        unsafe {
            let Some(record) = info.as_ref().and_then(|i| i.ExceptionRecord.as_ref()) else { return GO_ON };
            let address = record.ExceptionAddress as usize;
            let mut module = std::ptr::null_mut();
            let mut name = [0u16; 300];
            let mut length = 0;
            if GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, address as *const u16, &mut module) != 0 {
                length = GetModuleFileNameW(module, name.as_mut_ptr(), name.len() as u32) as usize;
            }
            // Only the file's own name, not the folder it is in.
            let path = &name[..length.min(name.len())];
            let from = path.iter().rposition(|c| *c == u16::from(b'\\')).map_or(0, |i| i + 1);
            let mut own = [b'?'; 64];
            let mut n = 0;
            for c in path[from..].iter().take(own.len()) {
                own[n] = if (0x20..0x7f).contains(c) { *c as u8 } else { b'_' };
                n += 1;
            }
            let own = std::str::from_utf8(&own[..n]).unwrap_or("?");
            let mut line = [0u8; 200];
            let mut out = std::io::Cursor::new(&mut line[..]);
            let _ = writeln!(out, "CRASH outside Lamma's own code: {:#010x} in {}+{:#x}", record.ExceptionCode as u32, if own.is_empty() { "an unknown place" } else { own }, address.wrapping_sub(module as usize));
            let end = out.position() as usize;
            if let Some(mut file) = FILE.get() {
                let _ = file.write_all(&line[..end]);
            }
        }
        GO_ON
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_crash_says_is_cleaned_of_anything_private() {
        assert_eq!(clean("byte index 3 is not a char boundary; it is inside 'é' (bytes 2..4) of `Amélie (2001) it's`"), "byte index 3 is not a char boundary; it is inside …");
        assert_eq!(clean("could not open C:\\Users\\Karim\\Videos\\film.mkv now"), "could not open … now");
        assert_eq!(clean("index out of bounds: the len is 0 but the index is 4"), "index out of bounds: the len is 0 but the index is 4");
        assert_eq!(short_path("C:\\Users\\r\\.cargo\\registry\\egui-0.31.1\\src\\context.rs"), "egui-0.31.1/src/context.rs");
    }

    /// The video player or the graphics driver crashing: this test runs itself a second time,
    /// and that second run breaks on purpose.
    #[cfg(windows)]
    #[test]
    fn a_crash_outside_our_own_code_is_written_down() {
        if let Some(folder) = std::env::var_os("LAMMA_TEST_CRASH") {
            start(Path::new(&folder), "test");
            // SAFETY: none, that is the point: nothing lives at this address. (No "has stopped
            // working" window either: nobody is there to press its button.)
            unsafe { windows_sys::Win32::System::Diagnostics::Debug::SetErrorMode(windows_sys::Win32::System::Diagnostics::Debug::SEM_NOGPFAULTERRORBOX) };
            unsafe { std::ptr::read_volatile(std::ptr::without_provenance::<u8>(64)) };
            return;
        }
        let folder = std::env::temp_dir().join(format!("lamma-crash-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let me = std::env::current_exe().unwrap();
        let mut second = std::process::Command::new(me).args(["--exact", "report::tests::a_crash_outside_our_own_code_is_written_down"]).env("LAMMA_TEST_CRASH", &folder).spawn().unwrap();
        // The line is there at once; some systems then keep the broken program for a while.
        let mut text = String::new();
        for _ in 0..100 {
            std::thread::sleep(Duration::from_millis(100));
            text = std::fs::read_to_string(folder.join(FILE_NAME)).unwrap_or_default();
            if text.contains("CRASH") {
                break;
            }
        }
        let _ = second.kill();
        let _ = second.wait();
        assert!(text.contains("CRASH outside Lamma's own code: 0xc0000005 in ") && text.contains(".exe+0x"), "{text}");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_log_says_how_the_last_time_ended_and_what_went_wrong() {
        let folder = std::env::temp_dir().join(format!("lamma-log-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(FILE_NAME), "2026-12-24 20:00:00  in the film\n").unwrap();
        start(&folder, "test");
        let _ = std::thread::spawn(|| panic!("no such film: {}", "'Secret Title.mkv'")).join();
        note("left the room");
        closed();
        let text = std::fs::read_to_string(folder.join(FILE_NAME)).unwrap();
        assert!(text.contains("ended without closing properly"), "{text}");
        assert!(text.contains("CRASH in a helper at") && text.contains("report.rs:"), "{text}");
        assert!(!text.contains("Secret"), "{text}");
        assert!(text.trim_end().ends_with("closed"), "{text}");
        let _ = std::fs::remove_dir_all(&folder);
    }
}
