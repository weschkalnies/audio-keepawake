//! Gemeinsamer Kern von Kommandozeile und Fenster.
//!
//! Den Ton spielt immer das Kommandozeilenprogramm. Bedienoberflächen steuern es nur über
//! `control`, `config` und `autostart` und kennen sich gegenseitig nicht. Ein Symbol im
//! Infobereich kann deshalb später dieselben Funktionen nutzen wie das Fenster.

pub mod autostart;
pub mod config;
pub mod control;
pub mod engine;
mod signal;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
