//! `nifri-app.exe`: the Nifri app for Windows (a window, no console).
#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() {
    #[cfg(windows)]
    std::process::exit(nifri_windows::gui::main());
    #[cfg(not(windows))]
    {
        eprintln!("nifri-app is the Windows app; on this OS use the nifri-windows --fake client for tests");
        std::process::exit(2);
    }
}
