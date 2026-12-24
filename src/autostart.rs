//! Autostart für den angemeldeten Benutzer, ohne Administratorrechte:
//! systemd-User-Dienst (Linux), LaunchAgent (macOS), Run-Schlüssel der Registry (Windows).

use std::path::Path;
use std::process::Command;

use crate::Result;

fn text(program: &Path) -> Result<&str> {
    program
        .to_str()
        .ok_or_else(|| "Der Programmpfad enthält ungültige Zeichen".into())
}

/// Führt einen Systembefehl aus und liefert seine Ausgabe, bei Misserfolg seine Fehlermeldung.
pub fn call(command: &mut Command) -> Result<String> {
    // Aus dem Fenster heraus würde Windows sonst kurz eine Konsole zeigen.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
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
    use std::path::PathBuf;

    use super::*;

    const UNIT: &str = "audio-keepawake.service";

    fn file() -> Result<PathBuf> {
        let folder = dirs::config_dir().ok_or("kein Konfigurationsordner gefunden")?;
        Ok(folder.join("systemd/user").join(UNIT))
    }

    fn systemctl(args: &[&str]) -> Result<String> {
        call(Command::new("systemctl").arg("--user").args(args))
    }

    pub fn register(program: &Path) -> Result<()> {
        let file = file()?;
        std::fs::create_dir_all(file.parent().ok_or("ungültiger Pfad")?)?;
        std::fs::write(&file, systemd_unit(text(program)?))?;
        systemctl(&["daemon-reload"])?;
        systemctl(&["enable", UNIT])?;
        Ok(())
    }

    pub fn start(_program: &Path) -> Result<()> {
        systemctl(&["restart", UNIT])?;
        Ok(())
    }

    pub fn stop() -> Result<()> {
        if file()?.exists() {
            systemctl(&["stop", UNIT])?;
        }
        Ok(())
    }

    pub fn unregister() -> Result<()> {
        let file = file()?;
        if file.exists() {
            systemctl(&["disable", UNIT])?;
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
    use std::path::PathBuf;

    use super::*;

    fn file() -> Result<PathBuf> {
        let home = dirs::home_dir().ok_or("kein Benutzerordner gefunden")?;
        Ok(home.join(format!("Library/LaunchAgents/{LABEL}.plist")))
    }

    fn domain() -> Result<String> {
        Ok(format!("gui/{}", call(Command::new("id").arg("-u"))?))
    }

    pub fn stop() -> Result<()> {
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

    pub fn register(program: &Path) -> Result<()> {
        let file = file()?;
        std::fs::create_dir_all(file.parent().ok_or("ungültiger Pfad")?)?;
        std::fs::write(&file, launch_agent(text(program)?))?;
        Ok(())
    }

    pub fn start(_program: &Path) -> Result<()> {
        stop()?;
        call(
            Command::new("launchctl")
                .arg("bootstrap")
                .arg(domain()?)
                .arg(file()?),
        )?;
        Ok(())
    }

    pub fn unregister() -> Result<()> {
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

    /// Beendet andere laufende Instanzen, auch ältere Versionen ohne Stoppdatei.
    pub fn stop() -> Result<()> {
        let filter = format!("PID ne {}", std::process::id());
        // Läuft keine andere Instanz, ist das kein Fehler.
        let _ = call(Command::new("taskkill").args([
            "/F",
            "/FI",
            &filter,
            "/IM",
            "audio-keepawake.exe",
        ]));
        Ok(())
    }

    pub fn register(program: &Path) -> Result<()> {
        let value = format!("\"{}\" background", text(program)?);
        call(
            Command::new("reg").args(["add", KEY, "/v", NAME, "/t", "REG_SZ", "/d", &value, "/f"]),
        )?;
        Ok(())
    }

    pub fn start(program: &Path) -> Result<()> {
        crate::control::start(program)
    }

    pub fn unregister() -> Result<()> {
        if is_enabled()? {
            call(Command::new("reg").args(["delete", KEY, "/v", NAME, "/f"]))?;
        }
        Ok(())
    }

    pub fn is_enabled() -> Result<bool> {
        Ok(call(Command::new("reg").args(["query", KEY, "/v", NAME])).is_ok())
    }
}

/// `register` und `unregister` ändern nur den Start bei der Anmeldung, nicht das laufende Programm.
pub use system::{is_enabled, register, unregister};

/// Richtet den Start bei der Anmeldung ein und startet das Programm sofort neu.
pub fn enable(program: &Path) -> Result<()> {
    register(program)?;
    stop()?;
    system::start(program)
}

/// Entfernt den Start bei der Anmeldung und beendet das Programm.
pub fn disable() -> Result<()> {
    stop()?;
    unregister()
}

fn stop() -> Result<()> {
    // Erst freundlich mit Ausblenden, danach räumt der Systemdienst auf.
    let stopped = crate::control::stop();
    system::stop()?;
    if crate::control::is_running()? {
        stopped
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_program_paths() {
        assert!(systemd_unit("/a b/50%/$x").contains("ExecStart=\"/a b/50%%/$$x\"\n"));
        assert!(launch_agent("/A & B/<x>").contains("<string>/A &amp; B/&lt;x&gt;</string>"));
    }
}
