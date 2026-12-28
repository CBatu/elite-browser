mod app;
mod browser;
mod shortcuts;
mod state;

fn main() -> wry::Result<()> {
    app::run()
}
