#[cfg(windows)]
mod api;
#[cfg(windows)]
mod models;
#[cfg(windows)]
mod slint_app;
#[cfg(windows)]
mod updater;

#[cfg(not(windows))]
mod web_shell;

/// Start the native desktop UI on Windows. Other targets keep the existing Wry entry point.
pub fn run_desktop() {
    #[cfg(windows)]
    slint_app::run();

    #[cfg(not(windows))]
    web_shell::run();
}
