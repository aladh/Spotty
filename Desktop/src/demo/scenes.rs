use crate::{core, demo, shell, ui};

pub fn run_demo() {
    use crate::{model::Command, state::State};
    use rune::AppSpec;

    fn playlist(s: &mut State) {
        s.navigate("open", "spotify:playlist:0");
    }

    let spec = AppSpec {
        scenes: &[
            ("home", |_| {}),
            ("measure-paused", |s| demo::benchmark::begin(s, "paused")),
            ("measure-playing", |s| demo::benchmark::begin(s, "playing")),
            ("measure-browse", |s| demo::benchmark::begin(s, "browse")),
            ("playlist", playlist),
            ("liked", |s| s.navigate("open", "liked")),
            ("playing", |s| {
                playlist(s);
                s.command(Command::Toggle);
                s.command(Command::Seek { fraction: 0.4 });
            }),
            ("album", |s| s.navigate("open", "spotify:album:2")),
            ("artist", |s| s.navigate("open", "spotify:artist:1")),
            ("discography", |s| {
                s.navigate("open", "discography:spotify:artist:1")
            }),
            ("search", |s| {
                s.search.replace_text("a");
                s.navigate("search", "a");
            }),
            ("queue", |s| {
                playlist(s);
                s.navigate("panel", "queue");
            }),
            ("history", |s| {
                playlist(s);
                s.navigate("panel", "queue");
                s.navigate("queue_tab", "history");
            }),
            ("devices", |s| {
                playlist(s);
                s.navigate("panel", "devices");
            }),
            ("selected", |s| {
                playlist(s);
                s.select(1, Default::default());
                s.select(
                    3,
                    core::Modifiers {
                        extend: true,
                        ..Default::default()
                    },
                );
            }),
            ("filtered", |s| {
                playlist(s);
                s.navigate("filter", "Silver");
            }),
            ("cached", |s| {
                playlist(s);
                s.library.status.cached = true;
                s.catalog.status.cached = true;
            }),
            ("error", |s| {
                playlist(s);
                s.catalog.status.error = Some("Unable to refresh playlist".into());
            }),
            ("signed-out", |s| s.command(Command::Logout)),
        ],
        ..AppSpec::new("Spotty Demo", (1220., 780.), demo::initial, ui::view)
    };
    let app = shell::app(spec);
    let _ = shell::APP.set(app.handle());
    app.run();
}
