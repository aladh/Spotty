//! Finite measurements are driven by measure.py against a real window. Wait
//! for a visible 1,000-row table, then let the parent sample just this PID.
use crate::{core::Modifiers, state::State};
use rune::Tx;

pub struct Measurement {
    pub scenario: &'static str,
    pub started: bool,
    due: f64,
    step: usize,
}

pub fn begin(s: &mut State, scenario: &'static str) {
    s.navigate("open", "spotify:playlist:0");
    if scenario == "playing" {
        s.command(crate::model::Command::Toggle);
    }
    s.demo.as_mut().unwrap().measurement = Some(Measurement {
        scenario,
        started: false,
        due: 0.,
        step: 0,
    });
}

pub fn visible(s: &mut State, showing: bool, tx: &mut Tx) {
    let Some(measure) = s.demo.as_mut().and_then(|d| d.measurement.as_mut()) else {
        return;
    };
    if !showing || measure.started {
        return;
    }
    assert_eq!(s.order.len(), 1000);
    assert_eq!(s.player.playing, measure.scenario == "playing");
    measure.started = true;
    measure.due = tx.clock() + 0.1;
    println!("SPOTTY_VISIBLE {}", measure.scenario);
    tx.wake_at(measure.due);
}

/// One action every 100 ms, repeating every six seconds. Exercise the same
/// selection, sort, filtering and virtual scroll paths used by the controls.
pub fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    let Some(measure) = s.demo.as_mut().and_then(|d| d.measurement.as_mut()) else {
        return false;
    };
    if !measure.started || measure.scenario != "browse" {
        return false;
    }
    if now + 1e-6 < measure.due {
        tx.wake_at(measure.due);
        return false;
    }
    measure.due = now + 0.1;
    tx.wake_at(measure.due);
    let action = measure.step % 60;
    measure.step += 1;
    match action {
        0 => s.navigate("sort", "title"),
        21 => s.navigate("filter", "Silver"),
        22..=26 => s.select(action - 22, Modifiers::default()),
        27 => s.navigate("filter", ""),
        28 => s.navigate("sort", "added"),
        29..=58 => {
            tx.scroll_to_instant("catalog", 0., (58 - action) as f32 * 1700.);
            return false;
        }
        59 => s.select(0, Modifiers::default()),
        n => {
            tx.scroll_to_instant("catalog", 0., n as f32 * 2500.);
            return false;
        }
    }
    true
}
