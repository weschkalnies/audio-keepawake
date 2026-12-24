//! Was beim Schließen und Minimieren passiert. Eigene Datei, weil es nur das Fenster betrifft.

use std::path::PathBuf;

use audio_keepawake::{Result, config};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OnClose {
    #[default]
    Tray,
    Keep,
    Stop,
}

impl OnClose {
    pub const ALL: [Self; 3] = [Self::Tray, Self::Keep, Self::Stop];

    /// Ohne Infobereich gilt stattdessen das normale Verhalten.
    pub fn effective(self, tray: bool) -> Self {
        if self == Self::Tray && !tray {
            Self::Keep
        } else {
            self
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Tray => "Im Infobereich weiterlaufen",
            Self::Keep => "Beenden, Ton läuft weiter",
            Self::Stop => "Beenden und Ton ausschalten",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OnMinimize {
    #[default]
    Keep,
    Tray,
    Stop,
}

impl OnMinimize {
    pub const ALL: [Self; 3] = [Self::Keep, Self::Tray, Self::Stop];

    /// Ohne Infobereich gilt stattdessen das normale Verhalten.
    pub fn effective(self, tray: bool) -> Self {
        if self == Self::Tray && !tray {
            Self::Keep
        } else {
            self
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Keep => "Ton läuft weiter",
            Self::Tray => "In den Infobereich, Ton läuft weiter",
            Self::Stop => "Ton ausschalten",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Behavior {
    pub on_close: OnClose,
    pub on_minimize: OnMinimize,
}

impl Behavior {
    fn path() -> Result<PathBuf> {
        Ok(config::path()?.with_file_name("window.toml"))
    }

    pub fn load() -> Result<Self> {
        match std::fs::read_to_string(Self::path()?) {
            Ok(text) => Ok(toml::from_str(&text)?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }

    pub fn save(&self) -> Result<()> {
        config::replace_file(&Self::path()?, &toml::to_string(self)?)
    }
}
