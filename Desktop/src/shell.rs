//! Rune owns the only window, the native menu bar and keyboard routing.
use crate::{model::Command, state::State, ui};
use rune::{App, AppHandle, AppSpec, MenuItem, Tx};
use std::sync::OnceLock;

pub static APP: OnceLock<AppHandle<State>> = OnceLock::new();

#[derive(Clone, Copy, Default, PartialEq)]
pub struct Menu {
    update: bool,
    sign_out: bool,
    back: bool,
    forward: bool,
    inspector: bool,
    play: bool,
    skip: bool,
    modes: bool,
    can_browse: bool,
}

impl Menu {
    fn read(s: &State) -> Self {
        Self {
            update: s.session.can_update,
            sign_out: s.session.can_sign_out,
            back: !s.window.back.is_empty(),
            forward: !s.window.forward.is_empty(),
            inspector: !s.window.panel.is_empty(),
            play: s.player.can_toggle,
            skip: s.player.can_skip,
            modes: s.player.can_change_modes,
            can_browse: s.session.catalog,
        }
    }

    fn items(self) -> Vec<MenuItem<State>> {
        type Item = MenuItem<State>;
        let shortcut = |name: &str| name.parse().expect("valid menu shortcut");
        let view = "View";
        let playback = "Playback";
        vec![
            Item::new("Check for Updates…", |s, _| {
                if s.session.can_update {
                    s.command(Command::Update)
                }
            })
            .enabled(self.update),
            Item::new("Sign Out", |s, _| {
                if s.session.can_sign_out {
                    s.command(Command::Logout)
                }
            })
            .enabled(self.sign_out),
            Item::new("Go Back", |s, _| s.navigate("back", ""))
                .menu(view)
                .key_equivalent(shortcut("mod+["))
                .enabled(self.back),
            Item::new("Go Forward", |s, _| s.navigate("forward", ""))
                .menu(view)
                .key_equivalent(shortcut("mod+]"))
                .enabled(self.forward),
            Item::new("Search", search)
                .menu(view)
                .key_equivalent(shortcut("mod+l")),
            Item::new(
                if self.inspector {
                    "Hide Inspector"
                } else {
                    "Show Inspector"
                },
                inspector,
            )
            .menu(view)
            .key_equivalent(shortcut("mod+ctrl+i")),
            Item::separator().menu(view),
            Item::new("Liked Songs", |s, _| s.navigate("open", "liked"))
                .menu(view)
                .enabled(self.can_browse),
            Item::new("Albums", |s, _| s.navigate("open", "albums"))
                .menu(view)
                .enabled(self.can_browse),
            Item::new("Artists", |s, _| s.navigate("open", "artists"))
                .menu(view)
                .enabled(self.can_browse),
            Item::new("Play/Pause", |s, _| {
                if s.player.can_toggle {
                    s.command(Command::Toggle)
                }
            })
            .menu(playback)
            .enabled(self.play),
            Item::new("Previous", |s, _| {
                if s.player.can_skip {
                    s.command(Command::Previous)
                }
            })
            .menu(playback)
            .enabled(self.skip)
            .key_equivalent(shortcut("mod+shift+left")),
            Item::new("Next", |s, _| {
                if s.player.can_skip {
                    s.command(Command::Next)
                }
            })
            .menu(playback)
            .enabled(self.skip)
            .key_equivalent(shortcut("mod+shift+right")),
            Item::separator().menu(playback),
            Item::new("Toggle Shuffle", |s, _| {
                if s.player.can_change_modes {
                    s.command(Command::Shuffle)
                }
            })
            .menu(playback)
            .enabled(self.modes),
            Item::new("Cycle Repeat Mode", |s, _| {
                if s.player.can_change_modes {
                    s.command(Command::Repeat)
                }
            })
            .menu(playback)
            .enabled(self.modes),
        ]
    }
}

pub fn search(s: &mut State, tx: &mut Tx) {
    s.navigate("open", "search");
    tx.focus("search", true);
    tx.select_all_text("search");
}

pub fn inspector(s: &mut State, _: &mut Tx) {
    let panel = if s.window.panel.is_empty() {
        s.last_panel.clone()
    } else {
        s.window.panel.clone()
    };
    s.navigate("panel", if panel.is_empty() { "queue" } else { &panel });
}

fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    let menu = Menu::read(s);
    if s.menu != menu {
        s.menu = menu;
        if let Some(app) = APP.get() {
            let _ = app.set_menu(menu.items());
        }
    }
    s.poll(now, tx)
}

pub fn app(mut spec: AppSpec<State>) -> App<State> {
    spec.min_size = Some((960., 640.));
    spec.poll = Some(poll);
    spec.on_key = Some(ui::key);
    let mut app = App::new(spec)
        .color_scheme(rune::ColorScheme::Dark)
        .titlebar(rune::Titlebar::new(ui::TOOLBAR))
        .on_open_url(|s, link, _| s.open_link(link));
    for item in Menu::default().items() {
        app = app.menu_item(item);
    }
    app
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_menu_shortcuts_parse_before_launch() {
        assert!(Menu::default().items().len() >= 12);
    }

    #[cfg(feature = "demo")]
    #[test]
    fn sign_out_replaces_the_live_menu_even_without_an_updater() {
        let mut s = crate::demo::fixture();
        s.menu = Menu::read(&s);
        assert!(s.menu.sign_out && s.menu.can_browse && s.menu.play);
        s.command(Command::Logout);
        let next = Menu::read(&s);
        assert!(!next.can_browse && !next.play && !next.sign_out);
        assert!(s.menu != next, "poll must replace the installed menu");
    }
}
