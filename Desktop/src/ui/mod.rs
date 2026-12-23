mod playhead;
pub use playhead::Playhead;
mod actions;
mod artist;
mod browse;
mod catalog;
mod detail;
mod icons;
mod inspector;
mod navigation;
mod player;
mod queue;
mod releases;
mod session;
mod style;
mod table;
use crate::{model::Command, state::State};
pub use navigation::TOOLBAR;
use rune::{Color, Cx, El, Key, KeyEvent, Tx, col, row};
use style::*;

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let (w, h) = cx.window_size();
    let focused = cx.window_focused();
    let remote = s.player.remote.is_some();
    let rail = !s.window.panel.is_empty();
    let width = w - s.sidebar - 6. - if rail { s.inspector + 6. } else { 0. };
    let height = h - TOOLBAR - player::SHELF - if remote { player::BANNER } else { 0. };
    let mut middle = row()
        .key("workspace")
        .size(w, height)
        .child(navigation::sidebar(s, focused))
        .child(navigation::separator(true))
        .child(if s.session.connected || s.session.catalog {
            catalog::content(s, width, height, focused)
        } else {
            session::connect(s, width, height)
        });
    if rail {
        middle = middle
            .child(navigation::separator(false))
            .child(inspector::view(s, height, focused));
    }
    let root = col()
        .key("spotty")
        .size(w, h)
        .fill(Color::BLACK)
        .child(navigation::toolbar(s, w))
        .child(middle)
        .child(player::shelf(s, w));
    let root = if let Some(name) = &s.player.remote {
        root.child(player::banner(s, name))
    } else {
        root
    };
    let root = session::notices(root, s, w, TOOLBAR + height);
    #[cfg(feature = "demo")]
    let root = if s.demo.as_ref().is_some_and(|d| d.measurement.is_some()) {
        root.on_visible(crate::demo::benchmark::visible)
    } else {
        root
    };
    if s.about {
        root.child(artist::dialog(s, w, h))
    } else {
        root
    }
}

// Rune normally maps Space on a focusable row to its click action. A
// selected row is a browsing surface in Spotty. Its focused child buttons
// retain Rune's own press / repeat / release handling.
fn row_keys(
    key: String,
    on_key: impl Fn(&mut State, &KeyEvent, &mut Tx) -> bool + 'static,
) -> impl Fn(&mut State, &KeyEvent, &mut Tx) -> bool {
    move |s, ev, tx| {
        if tx.focused() != Some(key.as_str()) {
            return false;
        }
        if matches!(&ev.key, Key::Text(t) if t == " ") && ev.mods == Default::default() {
            if !tx.key_repeat() && s.player.can_toggle {
                s.command(Command::Toggle);
            }
            return true;
        }
        on_key(s, ev, tx)
    }
}

pub fn key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match &ev.key {
        Key::Command('[') => s.navigate("back", ""),
        Key::Command(']') => s.navigate("forward", ""),
        Key::Command('l') => crate::shell::search(s, tx),
        Key::Command('i') if ev.mods.ctrl => crate::shell::inspector(s, tx),
        Key::Escape => clear_focus(s, tx),
        Key::Text(t)
            if t == " "
                && !tx.key_repeat()
                && ev.mods == Default::default()
                && s.player.can_toggle
                && !s.about
                && !tx.text_focused() =>
        {
            s.command(Command::Toggle)
        }
        _ => return false,
    }
    true
}

#[cfg(all(test, feature = "demo"))]
mod tests;
