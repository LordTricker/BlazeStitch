// Modified by Oskar Moszczyński (BlazeCode) for BlazeStitch, an independent fork of ZigZag (Apache-2.0). See NOTICE and the Git history for what changed.
//! The canvas's view of the design: which point is at its center, and
//! how close in it is. Screen positions are in points, the window's or
//! the view's own, as `emath` (egui's math, no UI) has them.

use crate::geom::P;
use epaint::emath::{Pos2, Rect, Vec2};

/// Maps design units (0.1 mm, y down) to screen points.
#[derive(Clone, Copy, Debug)]
pub struct View {
    /// Design point (units) shown at the canvas center.
    pub center: P,
    /// Screen points per millimetre.
    pub scale: f32,
    /// The canvas turned half a turn about its center: the design as the
    /// machine has it (the hoop put in with its mounting plate away from
    /// the person), rather than as it is drawn.
    pub flip: bool,
}

impl Default for View {
    fn default() -> Self {
        View {
            center: P::default(),
            scale: 8.0,
            flip: false,
        }
    }
}

impl View {
    /// 1, or -1 when the canvas is turned: the sign of design-to-screen.
    pub fn sign(self) -> f64 {
        if self.flip { -1.0 } else { 1.0 }
    }
    /// Move the view so the design follows a pointer that moved `d` screen
    /// points (a pan, or a scroll).
    pub fn pan_by(&mut self, d: Vec2) {
        let k = 10.0 / self.scale as f64 * self.sign();
        self.center = self.center - P::new(d.x as f64, d.y as f64) * k;
    }
    pub fn to_screen(self, rect: Rect, p: P) -> Pos2 {
        let d = (p - self.center) * (self.scale as f64 / 10.0 * self.sign());
        rect.center() + Vec2::new(d.x as f32, d.y as f32)
    }
    pub fn to_design(self, rect: Rect, s: Pos2) -> P {
        let scale = if self.scale.is_finite() && self.scale > 0.0 {
            self.scale as f64
        } else {
            1.0
        };
        let d = s - rect.center();
        self.center + P::new(d.x as f64, d.y as f64) * (10.0 / scale * self.sign())
    }
    /// Zoom by `factor`, keeping the design point under `anchor` fixed.
    pub fn zoom_at(&mut self, rect: Rect, anchor: Pos2, factor: f32) {
        if !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let before = self.to_design(rect, anchor);
        self.scale = (self.scale * factor).clamp(1.0, 120.0);
        let after = self.to_design(rect, anchor);
        self.center = self.center + (before - after);
    }
    /// Scale by `factor` about the canvas center (the interface changing
    /// size under a design that isn't to).
    pub fn rescale(&mut self, factor: f32) {
        if !factor.is_finite() || factor <= 0.0 {
            return;
        }
        self.scale = (self.scale * factor).clamp(1.0, 120.0);
    }
    /// Fit a box of `w_mm` × `h_mm` centered at `c` into `rect`.
    pub fn fit(&mut self, rect: Rect, c: P, w_mm: f64, h_mm: f64) {
        self.center = c;
        let s = (rect.width() as f64 / (w_mm * 1.15)).min(rect.height() as f64 / (h_mm * 1.15));
        self.scale = (s as f32).clamp(1.0, 120.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turned_canvas_is_the_same_view_half_a_turn_about_its_center() {
        let rect = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(400.0, 300.0));
        let mut v = View { center: P::new(100.0, 50.0), scale: 8.0, flip: false };
        let p = P::new(250.0, 20.0);
        let a = v.to_screen(rect, p);
        v.flip = true;
        let b = v.to_screen(rect, p);
        // Opposite sides of the canvas's center, the same distance out.
        assert!(((a.x + b.x) / 2.0 - 200.0).abs() < 1e-3 && ((a.y + b.y) / 2.0 - 150.0).abs() < 1e-3);
        let grid = super::super::canvas::grid_lines(rect, &v, 50.0);
        assert!(grid.iter().any(|&(_, _, horizontal)| horizontal));
        assert!(grid.iter().any(|&(_, _, horizontal)| !horizontal));
        // Back again, whichever way it's turned.
        for flip in [false, true] {
            v.flip = flip;
            let q = v.to_design(rect, v.to_screen(rect, p));
            assert!((q.x - p.x).abs() < 1e-6 && (q.y - p.y).abs() < 1e-6);
        }
        // Dragging the design to the right moves it right, turned or not.
        for flip in [false, true] {
            v.flip = flip;
            let before = v.to_screen(rect, p);
            v.pan_by(Vec2::new(30.0, -10.0));
            let after = v.to_screen(rect, p);
            assert!((after.x - before.x - 30.0).abs() < 1e-3 && (after.y - before.y + 10.0).abs() < 1e-3);
        }
    }
}
