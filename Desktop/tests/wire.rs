//! Bidirectional compatibility test against the shipped Swift value types.
//! Run with `cargo test --test wire` on a machine with Swift 6.4.
use spotty_desktop::model::{Command::*, Event, Item, Message, Request};
use std::{
    io::Write,
    process::{Command, Stdio},
};

#[test]
fn swift_and_rust_exchange_commands_and_publications() {
    let playlist = Item {
        uri: "spotify:playlist:one".into(),
        artwork: Some("file:///cover.jpg".into()),
        ..Item::default()
    };
    let ids = vec!["second".to_string(), "first".to_string()];
    let commands = [
        Restore,
        Load {
            uri: playlist.uri.clone(),
            request: 5,
            query: String::new(),
            item: Some(playlist.clone()),
            force: true,
        },
        LoadAlbum {
            request: 5,
            item: Item {
                uri: "spotify:album:3".into(),
                ..Item::default()
            },
        },
        Play {
            source: "table".into(),
            id: "first".into(),
            restart: true,
        },
        Add {
            ids: ids.clone(),
            target: "spotify:playlist:another".into(),
            source: "table".into(),
        },
        Enqueue {
            ids: ids.clone(),
            source: "table".into(),
        },
        Remove { ids: ids.clone() },
        CanRemove { ids: ids.clone() },
        RemoveQueue { ids },
        Artwork {
            key: 17,
            url: "file:///cover.jpg".into(),
            size: 112,
        },
        Seek { fraction: 0.375 },
        Transfer {
            id: "this-mac".into(),
        },
        Connect,
        Cancel,
        Logout,
        Update,
        RetryLibrary,
        Activate { item: playlist },
        Toggle,
        Previous,
        Next,
        Repeat,
        Shuffle,
        Dismiss { id: "note".into() },
        Inspect { open: true },
        Shutdown,
    ]
    .map(|command| Request {
        account: u64::MAX,
        revision: 7,
        player: 31,
        queue: 12,
        route: 5,
        version: "revision".into(),
        command,
    });
    let mut swift = Command::new("bash")
        .arg("tests/wire.sh")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    swift
        .stdin
        .take()
        .unwrap()
        .write_all(&serde_json::to_vec(&commands).unwrap())
        .unwrap();
    let output = swift.wait_with_output().unwrap();
    assert!(output.status.success());
    let messages = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| {
            let packet: Message = serde_json::from_str(line).unwrap();
            assert_eq!(packet.account, u64::MAX);
            packet.event
        })
        .collect::<Vec<_>>();
    let [
        Event::Session(session),
        Event::Library(library),
        Event::Catalog(page),
        Event::Player(player),
        Event::Clock(clock),
        Event::Panel(panel),
        Event::Album(album),
        Event::EvictAlbum { request, uri },
    ] = &messages[..]
    else {
        panic!("missing publication")
    };
    assert!(session.can_update && session.can_sign_out && session.revision == 7);
    let item = library.nodes[0].children[0].playlist.as_ref().unwrap();
    assert_eq!(item.artwork.as_deref(), Some("file:///cover.jpg"));
    assert_eq!(page.uri, item.uri);
    assert!(page.editable && page.status.loaded);
    let row = &page.tracks[0];
    assert_eq!(row.added_at, Some(1_725_012_345.5));
    assert_eq!(row.artists[0].title, "Tēa");
    assert_eq!(row.uid.as_deref(), Some("unique"));
    assert_eq!(page.play_counts[&row.uri], 412);
    assert_eq!(player.current.as_ref().unwrap().title, "夜 • Café");
    assert!(player.can_seek && player.can_change_modes && player.repeat == "track");
    assert_eq!(clock.token, player.token);
    assert_eq!(clock.position, 15.5);
    assert!(panel.devices[0].active && panel.devices[0].local);
    assert_eq!(panel.queue_headings[&panel.queue[0].id], "Next in queue");
    assert_eq!((&album.uri, album.request), (uri, *request));
    assert_eq!(album.tracks[0].uri, row.uri);
    assert_eq!((*request, uri.as_str()), (5, "spotify:album:3"));
}

#[test]
fn each_publication_has_one_typed_event_and_an_account() {
    let packet: Message = serde_json::from_str(
        r#"{"event":{"clock":{"token":4,"position":7.5,"duration":100}},"account":9}"#,
    )
    .unwrap();
    assert_eq!(packet.account, 9);
    assert!(
        matches!(packet.event, Event::Clock(clock) if clock.token == 4 && clock.position == 7.5)
    );
    for input in [
        r#"{"event":{"clock":{"token":4,"position":7.5,"duration":100}}}"#,
        r#"{"account":9,"event":{}}"#,
        r#"{"account":9,"event":{"unknown":{}}}"#,
        r#"{"account":9,"event":{"catalog":{},"album":{}}}"#,
        r#"{"account":9,"event":{"catalog":{"tracks":false}}}"#,
    ] {
        assert!(serde_json::from_str::<Message>(input).is_err(), "{input}");
    }
}
