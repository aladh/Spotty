use super::style::duration;
use rune::{Live, LiveText};
use std::cell::Cell;

/// A position tick is a paint change. Keep the meter, thumb, accessible
/// value and fixed-width time labels live without re-running catalog layout.
pub struct Playhead {
    pub fraction: Live<f32>,
    pub seconds: Live<f32>,
    pub thumb: Live<[f32; 2]>,
    pub elapsed: LiveText,
    pub remaining: LiveText,
    width: Cell<f32>,
    shown: Cell<(u64, u64)>,
}

impl Default for Playhead {
    fn default() -> Self {
        Self {
            fraction: Live::new(0.),
            seconds: Live::new(0.),
            thumb: Live::new([0., 0.]),
            elapsed: LiveText::new("0:00"),
            remaining: LiveText::new("−0:00"),
            width: Cell::new(0.),
            shown: Cell::new((0, 0)),
        }
    }
}

impl Playhead {
    pub fn layout(&self, width: f32, position: f64, length: f64) {
        self.width.set(width);
        self.set(position, length);
    }

    pub fn set(&self, position: f64, length: f64) {
        let ratio = if length > 0. {
            (position / length).clamp(0., 1.) as f32
        } else {
            0.
        };
        self.fraction.set(ratio);
        self.seconds.set(position as f32);
        self.thumb.set([self.width.get() * ratio, 0.]);
        let remaining = (length - position).max(0.);
        let now = (position as u64, remaining as u64);
        if self.shown.replace(now) != now {
            self.elapsed.set(duration(position));
            self.remaining.set(format!("−{}", duration(remaining)));
        }
    }
}
