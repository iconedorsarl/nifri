//! One task on its own thread: start the brain if none answers, connect,
//! ask for consent before the first frame, send the request and follow it.
//! Everything the window must show goes through `Ui`, which posts a message
//! to the window so it wakes up.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use nifri_client_core::consent::{self, Gate};
use nifri_client_core::fakes;
use nifri_client_core::privacy::{CaptureScope, private_display};
use nifri_client_core::protocol::Mode;
use nifri_client_core::runner::FAKE_TARGET;
use nifri_client_core::transport::WsTransport;
use nifri_client_core::{Client, ClientConfig, disclosure, owner};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use crate::app_session::{AppEvent, Ending, Watcher, follow};
use crate::{CLIENT_NAME, brain, hooks, win};

/// The window's message for "something arrived from the task thread".
pub const WM_TASK: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 1;

/// What the task thread tells the window.
pub enum Msg {
    /// Before the session: "Starting the brain", "Connecting".
    Status(String),
    /// A line to show as information (what is shared, with whom).
    Note(String),
    Event(AppEvent),
    /// Ask before sharing the screen; answer on `reply`.
    Consent {
        question: String,
        reply: Sender<bool>,
    },
    /// Ask before a risky command; no answer within `seconds` is a no.
    Confirm {
        summary: String,
        seconds: f64,
        reply: Sender<bool>,
    },
    Ended(Ending),
}

/// The request the window sends.
#[derive(Clone)]
pub struct Request {
    pub text: String,
    pub mode: Mode,
    /// The app to work in (Background mode): its executable name.
    pub app: Option<String>,
    pub brain: String,
    /// The fake backends: a test image instead of the screen, nothing posted.
    pub fake: bool,
}

/// Sends to the window and wakes it.
#[derive(Clone)]
pub struct Ui {
    tx: Sender<Msg>,
    hwnd: isize,
}

impl Ui {
    pub fn new(tx: Sender<Msg>, hwnd: HWND) -> Self {
        Ui {
            tx,
            hwnd: hwnd.0 as isize,
        }
    }
    pub fn send(&self, m: Msg) {
        if self.tx.send(m).is_ok() {
            // SAFETY: posting to our own window; a closed window ignores it.
            unsafe {
                let _ = PostMessageW(Some(HWND(self.hwnd as *mut _)), WM_TASK, WPARAM(0), LPARAM(0));
            }
        }
    }
}

/// Run one task to its end. `stop` is the window's Stop button.
pub fn run(req: Request, ui: Ui, stop: Arc<AtomicBool>) {
    let ending = match task(&req, &ui, &stop) {
        Ok(e) => e,
        Err(e) => Ending::Failed(e),
    };
    ui.send(Msg::Ended(ending));
}

fn task(req: &Request, ui: &Ui, stop: &Arc<AtomicBool>) -> Result<Ending, String> {
    win::init()?;
    let mut brain_url = req.brain.clone();
    let mut owner_token = None;
    let mut _started = None;
    if !req.fake {
        ui.send(Msg::Status(
            crate::lang::tr("Démarrage du cerveau", "Starting the brain").into(),
        ));
        let exe = std::env::current_exe().unwrap_or_default();
        let ensured = brain::ensure(&req.brain, &exe, brain::START_WAIT).map_err(crate::explain)?;
        brain_url = ensured.url;
        owner_token = ensured.owner_token;
        _started = ensured.started;
    }
    ui.send(Msg::Status(crate::lang::tr("Connexion", "Connecting").into()));

    let mut cfg = ClientConfig::new(CLIENT_NAME);
    cfg.owner_token = owner_token.or_else(|| owner::from_env(&brain_url));
    cfg.mode = req.mode;
    let target = match (&req.app, req.fake) {
        (Some(_), true) => Some(FAKE_TARGET),
        (Some(name), false) => Some(win::find_target(name)?),
        (None, _) => None,
    };
    let backends = if req.fake {
        fakes::backends(target).0
    } else {
        win::backends(target, req.mode == Mode::Background)?
    };
    if let (Some(name), Some(binding)) = (&req.app, target) {
        // The display the app's windows are on (as the command-line client).
        let display = match backends.capture.displays().as_slice() {
            [] => return Err("no display".into()),
            [only] => only.id,
            displays => private_display(binding, displays, &backends.capture.windows())
                .ok_or_else(|| format!("no visible window of {name} on any display"))?,
        };
        cfg.scope = CaptureScope::Private {
            display,
            binding,
            name: name.clone(),
        };
    }
    let monitor = if req.fake {
        None
    } else {
        Some(win::monitor::Monitor::start()?)
    };

    let t = WsTransport::connect(&brain_url, Duration::from_secs(5))?;
    let mut c = Client::new(cfg, t, backends);
    let stop_flag = stop.clone();
    c.set_user_monitor(Box::new(move || {
        let mut events = monitor.as_ref().map(|m| m.drain()).unwrap_or_default();
        if stop_flag.swap(false, Ordering::SeqCst) {
            // The Stop button is Esc twice.
            events.extend(hooks::hooks_lost(win::monitor::now()));
        }
        events
    }));
    let created = c.start(Duration::from_secs(5))?;
    ui.send(Msg::Note(disclosure::line(&created, &disclosure::env_base_url)));

    if !req.fake {
        let asker = ui.clone();
        let mut gate = Gate::new(
            consent::default_path(),
            false,
            Box::new(move |question: &str| {
                let (tx, rx) = channel();
                asker.send(Msg::Consent {
                    question: crate::app_session::plain_question(question),
                    reply: tx,
                });
                // A closed window is a no.
                Some(if rx.recv().unwrap_or(false) {
                    "\n".into()
                } else {
                    "n\n".into()
                })
            }),
        );
        let mut recipients = disclosure::recipients(&created, &disclosure::env_base_url);
        recipients.extend(disclosure::brain_recipient(&brain_url));
        let notes = ui.clone();
        gate.check(&recipients, &mut |line| notes.send(Msg::Note(line)))?;
    }

    let asker = ui.clone();
    c.set_confirm_hook(Box::new(move |r| {
        let (tx, rx) = channel();
        asker.send(Msg::Confirm {
            summary: r.summary.clone(),
            seconds: r.countdown_s,
            reply: tx,
        });
        rx.recv_timeout(Duration::from_secs_f64(r.countdown_s.clamp(1.0, 300.0)))
            .unwrap_or(false)
    }));

    if !c.capture_once()? {
        ui.send(Msg::Note(
            crate::lang::tr(
                "Le premier coup d'œil à l'écran n'a rien envoyé.",
                "The first look at the screen sent nothing.",
            )
            .into(),
        ));
    }
    c.send_text(&req.text)?;
    let mut watcher = Watcher::new(req.mode);
    let events = ui.clone();
    let ending = follow(&mut c, &mut watcher, Duration::from_secs(300), &mut |e| {
        events.send(Msg::Event(e))
    });
    c.release_input();
    for hint in c.refusal_hints() {
        ui.send(Msg::Note(hint));
    }
    Ok(ending)
}
