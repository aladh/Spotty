use super::*;
use rune::{Env, Runtime};

fn window() -> Runtime<State> {
    let mut runtime = Runtime::new(
        crate::demo::fixture(),
        view,
        (1220., 780.),
        Env::new(true, 1.),
    );
    runtime.on_key = Some(key);
    runtime.poll = Some(State::poll);
    runtime.frame(0.);
    runtime
}

fn press(rt: &mut Runtime<State>, target: &str) {
    let (x, y) = rt
        .find(target)
        .unwrap_or_else(|| panic!("control {target} is missing"));
    rt.pointer_move(x, y);
    rt.frame(0.025);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.025);
}

fn type_key(rt: &mut Runtime<State>, key: Key) {
    let event = KeyEvent {
        key,
        mods: Default::default(),
    };
    rt.key(event.clone());
    rt.frame(0.025);
    rt.key_up(event);
}

#[test]
fn navigating_selecting_and_playing_are_independent() {
    let mut rt = window();
    press(&mut rt, "quick-0-open");
    assert_eq!(rt.state.window.page.uri, "spotify:playlist:0");
    assert_eq!(rt.state.order.len(), 1000);
    assert!(!rt.state.player.playing);
    assert!(rt.find("track-999").is_none(), "the full table was mounted");
    press(&mut rt, "track-1");
    assert_eq!(rt.state.selected(), ["row-1"]);
    assert!(!rt.state.player.playing);
    type_key(&mut rt, Key::Down);
    assert_eq!(rt.state.selected(), ["row-2"]);
    type_key(&mut rt, Key::Enter);
    assert!(rt.state.player.playing);
    assert_eq!(rt.state.player.current.as_ref().unwrap().id, "row-2");
    press(&mut rt, "row-play-2");
    assert!(!rt.state.player.playing);
    press(&mut rt, "sort-added");
    assert_eq!(rt.state.track(0).id, "row-999");
    assert_eq!(rt.state.selected(), ["row-2"]);
    press(&mut rt, "back");
    assert_eq!(rt.state.window.page.uri, "home");
    press(&mut rt, "forward");
    assert_eq!(rt.state.selected(), ["row-2"]);
    assert_eq!(rt.state.track(0).id, "row-999");
}

#[test]
fn text_input_and_two_stage_escape_are_scoped() {
    let mut rt = window();
    press(&mut rt, &row_key("lib", "spotify:playlist:0"));
    press(&mut rt, "show-filter");
    type_key(&mut rt, Key::Text("Sílver".into()));
    assert_eq!(rt.state.order.len(), 21);
    type_key(&mut rt, Key::Escape);
    assert_eq!(rt.state.order.len(), 1000);
    assert!(rt.state.window.page.filter_open);
    type_key(&mut rt, Key::Escape);
    assert!(!rt.state.window.page.filter_open);
    press(&mut rt, "search");
    type_key(&mut rt, Key::Text("coast".into()));
    assert_eq!(rt.state.window.page.uri, "search");
    assert_eq!(rt.state.window.search, "coast");
    type_key(&mut rt, Key::Text(" ".into()));
    assert!(!rt.state.player.playing);
    press(&mut rt, "category-Albums");
    assert_eq!(rt.state.window.page.category, "Albums");
    press(&mut rt, "clear-search");
    assert_eq!(rt.state.window.page.category, "All");
    assert_eq!(rt.state.window.search, "");
}

#[test]
fn search_icons_and_padding_route_to_their_text_editor() {
    let mut rt = window();
    let click = |rt: &mut Runtime<State>, x, y| {
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.025);
        assert!(rt.take_titlebar_action().is_none());
    };
    let (x, y) = rt.find("search-box").unwrap();
    click(&mut rt, x - 206., y);
    assert!(rt.state.search.focused);
    type_key(&mut rt, Key::Text("coast".into()));
    assert_eq!(rt.state.window.search, "coast");
    press(&mut rt, "clear-search");
    assert!(rt.state.search.focused && rt.state.window.search.is_empty());
    press(&mut rt, "home");
    click(&mut rt, x, y - 17.);
    assert!(rt.state.search.focused);

    press(&mut rt, &row_key("lib", "spotify:playlist:0"));
    press(&mut rt, "show-filter");
    type_key(&mut rt, Key::Text("night".into()));
    press(&mut rt, "track-0");
    assert!(!rt.state.filter.focused);
    let (x, y) = rt.find("playlist-search").unwrap();
    click(&mut rt, x - 106., y);
    assert!(rt.state.filter.focused);
    press(&mut rt, "clear-filter");
    assert!(rt.state.filter.focused && rt.state.window.page.filter.is_empty());
}

#[test]
fn seek_commits_on_release_and_rejects_a_replaced_track() {
    let mut rt = window();
    let (x, y) = rt.find("progress").unwrap();
    rt.pointer_down(x, y);
    rt.frame(0.02);
    assert_eq!(rt.state.timeline.sample.position, 0.);
    assert!((rt.state.position() - 90.).abs() < 1.);
    rt.pointer_up(x, y);
    rt.frame(0.02);
    assert!((rt.state.timeline.sample.position - 90.).abs() < 1.);
    rt.pointer_down(x + 10., y);
    rt.frame(0.05);
    rt.update(|s, _| s.command(Command::Next));
    rt.frame(0.02);
    rt.pointer_up(x + 30., y);
    rt.frame(0.05);
    assert_eq!(rt.state.timeline.sample.position, 0.);
    assert!(rt.state.timeline.seek.is_none());
}

#[test]
fn cancelling_a_drag_discards_the_preview() {
    let mut rt = window();
    let (x, y) = rt.find("progress").unwrap();
    rt.pointer_down(x, y);
    rt.frame(0.02);
    assert!(rt.state.timeline.seek.is_some());
    rt.cancel_pointer();
    rt.frame(0.02);
    assert!(rt.state.timeline.seek.is_none());
    assert_eq!(rt.state.position(), 0.);

    let sidebar = rt.state.sidebar;
    let (x, y) = rt.find("library-divider").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_move(x + 25., y);
    rt.frame(0.02);
    assert!(rt.state.sidebar > sidebar);
    rt.cancel_pointer();
    rt.frame(0.02);
    assert_eq!(rt.state.sidebar, sidebar);
}

#[test]
fn revoking_seek_permission_discards_a_drag_on_the_same_track() {
    use crate::model::{Event, Message, Player};
    let mut rt = window();
    let current = rt.state.player.current.as_ref().unwrap().uri.clone();
    let (x, y) = rt.find("progress").unwrap();
    rt.pointer_down(x, y);
    rt.frame(0.02);
    assert!(rt.state.timeline.seek.is_some());
    rt.update(|s, _| {
        let player = Player {
            token: s.player.token,
            current: s.player.current.clone(),
            context: s.player.context.clone(),
            can_seek: false,
            pending: true,
            ..Default::default()
        };
        s.receive(Message {
            account: s.account,
            event: Event::Player(Box::new(player)),
        });
    });
    assert_eq!(rt.state.player.current.as_ref().unwrap().uri, current);
    assert!(rt.state.timeline.seek.is_none());
    assert_eq!(rt.state.position(), 0.);
    rt.pointer_up(x, y);
    rt.frame(0.02);
    assert_eq!(rt.state.position(), 0.);
}

#[test]
fn compact_header_uses_the_same_play_target() {
    let mut rt = window();
    press(&mut rt, &row_key("lib", "spotify:playlist:0"));
    rt.update(|_, tx| tx.scroll_to_instant("catalog", 0., 1000.));
    for _ in 0..3 {
        rt.frame(0.02);
    }
    assert!(rt.find("compact-play").is_some());
    press(&mut rt, "compact-play");
    assert!(rt.state.player.playing);
    rt.update(|_, tx| tx.scroll_to_instant("catalog", 0., 0.));
    for _ in 0..3 {
        rt.frame(0.02);
    }
    assert!(rt.find("compact-play").is_none());
    press(&mut rt, "detail-play");
    assert!(!rt.state.player.playing);
}

#[test]
fn switching_inspectors_retains_history_and_queue_selection_without_transfer() {
    let mut rt = window();
    press(&mut rt, "queue");
    press(&mut rt, &row_key("queued", "row-1"));
    assert!(rt.state.removable);
    assert!(!rt.state.player.playing);
    press(&mut rt, "tab-history");
    press(&mut rt, &row_key("played", "row-10"));
    type_key(&mut rt, Key::Delete);
    assert_eq!(rt.state.panel.queue.len(), 25);
    press(&mut rt, "devices");
    assert_eq!(rt.state.player.remote.as_deref(), Some("Living Room"));
    press(&mut rt, "queue");
    assert!(rt.state.window.history);
    assert!(rt.state.history_selection.ids.contains("row-10"));
    press(&mut rt, "tab-upcoming");
    assert_eq!(rt.state.queue_selected(), ["row-1"]);
    press(&mut rt, &row_key("queued", "row-1"));
    assert!(rt.state.removable);
    type_key(&mut rt, Key::Delete);
    assert_eq!(rt.state.panel.queue.len(), 24);
    assert_eq!(rt.state.panel.queue[0].id, "row-2");
    press(&mut rt, "devices");
    press(&mut rt, "device-0");
    assert!(rt.state.player.remote.is_none());
    assert_eq!(rt.state.window.panel, "devices");
}

#[test]
fn release_list_requests_visible_albums_and_keeps_its_route() {
    let mut rt = window();
    rt.update(|s, _| s.navigate("open", "discography:spotify:artist:0"));
    for _ in 0..5 {
        rt.frame(0.025);
    }
    let s = &rt.state;
    assert_eq!(s.releases.len(), 10);
    assert!(s.albums.contains_key("spotify:album:0"));
    assert!(s.albums.len() < s.releases.len());
    let before = s.albums.len();
    press(&mut rt, "release-layout");
    assert!(rt.state.window.page.grid);
    assert_eq!(rt.state.albums.len(), before);
    press(&mut rt, "release-0-open");
    assert_eq!(rt.state.window.page.uri, "spotify:album:0");
    assert!(!rt.state.player.playing);
    press(&mut rt, "back");
    assert!(rt.state.window.page.grid);
}

#[test]
fn signout_retires_controls_history_and_cached_metadata() {
    let mut rt = window();
    press(&mut rt, "quick-1-open");
    let prev = rt.state.stamp();
    rt.update(|s, _| s.command(Command::Logout));
    rt.frame(0.025);
    assert!(!rt.state.current(prev));
    assert!(rt.state.window.back.is_empty());
    assert!(rt.state.catalog.tracks.is_empty());
    assert!(rt.find("detail-play").is_none());
    press(&mut rt, "connect");
    assert!(rt.state.session.connected);
    assert_eq!(rt.state.window.page.uri, "home");
    assert!(!rt.state.player.playing);
}

fn settle(rt: &mut Runtime<State>) {
    for _ in 0..16 {
        rt.frame(1. / 30.);
    }
}

#[test]
fn playlist_history_restores_virtual_viewport_and_selection() {
    let mut rt = window();
    press(&mut rt, "quick-0-open");
    press(&mut rt, "track-1");
    rt.update(|_, tx| tx.scroll_to_instant("catalog", 0., 2300.));
    settle(&mut rt);
    assert!(rt.state.interaction.scroll > 2200.);
    let offset = rt.state.interaction.scroll;
    press(&mut rt, "home");
    settle(&mut rt);
    press(&mut rt, "back");
    settle(&mut rt);
    assert_eq!(rt.state.selected(), ["row-1"]);
    assert!(rt.find("compact-play").is_some());
    assert!(rt.find("track-38").is_some());
    assert!((rt.state.interaction.scroll - offset).abs() < 1.);
}

#[test]
fn end_home_and_range_selection_cross_virtual_pages() {
    let mut rt = window();
    press(&mut rt, "quick-0-open");
    press(&mut rt, "track-1");
    type_key(&mut rt, Key::End);
    settle(&mut rt);
    assert_eq!(rt.state.selected(), ["row-999"]);
    assert_eq!(focused(&mut rt), Some(row_key("row", "row-999")));
    assert!(rt.find("track-999").is_some());
    type_key(&mut rt, Key::Home);
    settle(&mut rt);
    assert_eq!(rt.state.selected(), ["row-0"]);
    assert!(rt.find("track-0").is_some());
    type_key(&mut rt, Key::Command('a'));
    assert_eq!(rt.state.selected().len(), 1000);
    type_key(&mut rt, Key::Enter);
    assert!(!rt.state.player.playing);
}

#[test]
fn moving_up_across_virtual_pages_keeps_the_entire_row_below_the_pinned_header() {
    fn check_row(rt: &mut Runtime<State>, index: usize) {
        let (_, y) = rt.find(&format!("track-{index}")).unwrap();
        let top = TOOLBAR + detail::COMPACT_BAR + table::HEADER_HEIGHT;
        let bottom = 780. - player::SHELF - player::BANNER;
        assert!(
            y - 28. >= top - 0.5 && y + 28. <= bottom + 0.5,
            "row {index} center {y}"
        );
    }
    let mut rt = window();
    press(&mut rt, "quick-0-open");
    press(&mut rt, "track-1");
    type_key(&mut rt, Key::End);
    settle(&mut rt);
    check_row(&mut rt, 999);
    for _ in 0..12 {
        type_key(&mut rt, Key::Up);
        settle(&mut rt);
    }
    assert_eq!(rt.state.selected(), ["row-987"]);
    assert!(rt.find("compact-play").is_some());
    check_row(&mut rt, 987);
    type_key(&mut rt, Key::Home);
    settle(&mut rt);
    check_row(&mut rt, 0);
}

#[test]
fn player_artwork_and_artist_links_only_navigate() {
    let mut rt = window();
    press(&mut rt, "now-artwork");
    assert_eq!(rt.state.window.page.uri, "spotify:album:0");
    press(&mut rt, "back");
    rt.pointer_move(116., 735.);
    rt.frame(0.02);
    rt.pointer_down(116., 735.);
    rt.pointer_up(116., 735.);
    rt.frame(0.02);
    assert_eq!(rt.state.window.page.uri, "spotify:artist:0");
    assert!(!rt.state.player.playing);
}

#[test]
fn subtitle_link_opens_artist_without_acting_on_the_row() {
    let mut rt = window();
    press(&mut rt, "quick-0-open");
    let (_, y) = rt.find("track-1").unwrap();
    rt.pointer_move(383., y + 10.);
    rt.frame(0.02);
    rt.pointer_down(383., y + 10.);
    rt.pointer_up(383., y + 10.);
    rt.frame(0.02);
    assert_eq!(rt.state.window.page.uri, "spotify:artist:1");
    assert!(!rt.state.player.playing);
    press(&mut rt, "back");
    assert!(rt.state.selected().is_empty());
}

#[test]
fn timeline_ticks_update_playhead_and_stop_at_the_confirmed_duration() {
    let mut rt = window();
    press(&mut rt, "toggle");
    assert!(rt.state.player.playing);
    for _ in 0..9 {
        rt.frame(0.25);
    }
    assert!(rt.state.position() > 1.);
    assert!(rt.state.timeline.display.fraction.get() > 0.);
    assert_ne!(&*rt.state.timeline.display.elapsed.get(), "0:00");
    let token = rt.state.player.token;
    rt.update(|s, _| {
        s.timeline.sample.position = 179.75;
        s.timeline.received = s.clock;
    });
    for _ in 0..5 {
        rt.frame(0.25);
    }
    assert_eq!(rt.state.position(), 180.);
    assert_eq!(rt.state.player.token, token);
}

#[test]
fn row_activation_is_independent_of_plain_space_and_text_entry() {
    let mut rt = window();
    press(&mut rt, "quick-0-open");
    press(&mut rt, "track-1");
    type_key(&mut rt, Key::Text(" ".into()));
    assert!(rt.state.player.playing);
    assert_eq!(rt.state.player.current.as_ref().unwrap().id, "row-0");
    press(&mut rt, "show-filter");
    type_key(&mut rt, Key::Text(" ".into()));
    assert!(rt.state.player.playing);
}

#[test]
fn folder_return_and_disclosure_keep_library_navigation_independent() {
    let mut rt = window();
    press(&mut rt, &row_key("lib", "spotify:playlist:0"));
    for _ in 0..20 {
        type_key(&mut rt, Key::Down);
    }
    assert_eq!(rt.state.library_focus.as_deref(), Some("folder-0"));
    assert!(rt.state.window.folders.is_empty());
    let previous = rt.state.window.page.uri.clone();
    type_key(&mut rt, Key::Enter);
    assert_eq!(rt.state.window.folders, ["folder-0"]);
    assert_eq!(&rt.state.library_rows[20].caption, "4 playlists");
    press(&mut rt, &row_key("disclose", "folder-0"));
    assert!(rt.state.window.folders.is_empty());
    assert_eq!(rt.state.window.page.uri, previous);
    assert!(!rt.state.player.playing);
}

#[test]
fn space_on_a_focused_play_button_activates_the_button_once() {
    let mut rt = window();
    press(&mut rt, "quick-0-open");
    press(&mut rt, "track-2");
    rt.update(|_, tx| tx.focus("row-play-2", true));
    rt.frame(0.025);
    type_key(&mut rt, Key::Text(" ".into()));
    rt.frame(0.025);
    assert!(rt.state.player.playing);
    assert_eq!(rt.state.player.current.as_ref().unwrap().id, "row-2");
    assert_eq!(rt.state.timeline.sample.position, 0.);
}

fn tab_key(rt: &mut Runtime<State>, backwards: bool) {
    let event = KeyEvent {
        key: Key::Tab,
        mods: rune::Mods {
            shift: backwards,
            ..Default::default()
        },
    };
    rt.key(event.clone());
    rt.frame(0.025);
    rt.key_up(event);
    rt.frame(0.025);
}

fn focused(rt: &mut Runtime<State>) -> Option<String> {
    let mut key = None;
    rt.update(|_, tx| {
        key = tx.focused().map(String::from);
        tx.live_only();
    });
    key
}

fn has_ring(rt: &Runtime<State>, key: &str) -> bool {
    let node = rt.core().find_named_node(key, |_| true).unwrap();
    rt.core().node_focus_ring(node, None).is_some()
}

fn test_row_focus(rt: &mut Runtime<State>, key: &str, play: &str) {
    assert_eq!(focused(rt).as_deref(), Some(key));
    tab_key(rt, false);
    assert_eq!(focused(rt).as_deref(), Some(play));
    assert!(has_ring(rt, play) && !has_ring(rt, key));
    tab_key(rt, true);
    assert_eq!(focused(rt).as_deref(), Some(key));
    assert!(has_ring(rt, key) && !has_ring(rt, play));
    tab_key(rt, false);
    tab_key(rt, false);
    assert!(
        focused(rt)
            .as_ref()
            .is_some_and(|k| !k.starts_with(&key[..key.find('-').unwrap() + 1])),
        "focus stuck in list: {:?}",
        focused(rt)
    );
    assert!(!rt.state.player.playing);
}

#[test]
fn range_selection_paints_one_focus_ring_and_skips_the_play_button() {
    let mut rt = window();
    press(&mut rt, "quick-0-open");
    press(&mut rt, "track-1");
    let event = KeyEvent {
        key: Key::Down,
        mods: rune::Mods {
            shift: true,
            ..Default::default()
        },
    };
    rt.key(event.clone());
    rt.frame(0.025);
    rt.key_up(event);
    assert_eq!(rt.state.selected(), ["row-1", "row-2"]);
    assert!(has_ring(&rt, &row_key("row", "row-2")));
    assert!(!has_ring(&rt, "row-play-2"));
    tab_key(&mut rt, false);
    assert_ne!(focused(&mut rt).as_deref(), Some("row-play-2"));
    assert!(!rt.state.player.playing);
}

#[test]
fn tab_moves_between_the_active_library_row_and_its_artwork() {
    let mut rt = window();
    let key = row_key("lib", "spotify:playlist:1");
    press(&mut rt, &key);
    test_row_focus(&mut rt, &key, &format!("{key}-play"));
}

#[test]
fn tab_moves_between_the_active_track_and_its_number() {
    let mut rt = window();
    press(&mut rt, "quick-0-open");
    press(&mut rt, "track-2");
    test_row_focus(&mut rt, &row_key("row", "row-2"), "row-play-2");
}

#[test]
fn tab_moves_between_the_active_queue_row_and_its_artwork() {
    let mut rt = window();
    press(&mut rt, "queue");
    let key = row_key("queued", "row-2");
    press(&mut rt, &key);
    test_row_focus(&mut rt, &key, &format!("{key}-play"));
}

#[test]
fn queue_keyboard_scrolls_across_manual_context_and_recommended_sections() {
    let mut rt = window();
    press(&mut rt, "queue");
    press(&mut rt, &row_key("queued", "row-1"));
    type_key(&mut rt, Key::End);
    for _ in 0..20 {
        rt.frame(0.05);
    }
    assert_eq!(rt.state.queue_selected(), ["row-25"]);
    assert_eq!(focused(&mut rt), Some(row_key("queued", "row-25")));
    let (_, y) = rt
        .find(&row_key("queued", "row-25"))
        .expect("last track mounted");
    assert!((110.0..675.0).contains(&y), "last track at {y}");
    type_key(&mut rt, Key::Up);
    assert_eq!(rt.state.queue_selected(), ["row-24"]);
    type_key(&mut rt, Key::Home);
    assert_eq!(rt.state.queue_selected(), ["current"]);
}

#[test]
fn unknown_durations_reset_both_labels_and_spoken_position() {
    let meter = Playhead::default();
    assert_eq!(&*meter.elapsed.get(), "—:—");
    assert_eq!(&*meter.remaining.get(), "—:—");
    assert!(meter.set(0., 181.));
    assert_eq!(&*meter.elapsed.get(), "0:00");
    assert!(!meter.set(0.5, 181.));
    assert!(meter.set(61., 181.));
    assert_eq!(
        playhead::description(61., 181.),
        "1 minute 1 second of 3 minutes 1 second"
    );
    assert!(meter.set(61., 0.));
    assert_eq!(&*meter.elapsed.get(), "—:—");
    assert_eq!(&*meter.remaining.get(), "—:—");
    assert_eq!(spoken_duration(0.), "Duration unavailable");
    assert_eq!(playhead::description(10., 0.), "Duration unavailable");
    assert_eq!(spoken_duration(180.), "3 minutes");
}

#[test]
fn return_does_not_play_the_unselected_focused_song() {
    let mut rt = window();
    press(&mut rt, "quick-0-open");
    press(&mut rt, "track-1");
    let other = row_key("row", "row-2");
    rt.update(|_, tx| tx.focus(&other, true));
    rt.frame(0.02);
    assert_eq!(focused(&mut rt).as_deref(), Some(other.as_str()));
    assert_eq!(rt.state.selected(), ["row-1"]);
    type_key(&mut rt, Key::Enter);
    assert!(!rt.state.player.playing);
    assert_eq!(rt.state.selected(), ["row-1"]);
}

#[test]
fn discography_allocates_every_loaded_song_before_the_next_header() {
    let mut rt = window();
    rt.update(|s, _| s.navigate("open", "discography:spotify:artist:0"));
    settle(&mut rt);
    let first = rt.state.releases[0].uri.clone();
    let second = rt.state.releases[1].uri.clone();
    let length = rt.state.albums[&first].tracks.len();
    assert!(length > 6);
    rt.update(|_, tx| tx.scroll_to_instant("catalog", 0., length as f32 * 56. - 90.));
    settle(&mut rt);
    let key = row_key("release", &first);
    let (_, last_y) = rt
        .find(&format!("{key}-{}", length - 1))
        .expect("last song");
    let (_, next_y) = rt
        .find(&format!("{}-play", row_key("release", &second)))
        .expect("next album");
    assert!(
        next_y > last_y + 76.,
        "header {next_y} overlaps track {last_y}"
    );
    let album = rt.state.albums.get_mut(&first).unwrap();
    let selected = [album.tracks[0].id.clone(), album.tracks[1].id.clone()];
    album.unavailable.insert(album.tracks[1].uri.clone());
    let album = &rt.state.albums[&first];
    assert!(actions::can_enqueue(&rt.state, album, &selected[..1]));
    assert!(!actions::can_enqueue(&rt.state, album, &selected));
}

#[test]
fn pending_playback_keeps_unavailable_rows_disabled_across_views() {
    let mut rt = window();
    rt.update(|s, _| s.navigate("open", "discography:spotify:artist:0"));
    settle(&mut rt);
    let first = rt.state.releases[0].uri.clone();
    let blocked = rt.state.albums[&first].tracks[1].clone();
    rt.update(|s, _| {
        s.player.pending = true;
        s.player.can_start = false;
        s.albums
            .get_mut(&first)
            .unwrap()
            .unavailable
            .insert(blocked.uri.clone());
    });
    settle(&mut rt);
    let s = &rt.state;
    let plan = s.activation(&blocked.uri, false, false);
    assert!(table::hover_action(plan, s.player.pending, true).is_none());
    assert!(table::hover_action(plan, s.player.pending, false).is_some());
    let name = format!("Play {}, Unavailable", blocked.title);
    assert!(
        rt.accessibility_tree()
            .nodes
            .iter()
            .any(|(_, node)| { node.label() == Some(name.as_str()) && node.is_disabled() })
    );
    press(&mut rt, &format!("{}-1-play", row_key("release", &first)));
    assert!(!rt.state.player.playing);
}

#[test]
fn follower_count_alone_can_open_artist_about() {
    let mut rt = window();
    rt.update(|s, _| {
        s.navigate("open", "spotify:artist:0");
        s.catalog.portrait = None;
        s.catalog.banner = None;
        s.catalog.biography.clear();
        s.catalog.listeners = None;
        s.catalog.followers = Some(250);
    });
    settle(&mut rt);
    rt.update(|_, tx| tx.scroll_into_view("about"));
    settle(&mut rt);
    press(&mut rt, "about");
    assert!(rt.state.about);
    assert!(rt.find("about-dialog").is_some());
}

#[test]
fn leaving_search_through_an_artist_link_releases_the_text_field() {
    let mut rt = window();
    press(&mut rt, "search");
    type_key(&mut rt, Key::Text("a".into()));
    assert_eq!(focused(&mut rt).as_deref(), Some("search"));
    let (_, y) = rt.find("track-0").unwrap();
    rt.pointer_move(340., y + 10.);
    rt.frame(0.02);
    rt.pointer_down(340., y + 10.);
    rt.pointer_up(340., y + 10.);
    settle(&mut rt);
    assert_eq!(rt.state.window.page.uri, "spotify:artist:0");
    assert!(!rt.state.search.focused);
    type_key(&mut rt, Key::Text(" ".into()));
    assert!(rt.state.player.playing);
    assert_eq!(rt.state.search.text, "a");
    assert_eq!(rt.state.window.page.uri, "spotify:artist:0");
}

#[test]
fn search_to_discography_with_both_rails_visible() {
    let mut s = crate::demo::fixture();
    s.navigate("open", "spotify:playlist:0");
    s.navigate("panel", "queue");
    let mut rt = Runtime::new(s, view, (960., 640.), Env::new(true, 1.));
    rt.on_key = Some(key);
    rt.poll = Some(State::poll);
    settle(&mut rt);
    for (from, to) in [(233., 277.), (677., 540.)] {
        rt.pointer_down(from, 260.);
        rt.pointer_move(to, 260.);
        rt.pointer_up(to, 260.);
        settle(&mut rt);
    }
    assert_eq!((rt.state.sidebar, rt.state.inspector), (260., 360.));
    press(&mut rt, "search");
    type_key(&mut rt, Key::Text("a".into()));
    settle(&mut rt);
    let (_, y) = rt.find("track-0").unwrap();
    rt.pointer_move(392., y + 10.);
    rt.frame(0.016);
    rt.pointer_down(392., y + 10.);
    rt.pointer_up(392., y + 10.);
    settle(&mut rt);
    assert_eq!(rt.state.window.page.uri, "spotify:artist:0");
    rt.update(|s, _| s.navigate("open", "discography:spotify:artist:0"));
    settle(&mut rt);
    press(&mut rt, "release-layout");
    assert!(rt.state.window.page.grid);
    assert_eq!(rt.state.window.panel, "queue");
    assert!(!rt.state.player.playing);
}

#[test]
fn resize_song_columns_by_pointer_and_keyboard_without_sorting() {
    let mut rt = window();
    rt.update(|s, _| s.navigate("open", "liked"));
    settle(&mut rt);
    let order = rt.state.order.clone();
    let (x, y) = rt.find("resize-0").unwrap();
    let (other, _) = rt.find("resize-1").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_move(x + 50., y);
    rt.frame(0.02);
    rt.pointer_up(x + 50., y);
    settle(&mut rt);
    let moved = rt.find("resize-0").unwrap().0;
    assert!((moved - x - 50.).abs() <= 1., "{x} -> {moved}");
    assert!((rt.find("resize-1").unwrap().0 - other).abs() <= 1.);
    rt.update(|_, tx| tx.focus("resize-0", true));
    settle(&mut rt);
    assert_eq!(focused(&mut rt).as_deref(), Some("resize-0"));
    type_key(&mut rt, Key::Right);
    settle(&mut rt);
    let adjusted = rt.find("resize-0").unwrap().0;
    assert!(
        (adjusted - moved - 8.).abs() <= 1.,
        "{moved} -> {adjusted} {:?}",
        rt.state.interaction.song_edges
    );
    assert_eq!(rt.state.order, order);
    rt.update(|s, _| s.navigate("open", "home"));
    settle(&mut rt);
    rt.update(|s, _| s.navigate("back", ""));
    settle(&mut rt);
    assert_eq!(rt.find("resize-0").unwrap().0, adjusted);
    rt.pointer_down(other, y);
    rt.pointer_move(other - 90., y);
    rt.frame(0.02);
    rt.cancel_pointer();
    settle(&mut rt);
    assert!((rt.find("resize-1").unwrap().0 - other).abs() <= 1.);
    rt.update(|_, tx| tx.focus("resize-0", true));
    settle(&mut rt);
    assert_eq!(focused(&mut rt).as_deref(), Some("resize-0"));
    type_key(&mut rt, Key::Home);
    settle(&mut rt);
    assert_eq!(rt.find("resize-0").unwrap().0, x);
    for (edges, divider) in [([100, 300], "resize-0"), ([850, 900], "resize-1")] {
        rt.update(|s, tx| {
            s.interaction.song_edges = Some(edges);
            tx.focus(divider, true);
        });
        settle(&mut rt);
        type_key(&mut rt, Key::Home);
        settle(&mut rt);
        assert_eq!(rt.state.interaction.song_edges, None);
        // The positions animate. Check the rendered centers to subpixel accuracy.
        assert!((rt.find("resize-0").unwrap().0 - x).abs() < 0.25);
        assert!((rt.find("resize-1").unwrap().0 - other).abs() < 0.25);
    }
    assert_eq!(rt.state.order, order);
}

#[test]
fn accessibility_tree_reports_current_track_and_actual_sort_order() {
    let mut rt = window();
    press(&mut rt, "quick-0-open");
    settle(&mut rt);
    let row = |state: &Runtime<State>, suffix: &str| {
        state.accessibility_tree().nodes.iter().any(|(_, node)| {
            node.label().is_some_and(|label| {
                label.starts_with("1. Silver Lining, Harbor Lights") && label.ends_with(suffix)
            })
        })
    };
    let sorted = |state: &Runtime<State>, value| {
        state.accessibility_tree().nodes.iter().any(|(_, node)| {
            node.label() == Some("Sort by Date added") && node.value() == Some(value)
        })
    };
    assert!(row(&rt, "Current track, paused"));
    assert!(sorted(&rt, "Sorted descending"));
    press(&mut rt, "toggle");
    settle(&mut rt);
    assert!(row(&rt, "Current track, playing"));
    press(&mut rt, "sort-added");
    settle(&mut rt);
    assert!(sorted(&rt, "Sorted ascending"));
    assert!(!row(&rt, "Current track, playing"));
}

#[test]
fn moving_selection_paints_one_complete_highlight_on_the_first_frame() {
    let mut rt = window();
    rt.window_focus(true);
    rt.set_system_reduced_motion(false);
    press(&mut rt, "quick-0-open");
    press(&mut rt, "track-1");
    rt.pointer_move(80., 28.);
    settle(&mut rt);
    let check = |rt: &Runtime<State>, id| {
        let y = rt.find(&row_key("row", id)).unwrap().1;
        let rows = rt.elements();
        let other = row_key("row", if id == "row-1" { "row-2" } else { "row-1" });
        let previous = rows
            .iter()
            .find(|e| e.key.as_ref() == Some(&other))
            .unwrap();
        assert_eq!(previous.hover, 0., "the other row still has a hover tint");
        let mut fills = rows.iter().filter(|e| {
            e.rect[2] > 500. && e.rect[3] == 56. && e.rect[1] > TOOLBAR && e.fill.a > 0.
        });
        let highlight = fills.next().expect("missing row selection");
        assert_eq!(highlight.rect[1] + 28., y);
        assert_eq!(highlight.fill, selected(rt.window_focused()));
        assert!(
            fills.next().is_none(),
            "stale highlight on the previous row"
        );
    };
    check(&rt, "row-1");
    type_key(&mut rt, Key::Down);
    check(&rt, "row-2");
    type_key(&mut rt, Key::Up);
    check(&rt, "row-1");
    rt.window_focus(false);
    rt.frame(0.016);
    check(&rt, "row-1");
}
