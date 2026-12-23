use super::style::{duration, spoken_time};
use rune::{Live, LiveText};
use std::cell::Cell;

pub const UNKNOWN: &str = "—:—";

pub fn description(position: f64, length: f64) -> String {
    if length > 0. {
        format!("{} of {}", spoken_time(position), spoken_time(length))
    } else {
        "Duration unavailable".into()
    }
}

/// The meter, thumb and fixed-width labels are paint changes. Only a whole
/// second of movement with an attached accessibility adapter needs a new
/// spoken description in the semantic tree.
pub struct Playhead {
    pub fraction: Live<f32>,
    pub seconds: Live<f32>,
    pub thumb: Live<[f32; 2]>,
    pub elapsed: LiveText,
    pub remaining: LiveText,
    width: Cell<f32>,
    shown: Cell<Option<(u64, u64)>>,
}

impl Default for Playhead {
    fn default() -> Self {
        Self {
            fraction: Live::new(0.),
            seconds: Live::new(0.),
            thumb: Live::new([0., 0.]),
            elapsed: LiveText::new(UNKNOWN),
            remaining: LiveText::new(UNKNOWN),
            width: Cell::new(0.),
            shown: Cell::new(None),
        }
    }
}

impl Playhead {
    pub fn layout(&self, width: f32, position: f64, length: f64) {
        self.width.set(width);
        self.set(position, length);
    }

    pub fn set(&self, position: f64, length: f64) -> bool {
        let known = length > 0.;
        let ratio = if known {
            (position / length).clamp(0., 1.) as f32
        } else {
            0.
        };
        self.fraction.set(ratio);
        self.seconds.set(if known { position as f32 } else { 0. });
        self.thumb.set([self.width.get() * ratio, 0.]);
        let remaining = (length - position).max(0.);
        let now = known.then_some((position as u64, remaining as u64));
        let previous = self.shown.replace(now);
        if previous != now {
            if known {
                self.elapsed.set(duration(position));
                self.remaining.set(format!("−{}", duration(remaining)));
            } else {
                self.elapsed.set(UNKNOWN);
                self.remaining.set(UNKNOWN);
            }
        }
        previous.map(|v| v.0) != now.map(|v| v.0)
    }
}
