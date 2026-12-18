//! The apps that have a window open, by executable name, for the
//! Background mode's app picker.

use crate::win::probe;
use crate::winlist;

/// Executable names (without ".exe") of the apps with a visible window,
/// sorted, without Nifri itself and the Windows shell.
pub fn open_apps() -> Vec<String> {
    let own = std::process::id();
    let mut names: Vec<String> = probe::raw_windows()
        .into_iter()
        .filter(|w| w.visible && !w.cloaked && !w.tool && w.pid != own && !winlist::is_shell_window(&w.class))
        .filter(|w| w.bounds[2] - w.bounds[0] > 120 && w.bounds[3] - w.bounds[1] > 80)
        .filter_map(|w| {
            let pid = w
                .hosted
                .iter()
                .find(|(class, _, _)| class == winlist::CORE_WINDOW_CLASS)
                .map_or(w.pid, |h| h.1);
            let path = probe::image_path(pid)?;
            let file = path.rsplit(['\\', '/']).next()?.to_string();
            let stem = file
                .strip_suffix(".exe")
                .or_else(|| file.strip_suffix(".EXE"))
                .unwrap_or(&file)
                .to_string();
            (!stem.eq_ignore_ascii_case("explorer") || !w.class.is_empty()).then_some(stem)
        })
        .collect();
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    names.retain(|n| !n.eq_ignore_ascii_case("nifri-app") && !n.eq_ignore_ascii_case("ApplicationFrameHost"));
    names
}
