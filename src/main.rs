mod app;
#[cfg(feature = "benchmark")]
mod benchmark;
mod browser;
mod history;
mod resources;
mod shortcuts;
mod state;
mod window_frame;

fn main() -> wry::Result<()> {
    // Set the WebView2 initial surface color before creating any WebViews.
    #[cfg(target_os = "windows")]
    unsafe {
        std::env::set_var("WEBVIEW2_DEFAULT_BACKGROUND_COLOR", "FF111111");
    }
    app::run()
}
