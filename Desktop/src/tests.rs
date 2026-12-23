use super::{core::Modifiers, demo, model::*};

#[test]
fn native_blood_preserves_duplicate_rows_and_window_interaction() {
    let mut s = demo::fixture();
    s.navigate("open", "spotify:playlist:0");
    assert_eq!(s.order.len(), 1000, "{:?}", s.error);
    assert_eq!(s.track(0).title, "Silver Lining");
    s.select(0, Modifiers::default());
    s.select(
        48,
        Modifiers {
            toggle: true,
            ..Default::default()
        },
    );
    assert_eq!(s.selected(), ["row-0", "row-48"]);
    s.navigate("sort", "title");
    s.navigate("filter", "SÍLVER");
    assert_eq!(s.order.len(), 21);
    assert_eq!(s.selected(), ["row-0", "row-48"]);
    s.navigate("open", "home");
    s.navigate("back", "");
    assert_eq!(s.window.page.uri, "spotify:playlist:0");
    assert_eq!(s.selected(), ["row-0", "row-48"]);
    s.navigate("filter", "glass");
    assert!(s.selected().is_empty());
    s.navigate("escape", "");
    assert!(s.selected().is_empty());
    assert_eq!(s.order.len(), 1000);
}

#[test]
fn artwork_uses_original_jpegs() {
    let s = demo::initial();
    assert_eq!(s.artwork.tint(Some("demo-0")), rune::Color::srgb(0x283a51));
}

#[test]
fn clock_cannot_change_catalog_and_late_events_cannot_restore_old_account() {
    let mut s = demo::fixture();
    s.navigate("open", "spotify:playlist:0");
    let order = s.order.clone();
    let storage = s.order.as_ptr();
    s.receive(Message {
        account: 1,
        event: Event::Clock(Clock {
            token: 1,
            position: 56.,
            duration: 180.,
        }),
    });
    assert_eq!(s.position(), 56.);
    assert_eq!(s.order, order);
    assert_eq!(s.order.as_ptr(), storage);
    s.receive(Message {
        account: 1,
        event: Event::Clock(Clock {
            token: 2,
            ..Default::default()
        }),
    });
    assert_eq!(s.position(), 56.);
    s.command(Command::Logout);
    s.receive(Message {
        account: 1,
        event: Event::Session(Session {
            connected: true,
            ..Default::default()
        }),
    });
    assert!(!s.session.connected);
    assert_eq!(s.window.page.uri, "home");
    assert!(s.order.is_empty() && s.queue_ids().is_empty() && s.library_rows.is_empty());
}

#[test]
fn converts_translucent_provider_pixels_to_straight_srgb() {
    let mut rgba = [60, 128, 0, 128, 255, 255, 255, 255, 0, 0, 0, 0];
    crate::artwork::straight_alpha(&mut rgba);
    assert_eq!(rgba, [120, 255, 0, 128, 255, 255, 255, 255, 0, 0, 0, 0]);
}

#[test]
fn rejected_artwork_requests_release_their_slots() {
    extern "C" fn reject(_: *const u8, _: usize) -> bool {
        false
    }
    let mut state = crate::state::State::new(Some(reject));
    for n in 0..12 {
        state.request_art(format!("synthetic-{n}"), 112);
    }
    assert!(state.artwork.pending.is_empty());
}

#[test]
fn jitter_preserves_the_clock_and_only_moderate_drift_is_eased() {
    let mut s = demo::fixture();
    let tick = |s: &mut crate::state::State, position| {
        s.receive(Message {
            account: 1,
            event: Event::Clock(Clock {
                token: 1,
                position,
                duration: 180.,
            }),
        })
    };
    s.player.playing = true;
    s.clock = 10.;
    tick(&mut s, 10.2);
    assert_eq!(s.position(), 10.);
    tick(&mut s, 11.);
    assert_eq!(s.position(), 10.);
    s.clock = 10.3;
    assert!(s.position() > 10.3 && s.position() < 11.3);
    s.clock = 11.;
    assert_eq!(s.position(), 12.);
    tick(&mut s, 80.);
    assert_eq!(s.position(), 80.);
    s.player.playing = false;
    tick(&mut s, 81.);
    assert_eq!(s.position(), 81.);
    s.clock = 15.;
    assert_eq!(s.position(), 81.);
}

#[test]
fn a_rejected_read_shows_a_retry_instead_of_waiting_for_a_publication() {
    extern "C" fn reject(_: *const u8, _: usize) -> bool {
        false
    }
    let mut state = crate::state::State::new(Some(reject));
    state.session.catalog = true;
    state.navigate("open", "spotify:artist:missing");
    assert!(state.catalog.status.error.is_some());
    assert!(!state.catalog.status.loading);

    let item = crate::model::Item {
        uri: "spotify:album:missing".into(),
        ..Default::default()
    };
    state.command(crate::model::Command::LoadAlbum {
        request: state.request,
        item: item.clone(),
    });
    let status = &state.albums[&item.uri].status;
    assert!(status.error.is_some() && !status.loading);
}

fn catalog_session(account: u64, revision: u64, catalog: bool) -> Message {
    Message {
        account,
        event: Event::Session(Session {
            revision,
            catalog,
            ..Default::default()
        }),
    }
}

#[test]
fn a_launch_link_survives_first_restore_and_ignores_unsupported_links() {
    let mut s = crate::state::State::new(None);
    s.open_link("https://open.spotify.com/intl-de/album/aB3?si=shared");
    s.receive(catalog_session(1, 0, false));
    s.open_link("https://open.spotify.com.invalid/artist/wrong");
    s.open_link("spotify:track:wrong");
    s.receive(catalog_session(1, 1, true));
    assert_eq!(s.window.page.uri, "spotify:album:aB3");
    assert_eq!(s.window.back, ["home"]);
    assert_eq!(s.request, 1);
    s.open_link("spotify:playlist:Ab5");
    assert_eq!(s.window.page.uri, "spotify:playlist:Ab5");
    assert_eq!(s.request, 2);
}

#[test]
fn a_link_received_during_recovery_belongs_only_to_that_account() {
    let mut s = crate::state::State::new(None);
    s.receive(catalog_session(1, 1, true));
    s.receive(catalog_session(1, 2, false));
    s.open_link("spotify:playlist:one");
    s.receive(catalog_session(1, 3, true));
    assert_eq!(s.window.page.uri, "spotify:playlist:one");
    s.receive(catalog_session(1, 4, false));
    s.open_link("spotify:playlist:two");
    s.receive(catalog_session(2, 5, false));
    s.receive(catalog_session(2, 6, true));
    assert_eq!(s.window.page.uri, "home");
    assert!(s.window.back.is_empty());
}
