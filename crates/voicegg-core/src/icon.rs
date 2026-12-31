//! The VoiceGG mark, drawn in code: sound above a line, and what is left of it below.
//! What crosses the line is what other people hear, so the mark itself tells the state.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Glyph {
    /// Noise stays above; the voice crosses.
    Clean,
    /// Everything crosses.
    Original,
    /// Nothing crosses.
    Silent,
}

/// Bars as (left edge, width, height above, height below) on a 16 x 16 grid; the line is at y=9.
fn bars(g: Glyph) -> [(f32, f32, f32, f32); 3] {
    let below = match g {
        Glyph::Clean => [0.0, 3.5, 0.0],
        Glyph::Original => [2.5, 3.5, 2.5],
        Glyph::Silent => [0.0; 3],
    };
    [
        (3.0, 2.0, 3.0, below[0]),
        (7.0, 2.0, 5.5, below[1]),
        (11.0, 2.0, 3.5, below[2]),
    ]
}

/// `size` x `size` straight-alpha RGBA: a rounded tile with the mark on it.
pub fn rgba(size: u32, tile: [u8; 3], ink: [u8; 3], glyph: Glyph) -> Vec<u8> {
    const GRID: u32 = 4; // samples per pixel side, for smooth edges
    const RADIUS: f32 = 3.5;
    let unit = |p: u32, s: u32| ((p * GRID + s) as f32 + 0.5) * 16.0 / (size * GRID) as f32;
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let (mut inside, mut mark) = (0u32, 0u32);
            for s in 0..GRID * GRID {
                let (u, v) = (unit(x, s % GRID), unit(y, s / GRID));
                let dx = (RADIUS - u).max(u - (16.0 - RADIUS)).max(0.0);
                let dy = (RADIUS - v).max(v - (16.0 - RADIUS)).max(0.0);
                if dx * dx + dy * dy > RADIUS * RADIUS {
                    continue;
                }
                inside += 1;
                mark += bars(glyph).iter().any(|&(left, w, up, down)| {
                    u >= left
                        && u < left + w
                        && ((v <= 8.5 && v > 8.5 - up) || (v >= 9.5 && v < 9.5 + down))
                }) as u32;
            }
            let share = mark as f32 / inside.max(1) as f32;
            for (t, i) in tile.into_iter().zip(ink) {
                out.push((f32::from(t) + (f32::from(i) - f32::from(t)) * share) as u8);
            }
            out.push((inside * 255 / (GRID * GRID)) as u8);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states_differ_without_colour() {
        let draw = |g| rgba(32, [0; 3], [255; 3], g);
        let (clean, original, silent) = (
            draw(Glyph::Clean),
            draw(Glyph::Original),
            draw(Glyph::Silent),
        );
        assert_eq!(clean.len(), 32 * 32 * 4);
        assert_eq!(clean[3], 0, "the corner is transparent");
        assert!(clean != original && clean != silent && original != silent);
    }
}
