//! Gemeinsamer Kern von Kommandozeile und Fenster.
//!
//! Den Ton spielt immer das Kommandozeilenprogramm. Bedienoberflächen steuern es nur über
//! `control`, `config` und `autostart`.

pub mod autostart;
pub mod config;
pub mod control;
pub mod engine;
mod signal;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
