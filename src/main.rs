#[path = "core/app/mod.rs"]
mod app;
#[cfg(feature = "benchmark")]
#[path = "core/benchmark.rs"]
mod benchmark;
#[path = "core/browser/mod.rs"]
mod browser;
#[path = "core/history.rs"]
mod history;
#[path = "core/resources.rs"]
mod resources;
#[path = "core/shortcuts.rs"]
mod shortcuts;
#[path = "core/state.rs"]
mod state;
#[path = "core/window_frame.rs"]
mod window_frame;

fn main() -> wry::Result<()> {
    // Set the WebView2 initial surface color before creating any WebViews.
    #[cfg(target_os = "windows")]
    unsafe {
        std::env::set_var("WEBVIEW2_DEFAULT_BACKGROUND_COLOR", "FF111111");
    }
    app::run()
}
