use serde::{Deserialize, Serialize};

/// Control point in `0..=127` on both axes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CurvePoint {
    pub x: u8,
    pub y: u8,
}

impl CurvePoint {
    pub const fn new(x: u8, y: u8) -> Self {
        Self { x, y }
    }
}

/// Compiles a stick response curve into the nine-point bank the controller plays.
///
/// Ported from OpenVader's `StickCurveCompiler` (originally from OpenFlydigi, MIT).
/// Linear `(0, 0, (63,63), (127,127))` produces `[50, 62, 75, 87, 100, 112, 125, 137, 150]`.
pub struct StickCurveCompiler;

impl StickCurveCompiler {
    pub const POINTS: usize = 9;

    /// Polyline nodes in percent (`x` = stick travel, `y` = output).
    pub fn nodes(
        dead_zone: u8,
        outer_dead_zone: u8,
        point1: CurvePoint,
        point2: CurvePoint,
    ) -> Vec<(f64, f64)> {
        let start = (dead_zone as f64, 0.0);
        let end = (100.0 - outer_dead_zone as f64, 100.0);
        let span = end.0 - start.0;
        if span <= 0.0 {
            return vec![start, end];
        }
        let scale = 100.0 / 127.0;
        let interior = |p: CurvePoint| {
            (
                start.0 + span * (p.x as f64 * scale) / 100.0,
                p.y as f64 * scale,
            )
        };
        vec![start, interior(point1), interior(point2), end]
    }

    /// Evaluates output at `x`, extrapolating the end segments past either end.
    pub fn sample(nodes: &[(f64, f64)], x: f64) -> f64 {
        if nodes.is_empty() {
            return x;
        }
        if nodes.len() == 1 {
            return nodes[0].1;
        }
        for i in 0..nodes.len() - 1 {
            let (ax, ay) = nodes[i];
            let (bx, by) = nodes[i + 1];
            if x <= bx || i == nodes.len() - 2 {
                if (ax - bx).abs() < f64::EPSILON {
                    return if x < ax { ay } else { by };
                }
                return ay + (by - ay) * (x - ax) / (bx - ax);
            }
        }
        nodes.last().unwrap().1
    }

    /// Bank bytes are `output_percent + 50`, truncated toward zero, clamped to `0..=150`.
    pub fn bank(
        dead_zone: u8,
        outer_dead_zone: u8,
        point1: CurvePoint,
        point2: CurvePoint,
    ) -> [u8; Self::POINTS] {
        let n = Self::nodes(dead_zone, outer_dead_zone, point1, point2);
        let mut out = [0u8; Self::POINTS];
        for (i, slot) in out.iter_mut().enumerate() {
            let value = Self::sample(&n, 100.0 * i as f64 / (Self::POINTS - 1) as f64);
            let clamped = value.clamp(-50.0, 100.0) as i32;
            *slot = (clamped + 50) as u8;
        }
        out
    }

    /// Response the controller will produce (`0.0..=1.0`) for UI drawing.
    pub fn response(bank: &[u8], travel: f64) -> f64 {
        if bank.len() != Self::POINTS {
            return travel;
        }
        let position = travel.clamp(0.0, 1.0) * (Self::POINTS - 1) as f64;
        let i = (position as usize).min(Self::POINTS - 2);
        let t = position - i as f64;
        let a = bank[i] as f64 - 50.0;
        let b = bank[i + 1] as f64 - 50.0;
        (a + (b - a) * t).clamp(0.0, 100.0) / 100.0
    }
}
