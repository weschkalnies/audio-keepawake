use std::f64::consts::TAU;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use crate::config::Settings;

/// Länge eines Signals samt Ein- und Ausblendung.
const PULSE_SECONDS: f64 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wish {
    /// In Hz.
    pub frequency: f64,
    /// Von 0 bis 1.
    pub amplitude: f64,
    /// Sekunden vom Beginn eines Signals zum nächsten, 0 = Dauerton.
    pub interval: u32,
}

/// Gewünschter Ton, vom laufenden Audiostream ohne Sperre lesbar.
/// Frequenz und Pegel liegen zusammen in einem Wert, damit nie eine Mischung aus alt und neu gilt.
/// Beim Abstand wäre sie harmlos, weil jede Änderung erst ausgeblendet wird.
pub struct Target {
    tone: AtomicU64,
    interval: AtomicU32,
}

impl Target {
    const SILENCE: u64 = 0;

    pub fn new(settings: &Settings) -> Self {
        let target = Self {
            tone: AtomicU64::new(Self::SILENCE),
            interval: AtomicU32::new(0),
        };
        target.set(settings);
        target
    }

    pub fn set(&self, settings: &Settings) {
        let frequency = (settings.frequency as f32).to_bits();
        let amplitude = ((settings.amplitude / 100.0) as f32).to_bits();
        self.interval
            .store(settings.interval * 60, Ordering::Relaxed);
        self.tone.store(
            u64::from(frequency) << 32 | u64::from(amplitude),
            Ordering::Relaxed,
        );
    }

    /// Ton ausblenden.
    pub fn silence(&self) {
        self.tone.store(Self::SILENCE, Ordering::Relaxed);
    }

    /// None = Stille.
    pub fn get(&self) -> Option<Wish> {
        let bits = self.tone.load(Ordering::Relaxed);
        (bits != Self::SILENCE).then(|| Wish {
            frequency: f64::from(f32::from_bits((bits >> 32) as u32)),
            amplitude: f64::from(f32::from_bits(bits as u32)),
            interval: self.interval.load(Ordering::Relaxed),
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
    wish: Option<Wish>,
    /// Samples seit Beginn des letzten Signals.
    elapsed: u64,
    /// So viele Samples bis zum Ausblenden eines Signals.
    pulse: u64,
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
            wish: None,
            elapsed: 0,
            pulse: ((PULSE_SECONDS - fade_seconds) * sample_rate) as u64,
        }
    }

    /// Macht aus dem Wunsch kurze Signale mit Pausen. Nach jeder Änderung kommt sofort eines.
    fn pulsed(&mut self, wish: Option<Wish>) -> Option<(f64, f64)> {
        if wish != self.wish {
            self.wish = wish;
            self.elapsed = 0;
        }
        let wish = wish?;
        let on = wish.interval == 0 || self.elapsed < self.pulse;
        self.elapsed += 1;
        if self.elapsed as f64 >= f64::from(wish.interval) * self.sample_rate {
            self.elapsed = 0;
        }
        on.then_some((wish.frequency, wish.amplitude))
    }

    /// Neue Werte gelten erst, wenn der bisherige Ton ausgeblendet ist.
    pub fn next(&mut self, wish: Option<Wish>) -> f32 {
        let target = self.pulsed(wish);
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

    fn steady(frequency: f64, amplitude: f64) -> Wish {
        Wish {
            frequency,
            amplitude,
            interval: 0,
        }
    }

    #[test]
    fn plays_short_pulses_with_silence_between() {
        let rate = 8_000;
        let mut tone = Tone::new(rate, 0.5);
        let wish = Wish {
            interval: 60,
            ..steady(40.0, 0.25)
        };
        for _ in 0..3 {
            let minute: Vec<f32> = (0..60 * rate).map(|_| tone.next(Some(wish))).collect();
            let (pulse, pause) = minute.split_at(5 * rate as usize + 2);
            let peak = pulse.iter().fold(0f32, |m, s| m.max(s.abs()));
            assert!((peak - 0.25).abs() < 1e-3, "{peak}");
            assert!(pulse[4 * rate as usize..].iter().any(|s| s.abs() > 0.2));
            assert!(pause.iter().all(|s| *s == 0.0));
        }
    }

    fn measure(tone: &mut Tone, wish: Wish) -> (usize, f32) {
        let samples: Vec<f32> = (0..48_000).map(|_| tone.next(Some(wish))).collect();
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
            let wish = steady(frequency, amplitude);
            measure(&mut tone, wish);
            measure(&mut tone, wish);
            let (crossings, peak) = measure(&mut tone, wish);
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
                0..10_000 => Some(steady(15.0, 1.0)),
                10_000..30_000 => Some(steady(20.0, 0.5)),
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
            interval: 5,
            ..Settings::default()
        };
        let target = Target::new(&settings);
        let wish = Wish {
            interval: 300,
            ..steady(20.0, 0.5)
        };
        assert_eq!(target.get(), Some(wish));
        target.silence();
        assert_eq!(target.get(), None);
    }
}
