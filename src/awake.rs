//! Keeps the computer from falling asleep while a film is on its way to or from it. The
//! screen may still go dark.

#[derive(Default)]
pub struct Awake {
    on: bool,
    #[cfg(target_os = "macos")]
    helper: Option<std::process::Child>,
}

impl Awake {
    pub fn set(&mut self, on: bool) {
        if on == self.on {
            return;
        }
        self.on = on;
        #[cfg(target_os = "macos")]
        {
            use std::process::{Command, Stdio};
            if let Some(mut helper) = self.helper.take() {
                let _ = helper.kill();
                let _ = helper.wait();
            }
            if on {
                // The Mac's own tool for it; it also ends by itself when Lamma does.
                let me = std::process::id().to_string();
                self.helper = Command::new("/usr/bin/caffeinate").args(["-i", "-w", &me]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok();
            }
        }
        #[cfg(windows)]
        {
            #[link(name = "kernel32")]
            unsafe extern "system" {
                fn SetThreadExecutionState(flags: u32) -> u32;
            }
            const CONTINUOUS: u32 = 0x8000_0000;
            const SYSTEM_REQUIRED: u32 = 1;
            // SAFETY: takes flags only. It counts for this thread, which lives as long as the window.
            unsafe { SetThreadExecutionState(if on { CONTINUOUS | SYSTEM_REQUIRED } else { CONTINUOUS }) };
        }
    }
}
