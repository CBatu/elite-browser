use crate::browser::UserEvent;
use std::{
    io::{Read, Write},
    net::TcpListener,
    thread,
    time::{Duration, Instant},
};
use tao::event_loop::EventLoopProxy;

pub fn start(proxy: EventLoopProxy<UserEvent>) {
    if std::env::var_os("ELITE_BENCHMARK_LOG").is_none() {
        return;
    }
    thread::spawn(move || {
        let listener = TcpListener::bind("127.0.0.1:0").expect("benchmark listener");
        let port = listener.local_addr().expect("benchmark address").port();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                thread::spawn(move || {
                    let mut stream = stream;
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                    let mut request = [0u8; 4096];
                    if !matches!(stream.read(&mut request), Ok(n) if n > 0) {
                        return;
                    }
                    let body = "<!doctype html><title>Local benchmark</title><h1>Local benchmark</h1><input placeholder='State test'>";
                    let response = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        body.len(),
                        body
                    );
                    if stream.write_all(response.as_bytes()).is_ok() {
                        record("http-served", Instant::now());
                    }
                });
            }
        });
        let mark = |name: &str| {
            let _ = proxy.send_event(UserEvent::BenchmarkMark(name.to_owned(), Instant::now()));
        };
        let send = |event| {
            let _ = proxy.send_event(event);
        };
        thread::sleep(Duration::from_secs(3));
        mark("empty");
        if std::env::var_os("ELITE_BENCHMARK_TAB_CONTROLS").is_some() {
            send(UserEvent::NewTab(format!(
                "http://127.0.0.1:{port}/foreground"
            )));
            thread::sleep(Duration::from_secs(2));
            send(UserEvent::NewBackgroundTab(format!(
                "http://127.0.0.1:{port}/background"
            )));
            thread::sleep(Duration::from_secs(2));
            mark("tab-controls-tested");
            mark("tab-controls-complete");
            return;
        }
        if std::env::var_os("ELITE_BENCHMARK_HISTORY").is_some() {
            send(UserEvent::OpenHistoryPage);
            thread::sleep(Duration::from_secs(2));
            send(UserEvent::SetTheme(crate::state::Theme::Light));
            send(UserEvent::SetSaveHistory(false));
            thread::sleep(Duration::from_secs(2));
            send(UserEvent::SetSaveHistory(true));
            mark("history-theme-and-toggle");
            return;
        }
        send(UserEvent::NewTab(format!("http://127.0.0.1:{port}/?tab=1")));
        thread::sleep(Duration::from_secs(3));
        mark("one-local-tab");
        if std::env::var_os("ELITE_BENCHMARK_SINGLE").is_some() {
            return;
        }
        for index in 2..=10 {
            send(UserEvent::NewTab(format!(
                "http://127.0.0.1:{port}/?tab={index}"
            )));
            thread::sleep(Duration::from_millis(300));
        }
        thread::sleep(Duration::from_secs(3));
        mark("ten-local-tabs");
        for index in 11..=30 {
            send(UserEvent::NewTab(format!(
                "http://127.0.0.1:{port}/?tab={index}"
            )));
            thread::sleep(Duration::from_millis(300));
        }
        thread::sleep(Duration::from_secs(3));
        mark("thirty-local-tabs");
        send(UserEvent::SwitchTab(1));
        thread::sleep(Duration::from_secs(30));
        mark("background-30s");
        for index in (1..=30).cycle().take(90) {
            send(UserEvent::SwitchTab(index));
            mark("switch");
            thread::sleep(Duration::from_millis(60));
        }
        send(UserEvent::ToggleSettingsPanel);
        thread::sleep(Duration::from_secs(2));
        send(UserEvent::ToggleSettingsPanel);
        send(UserEvent::CloseTab(30));
        mark("settings-and-close");
        if std::env::var_os("ELITE_BENCHMARK_DISCARD_SECONDS").is_some() {
            send(UserEvent::SwitchTab(1));
            thread::sleep(Duration::from_secs(2));
            send(UserEvent::Back);
            thread::sleep(Duration::from_secs(2));
            send(UserEvent::Forward);
            thread::sleep(Duration::from_secs(2));
            mark("restore-back-forward");
        }
        thread::sleep(Duration::from_secs(300));
        mark("background-5m");
    });
}

pub fn record(name: &str, sent: Instant) {
    let Some(path) = std::env::var_os("ELITE_BENCHMARK_LOG") else {
        return;
    };
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(
            file,
            "{name},queue_ms={:.3}",
            sent.elapsed().as_secs_f64() * 1000.0
        );
    }
}
