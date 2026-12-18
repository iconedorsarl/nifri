//! The language of the Windows app: French by default, English on request
//! (`nifri-app --lang en`, or `NIFRI_LANG=en`). One global for the app's
//! threads; a test can override it for its own thread.

use std::cell::Cell;
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Fr,
    En,
}

static GLOBAL: AtomicU8 = AtomicU8::new(0);

thread_local! {
    static OVERRIDE: Cell<Option<Lang>> = const { Cell::new(None) };
}

/// `en`/`english` (any case) is English; anything else, or nothing, is French.
pub fn parse(s: Option<&str>) -> Lang {
    match s.map(|s| s.trim().to_ascii_lowercase()) {
        Some(s) if s == "en" || s.starts_with("en-") || s.starts_with("en_") || s == "english" => Lang::En,
        _ => Lang::Fr,
    }
}

/// The app's language for every thread.
pub fn set(lang: Lang) {
    GLOBAL.store(lang as u8, Ordering::Relaxed);
}

/// This thread only (tests).
pub fn set_for_thread(lang: Option<Lang>) {
    OVERRIDE.with(|o| o.set(lang));
}

pub fn get() -> Lang {
    OVERRIDE
        .with(|o| o.get())
        .unwrap_or(match GLOBAL.load(Ordering::Relaxed) {
            1 => Lang::En,
            _ => Lang::Fr,
        })
}

/// The French or the English text, by the current language.
pub fn tr(fr: &'static str, en: &'static str) -> &'static str {
    match get() {
        Lang::Fr => fr,
        Lang::En => en,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn french_unless_english_is_asked_for() {
        assert_eq!(parse(None), Lang::Fr);
        assert_eq!(parse(Some("fr")), Lang::Fr);
        assert_eq!(parse(Some("de")), Lang::Fr);
        assert_eq!(parse(Some("EN")), Lang::En);
        assert_eq!(parse(Some("en-US")), Lang::En);
        set_for_thread(None);
        assert_eq!(tr("Prêt", "Ready"), if get() == Lang::Fr { "Prêt" } else { "Ready" });
        set_for_thread(Some(Lang::En));
        assert_eq!(tr("Prêt", "Ready"), "Ready");
        set_for_thread(None);
    }
}
