//! Programmsymbol: eine Lautsprecherbox, deren Tieftöner ein offenes Auge ist.
//! Auch build.rs bindet diese Datei ein, für das Symbol der Windows-Programme.
//! Für die README liegt dieselbe Zeichnung in assets/icon.svg.

pub const GREEN: [u8; 3] = [46, 160, 67];

/// Weiße Box auf farbigem Kreis als RGBA. Koordinaten von -1 bis 1, y zeigt nach unten.
pub fn picture(size: u32, color: [u8; 3]) -> Vec<u8> {
    const SAMPLES: u32 = 4;
    let inside = |x: f32, y: f32| x.hypot(y) <= 0.96;
    let white = |x: f32, y: f32| {
        let corner = 0.14;
        let (dx, dy) = (x.abs() - 0.5 + corner, y.abs() - 0.7 + corner);
        let cabinet = dx.max(0.0).hypot(dy.max(0.0)) <= corner;
        let tweeter = x.hypot(y + 0.4) <= 0.13;
        let eye = (y - 0.2).abs() <= 0.26 * (1.0 - (x / 0.42).powi(2));
        let pupil = x.hypot(y - 0.2) <= 0.14;
        cabinet && !tweeter && (!eye || pupil)
    };
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    for row in 0..size {
        for column in 0..size {
            let (mut covered, mut whites) = (0, 0);
            for sample in 0..SAMPLES * SAMPLES {
                let at = |pixel: u32, part: u32| {
                    let position = pixel as f32 + (part as f32 + 0.5) / SAMPLES as f32;
                    position / size as f32 * 2.0 - 1.0
                };
                let (x, y) = (at(column, sample % SAMPLES), at(row, sample / SAMPLES));
                if inside(x, y) {
                    covered += 1;
                    whites += u32::from(white(x, y));
                }
            }
            for channel in color {
                let channel = u32::from(channel);
                let mixed = (channel * (covered - whites) + 255 * whites) / covered.max(1);
                pixels.push(mixed as u8);
            }
            pixels.push((covered * 255 / (SAMPLES * SAMPLES)) as u8);
        }
    }
    pixels
}
