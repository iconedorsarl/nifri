//! The Nifri app for Windows (`nifri-app.exe`): a window to ask, follow and
//! stop a task, and the on-screen companion. Windows only.
//!
//! ```text
//! nifri-app [--brain ws://127.0.0.1:8765/v1/session] [--fake]
//!           [--ask TEXT] [--mode dry-run|background|guide] [--app NAME]
//!           [--show-in-captures] [--theme light|dark] [--lang fr|en]
//! ```
//!
//! French by default; `--lang en` (or `NIFRI_LANG=en`) shows it in English.
//!
//! ```text
//! ```
//!
//! `--fake` sends a test image instead of the screen and posts nothing;
//! `--ask` starts a task at launch (demos and screenshots). Nifri's windows
//! are left out of every screen capture (so the model never sees them);
//! `--show-in-captures` keeps them in, for screenshots of Nifri itself.

mod apps;
mod companion;
mod icon;
mod paint;
mod window;
mod worker;

use nifri_client_core::protocol::{DEFAULT_BRAIN_URL, Mode};

pub fn main() -> i32 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut opts = window::Options {
        brain: DEFAULT_BRAIN_URL.into(),
        fake: false,
        ask: None,
        mode: Mode::DryRun,
        app: None,
        capturable: false,
        theme: None,
    };
    crate::lang::set(crate::lang::parse(std::env::var("NIFRI_LANG").ok().as_deref()));
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        let mut value = || it.next().cloned().unwrap_or_default();
        match flag.as_str() {
            "--brain" => opts.brain = value(),
            "--fake" => opts.fake = true,
            "--ask" => opts.ask = Some(value()).filter(|s| !s.trim().is_empty()),
            "--mode" => {
                opts.mode = Mode::parse(&value())
                    .filter(|m| *m != Mode::Drive)
                    .unwrap_or(Mode::DryRun)
            }
            "--app" => opts.app = Some(value()).filter(|s| !s.is_empty()),
            "--show-in-captures" => opts.capturable = true,
            "--theme" => opts.theme = Some(value() == "dark"),
            "--lang" => crate::lang::set(crate::lang::parse(Some(&value()))),
            _ => {}
        }
    }
    // The brain this app starts writes its messages (say, done) in the
    // app's language, unless the user chose one for it.
    if crate::lang::get() == crate::lang::Lang::Fr && std::env::var_os("NIFRI_STT_LANGUAGE").is_none() {
        // SAFETY: at startup, before any other thread of this process exists.
        unsafe { std::env::set_var("NIFRI_STT_LANGUAGE", "fr") };
    }
    window::run(opts)
}
