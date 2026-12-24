//! Autostart für den angemeldeten Benutzer, ohne Administratorrechte:
//! systemd-User-Dienst (Linux), LaunchAgent (macOS), Run-Schlüssel der Registry (Windows).

use std::path::PathBuf;
use std::process::Command;

use crate::Result;

fn program() -> Result<String> {
    let path: PathBuf = std::env::current_exe()?;
    path.into_os_string()
        .into_string()
        .map_err(|_| "Der Programmpfad enthält ungültige Zeichen".into())
}

/// Führt einen Systembefehl aus und liefert seine Ausgabe, bei Misserfolg seine Fehlermeldung.
fn call(command: &mut Command) -> Result<String> {
    let name = command.get_program().to_string_lossy().into_owned();
    let output = command.output().map_err(|e| format!("{name}: {e}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        let text = String::from_utf8_lossy(&output.stderr);
        Err(format!("{name}: {}", text.trim()).into())
    }
}

#[cfg(any(target_os = "linux", test))]
fn systemd_unit(program: &str) -> String {
    let program = program
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('%', "%%")
        .replace('$', "$$");
    format!(
        "[Unit]\n\
         Description=Lautsprecher mit unhörbarem Ton wach halten\n\
         After=pipewire-pulse.service pulseaudio.service\n\n\
         [Service]\n\
         ExecStart=\"{program}\"\n\
         Restart=on-failure\n\
         RestartSec=30\n\n\
         [Install]\n\
         WantedBy=default.target\n"
    )
}

#[cfg(any(target_os = "macos", test))]
const LABEL: &str = "io.github.weschkalnies.audio-keepawake";

#[cfg(any(target_os = "macos", test))]
fn launch_agent(program: &str) -> String {
    let program = program
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{LABEL}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{program}</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>KeepAlive</key>
    <dict>
        <key>SuccessfulExit</key>
        <false/>
    </dict>
    <key>ThrottleInterval</key>
    <integer>30</integer>
</dict>
</plist>
"#
    )
}

#[cfg(target_os = "linux")]
mod system {
    use super::*;

    const UNIT: &str = "audio-keepawake.service";

    fn file() -> Result<PathBuf> {
        let folder = dirs::config_dir().ok_or("kein Konfigurationsordner gefunden")?;
        Ok(folder.join("systemd/user").join(UNIT))
    }

    fn systemctl(args: &[&str]) -> Result<String> {
        call(Command::new("systemctl").arg("--user").args(args))
    }

    pub fn enable() -> Result<()> {
        let file = file()?;
        std::fs::create_dir_all(file.parent().ok_or("ungültiger Pfad")?)?;
        std::fs::write(&file, systemd_unit(&program()?))?;
        systemctl(&["daemon-reload"])?;
        systemctl(&["enable", UNIT])?;
        systemctl(&["restart", UNIT])?;
        Ok(())
    }

    pub fn disable() -> Result<()> {
        let file = file()?;
        if file.exists() {
            systemctl(&["disable", "--now", UNIT])?;
            std::fs::remove_file(file)?;
            systemctl(&["daemon-reload"])?;
        }
        Ok(())
    }

    pub fn is_enabled() -> Result<bool> {
        Ok(file()?.exists() && systemctl(&["is-enabled", UNIT]).is_ok())
    }
}

#[cfg(target_os = "macos")]
mod system {
    use super::*;

    fn file() -> Result<PathBuf> {
        let home = dirs::home_dir().ok_or("kein Benutzerordner gefunden")?;
        Ok(home.join(format!("Library/LaunchAgents/{LABEL}.plist")))
    }

    fn domain() -> Result<String> {
        Ok(format!("gui/{}", call(Command::new("id").arg("-u"))?))
    }

    fn unload() -> Result<()> {
        let target = format!("{}/{LABEL}", domain()?);
        if call(Command::new("launchctl").args(["print", &target])).is_ok() {
            call(Command::new("launchctl").args(["bootout", &target]))?;
            // bootout kehrt zurück, bevor das Programm ausgeblendet und beendet ist.
            for _ in 0..50 {
                if call(Command::new("launchctl").args(["print", &target])).is_err() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        }
        Ok(())
    }

    pub fn enable() -> Result<()> {
        let file = file()?;
        unload()?;
        std::fs::create_dir_all(file.parent().ok_or("ungültiger Pfad")?)?;
        std::fs::write(&file, launch_agent(&program()?))?;
        call(
            Command::new("launchctl")
                .arg("bootstrap")
                .arg(domain()?)
                .arg(&file),
        )?;
        Ok(())
    }

    pub fn disable() -> Result<()> {
        unload()?;
        let file = file()?;
        if file.exists() {
            std::fs::remove_file(file)?;
        }
        Ok(())
    }

    pub fn is_enabled() -> Result<bool> {
        Ok(file()?.exists())
    }
}

#[cfg(windows)]
mod system {
    use super::*;

    const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    const NAME: &str = "audio-keepawake";

    /// Beendet andere laufende Instanzen, nicht den aktuellen Prozess.
    fn stop_others() -> Result<()> {
        let path = PathBuf::from(program()?);
        let image = path.file_name().ok_or("ungültiger Pfad")?;
        let filter = format!("PID ne {}", std::process::id());
        // Läuft keine andere Instanz, ist das kein Fehler.
        let _ = call(
            Command::new("taskkill")
                .args(["/F", "/FI", &filter, "/IM"])
                .arg(image),
        );
        Ok(())
    }

    pub fn enable() -> Result<()> {
        let value = format!("\"{}\" background", program()?);
        call(
            Command::new("reg").args(["add", KEY, "/v", NAME, "/t", "REG_SZ", "/d", &value, "/f"]),
        )?;
        stop_others()?;
        start_hidden()
    }

    pub fn disable() -> Result<()> {
        if is_enabled()? {
            call(Command::new("reg").args(["delete", KEY, "/v", NAME, "/f"]))?;
            stop_others()?;
        }
        Ok(())
    }

    pub fn is_enabled() -> Result<bool> {
        Ok(call(Command::new("reg").args(["query", KEY, "/v", NAME])).is_ok())
    }

    pub fn start_hidden() -> Result<()> {
        use std::os::windows::process::CommandExt;
        use std::process::Stdio;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        Command::new(program()?)
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        Ok(())
    }
}

#[cfg(windows)]
pub use system::start_hidden;
pub use system::{disable, enable, is_enabled};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_program_paths() {
        assert!(systemd_unit("/a b/50%/$x").contains("ExecStart=\"/a b/50%%/$$x\"\n"));
        assert!(launch_agent("/A & B/<x>").contains("<string>/A &amp; B/&lt;x&gt;</string>"));
    }
}
