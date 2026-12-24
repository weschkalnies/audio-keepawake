use std::f64::consts::TAU;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::config::Settings;

/// Gewünschter Ton, vom laufenden Audiostream ohne Sperre lesbar.
/// Frequenz und Pegel liegen zusammen in einem Wert, damit nie eine Mischung aus alt und neu gilt.
pub struct Target(AtomicU64);

impl Target {
    const SILENCE: u64 = 0;

    pub fn new(settings: &Settings) -> Self {
        let target = Self(AtomicU64::new(Self::SILENCE));
        target.set(settings);
        target
    }

    pub fn set(&self, settings: &Settings) {
        let frequency = (settings.frequency as f32).to_bits();
        let amplitude = ((settings.amplitude / 100.0) as f32).to_bits();
        self.0.store(
            u64::from(frequency) << 32 | u64::from(amplitude),
            Ordering::Relaxed,
        );
    }

    /// Ton ausblenden.
    pub fn silence(&self) {
        self.0.store(Self::SILENCE, Ordering::Relaxed);
    }

    /// Frequenz in Hz und Pegel von 0 bis 1, None = Stille.
    pub fn get(&self) -> Option<(f64, f64)> {
        let bits = self.0.load(Ordering::Relaxed);
        (bits != Self::SILENCE).then(|| {
            (
                f64::from(f32::from_bits((bits >> 32) as u32)),
                f64::from(f32::from_bits(bits as u32)),
            )
        })
    }
}

/// Sinus mit weicher Ein- und Ausblendung, damit es beim Starten, Ändern und Beenden nicht knackt.
pub struct Tone {
    sample_rate: f64,
    phase: f64,
    frequency: f64,
    amplitude: f64,
    gain: f64,
    gain_step: f64,
}

impl Tone {
    pub fn new(sample_rate: u32, fade_seconds: f64) -> Self {
        let sample_rate = f64::from(sample_rate);
        Self {
            sample_rate,
            phase: 0.0,
            frequency: 0.0,
            amplitude: 0.0,
            gain: 0.0,
            gain_step: 1.0 / (fade_seconds * sample_rate),
        }
    }

    /// Neue Werte gelten erst, wenn der bisherige Ton ausgeblendet ist.
    pub fn next(&mut self, target: Option<(f64, f64)>) -> f32 {
        if self.gain == 0.0
            && let Some((frequency, amplitude)) = target
        {
            self.frequency = frequency;
            self.amplitude = amplitude;
        }
        let step = if target == Some((self.frequency, self.amplitude)) {
            self.gain_step
        } else {
            -self.gain_step
        };
        self.gain = (self.gain + step).clamp(0.0, 1.0);
        let value = (self.phase * TAU).sin() * self.amplitude * self.gain;
        self.phase = (self.phase + self.frequency / self.sample_rate).fract();
        value as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measure(tone: &mut Tone, target: (f64, f64)) -> (usize, f32) {
        let samples: Vec<f32> = (0..48_000).map(|_| tone.next(Some(target))).collect();
        let crossings = samples
            .windows(2)
            .filter(|w| w[0] < 0.0 && w[1] >= 0.0)
            .count();
        (crossings, samples.iter().fold(0f32, |m, s| m.max(s.abs())))
    }

    #[test]
    fn follows_requested_frequency_and_amplitude() {
        let mut tone = Tone::new(48_000, 0.5);
        for (frequency, amplitude) in [(15.0, 0.01), (30.0, 0.05), (1000.0, 0.01)] {
            // Ausblenden und Einblenden dauern zusammen eine Sekunde.
            measure(&mut tone, (frequency, amplitude));
            measure(&mut tone, (frequency, amplitude));
            let (crossings, peak) = measure(&mut tone, (frequency, amplitude));
            assert!(crossings.abs_diff(frequency as usize) <= 1, "{crossings}");
            assert!((f64::from(peak) - amplitude).abs() < 1e-5, "{peak}");
        }
    }

    #[test]
    fn starts_changes_and_stops_without_jumps() {
        let mut tone = Tone::new(48_000, 0.1);
        let mut previous = 0.0;
        for i in 0..40_000 {
            let target = match i {
                0..10_000 => Some((15.0, 1.0)),
                10_000..30_000 => Some((20.0, 0.5)),
                _ => None,
            };
            let value = tone.next(target);
            assert!((value - previous).abs() < 0.003);
            previous = value;
        }
        assert_eq!(previous, 0.0);
    }

    #[test]
    fn target_keeps_values() {
        let settings = Settings {
            frequency: 20.0,
            amplitude: 50.0,
            ..Settings::default()
        };
        let target = Target::new(&settings);
        assert_eq!(target.get(), Some((20.0, 0.5)));
        target.silence();
        assert_eq!(target.get(), None);
    }
}
