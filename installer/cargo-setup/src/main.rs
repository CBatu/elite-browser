use std::{
    path::PathBuf,
    process::{Command, ExitCode},
};

fn main() -> ExitCode {
    let project_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let script = project_root.join("installer/build-installer.ps1");
    let powershell = PathBuf::from(std::env::var_os("WINDIR").unwrap_or_default())
        .join("System32")
        .join("WindowsPowerShell")
        .join("v1.0")
        .join("powershell.exe");
    let status = Command::new(powershell)
        .args([
            "-NoLogo",
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(script)
        .status();

    match status {
        Ok(status) => ExitCode::from(status.code().unwrap_or(1).clamp(0, 255) as u8),
        Err(error) => {
            eprintln!("Kurulum betiği başlatılamadı: {error}");
            ExitCode::FAILURE
        }
    }
}
