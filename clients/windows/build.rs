// Embed the Nifri app icon (resources/app.rc -> resources/nifri.ico) into
// nifri-app.exe, so Explorer, the taskbar, a Desktop or Start-menu shortcut
// and the Apps-and-features entry all show the brand mark. The window and
// taskbar icon is still drawn at run time (src/gui/icon.rs); this is the
// executable file's own shell icon, which only a resource can set.
//
// Only the GUI app gets it (not the headless nifri-windows.exe or the test
// fixture), and only when building on Windows for Windows. `make check-windows`
// cross-checks the Windows backend from Linux/macOS: there `#[cfg(windows)]`
// (the build host) compiles this out and embed-resource is not a dependency
// (it is declared under [target.'cfg(windows)'.build-dependencies]), so those
// hosts need no resource compiler.
fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=resources/app.rc");
        println!("cargo:rerun-if-changed=resources/nifri.ico");
        embed_resource::compile_for("resources/app.rc", ["nifri-app"], embed_resource::NONE)
            .manifest_optional()
            .expect("embed the Nifri app icon into nifri-app.exe");
    }
}
