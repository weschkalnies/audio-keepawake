//! Start des Symbols bei der Anmeldung. Unabhängig vom Autostart des Tons, der die GUI nie braucht.

use audio_keepawake::Result;

/// Startet ohne Fenster, nur mit dem Symbol im Infobereich.
pub const TRAY_ONLY: &str = "--tray";

fn program() -> Result<String> {
    std::env::current_exe()?
        .into_os_string()
        .into_string()
        .map_err(|_| "Der Programmpfad enthält ungültige Zeichen".into())
}

pub fn set(enabled: bool) -> Result<()> {
    if enabled {
        system::enable(&program()?)
    } else if system::is_enabled()? {
        system::disable()
    } else {
        Ok(())
    }
}

pub use system::is_enabled;

#[cfg(any(target_os = "linux", test))]
fn desktop_entry(program: &str) -> String {
    let mut quoted = String::new();
    for character in program.chars() {
        match character {
            '"' | '`' | '$' | '\\' => quoted.extend(['\\', character]),
            '%' => quoted.push_str("%%"),
            _ => quoted.push(character),
        }
    }
    // Die Datei selbst wertet Rückstriche noch einmal aus.
    let quoted = quoted.replace('\\', "\\\\");
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=audio-keepawake\n\
         Exec=\"{quoted}\" {TRAY_ONLY}\n\
         Terminal=false\n"
    )
}

#[cfg(any(target_os = "macos", test))]
const LABEL: &str = "io.github.weschkalnies.audio-keepawake-gui";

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
        <string>{TRAY_ONLY}</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
</dict>
</plist>
"#
    )
}

#[cfg(unix)]
mod system {
    use std::path::PathBuf;

    use super::*;

    #[cfg(target_os = "macos")]
    fn file() -> Result<PathBuf> {
        let home = dirs::home_dir().ok_or("kein Benutzerordner gefunden")?;
        Ok(home.join(format!("Library/LaunchAgents/{LABEL}.plist")))
    }

    #[cfg(not(target_os = "macos"))]
    fn file() -> Result<PathBuf> {
        let folder = dirs::config_dir().ok_or("kein Konfigurationsordner gefunden")?;
        Ok(folder.join("autostart/audio-keepawake-gui.desktop"))
    }

    pub fn enable(program: &str) -> Result<()> {
        #[cfg(target_os = "macos")]
        let text = launch_agent(program);
        #[cfg(not(target_os = "macos"))]
        let text = desktop_entry(program);
        audio_keepawake::config::replace_file(&file()?, &text)
    }

    pub fn disable() -> Result<()> {
        Ok(std::fs::remove_file(file()?)?)
    }

    pub fn is_enabled() -> Result<bool> {
        Ok(file()?.exists())
    }
}

#[cfg(windows)]
mod system {
    use std::process::Command;

    use audio_keepawake::autostart::call;

    use super::*;

    const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    const NAME: &str = "audio-keepawake-gui";

    pub fn enable(program: &str) -> Result<()> {
        let value = format!("\"{program}\" {TRAY_ONLY}");
        call(
            Command::new("reg").args(["add", KEY, "/v", NAME, "/t", "REG_SZ", "/d", &value, "/f"]),
        )?;
        Ok(())
    }

    pub fn disable() -> Result<()> {
        call(Command::new("reg").args(["delete", KEY, "/v", NAME, "/f"]))?;
        Ok(())
    }

    pub fn is_enabled() -> Result<bool> {
        Ok(call(Command::new("reg").args(["query", KEY, "/v", NAME])).is_ok())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_program_paths() {
        assert!(desktop_entry("/a b/50%/$x").contains("Exec=\"/a b/50%%/\\\\$x\" --tray\n"));
        assert!(launch_agent("/A & B").contains("<string>/A &amp; B</string>"));
    }
}
