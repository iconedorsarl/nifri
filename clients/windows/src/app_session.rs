//! What the Windows app shows while a task runs: one request, the brain's
//! labels, each command as a step, where each pointer command aims (for the
//! on-screen companion), what Nifri says, and how the task ended.
//!
//! OS-neutral and tested with the fake backends; `gui` (Windows only) draws
//! it. The safety rules are the session's own: this module only watches.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use nifri_client_core::Client;
use nifri_client_core::lines::{self, Line};
use nifri_client_core::protocol::{BrainEvent, CommandResult, Mode};
use nifri_client_core::transport::Transport;

use crate::lang::{Lang, get as lang, tr};

/// How a step stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepState {
    /// Planned, not run yet.
    Pending,
    /// Ran (or, in dry-run, was planned without being posted).
    Done,
    /// Refused or failed.
    Failed,
    /// Something said, not done.
    Info,
}

/// What the session tells the window.
#[derive(Debug, Clone, PartialEq)]
pub enum AppEvent {
    /// The brain's short status: "Thinking", "Working", "Paused"...
    Label(String),
    /// A step to add, or to update when `id` was already shown.
    Step { id: String, text: String, state: StepState },
    /// Where a pointer command aims, in global (physical) pixels.
    Point { x: f64, y: f64 },
}

/// How a task ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ending {
    Done,
    /// Esc twice, or the window's Stop button.
    StoppedByYou,
    Failed(String),
}

/// The words the window uses for a mode.
pub fn mode_name(mode: Mode) -> &'static str {
    match mode {
        Mode::DryRun => tr("Simulation", "Dry-run"),
        Mode::Background => tr("Arrière-plan", "Background"),
        Mode::Guide => tr("Guide", "Guide"),
        Mode::Drive => tr("Pilotage", "Drive"),
    }
}

/// One plain sentence under the mode switch.
pub fn mode_hint(mode: Mode) -> &'static str {
    match mode {
        Mode::DryRun => tr(
            "Montre ce qu'il ferait. Rien n'est cliqué.",
            "Shows what it would do. Nothing is clicked.",
        ),
        Mode::Background => tr(
            "Agit dans l'app choisie. Votre pointeur ne bouge pas.",
            "Works inside the app you pick. Your pointer stays put.",
        ),
        Mode::Guide => tr(
            "Montre et explique. Nifri ne clique pas.",
            "Points and explains. Nifri does not click.",
        ),
        Mode::Drive => tr(
            "Utilise votre vraie souris et votre clavier.",
            "Uses your real mouse and keyboard.",
        ),
    }
}

/// A command line as a step, in plain words. `dry_run` says "would".
pub fn describe(line: &str, dry_run: bool) -> String {
    // (English imperative, French infinitive, French conditional).
    let verb = |en: &str, fr: &str, fr_would: &str| match (lang(), dry_run) {
        (Lang::En, true) => format!("Would {}", en.to_lowercase()),
        (Lang::En, false) => en.to_string(),
        (Lang::Fr, true) => fr_would.to_string(),
        (Lang::Fr, false) => fr.to_string(),
    };
    let times = |n: u32| match lang() {
        Lang::En => format!("({n} times)"),
        Lang::Fr => format!("({n} fois)"),
    };
    let element = tr("l'élément", "element");
    match lines::parse(line) {
        Ok(Line::Click { x, y, count, .. }) if count > 1 => format!(
            "{} {x}, {y} {}",
            verb("Click at", "Cliquer en", "Cliquerait en"),
            times(count)
        ),
        Ok(Line::Click { x, y, .. }) => format!("{} {x}, {y}", verb("Click at", "Cliquer en", "Cliquerait en")),
        Ok(Line::Double { x, y }) => format!(
            "{} {x}, {y}",
            verb("Double-click at", "Double-cliquer en", "Double-cliquerait en")
        ),
        Ok(Line::Move { x, y }) => format!("{} {x}, {y}", verb("Point at", "Pointer en", "Pointerait en")),
        Ok(Line::Drag { x1, y1, x2, y2 }) => format!(
            "{} {x1}, {y1} {} {x2}, {y2}",
            verb("Drag from", "Glisser de", "Glisserait de"),
            tr("à", "to")
        ),
        Ok(Line::Scroll { dy, .. }) if dy > 0 => verb("Scroll down", "Défiler vers le bas", "Défilerait vers le bas"),
        Ok(Line::Scroll { .. }) => verb("Scroll up", "Défiler vers le haut", "Défilerait vers le haut"),
        Ok(Line::Type { text }) | Ok(Line::TypeElement { text, .. }) => {
            format!("{} \u{201c}{}\u{201d}", verb("Type", "Taper", "Taperait"), short(&text))
        }
        Ok(Line::Press { keys }) => format!(
            "{} {}",
            verb("Press", "Appuyer sur", "Appuierait sur"),
            keys_name(&keys)
        ),
        Ok(Line::PressElement { n }) => format!("{} {element} {n}", verb("Press", "Appuyer sur", "Appuierait sur")),
        Ok(Line::FocusElement { n }) => format!("{} {element} {n}", verb("Focus", "Activer", "Activerait")),
        Ok(Line::Open { target }) => format!("{} {target}", verb("Open", "Ouvrir", "Ouvrirait")),
        Ok(Line::Wait { ms }) => match lang() {
            Lang::En => format!("Wait {:.1} s", ms as f64 / 1000.0),
            Lang::Fr => format!("Attendre {} s", format!("{:.1}", ms as f64 / 1000.0).replace('.', ",")),
        },
        Ok(Line::Hold { key }) => format!(
            "{} {}",
            verb("Hold", "Maintenir", "Maintiendrait"),
            keys_name(std::slice::from_ref(&key))
        ),
        Ok(Line::Release { key }) => format!("{} {key}", tr("Relâcher", "Let go of")),
        Ok(Line::NoInput { .. }) => capitalized(line),
        Err(_) => capitalized(line),
    }
}

/// A label or a confirmation summary from the brain in plain words: a
/// command line reads as what it does, anything else stays as written.
pub fn plain_summary(text: &str) -> String {
    plain_confirm(text).0
}

/// A confirmation summary split in two: what Nifri will do, in plain words,
/// and what it lands on when the brain names it (`type "x" (the focused
/// element: text field "Name")` gives the target in parentheses).
pub fn plain_confirm(text: &str) -> (String, Option<String>) {
    let line = |l: &str| match lines::parse(l) {
        Ok(Line::NoInput { .. }) | Err(_) => None,
        Ok(_) => Some(describe(l, false)),
    };
    if let Some(open) = text.strip_suffix(')').and_then(|t| t.rfind(" (")) {
        if let Some(head) = line(&text[..open]) {
            return (head, Some(text[open + 2..text.len() - 1].to_string()));
        }
    }
    (line(text).unwrap_or_else(|| text.to_string()), None)
}

fn short(text: &str) -> String {
    let text = text.replace('\n', " / ");
    let text = text.as_str();
    const MAX: usize = 40;
    let first: String = text.chars().take(MAX).collect();
    if text.chars().count() > MAX {
        format!("{first}\u{2026}")
    } else {
        first
    }
}

fn keys_name(keys: &[String]) -> String {
    keys.iter().map(|k| capitalized(k)).collect::<Vec<_>>().join("+")
}

fn capitalized(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

/// Watches one client and turns what it does into [`AppEvent`]s.
pub struct Watcher {
    dry_run: bool,
    lines: HashMap<String, String>,
    results: usize,
    points: usize,
    said: usize,
}

impl Watcher {
    pub fn new(mode: Mode) -> Self {
        Watcher {
            dry_run: mode == Mode::DryRun,
            lines: HashMap::new(),
            results: 0,
            points: 0,
            said: 0,
        }
    }

    /// The events since the last call: the brain event just pumped, then
    /// what the client recorded meanwhile (points, results, words said).
    pub fn events<T: Transport>(&mut self, c: &Client<T>, event: Option<&BrainEvent>) -> Vec<AppEvent> {
        let mut out = Vec::new();
        match event {
            Some(BrainEvent::Label(l)) => out.push(AppEvent::Label(l.label.clone())),
            Some(BrainEvent::Commands(batch)) => {
                for cmd in &batch.cmds {
                    if matches!(lines::parse(&cmd.line), Ok(Line::NoInput { .. })) {
                        continue; // say/done/note lines: the words come as Say
                    }
                    self.lines.insert(cmd.cmd_id.clone(), cmd.line.clone());
                    out.push(AppEvent::Step {
                        id: cmd.cmd_id.clone(),
                        text: describe(&cmd.line, self.dry_run),
                        state: StepState::Pending,
                    });
                }
            }
            _ => {}
        }
        for (_, x, y) in c.points.iter().skip(self.points) {
            out.push(AppEvent::Point { x: *x, y: *y });
        }
        self.points = c.points.len();
        for r in c.results.iter().skip(self.results) {
            if let Some(step) = self.result_step(r) {
                out.push(step);
            }
        }
        self.results = c.results.len();
        for (i, s) in c.said.iter().enumerate().skip(self.said) {
            out.push(AppEvent::Step {
                id: format!("say-{i}"),
                text: s.clone(),
                state: StepState::Info,
            });
        }
        self.said = c.said.len();
        out
    }

    fn result_step(&self, r: &CommandResult) -> Option<AppEvent> {
        let line = self.lines.get(&r.cmd_id)?;
        let text = match (&r.error, r.ok) {
            (_, true) => describe(line, self.dry_run),
            (Some(e), false) => format!("{} \u{2014} {}", describe(line, self.dry_run), plain_error(e)),
            (None, false) => describe(line, self.dry_run),
        };
        Some(AppEvent::Step {
            id: r.cmd_id.clone(),
            text,
            state: if r.ok { StepState::Done } else { StepState::Failed },
        })
    }
}

/// A session note (from the disclosure or the consent step) in the app's
/// words. The facts stay; only the terminal phrasing goes.
pub fn plain_note(note: &str) -> String {
    if note.starts_with("hosted services: none") {
        return tr(
            "Rien ne part vers un service hébergé : le modèle tourne sur cet ordinateur.",
            "Nothing goes to a hosted service: the model runs on this computer.",
        )
        .into();
    }
    if let Some(rest) = note.strip_prefix("hosted services the brain sends screen, text or audio to: ") {
        return format!("{} {rest}", tr("Envoyé à :", "Sent to:"));
    }
    if note.starts_with("consent: accepted") {
        return tr(
            "Vous avez accepté de partager votre écran pour cette tâche.",
            "You agreed to share your screen for this task.",
        )
        .into();
    }
    note.to_string()
}

/// The consent question without its terminal instructions (the app has buttons).
pub fn plain_question(question: &str) -> String {
    if lang() == Lang::Fr {
        return french_question(question);
    }
    question
        .split(" Press Enter")
        .next()
        .unwrap_or(question)
        .trim()
        .to_string()
}

/// The consent question in French: who gets the screen, from the core's
/// English question (`Nifri sends your screen, ... to WHOM, while this run
/// lasts.[ The recipients changed since you last accepted: X is new.] ...`).
fn french_question(question: &str) -> String {
    let whom = question
        .split_once("the app you use to ")
        .and_then(|(_, rest)| rest.split_once(", while this run lasts."))
        .map(|(whom, _)| whom);
    let whom = match whom {
        Some("the brain on this computer; it names no hosted service") | None => {
            "au cerveau de Nifri sur cet ordinateur, qui ne nomme aucun service hébergé".to_string()
        }
        Some(names) => format!("à {names}"),
    };
    let changed = question
        .split_once("The recipients changed since you last accepted: ")
        .and_then(|(_, rest)| rest.split_once(" is new."))
        .map(|(new, _)| format!(" Les destinataires ont changé depuis votre dernier accord : {new} est nouveau."))
        .unwrap_or_default();
    format!(
        "Nifri envoie votre écran, le texte que vous tapez et le texte de l'app utilisée {whom}, \
         pendant cette tâche.{changed} Aucune image n'est envoyée avant votre accord."
    )
}

/// A label from the brain in the app's language; a command line reads as
/// what it does (see [`plain_summary`]).
pub fn plain_label(label: &str) -> String {
    let known = match label {
        "Listening" => Some(tr("À l'écoute", "Listening")),
        "Paused" => Some(tr("En pause", "Paused")),
        "Thinking" | "Planning" => Some(tr("Réflexion", "Thinking")),
        "Waiting for you" | "Waiting" => Some(tr("En attente de vous", "Waiting for you")),
        "Working" => Some(tr("En cours", "Working")),
        "Done" => Some(tr("Terminé", "Done")),
        _ => None,
    };
    known.map_or_else(|| plain_summary(label), str::to_string)
}

/// A command error in plain words.
pub fn plain_error(e: &str) -> String {
    match e {
        "no_target_app" => tr("choisissez d'abord une app", "pick an app first").into(),
        "no_frame_mapping" => tr("l'écran a changé, nouvelle demande", "the screen changed, asking again").into(),
        "off_target_window" => tr("en dehors de l'app choisie", "outside the app you picked").into(),
        e if e.starts_with("bad_command: stopped by the user") => tr("arrêté par vous", "stopped by you").into(),
        e => e.strip_prefix("bad_command: ").unwrap_or(e).to_string(),
    }
}

/// Answer the brain until the task ends, a new frame each second while it
/// runs, handing every change to `emit`. `stop` is checked between reads;
/// the session itself stops on Esc twice (the window's Stop button sends
/// one through the user monitor).
pub fn follow<T: Transport>(
    c: &mut Client<T>,
    watcher: &mut Watcher,
    budget: Duration,
    emit: &mut dyn FnMut(AppEvent),
) -> Ending {
    let start = Instant::now();
    let mut last_frame = start;
    loop {
        if start.elapsed() >= budget {
            return Ending::Failed(
                tr(
                    "Nifri n'a pas eu le temps de finir cette tâche.",
                    "Nifri ran out of time for this task.",
                )
                .into(),
            );
        }
        if let Err(e) = c.poll_user() {
            return Ending::Failed(e);
        }
        if c.stopped() {
            return Ending::StoppedByYou;
        }
        let event = match c.pump(Duration::from_millis(100)) {
            Ok(e) => e,
            Err(e) => return Ending::Failed(e),
        };
        for e in watcher.events(c, event.as_ref()) {
            emit(e);
        }
        if c.stopped() {
            return Ending::StoppedByYou;
        }
        match &event {
            Some(BrainEvent::TaskUpdated(t)) if t.state == "done" => return Ending::Done,
            Some(BrainEvent::TaskUpdated(t)) if t.state == "stopped" => {
                return Ending::Failed(tr("La tâche a été arrêtée.", "The task was stopped.").into());
            }
            Some(BrainEvent::Error(e)) if matches!(e.code.as_str(), "missing_key" | "dry_run_only") => {
                return Ending::Failed(e.message.clone());
            }
            _ => {}
        }
        if last_frame.elapsed() >= Duration::from_secs(1) {
            if let Err(e) = c.capture_once() {
                return Ending::Failed(e);
            }
            last_frame = Instant::now();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nifri_client_core::ClientConfig;
    use nifri_client_core::fakes;
    use nifri_client_core::transport::mem_pair;
    use serde_json::{Value, json};

    fn say(brain: &mut impl Transport, kind: &str, data: Value) {
        let env = json!({"type": kind, "id": "evt_b", "session": "s_1", "ts": 1.0, "data": data});
        brain.send_text(env.to_string()).unwrap();
    }

    #[test]
    fn steps_read_as_plain_words() {
        crate::lang::set_for_thread(Some(Lang::En));
        assert_eq!(describe("click 640 360", false), "Click at 640, 360");
        assert_eq!(describe("click 640 360", true), "Would click at 640, 360");
        assert_eq!(describe("type \"Jev\"", false), "Type \u{201c}Jev\u{201d}");
        assert_eq!(describe("press ctrl+t", false), "Press Ctrl+T");
        assert_eq!(describe("press return", true), "Would press Return");
        assert_eq!(describe("wait 1500", false), "Wait 1.5 s");
        assert_eq!(describe("open \"Notepad\"", false), "Open Notepad");
        assert!(describe(&format!("type \"{}\"", "a".repeat(60)), false).ends_with("\u{2026}\u{201d}"));
        assert_eq!(
            plain_error("bad_command: point outside the frame"),
            "point outside the frame"
        );
        assert_eq!(
            plain_summary("type \"Milk\\n- Eggs\""),
            "Type \u{201c}Milk / - Eggs\u{201d}"
        );
        assert_eq!(plain_summary("Looking at the screen"), "Looking at the screen");
        assert_eq!(
            plain_confirm("type \"Milk, eggs\" (the focused element: text field)"),
            (
                "Type \u{201c}Milk, eggs\u{201d}".to_string(),
                Some("the focused element: text field".to_string())
            )
        );
        assert_eq!(plain_confirm("press enter").1, None);
        assert!(plain_note("hosted services: none, the brain's planner stay here").contains("this computer"));
        assert_eq!(
            plain_note("hosted services the brain sends screen, text or audio to: OpenRouter (planner)"),
            "Sent to: OpenRouter (planner)"
        );
        assert_eq!(
            plain_question(
                "Nifri sends your screen to X. No screen is sent before you accept. Press Enter to accept, or type n"
            ),
            "Nifri sends your screen to X. No screen is sent before you accept."
        );
    }

    #[test]
    fn a_dry_run_task_shows_its_steps_points_and_words() {
        crate::lang::set_for_thread(Some(Lang::En));
        let (client_end, mut brain) = mem_pair();
        let (backends, h) = fakes::backends(None);
        let mut c = Client::new(ClientConfig::new("nifri-test/0.1"), client_end, backends);
        say(
            &mut brain,
            "session.created",
            json!({"session": "s_1", "brain": "nifri/0.3"}),
        );
        c.start(Duration::from_secs(1)).unwrap();
        assert!(c.capture_once().unwrap());
        while let Ok(Some(_)) = brain.recv(Duration::from_millis(20)) {}

        say(&mut brain, "computer.label.updated", json!({"label": "Working"}));
        say(
            &mut brain,
            "computer.commands",
            json!({"frame_seq": 1, "cmds": [
                {"cmd_id": "c1", "line": "click 640 360"},
                {"cmd_id": "c2", "line": "type \"Jev\""},
                {"cmd_id": "c3", "line": "say \"Found Jev.\""}
            ]}),
        );
        say(&mut brain, "say", json!({"text": "Found Jev."}));
        say(
            &mut brain,
            "task.updated",
            json!({"task_id": 1, "state": "done", "title": "Find Jev"}),
        );

        let mut got = Vec::new();
        let mut w = Watcher::new(Mode::DryRun);
        let ending = follow(&mut c, &mut w, Duration::from_secs(5), &mut |e| got.push(e));
        assert_eq!(ending, Ending::Done);
        assert!(got.contains(&AppEvent::Label("Working".into())), "{got:?}");
        assert!(got.contains(&AppEvent::Point { x: 640.5, y: 360.5 }), "{got:?}");
        assert!(got.contains(&AppEvent::Step {
            id: "c1".into(),
            text: "Would click at 640, 360".into(),
            state: StepState::Done
        }));
        assert!(got.contains(&AppEvent::Step {
            id: "c2".into(),
            text: "Would type \u{201c}Jev\u{201d}".into(),
            state: StepState::Done
        }));
        assert!(
            !got.iter().any(|e| matches!(e, AppEvent::Step { id, .. } if id == "c3")),
            "say lines are not steps"
        );
        assert!(
            got.iter()
                .any(|e| matches!(e, AppEvent::Step { text, state: StepState::Info, .. } if text == "Found Jev.")),
            "{got:?}"
        );
        assert!(h.posted.borrow().is_empty(), "dry-run posts nothing");
    }

    #[test]
    fn steps_read_in_french_by_default() {
        crate::lang::set_for_thread(Some(Lang::Fr));
        assert_eq!(describe("click 640 360", true), "Cliquerait en 640, 360");
        assert_eq!(describe("type \"Jev\"", false), "Taper \u{201c}Jev\u{201d}");
        assert_eq!(describe("wait 1500", false), "Attendre 1,5 s");
        assert_eq!(mode_name(Mode::Background), "Arrière-plan");
        assert!(plain_note("hosted services: none, the brain's planner stay here").contains("cet ordinateur"));
        let q = plain_question(
            "Nifri sends your screen, the text you type and the text of the app you use to \
             OpenRouter, while this run lasts. No screen is sent before you accept. Press Enter to accept",
        );
        assert!(q.contains("à OpenRouter") && q.contains("avant votre accord"), "{q}");
        crate::lang::set_for_thread(None);
    }
}
