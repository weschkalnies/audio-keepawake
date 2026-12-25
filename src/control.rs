//! Steuert das im Hintergrund laufende Programm über Dateien im Konfigurationsordner:
//! `running.lock` ist gesperrt, solange es läuft, `status` beschreibt seinen Zustand,
//! und das Anlegen von `stop` beendet es.

use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime};

use crate::{Result, config};

const TIMEOUT: Duration = Duration::from_secs(5);
const POLL: Duration = Duration::from_millis(50);

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Off,
    /// Der Ton läuft, mit Gerät und Werten.
    Active(String),
    /// Das Programm läuft, kann aber gerade nicht spielen, mit Grund.
    Waiting(String),
}

fn file(name: &str) -> Result<PathBuf> {
    Ok(config::path()?.with_file_name(name))
}

fn open(name: &str) -> Result<File> {
    let path = file(name)?;
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    Ok(OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)?)
}

/// Kennzeichnet das laufende Programm. Verhindert auch, dass sich die Töne mehrerer Instanzen
/// über den erlaubten Pegel hinaus addieren.
pub struct Running {
    _lock: File,
}

impl Running {
    pub fn new() -> Result<Self> {
        let lock = open("running.lock")?;
        // Mehrere Versuche, weil is_running die Sperre für einen Augenblick selbst hält.
        for attempt in 0.. {
            match lock.try_lock() {
                Ok(()) => break,
                Err(TryLockError::WouldBlock) if attempt < 5 => std::thread::sleep(POLL),
                Err(TryLockError::WouldBlock) => return Err("audio-keepawake läuft bereits".into()),
                Err(TryLockError::Error(error)) => return Err(error.into()),
            }
        }
        // Vorläufig: Startzeit für die Laufzeitanzeige im Fenster.
        let _ = lock.set_modified(SystemTime::now());
        remove("stop");
        remove("status");
        Ok(Self { _lock: lock })
    }

    /// Dient nur der Anzeige, ein Schreibfehler darf den Ton nicht beenden.
    pub fn report(&self, state: &State) {
        let text = match state {
            State::Off => return,
            State::Active(text) => format!("active\n{text}"),
            State::Waiting(text) => format!("waiting\n{text}"),
        };
        let written = file("status").and_then(|path| config::replace_file(&path, &text));
        if let Err(error) = written {
            eprintln!("Zustand nicht gespeichert: {error}");
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        remove("status");
    }
}

fn remove(name: &str) {
    if let Ok(path) = file(name) {
        let _ = std::fs::remove_file(path);
    }
}

pub(crate) fn stop_requested() -> bool {
    file("stop").is_ok_and(|path| path.exists())
}

pub fn is_running() -> Result<bool> {
    match open("running.lock")?.try_lock() {
        Ok(()) => Ok(false),
        Err(TryLockError::WouldBlock) => Ok(true),
        Err(TryLockError::Error(error)) => Err(error.into()),
    }
}

/// Vorläufig: wie lange das Programm schon läuft, nur gültig, solange es läuft.
pub fn uptime() -> Option<Duration> {
    let started = file("running.lock")
        .ok()?
        .metadata()
        .ok()?
        .modified()
        .ok()?;
    started.elapsed().ok()
}

pub fn state() -> Result<State> {
    if !is_running()? {
        return Ok(State::Off);
    }
    let text = std::fs::read_to_string(file("status")?).unwrap_or_default();
    Ok(parse(&text))
}

fn parse(text: &str) -> State {
    match text.split_once('\n') {
        Some(("active", text)) => State::Active(text.into()),
        Some(("waiting", text)) => State::Waiting(text.into()),
        _ => State::Waiting("Startet".into()),
    }
}

fn wait_for(running: bool) -> Result<bool> {
    let deadline = Instant::now() + TIMEOUT;
    while Instant::now() < deadline {
        if is_running()? == running {
            return Ok(true);
        }
        std::thread::sleep(POLL);
    }
    Ok(false)
}

/// Beendet das laufende Programm, egal wie es gestartet wurde, und wartet auf sein Ende.
pub fn stop() -> Result<()> {
    if !is_running()? {
        return Ok(());
    }
    std::fs::write(file("stop")?, "")?;
    let stopped = wait_for(false);
    remove("stop");
    if stopped? {
        Ok(())
    } else {
        Err("Das laufende audio-keepawake reagiert nicht".into())
    }
}

/// Startet das Kommandozeilenprogramm ohne Konsole, es überlebt das Ende des Aufrufers.
pub fn start(program: &Path) -> Result<()> {
    if is_running()? {
        return Ok(());
    }
    let mut command = Command::new(program);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut child = command
        .spawn()
        .map_err(|e| format!("{}: {e}", program.display()))?;
    // Beendete Kindprozesse abholen, solange der Aufrufer noch läuft.
    std::thread::spawn(move || child.wait());
    if wait_for(true)? {
        Ok(())
    } else {
        Err("audio-keepawake ließ sich nicht starten".into())
    }
}

/// Sorgt dafür, dass es nur ein Fenster und ein Symbol gibt. Solange die Datei offen ist, gehört
/// das Fenster dem Aufrufer. Bei None ist schon eines da, mit `show` wird es gebeten, sich zu zeigen.
pub fn claim_window(show: bool) -> Result<Option<File>> {
    let lock = open("window.lock")?;
    match lock.try_lock() {
        Ok(()) => {
            remove("show");
            Ok(Some(lock))
        }
        Err(TryLockError::WouldBlock) => {
            if show {
                std::fs::write(file("show")?, "")?;
            }
            Ok(None)
        }
        Err(TryLockError::Error(error)) => Err(error.into()),
    }
}

/// Ob seit dem letzten Aufruf ein zweites Fenster gestartet werden sollte.
pub fn take_show_request() -> bool {
    file("show").is_ok_and(|path| std::fs::remove_file(path).is_ok())
}

/// Das Kommandozeilenprogramm im selben Ordner wie das aufrufende Programm.
pub fn sibling_program() -> Result<PathBuf> {
    let name = format!("audio-keepawake{}", std::env::consts::EXE_SUFFIX);
    let path = std::env::current_exe()?.with_file_name(name);
    if path.is_file() {
        Ok(path)
    } else {
        Err(format!(
            "{} fehlt, beide Programme gehören in denselben Ordner",
            path.display()
        )
        .into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_status() {
        assert_eq!(parse("active\nA, 15 Hz"), State::Active("A, 15 Hz".into()));
        assert_eq!(parse("waiting\nweg"), State::Waiting("weg".into()));
        assert!(matches!(parse(""), State::Waiting(_)));
    }
}
