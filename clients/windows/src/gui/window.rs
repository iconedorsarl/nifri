//! The Nifri window: ask for something, pick a mode (and the app, in
//! Background), follow the task step by step, answer Nifri's questions, stop.
//! Drawn with Direct2D; the text field is our own (typing, editing, paste).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use nifri_client_core::protocol::Mode;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
use windows::Win32::System::Registry::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

use super::companion::{Companion, Look, look_for};
use super::paint::{Kit, Palette, Pen, base, pt, rect};
use super::worker::{self, Msg, Request, Ui, WM_TASK};
use crate::app_session::{self, AppEvent, Ending, StepState};
use crate::lang::tr;

const WIDTH: f32 = 440.0;
const HEIGHT: f32 = 640.0;
const PAD: f32 = 22.0;
const TIMER: usize = 1;
const HOTKEY: i32 = 1;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Hit {
    Field,
    Send,
    Stop,
    Mode(Mode),
    PickApp,
    Allow,
    Deny,
}

enum PromptKind {
    Consent,
    Confirm,
}

struct Prompt {
    kind: PromptKind,
    text: String,
    /// What a confirmation lands on, when the brain names it.
    detail: Option<String>,
    deadline: Option<Instant>,
    /// When the question appeared: clicks on its buttons count only after
    /// ARM, so a click meant for another window cannot answer it.
    shown: Instant,
    reply: Sender<bool>,
}

struct Step {
    id: String,
    text: String,
    state: StepState,
}

pub struct Options {
    pub brain: String,
    pub fake: bool,
    /// Type this into the field and start it at once (screenshots, demos).
    pub ask: Option<String>,
    pub mode: Mode,
    pub app: Option<String>,
    /// Keep Nifri's windows in screen captures (screenshots of Nifri).
    pub capturable: bool,
    /// Light or dark (true); None follows the Windows app theme.
    pub theme: Option<bool>,
}

struct App {
    hwnd: HWND,
    kit: Kit,
    palette: Palette,
    rt: Option<ID2D1HwndRenderTarget>,
    scale: f32,
    // The field.
    input: Vec<char>,
    caret: usize,
    all: bool,
    focused: bool,
    blink: Instant,
    // Choices.
    mode: Mode,
    app: Option<String>,
    // The task.
    running: bool,
    stop: Arc<AtomicBool>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    status: Option<String>,
    title: Option<String>,
    started: Option<Instant>,
    finished: Option<Duration>,
    steps: Vec<Step>,
    notes: usize,
    prompt: Option<Prompt>,
    ending: Option<Ending>,
    // Input.
    hits: Vec<(D2D_RECT_F, Hit)>,
    hover: Option<Hit>,
    companion: Option<Companion>,
    last_tick: u128,
    opts: Options,
}

fn dark_theme() -> bool {
    let mut value: u32 = 1;
    let mut size = 4u32;
    // SAFETY: a DWORD read into a local.
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut u32 as *mut _),
            Some(&mut size),
        )
    };
    r.is_ok() && value == 0
}

pub fn run(opts: Options) -> i32 {
    // SAFETY: process-wide setting before any window.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let kit = match Kit::new() {
        Ok(k) => k,
        Err(e) => {
            message(&format!(
                "{}: {e}",
                tr("Nifri ne peut pas dessiner sa fenêtre", "Nifri cannot draw its window")
            ));
            return 1;
        }
    };
    let (tx, rx) = channel();
    let mut app = Box::new(App {
        hwnd: HWND::default(),
        companion: Companion::new(&kit, !opts.capturable).ok(),
        kit,
        palette: Palette::new(opts.theme.unwrap_or_else(dark_theme)),
        rt: None,
        scale: 1.0,
        input: opts.ask.clone().unwrap_or_default().chars().collect(),
        caret: opts.ask.as_ref().map_or(0, |a| a.chars().count()),
        all: false,
        focused: true,
        blink: Instant::now(),
        mode: opts.mode,
        app: opts.app.clone(),
        running: false,
        stop: Arc::new(AtomicBool::new(false)),
        tx,
        rx,
        status: None,
        title: None,
        started: None,
        finished: None,
        steps: Vec::new(),
        notes: 0,
        prompt: None,
        ending: None,
        hits: Vec::new(),
        hover: None,
        last_tick: 0,
        opts,
    });
    // SAFETY: window creation; the App box outlives the window (it is only
    // dropped after the message loop ends) and its pointer is the user data.
    unsafe {
        let Ok(instance) = GetModuleHandleW(None) else { return 1 };
        let class = w!("NifriWindow");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wndproc),
            hInstance: instance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hIcon: super::icon::make(&app.kit, 32).unwrap_or_default(),
            hIconSm: super::icon::make(&app.kit, 16).unwrap_or_default(),
            lpszClassName: class,
            ..Default::default()
        };
        RegisterClassExW(&wc);
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let ptr: *mut App = &mut *app;
        let Ok(hwnd) = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class,
            w!("Nifri"),
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            100,
            100,
            None,
            None,
            Some(instance.into()),
            Some(ptr as *const _),
        ) else {
            return 1;
        };
        app.hwnd = hwnd;
        let dpi = GetDpiForWindow(hwnd);
        app.scale = dpi as f32 / 96.0;
        place(hwnd, dpi);
        let dark = windows::core::BOOL::from(app.palette.dark);
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as *const _, 4);
        let round = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as *const _, 4);
        // The model never sees Nifri's own window.
        if !app.opts.capturable {
            let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
        }
        let _ = RegisterHotKey(Some(hwnd), HOTKEY, MOD_CONTROL | MOD_NOREPEAT, VK_SPACE.0 as u32);
        SetTimer(Some(hwnd), TIMER, 16, None);
        let _ = ShowWindow(hwnd, SW_SHOW);
        if app.opts.ask.is_some() {
            app.submit();
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    0
}

/// Size the window for its DPI, near the bottom right of the work area.
fn place(hwnd: HWND, dpi: u32) {
    let s = dpi as f32 / 96.0;
    let mut r = RECT {
        left: 0,
        top: 0,
        right: (WIDTH * s) as i32,
        bottom: (HEIGHT * s) as i32,
    };
    // SAFETY: plain window metrics for our own window.
    unsafe {
        let _ = AdjustWindowRectExForDpi(
            &mut r,
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
            false,
            WINDOW_EX_STYLE::default(),
            dpi,
        );
        let mut work = RECT::default();
        let _ = SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut work as *mut _ as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let margin = (24.0 * s) as i32;
        let _ = SetWindowPos(
            hwnd,
            None,
            work.right - w - margin,
            work.bottom - h - margin,
            w,
            h,
            SWP_NOZORDER,
        );
    }
}

fn message(text: &str) {
    let wide: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
    // SAFETY: a modal box with our own strings.
    unsafe {
        MessageBoxW(None, PCWSTR(wide.as_ptr()), w!("Nifri"), MB_OK | MB_ICONERROR);
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // SAFETY: the user data is the App the window was created with; the
    // message loop runs on this thread only.
    unsafe {
        if msg == WM_NCCREATE {
            let cs = &*(lp.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut App;
        if ptr.is_null() {
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        let app = &mut *ptr;
        app.hwnd = hwnd;
        match msg {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                BeginPaint(hwnd, &mut ps);
                app.paint();
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_SIZE => {
                if let Some(rt) = &app.rt {
                    let size = D2D_SIZE_U {
                        width: (lp.0 & 0xFFFF) as u32,
                        height: ((lp.0 >> 16) & 0xFFFF) as u32,
                    };
                    let _ = rt.Resize(&size);
                }
                LRESULT(0)
            }
            WM_DPICHANGED => {
                let dpi = (wp.0 & 0xFFFF) as u32;
                app.scale = dpi as f32 / 96.0;
                app.rt = None;
                let r = &*(lp.0 as *const RECT);
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                app.redraw();
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_LBUTTONDOWN => {
                let (x, y) = app.dips(lp);
                app.click(x, y);
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                let (x, y) = app.dips(lp);
                let hover = app.hit(x, y);
                if hover != app.hover {
                    app.hover = hover;
                    app.redraw();
                }
                LRESULT(0)
            }
            WM_SETCURSOR if (lp.0 & 0xFFFF) as u32 == HTCLIENT => {
                let cursor = match app.hover {
                    Some(Hit::Field) => IDC_IBEAM,
                    Some(_) => IDC_HAND,
                    None => IDC_ARROW,
                };
                SetCursor(LoadCursorW(None, cursor).ok());
                LRESULT(1)
            }
            WM_CHAR => {
                app.on_char(wp.0 as u32);
                LRESULT(0)
            }
            WM_KEYDOWN => {
                app.on_key(wp.0 as u16);
                LRESULT(0)
            }
            WM_SETFOCUS | WM_KILLFOCUS => {
                app.focused = msg == WM_SETFOCUS;
                app.redraw();
                LRESULT(0)
            }
            WM_TIMER => {
                app.on_timer();
                LRESULT(0)
            }
            WM_HOTKEY => {
                let _ = ShowWindow(hwnd, SW_RESTORE);
                let _ = SetForegroundWindow(hwnd);
                LRESULT(0)
            }
            m if m == WM_TASK => {
                app.drain();
                LRESULT(0)
            }
            WM_DESTROY => {
                app.stop.store(true, Ordering::SeqCst);
                if let Some(p) = app.prompt.take() {
                    let _ = p.reply.send(false);
                }
                let _ = KillTimer(Some(hwnd), TIMER);
                let _ = UnregisterHotKey(Some(hwnd), HOTKEY);
                app.companion = None;
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

impl App {
    fn dips(&self, lp: LPARAM) -> (f32, f32) {
        let x = (lp.0 & 0xFFFF) as i16 as f32;
        let y = ((lp.0 >> 16) & 0xFFFF) as i16 as f32;
        (x / self.scale, y / self.scale)
    }

    fn redraw(&self) {
        // SAFETY: invalidating our own window.
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        self.hits
            .iter()
            .rev()
            .find(|(r, _)| x >= r.left && x <= r.right && y >= r.top && y <= r.bottom)
            .map(|(_, h)| *h)
    }

    fn click(&mut self, x: f32, y: f32) {
        // SAFETY: keyboard focus to our own window.
        unsafe {
            let _ = SetFocus(Some(self.hwnd));
        }
        match self.hit(x, y) {
            Some(Hit::Field) => {
                self.all = false;
                self.caret = self.input.len();
            }
            Some(Hit::Send) => self.submit(),
            Some(Hit::Stop) => {
                self.stop.store(true, Ordering::SeqCst);
                self.status = Some(tr("Arrêt en cours", "Stopping").into());
            }
            Some(Hit::Mode(m)) if !self.running => self.mode = m,
            Some(Hit::PickApp) if !self.running => self.pick_app(),
            // A yes needs a click on the button once the question has been
            // on screen for ARM; no key answers yes.
            Some(Hit::Allow) if self.prompt.as_ref().is_some_and(|p| p.shown.elapsed() >= ARM) => self.answer(true),
            Some(Hit::Allow) => {}
            Some(Hit::Deny) => self.answer(false),
            _ => {}
        }
        self.redraw();
    }

    fn answer(&mut self, yes: bool) {
        if let Some(p) = self.prompt.take() {
            let _ = p.reply.send(yes);
            if let PromptKind::Confirm = p.kind {
                // A yes shows as the step itself once it runs; a no leaves a trace.
                if !yes {
                    self.add_step(
                        format!("confirm-{}", self.steps.len()),
                        format!("{} \u{2014} you said no", p.text),
                        StepState::Failed,
                    );
                }
                if let Some(c) = &mut self.companion {
                    c.set(Look::Working, tr("En cours", "Working"));
                }
            }
        }
        self.redraw();
    }

    fn submit(&mut self) {
        let text: String = self.input.iter().collect::<String>().trim().to_string();
        if self.running || text.is_empty() {
            return;
        }
        if self.mode == Mode::Background && self.app.is_none() {
            self.pick_app();
            if self.app.is_none() {
                return;
            }
        }
        self.running = true;
        self.stop.store(false, Ordering::SeqCst);
        self.title = Some(text.clone());
        self.started = Some(Instant::now());
        self.finished = None;
        self.steps.clear();
        self.notes = 0;
        self.ending = None;
        self.status = Some(tr("Démarrage", "Starting").into());
        self.add_step(
            "heard".into(),
            format!("{} \u{201c}{text}\u{201d}", tr("Demandé :", "Asked")),
            StepState::Done,
        );
        self.input.clear();
        self.caret = 0;
        if let Some(c) = &mut self.companion {
            c.set(Look::Thinking, tr("Réflexion", "Thinking"));
        }
        let req = Request {
            text,
            mode: self.mode,
            app: if self.mode == Mode::Background {
                self.app.clone()
            } else {
                None
            },
            brain: self.opts.brain.clone(),
            fake: self.opts.fake,
        };
        let ui = Ui::new(self.tx.clone(), self.hwnd);
        let stop = self.stop.clone();
        let _ = std::thread::Builder::new()
            .name("nifri-task".into())
            .spawn(move || worker::run(req, ui, stop));
        self.redraw();
    }

    fn add_step(&mut self, id: String, text: String, state: StepState) {
        match self.steps.iter_mut().find(|s| s.id == id) {
            Some(s) => {
                s.text = text;
                s.state = state;
            }
            None => self.steps.push(Step { id, text, state }),
        }
    }

    fn drain(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Status(s) => self.status = Some(s),
                Msg::Note(n) => {
                    self.notes += 1;
                    let id = format!("note-{}", self.notes);
                    self.add_step(id, app_session::plain_note(&n), StepState::Info);
                }
                Msg::Event(AppEvent::Label(l)) => {
                    let look = look_for(&l);
                    let l = app_session::plain_label(&l);
                    if let Some(c) = &mut self.companion {
                        c.set(look, &l);
                    }
                    self.status = Some(l);
                }
                Msg::Event(AppEvent::Step { id, text, state }) => self.add_step(id, text, state),
                Msg::Event(AppEvent::Point { x, y }) => {
                    if let Some(c) = &mut self.companion {
                        if c.look() == Look::Thinking {
                            c.set(Look::Working, tr("En cours", "Working"));
                        }
                        c.fly_to(x, y);
                    }
                }
                Msg::Consent { question, reply } => {
                    self.status = Some(tr("En attente de vous", "Waiting for you").into());
                    self.prompt = Some(Prompt {
                        kind: PromptKind::Consent,
                        text: question,
                        detail: None,
                        deadline: None,
                        shown: Instant::now(),
                        reply,
                    });
                    raise(self.hwnd);
                }
                Msg::Confirm {
                    summary,
                    seconds,
                    reply,
                } => {
                    self.status = Some(tr("En attente de vous", "Waiting for you").into());
                    let (summary, detail) = app_session::plain_confirm(&summary);
                    if let Some(c) = &mut self.companion {
                        c.set(Look::Waiting, &format!("{summary}?"));
                    }
                    raise(self.hwnd);
                    self.prompt = Some(Prompt {
                        kind: PromptKind::Confirm,
                        text: summary,
                        detail,
                        deadline: Some(Instant::now() + Duration::from_secs_f64(seconds)),
                        shown: Instant::now(),
                        reply,
                    });
                }
                Msg::Ended(e) => {
                    self.running = false;
                    self.prompt = None;
                    self.finished = self.started.map(|s| s.elapsed());
                    self.status = None;
                    if let Some(c) = &mut self.companion {
                        match &e {
                            Ending::Done => c.set(Look::Done, tr("Terminé", "Done")),
                            Ending::StoppedByYou => c.set(Look::Hidden, ""),
                            Ending::Failed(_) => c.set(Look::Error, tr("Impossible de finir", "Can't finish this")),
                        }
                    }
                    self.ending = Some(e);
                }
            }
        }
        self.redraw();
    }

    fn on_timer(&mut self) {
        if let Some(c) = &mut self.companion {
            c.tick(&self.kit, &self.palette);
        }
        if let Some(p) = &self.prompt
            && p.deadline.is_some_and(|d| Instant::now() >= d)
        {
            self.answer(false);
        }
        // Caret blink, the elapsed time and the countdown.
        let blink_phase = self.blink.elapsed().as_millis() / 530;
        if self.focused || self.running || self.prompt.is_some() {
            let now = blink_phase + self.started.map_or(0, |s| s.elapsed().as_millis() / 250);
            if now != self.last_tick {
                self.last_tick = now;
                self.redraw();
            }
        }
    }

    // ---------------------------------------------------------------- field

    fn on_char(&mut self, c: u32) {
        self.blink = Instant::now();
        match c {
            0x08 => {
                // Backspace
                if self.all {
                    self.input.clear();
                    self.caret = 0;
                } else if self.caret > 0 {
                    self.caret -= 1;
                    self.input.remove(self.caret);
                }
                self.all = false;
            }
            0x0D => self.submit(),
            0x01 => self.all = true, // Ctrl+A
            0x16 => self.paste(),    // Ctrl+V
            0x1B => {}
            c if c >= 0x20 => {
                if let Some(ch) = char::from_u32(c) {
                    if self.all {
                        self.input.clear();
                        self.caret = 0;
                        self.all = false;
                    }
                    self.input.insert(self.caret, ch);
                    self.caret += 1;
                }
            }
            _ => {}
        }
        self.redraw();
    }

    fn on_key(&mut self, vk: u16) {
        self.blink = Instant::now();
        let n = self.input.len();
        match VIRTUAL_KEY(vk) {
            VK_LEFT => self.caret = if self.all { 0 } else { self.caret.saturating_sub(1) },
            VK_RIGHT => self.caret = if self.all { n } else { (self.caret + 1).min(n) },
            VK_HOME => self.caret = 0,
            VK_END => self.caret = n,
            VK_DELETE => {
                if self.all {
                    self.input.clear();
                    self.caret = 0;
                } else if self.caret < n {
                    self.input.remove(self.caret);
                }
            }
            _ => return,
        }
        self.all = false;
        self.redraw();
    }

    fn paste(&mut self) {
        // SAFETY: the standard clipboard read: open, lock, copy, unlock, close.
        let text = unsafe {
            if OpenClipboard(Some(self.hwnd)).is_err() {
                return;
            }
            let mut out = String::new();
            if let Ok(h) = GetClipboardData(13) {
                let g = HGLOBAL(h.0);
                let p = GlobalLock(g) as *const u16;
                if !p.is_null() {
                    let mut len = 0;
                    while *p.add(len) != 0 {
                        len += 1;
                    }
                    out = String::from_utf16_lossy(std::slice::from_raw_parts(p, len));
                    let _ = GlobalUnlock(g);
                }
            }
            let _ = CloseClipboard();
            out
        };
        let clean: Vec<char> = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
        if self.all {
            self.input.clear();
            self.caret = 0;
            self.all = false;
        }
        for (i, c) in clean.iter().enumerate() {
            self.input.insert(self.caret + i, *c);
        }
        self.caret += clean.len();
    }

    fn pick_app(&mut self) {
        let names = super::apps::open_apps();
        // SAFETY: a popup menu shown and destroyed here.
        unsafe {
            let Ok(menu) = CreatePopupMenu() else { return };
            if names.is_empty() {
                let _ = AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, w!("No app window is open"));
            }
            for (i, n) in names.iter().enumerate() {
                let wide: Vec<u16> = n.encode_utf16().chain(Some(0)).collect();
                let flags = if self.app.as_deref() == Some(n.as_str()) {
                    MF_STRING | MF_CHECKED
                } else {
                    MF_STRING
                };
                let _ = AppendMenuW(menu, flags, i + 1, PCWSTR(wide.as_ptr()));
            }
            let r = self.hits.iter().find(|(_, h)| *h == Hit::PickApp).map(|(r, _)| *r);
            let mut p = POINT {
                x: (r.map_or(PAD, |r| r.left) * self.scale) as i32,
                y: (r.map_or(200.0, |r| r.bottom + 4.0) * self.scale) as i32,
            };
            let _ = ClientToScreen(self.hwnd, &mut p);
            let chosen = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_LEFTALIGN | TPM_TOPALIGN,
                p.x,
                p.y,
                None,
                self.hwnd,
                None,
            );
            let _ = DestroyMenu(menu);
            if chosen.0 > 0 {
                self.app = names.get(chosen.0 as usize - 1).cloned();
            }
        }
        self.redraw();
    }

    // ---------------------------------------------------------------- paint

    fn paint(&mut self) {
        if self.rt.is_none() {
            let mut r = RECT::default();
            // SAFETY: client size of our window; the render target is created
            // for it and kept until the device is lost or the DPI changes.
            unsafe {
                let _ = GetClientRect(self.hwnd, &mut r);
                let props = D2D1_RENDER_TARGET_PROPERTIES::default();
                let hprops = D2D1_HWND_RENDER_TARGET_PROPERTIES {
                    hwnd: self.hwnd,
                    pixelSize: D2D_SIZE_U {
                        width: (r.right - r.left) as u32,
                        height: (r.bottom - r.top) as u32,
                    },
                    presentOptions: D2D1_PRESENT_OPTIONS_NONE,
                };
                if let Ok(rt) = self.kit.d2d.CreateHwndRenderTarget(&props, &hprops) {
                    rt.SetDpi(96.0 * self.scale, 96.0 * self.scale);
                    self.rt = Some(rt);
                }
            }
        }
        let Some(hrt) = self.rt.clone() else { return };
        let rt = base(&hrt);
        // SAFETY: one frame.
        unsafe { rt.BeginDraw() };
        self.hits.clear();
        self.draw(&rt);
        // SAFETY: ends the frame; a lost device is recreated next time.
        if unsafe { rt.EndDraw(None, None) }.is_err() {
            self.rt = None;
        }
    }

    fn draw(&mut self, rt: &ID2D1RenderTarget) {
        let p = self.palette;
        let kit = &self.kit;
        let pen = Pen { rt, kit };
        let f = &kit.fonts;
        let w = WIDTH;
        let inner = w - 2.0 * PAD;
        // SAFETY: drawing inside BeginDraw/EndDraw.
        unsafe { rt.Clear(Some(&super::paint::rgb(p.surface, 1.0))) };

        // Header: the mark, the name, the status.
        pen.mark(PAD, 18.0, 26.0, [p.brand_hi, p.brand, p.brand_deep], false, true);
        pen.text("Nifri", &f.title, rect(PAD + 34.0, 19.0, 120.0, 26.0), p.ink, 1.0);
        let (status, dot) = match (&self.status, &self.ending, self.running) {
            (Some(s), _, true) if s == tr("En attente de vous", "Waiting for you") => (s.clone(), p.hold),
            (Some(s), _, true) => (s.clone(), p.brand),
            (_, Some(Ending::Failed(_)), false) => (tr("Arrêté", "Stopped").into(), p.cutaway),
            _ => (tr("Prêt", "Ready").into(), p.landed),
        };
        let sw = kit.text_width(&status, &f.body);
        pen.fill_circle(w - PAD - sw - 10.0, 31.5, 3.6, dot, 1.0);
        pen.text(&status, &f.body, rect(w - PAD - sw, 22.0, sw + 4.0, 20.0), p.ink2, 1.0);

        // The field.
        let fy = 62.0;
        let field = rect(PAD, fy, inner, 50.0);
        pen.fill_round(field, 12.0, p.sunken, 1.0);
        let ring = if self.focused {
            (p.brand, 0.55, 1.5)
        } else {
            (p.hairline.0, p.hairline.1, 1.0)
        };
        pen.stroke_round(field, 12.0, ring.0, ring.1, ring.2);
        self.hits.push((rect(PAD, fy, inner - 46.0, 50.0), Hit::Field));
        let tx = PAD + 16.0;
        let tmax = inner - 70.0;
        if self.input.is_empty() {
            pen.text_fit(
                tr("Demandez quelque chose à Nifri", "Ask Nifri to do something"),
                &f.field,
                rect(tx, fy + 13.0, tmax, 24.0),
                (p.ink3, 1.0),
            );
        } else {
            let text: String = self.input.iter().collect();
            // Keep the caret in view: show the end of a long line.
            let before: String = self.input[..self.caret].iter().collect();
            let shift = (kit.text_width(&before, &f.field) - tmax + 8.0).max(0.0);
            // SAFETY: a clip for the field's text.
            unsafe { rt.PushAxisAlignedClip(&rect(tx, fy + 6.0, tmax, 38.0), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
            if self.all {
                let tw = kit.text_width(&text, &f.field);
                pen.fill_round(rect(tx - shift - 1.0, fy + 13.0, tw + 2.0, 24.0), 3.0, p.brand, 0.22);
            }
            pen.text(&text, &f.field, rect(tx - shift, fy + 13.0, 4000.0, 24.0), p.ink, 1.0);
            if self.focused && !self.all && (self.blink.elapsed().as_millis() / 530) % 2 == 0 {
                let cx = tx - shift + kit.text_width(&before, &f.field);
                pen.fill_rect(rect(cx, fy + 14.0, 1.4, 22.0), p.brand, 1.0);
            }
            // SAFETY: pops the clip above.
            unsafe { rt.PopAxisAlignedClip() };
        }
        if self.input.is_empty() && self.focused && !self.running && (self.blink.elapsed().as_millis() / 530) % 2 == 0 {
            pen.fill_rect(rect(tx, fy + 14.0, 1.4, 22.0), p.brand, 1.0);
        }
        // Send, or Stop while a task runs.
        let (bx, by) = (PAD + inner - 44.0, fy + 8.0);
        let hot = |h| self.hover == Some(h);
        if self.running {
            let c = if hot(Hit::Stop) { 0xC42548 } else { p.cutaway };
            pen.fill_round(rect(bx, by, 34.0, 34.0), 10.0, c, 1.0);
            pen.fill_round(rect(bx + 12.0, by + 12.0, 10.0, 10.0), 2.0, 0xFFFFFF, 1.0);
            self.hits.push((rect(bx, by, 34.0, 34.0), Hit::Stop));
        } else {
            let ready = !self.input.is_empty();
            let c = if hot(Hit::Send) && ready { p.brand_deep } else { p.brand };
            pen.fill_round(rect(bx, by, 34.0, 34.0), 10.0, c, if ready { 1.0 } else { 0.35 });
            pen.line(
                &[pt(bx + 17.0, by + 24.0), pt(bx + 17.0, by + 10.5)],
                0xFFFFFF,
                1.0,
                2.2,
            );
            pen.line(
                &[
                    pt(bx + 11.5, by + 15.5),
                    pt(bx + 17.0, by + 10.0),
                    pt(bx + 22.5, by + 15.5),
                ],
                0xFFFFFF,
                1.0,
                2.2,
            );
            self.hits.push((rect(bx, by, 34.0, 34.0), Hit::Send));
        }
        // Ctrl+Space hint under the field.
        pen.text(
            tr("Ctrl+Espace ouvre Nifri", "Ctrl+Space opens Nifri"),
            &f.caption,
            rect(PAD + 4.0, fy + 54.0, 200.0, 16.0),
            p.ink3,
            1.0,
        );

        // Modes.
        let my = fy + 80.0;
        let seg = rect(PAD, my, inner, 36.0);
        pen.fill_round(seg, 10.0, p.sunken, 1.0);
        let modes = [Mode::DryRun, Mode::Background, Mode::Guide];
        let sw = (inner - 6.0) / 3.0;
        for (i, m) in modes.iter().enumerate() {
            let r = rect(PAD + 3.0 + sw * i as f32, my + 3.0, sw, 30.0);
            let on = self.mode == *m;
            if on {
                pen.fill_round(
                    rect(r.left, r.top + 1.0, sw, 30.0),
                    8.0,
                    0x000000,
                    if p.dark { 0.25 } else { 0.06 },
                );
                pen.fill_round(r, 8.0, if p.dark { 0x2E313B } else { 0xFFFFFF }, 1.0);
            } else if hot(Hit::Mode(*m)) && !self.running {
                pen.fill_round(r, 8.0, p.hairline.0, 0.05);
            }
            let name = app_session::mode_name(*m);
            let font = if on { &f.body_strong } else { &f.body };
            let tw = kit.text_width(name, font);
            let alpha = if self.running && !on { 0.45 } else { 1.0 };
            pen.text(
                name,
                font,
                rect(r.left + (sw - tw) / 2.0, r.top + 6.0, tw + 4.0, 20.0),
                if on { p.ink } else { p.ink2 },
                alpha,
            );
            self.hits.push((r, Hit::Mode(*m)));
        }
        pen.text(
            app_session::mode_hint(self.mode),
            &f.body,
            rect(PAD + 2.0, my + 44.0, inner, 20.0),
            p.ink2,
            1.0,
        );

        // The app to work in (Background).
        let mut y = my + 74.0;
        if self.mode == Mode::Background {
            pen.text(
                tr("App", "App"),
                &f.body_strong,
                rect(PAD + 2.0, y + 7.0, 40.0, 20.0),
                p.ink,
                1.0,
            );
            let name = self
                .app
                .clone()
                .unwrap_or_else(|| tr("Choisir une app", "Pick an app").into());
            let tw = kit.text_width(&name, &f.body);
            let r = rect(PAD + 44.0, y, tw + 44.0, 32.0);
            pen.fill_round(r, 9.0, if hot(Hit::PickApp) { p.card } else { p.sunken }, 1.0);
            pen.stroke_round(r, 9.0, p.hairline.0, p.hairline.1, 1.0);
            pen.text(
                &name,
                &f.body,
                rect(r.left + 12.0, y + 7.0, tw + 4.0, 20.0),
                if self.app.is_some() { p.ink } else { p.brand_text },
                1.0,
            );
            let cx = r.right - 17.0;
            pen.line(
                &[pt(cx - 4.0, y + 13.5), pt(cx, y + 17.5), pt(cx + 4.0, y + 13.5)],
                p.ink2,
                1.0,
                1.6,
            );
            self.hits.push((r, Hit::PickApp));
            y += 44.0;
        }

        // Divider.
        pen.fill_rect(rect(0.0, y, w, 1.0), p.hairline.0, p.hairline.1);
        y += 16.0;

        // The task card, or the empty state.
        let footer = HEIGHT - 34.0;
        if self.title.is_none() {
            let cy = y + (footer - y) / 2.0 - 70.0;
            pen.mark(
                w / 2.0 - 28.0,
                cy,
                56.0,
                [p.brand_hi, p.brand, p.brand_deep],
                false,
                true,
            );
            let t = tr("Écrivez-lui comme à une personne.", "Talk to it like a person.");
            let tw = kit.text_width(t, &f.body_strong);
            pen.text(
                t,
                &f.body_strong,
                rect((w - tw) / 2.0, cy + 72.0, tw + 4.0, 20.0),
                p.ink,
                1.0,
            );
            for (i, s) in [
                tr(
                    "\u{201c}Ouvre le Bloc-notes et écris une liste de courses\u{201d}",
                    "\u{201c}Open Notepad and write a shopping list\u{201d}",
                ),
                tr(
                    "\u{201c}Trouve la facture de mars dans Téléchargements\u{201d}",
                    "\u{201c}Find the invoice from March in Downloads\u{201d}",
                ),
            ]
            .iter()
            .enumerate()
            {
                let sw = kit.text_width(s, &f.body);
                pen.text(
                    s,
                    &f.body,
                    rect((w - sw) / 2.0, cy + 98.0 + 22.0 * i as f32, sw + 4.0, 20.0),
                    p.ink2,
                    1.0,
                );
            }
        } else {
            pen.text(
                tr("Maintenant", "Now"),
                &f.label,
                rect(PAD + 2.0, y, 80.0, 18.0),
                p.ink3,
                1.0,
            );
            y += 24.0;
            let card = rect(PAD, y, inner, footer - y - 12.0);
            pen.fill_round(card, 12.0, p.card, 1.0);
            let title = self.title.clone().unwrap_or_default();
            let elapsed = self
                .finished
                .or_else(|| self.started.map(|s| s.elapsed()))
                .unwrap_or_default()
                .as_secs();
            let time = format!("{}:{:02}", elapsed / 60, elapsed % 60);
            let tw = kit.text_width(&time, &f.mono);
            pen.text_fit(
                &title,
                &f.body_strong,
                rect(PAD + 16.0, y + 14.0, inner - tw - 48.0, 20.0),
                (p.ink, 1.0),
            );
            pen.text(
                &time,
                &f.mono,
                rect(PAD + inner - tw - 16.0, y + 16.0, tw + 4.0, 18.0),
                p.ink3,
                1.0,
            );
            let mut sy = y + 46.0;
            // The question, when Nifri asks one.
            let prompt_h = match self.prompt.as_ref().map(|p| &p.kind) {
                Some(PromptKind::Consent) => 150.0,
                Some(PromptKind::Confirm) => 118.0,
                None => 0.0,
            };
            let ending_h = if self.ending.is_some() { 40.0 } else { 0.0 };
            let room = card.bottom - sy - prompt_h - ending_h - 8.0;
            let rows = ((room / 26.0).floor().max(0.0)) as usize;
            let skip = self.steps.len().saturating_sub(rows);
            for (i, s) in self.steps.iter().enumerate().skip(skip) {
                let ix = PAD + 24.0;
                let iy = sy + 10.0;
                match s.state {
                    StepState::Done => {
                        pen.fill_circle(ix, iy, 8.0, p.brand, 0.14);
                        pen.line(
                            &[pt(ix - 3.5, iy), pt(ix - 1.0, iy + 2.6), pt(ix + 3.8, iy - 2.8)],
                            p.brand_text,
                            1.0,
                            1.7,
                        );
                    }
                    StepState::Pending => {
                        let pulse = 0.55 + 0.45 * (self.blink.elapsed().as_secs_f32() * 4.0).sin().abs();
                        pen.stroke_circle(ix, iy, 6.5, p.brand, pulse, 1.8);
                    }
                    StepState::Failed => {
                        pen.fill_circle(ix, iy, 8.0, p.cutaway, 0.14);
                        pen.line(&[pt(ix - 3.0, iy - 3.0), pt(ix + 3.0, iy + 3.0)], p.cutaway, 1.0, 1.7);
                        pen.line(&[pt(ix + 3.0, iy - 3.0), pt(ix - 3.0, iy + 3.0)], p.cutaway, 1.0, 1.7);
                    }
                    StepState::Info => pen.fill_circle(ix, iy, 3.0, p.ink3, 1.0),
                }
                let last = i + 1 == self.steps.len();
                let font = if s.state == StepState::Pending && last {
                    &f.body_strong
                } else {
                    &f.body
                };
                let ink = if s.state == StepState::Info { p.ink2 } else { p.ink };
                pen.text_fit(
                    &s.text,
                    font,
                    rect(PAD + 42.0, sy + 1.0, inner - 58.0, 20.0),
                    (ink, 1.0),
                );
                sy += 26.0;
            }
            if let Some(pr) = &self.prompt {
                let py = card.bottom - prompt_h - ending_h - 4.0;
                let box_ = rect(PAD + 10.0, py, inner - 20.0, prompt_h - 6.0);
                let tint = match pr.kind {
                    PromptKind::Confirm => p.hold,
                    PromptKind::Consent => p.brand,
                };
                pen.fill_round(box_, 10.0, if p.dark { 0x2A2D36 } else { 0xFFFFFF }, 1.0);
                pen.stroke_round(box_, 10.0, tint, 0.65, 1.4);
                let head = match pr.kind {
                    PromptKind::Confirm => format!("{}?", pr.text),
                    PromptKind::Consent => tr("Partager votre écran ?", "Share your screen?").into(),
                };
                pen.text_fit(
                    &head,
                    &f.body_strong,
                    rect(box_.left + 14.0, py + 10.0, inner - 48.0, 20.0),
                    (p.ink, 1.0),
                );
                let body = match pr.kind {
                    PromptKind::Confirm => {
                        let left = pr
                            .deadline
                            .map_or(0, |d| d.saturating_duration_since(Instant::now()).as_secs() + 1);
                        let on = match pr.detail.as_deref() {
                            Some(d) if d.starts_with("the focused element is unknown") => tr(
                                "Nifri ne sait pas quel champ a le focus. ",
                                "Nifri cannot tell which field has the focus. ",
                            )
                            .to_string(),
                            Some(d) => format!("{} {d}. ", tr("Sur", "On")),
                            None => String::new(),
                        };
                        match crate::lang::get() {
                            crate::lang::Lang::Fr => format!(
                                "{on}Impossible d'annuler : dites oui seulement si c'est ce que vous voulez. Nifri attend {left} s."
                            ),
                            crate::lang::Lang::En => format!(
                                "{on}This can't be undone: say yes only if it is what you want. Nifri waits {left} s."
                            ),
                        }
                    }
                    PromptKind::Consent => pr.text.split_whitespace().collect::<Vec<_>>().join(" "),
                };
                pen.text(
                    &body,
                    &f.caption,
                    rect(box_.left + 14.0, py + 32.0, inner - 48.0, prompt_h - 86.0),
                    p.ink2,
                    1.0,
                );
                let by = py + prompt_h - 46.0;
                let (yes, no) = match pr.kind {
                    PromptKind::Confirm => (tr("Oui, vas-y", "Yes, do it"), tr("Non", "No")),
                    PromptKind::Consent => (tr("Partager", "Share"), tr("Pas maintenant", "Not now")),
                };
                let yw = kit.text_width(yes, &f.label) + 28.0;
                let nw = kit.text_width(no, &f.label) + 28.0;
                let yr = rect(box_.right - 14.0 - yw, by, yw, 30.0);
                let nr = rect(yr.left - 8.0 - nw, by, nw, 30.0);
                pen.fill_round(yr, 8.0, if hot(Hit::Allow) { p.brand_deep } else { p.brand }, 1.0);
                pen.text(yes, &f.label, rect(yr.left + 14.0, by + 6.0, yw, 20.0), 0xFFFFFF, 1.0);
                pen.fill_round(nr, 8.0, if hot(Hit::Deny) { p.card } else { p.sunken }, 1.0);
                pen.stroke_round(nr, 8.0, p.hairline.0, p.hairline.1, 1.0);
                pen.text(no, &f.label, rect(nr.left + 14.0, by + 6.0, nw, 20.0), p.ink, 1.0);
                self.hits.push((yr, Hit::Allow));
                self.hits.push((nr, Hit::Deny));
            }
            if let Some(e) = &self.ending {
                let ey = card.bottom - ending_h;
                pen.fill_rect(rect(PAD + 14.0, ey, inner - 28.0, 1.0), p.hairline.0, p.hairline.1);
                let (text, color) = match e {
                    Ending::Done => (tr("Terminé.", "Done.").to_string(), p.landed),
                    Ending::StoppedByYou => (
                        tr("Arrêté. Plus rien ne s'exécutera.", "Stopped. Nothing else will run.").to_string(),
                        p.ink2,
                    ),
                    Ending::Failed(m) => (m.clone(), p.cutaway),
                };
                pen.fill_circle(PAD + 24.0, ey + 20.0, 3.6, color, 1.0);
                pen.text_fit(
                    &text,
                    &f.body,
                    rect(PAD + 36.0, ey + 10.0, inner - 52.0, 20.0),
                    (p.ink, 1.0),
                );
            }
        }

        // Footer.
        pen.fill_rect(rect(0.0, footer, w, 1.0), p.hairline.0, p.hairline.1);
        let tip = tr(
            "Échap deux fois arrête tout.  Toucher la souris met en pause.",
            "Esc twice stops everything.  Touching the mouse pauses it.",
        );
        pen.text(tip, &f.caption, rect(PAD, footer + 10.0, inner, 16.0), p.ink3, 1.0);
    }
}

/// How long a question is on screen before a click can say yes to it.
const ARM: Duration = Duration::from_millis(600);

/// Show our window above the others for a question, without taking the
/// keyboard: what the user is typing elsewhere never lands in Nifri, and
/// the taskbar button flashes until they look.
fn raise(hwnd: HWND) {
    // SAFETY: our own window handle, on its own thread.
    unsafe {
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, flags);
        let _ = SetWindowPos(hwnd, Some(HWND_NOTOPMOST), 0, 0, 0, 0, flags);
        let info = FLASHWINFO {
            cbSize: std::mem::size_of::<FLASHWINFO>() as u32,
            hwnd,
            dwFlags: FLASHW_TRAY | FLASHW_TIMERNOFG,
            uCount: 0,
            dwTimeout: 0,
        };
        let _ = FlashWindowEx(&info);
    }
}
