use std::f64::consts::TAU;

/// Sinus mit weicher Ein- und Ausblendung, damit es beim Starten und Beenden nicht knackt.
pub struct Tone {
    phase: f64,
    phase_step: f64,
    amplitude: f64,
    gain: f64,
    gain_step: f64,
}

impl Tone {
    pub fn new(frequency: f64, amplitude: f64, sample_rate: u32, fade_seconds: f64) -> Self {
        let rate = f64::from(sample_rate);
        Self {
            phase: 0.0,
            phase_step: frequency / rate,
            amplitude,
            gain: 0.0,
            gain_step: 1.0 / (fade_seconds * rate),
        }
    }

    pub fn next(&mut self, stopping: bool) -> f32 {
        let step = if stopping {
            -self.gain_step
        } else {
            self.gain_step
        };
        self.gain = (self.gain + step).clamp(0.0, 1.0);
        let value = (self.phase * TAU).sin() * self.amplitude * self.gain;
        self.phase = (self.phase + self.phase_step).fract();
        value as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_requested_frequency_and_amplitude() {
        let mut tone = Tone::new(15.0, 0.01, 48_000, 0.5);
        for _ in 0..48_000 {
            tone.next(false);
        }
        let samples: Vec<f32> = (0..48_000).map(|_| tone.next(false)).collect();
        let crossings = samples
            .windows(2)
            .filter(|w| w[0] < 0.0 && w[1] >= 0.0)
            .count();
        assert!((14..=16).contains(&crossings), "{crossings}");
        let peak = samples.iter().fold(0f32, |m, s| m.max(s.abs()));
        assert!((peak - 0.01).abs() < 1e-5, "{peak}");
    }

    #[test]
    fn starts_and_stops_without_jumps() {
        let mut tone = Tone::new(15.0, 1.0, 48_000, 0.1);
        let mut previous = 0.0;
        for i in 0..20_000 {
            let value = tone.next(i >= 10_000);
            assert!((value - previous).abs() < 0.003);
            previous = value;
        }
        assert_eq!(previous, 0.0);
    }
}
