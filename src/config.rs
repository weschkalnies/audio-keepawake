use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::Result;

pub const MIN_FREQUENCY: f64 = 10.0;
pub const MAX_FREQUENCY: f64 = 20_000.0;
/// Bis hier arbeitet der Subwoofer, darüber zunehmend die empfindlicheren kleinen Lautsprecher.
pub const BASS_LIMIT: f64 = 40.0;
pub const MIN_AMPLITUDE: f64 = 0.01;
const MAX_AMPLITUDE_BASS: f64 = 5.0;
const MAX_AMPLITUDE_ABOVE: f64 = 1.0;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub device: String,
    pub frequency: f64,
    pub amplitude: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            device: String::new(),
            frequency: 20.0,
            amplitude: 2.0,
        }
    }
}

impl Settings {
    pub fn load(path: &Path) -> Result<Self> {
        match std::fs::read_to_string(path) {
            Ok(text) => {
                toml::from_str(&text).map_err(|e| format!("{}:\n{e}", path.display()).into())
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("{}: {e}", path.display()).into()),
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        replace_file(path, &self.to_toml())
    }

    fn to_toml(&self) -> String {
        format!(
            "# Teil des Gerätenamens oder der ID, siehe \"audio-keepawake list\". Leer = Standardgerät.\n\
             device = {}\n\n\
             # Tonhöhe in Hz, {MIN_FREQUENCY} bis {MAX_FREQUENCY}. Unhörbar tief sind etwa 10 bis 20.\n\
             frequency = {:?}\n\n\
             # Pegel in Prozent. Höchstens {MAX_AMPLITUDE_BASS} bis {BASS_LIMIT} Hz, darüber höchstens {MAX_AMPLITUDE_ABOVE}.\n\
             amplitude = {:?}\n",
            toml::Value::String(self.device.clone()),
            self.frequency,
            self.amplitude,
        )
    }

    pub fn max_amplitude(&self) -> f64 {
        if self.frequency <= BASS_LIMIT {
            MAX_AMPLITUDE_BASS
        } else {
            MAX_AMPLITUDE_ABOVE
        }
    }

    /// Lehnt Werte ab, die Lautsprecher unnötig belasten. Auch NaN fällt hier durch.
    pub fn check(&self) -> Result<()> {
        if !(MIN_FREQUENCY..=MAX_FREQUENCY).contains(&self.frequency) {
            return Err(format!(
                "Frequenz {} Hz ist nicht erlaubt, möglich sind {MIN_FREQUENCY} bis {MAX_FREQUENCY} Hz",
                self.frequency
            )
            .into());
        }
        let max = self.max_amplitude();
        if !(MIN_AMPLITUDE..=max).contains(&self.amplitude) {
            return Err(format!(
                "Pegel {} % ist nicht erlaubt, bei {} Hz sind {MIN_AMPLITUDE} bis {max} % möglich",
                self.amplitude, self.frequency
            )
            .into());
        }
        Ok(())
    }
}

/// Ersetzt die Datei in einem Schritt, damit niemand einen halb geschriebenen Inhalt liest.
pub(crate) fn replace_file(path: &Path, text: &str) -> Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    // Ist die Datei ein symbolischer Link, soll er erhalten bleiben.
    let path = path.canonicalize().unwrap_or_else(|_| path.into());
    let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&temporary, text)?;
    std::fs::rename(&temporary, &path)?;
    Ok(())
}

pub fn path() -> Result<PathBuf> {
    let folder = dirs::config_dir().ok_or("kein Konfigurationsordner gefunden")?;
    Ok(folder.join("audio-keepawake").join("config.toml"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn allowed(frequency: f64, amplitude: f64) -> bool {
        let device = String::new();
        Settings {
            device,
            frequency,
            amplitude,
        }
        .check()
        .is_ok()
    }

    #[test]
    fn enforces_limits() {
        assert!(Settings::default().check().is_ok());
        assert!(allowed(10.0, 5.0) && allowed(40.0, 5.0) && allowed(20_000.0, 1.0));
        assert!(!allowed(9.9, 1.0) && !allowed(20_001.0, 1.0));
        assert!(!allowed(40.0, 5.1) && !allowed(40.1, 1.1) && !allowed(15.0, 0.0));
        assert!(!allowed(15.0, -1.0) && !allowed(f64::NAN, 1.0) && !allowed(15.0, f64::NAN));
        assert!(!allowed(15.0, f64::INFINITY));
    }

    #[test]
    fn survives_saving_and_loading() {
        let settings = Settings {
            device: "Gerät \"A\" \\ B".into(),
            frequency: 20.0,
            amplitude: 0.25,
        };
        assert_eq!(
            toml::from_str::<Settings>(&settings.to_toml()).unwrap(),
            settings
        );
    }
}
