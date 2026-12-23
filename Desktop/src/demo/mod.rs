//! Account-free fixture driver. The live artifact excludes all demo data,
//! Rune's command-line tooling and the image decoders used in this module.
pub mod benchmark;
mod fixtures;
pub mod scenes;

use crate::{core::folded, model::*, state::State};
use fixtures::*;
use rune::{Color, ImageLimits, decode_rgba_scaled, task};
use std::collections::{HashMap, HashSet};

macro_rules! cover {
    ($name:literal) => {
        include_bytes!(concat!(
            "../../../Tests/BrowsingHarness/Support/Artwork/",
            $name,
            ".jpg"
        ))
    };
}

const COVERS: &[(&[u8], u32)] = &[
    (cover!("tidal-light"), 0x283a51),
    (cover!("night-transit"), 0x41203d),
    (cover!("paper-sun"), 0x6a3321),
    (cover!("glass-garden"), 0x3b483c),
    (cover!("afterimage"), 0x52374b),
    (cover!("violet-orbit"), 0x3e3456),
];

#[derive(Default)]
pub struct Fixture {
    playlists: HashMap<String, Vec<Track>>,
    pub measurement: Option<benchmark::Measurement>,
    serial: u64,
    clear_at: Option<f64>,
}

fn art(i: usize) -> Option<String> {
    Some(format!("demo-{}", i % COVERS.len()))
}

fn item(kind: &str, i: usize) -> Item {
    let (name, subtitle) = match kind {
        "artist" => (ARTISTS[i % ARTISTS.len()], "Artist"),
        "album" => (ALBUMS[i % ALBUMS.len()], ARTISTS[i % ARTISTS.len()]),
        "playlist" => (PLAYLISTS[i % PLAYLISTS.len()], OWNERS[i % OWNERS.len()]),
        _ => (TITLES[i % TITLES.len()], ARTISTS[i % ARTISTS.len()]),
    };
    Item {
        uri: format!("spotify:{kind}:{i}"),
        title: name.into(),
        subtitle: subtitle.into(),
        artwork: art(i),
    }
}

fn number(uri: &str) -> usize {
    uri.rsplit(':')
        .next()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0)
}

fn track(i: usize) -> Track {
    let row = item("track", i);
    let album = item("album", i % ALBUMS.len());
    Track {
        id: format!("row-{i}"),
        uri: row.uri,
        title: row.title,
        artist: row.subtitle,
        album: album.title.clone(),
        album_item: Some(album),
        artists: vec![item("artist", i % ARTISTS.len())],
        artwork: art(i),
        duration: (180 + i % 60) as f64,
        added_at: Some(1766793600. - i as f64 * 86400.),
        played_at: Some("Played on December 27 at 9 PM".into()),
        uid: Some(format!("entry-{i}")),
    }
}

fn section(title: &str, kind: &str, n: usize, start: usize) -> Section {
    Section {
        title: title.into(),
        items: (start..start + n).map(|i| item(kind, i)).collect(),
    }
}

pub fn initial() -> State {
    let mut s = fixture();
    for (i, &(bytes, tint)) in COVERS.iter().enumerate() {
        let (w, h, rgba) = task::block_on(decode_rgba_scaled(bytes, 512, ImageLimits::default()))
            .expect("valid synthetic artwork");
        s.artwork.insert(
            art(i).unwrap(),
            512,
            w,
            h,
            rgba,
            Color::srgb(crate::core::surface(tint)),
        );
    }
    s
}

pub fn fixture() -> State {
    let mut s = State::new(None);
    s.demo = Some(Fixture::default());
    s.account = 1;
    s.prepared = true;
    dispatch(&mut s, Command::Restore);
    s
}

fn restore(s: &mut State) {
    let node = |i| {
        let list = item("playlist", i);
        Node {
            id: list.uri.clone(),
            title: list.title.clone(),
            playlist: Some(list),
            ..Default::default()
        }
    };
    let mut nodes: Vec<_> = (0..TOP_LEVEL).map(node).collect();
    for (i, title) in FOLDERS.iter().enumerate() {
        let from = TOP_LEVEL + i * FOLDER_SIZE;
        nodes.push(Node {
            id: format!("folder-{i}"),
            title: title.to_string(),
            playlist: None,
            children: (from..from + FOLDER_SIZE).map(node).collect(),
        });
    }
    s.session = Session {
        revision: 1,
        phase: "ready".into(),
        connected: true,
        catalog: true,
        can_sign_out: true,
        ..Default::default()
    };
    let library = Library {
        nodes,
        editable: (0..TOP_LEVEL)
            .step_by(5)
            .map(|i| item("playlist", i))
            .collect(),
        status: Status {
            loaded: true,
            ..Default::default()
        },
    };
    s.receive(Message {
        account: s.account,
        event: Event::Library(library),
    });
    s.player = Player {
        token: 1,
        current: Some(track(0)),
        context: Some(item("playlist", 0).uri),
        remote: Some("Living Room".into()),
        can_start: true,
        can_toggle: true,
        can_skip: true,
        can_seek: true,
        can_change_modes: true,
        can_transfer: true,
        repeat: "off".into(),
        ..Default::default()
    };
    s.timeline.sample = Clock {
        token: 1,
        position: 0.,
        duration: 180.,
    };
    s.panel = Panel {
        version: 1,
        queue_headings: [
            (1, "Next in queue"),
            (2, "Next in queue"),
            (25, "Recommended"),
        ]
        .into_iter()
        .map(|(n, h)| (format!("row-{n}"), h.to_owned()))
        .collect(),
        queue: (1..26).map(track).collect(),
        history: (10..25).map(track).collect(),
        context: Some(item("playlist", 0)),
        devices: ["This Mac", "Living Room", "Phone", "Kitchen"]
            .iter()
            .enumerate()
            .map(|(i, name)| Device {
                id: i.to_string(),
                name: name.to_string(),
                active: i == 1,
                kind: ["computer", "computer", "phone", "speaker"][i].into(),
                local: i == 0,
                ready: false,
            })
            .collect(),
    };
    s.load(false);
}

fn catalog(s: &mut State, uri: String, query: &str, request: u64) -> Catalog {
    let i = number(&uri) % PLAYLISTS.len();
    let mut c = Catalog {
        uri: uri.clone(),
        request,
        version: format!("demo-{request}"),
        status: Status {
            loaded: true,
            ..Default::default()
        },
        ..Default::default()
    };
    match uri.as_str() {
        "home" => {
            c.greeting = "Good evening".into();
            c.sections = vec![
                section("Jump back in", "playlist", 8, 0),
                section("Made for you", "playlist", 12, 2),
                section("Your favorite artists", "artist", 12, 0),
                section("Recently played", "album", 12, 5),
                section("More like Moonlit Drive", "playlist", 10, 10),
            ];
            for shelf in &mut c.sections[1..] {
                for card in &mut shelf.items {
                    if card.kind() == "Playlist" {
                        card.subtitle = DESCRIPTIONS[number(&card.uri)].into();
                    }
                }
            }
        }
        "search" => {
            let q = folded(query.trim());
            if !q.is_empty() {
                c.tracks = (0..TITLES.len())
                    .map(track)
                    .filter(|t| {
                        [&t.title, &t.artist, &t.album]
                            .iter()
                            .any(|text| folded(text).contains(&q))
                    })
                    .collect();
                c.sections = vec![
                    section("Artists", "artist", 12, 0),
                    section("Albums", "album", 12, 0),
                    section("Playlists", "playlist", TOP_LEVEL, 0),
                ];
                for shelf in &mut c.sections {
                    shelf.items.retain(|card| {
                        folded(&card.title).contains(&q) || folded(&card.subtitle).contains(&q)
                    });
                }
            }
        }
        "liked" => {
            c.item = Some(Item {
                uri,
                title: "Liked Songs".into(),
                ..Default::default()
            });
            c.tracks = (0..48).step_by(2).map(track).collect();
        }
        "albums" => c.sections.push(section("Albums", "album", 12, 0)),
        "artists" => c.sections.push(section("Artists", "artist", 12, 0)),
        _ if uri.starts_with("spotify:playlist:") => {
            c.item = Some(item("playlist", i));
            c.editable = i.is_multiple_of(5);
            c.description = DESCRIPTIONS[i].into();
            c.tracks = s
                .demo
                .as_mut()
                .unwrap()
                .playlists
                .entry(uri)
                .or_insert_with(|| (0..1000).map(|j| track(j + 7 * i)).collect())
                .clone();
        }
        _ if uri.starts_with("spotify:album:") => {
            c.item = Some(item("album", i));
            c.release_date = "2025".into();
            c.artists.push(item("artist", i));
            c.tracks = (0..12).map(|j| track(i + j * 12)).collect();
        }
        _ => {
            c.item = Some(item("artist", i));
            c.description = "Artist".into();
            c.verified = true;
            c.listeners = Some(2_582_177);
            c.followers = Some(158_106);
            c.tracks = (0..10).map(|j| track(i + j * 12)).collect();
            c.unavailable.insert(c.tracks[4].uri.clone());
            c.banner = art(i);
            c.portrait = art(i + 2);
            c.biography = "A collection of small hours, after-dark road trips and songs about coastal towns. Recorded between the city and the sea.".into();
            c.releases = section("", "album", 10, 0).items;
            for (j, release) in c.releases.iter().enumerate() {
                c.release_dates
                    .insert(release.uri.clone(), (2025 - j).to_string());
                c.release_kinds.insert(
                    release.uri.clone(),
                    ["Album", "Single", "EP", "Compilation"][j % 4].into(),
                );
            }
            c.sections = vec![
                section("Featuring", "playlist", 9, 1),
                section("Discovered on", "playlist", 8, 6),
                section("Artist Playlists", "playlist", 8, 0),
            ];
        }
    }
    for (i, t) in c.tracks.iter().take(12).enumerate() {
        c.play_counts
            .insert(t.uri.clone(), 58_510_253 - 3_123_456 * i as u64);
    }
    c
}

fn play(s: &mut State, t: Track) {
    if let Some(old) = s.player.current.replace(t.clone()) {
        s.panel.history.retain(|row| row.uri != old.uri);
        s.panel.history.insert(0, old);
    }
    s.player.token += 1;
    s.player.playing = true;
    s.timeline.sample = Clock {
        token: s.player.token,
        position: 0.,
        duration: t.duration,
    };
    s.timeline.received = s.clock;
}

fn toggle(s: &mut State) {
    s.timeline.sample.position = s.position();
    s.timeline.received = s.clock;
    s.player.playing = !s.player.playing;
}

pub fn poll(s: &mut State, now: f64, tx: &mut rune::Tx) -> bool {
    let mut changed = benchmark::poll(s, now, tx);
    let Some(demo) = s.demo.as_mut() else {
        return changed;
    };
    if let Some(due) = demo.clear_at {
        if now >= due {
            demo.clear_at = None;
            s.player.feedback = None;
            changed = true;
        } else {
            tx.wake_at(due);
        }
    }
    changed
}

fn feedback(s: &mut State, message: &str) {
    s.player.feedback = Some(message.into());
    if let Some(demo) = s.demo.as_mut() {
        demo.clear_at = Some(s.clock + 3.);
    }
}

pub fn dispatch(s: &mut State, command: Command) {
    match command {
        Command::Restore | Command::Connect => restore(s),
        Command::Logout => {
            let art = std::mem::take(&mut s.artwork);
            s.receive(Message {
                account: s.account + 1,
                event: Event::Session(Session {
                    phase: "signedOut".into(),
                    ..Default::default()
                }),
            });
            s.artwork = art;
        }
        Command::Load {
            request,
            uri,
            query,
            ..
        } => {
            let page = catalog(s, uri, &query, request);
            s.receive(Message {
                account: s.account,
                event: Event::Catalog(Box::new(page)),
            });
        }
        Command::LoadAlbum { request, item } => {
            let album = catalog(s, item.uri, "", request);
            s.receive(Message {
                account: s.account,
                event: Event::Album(Box::new(album)),
            });
        }
        Command::Activate { item } => {
            if s.player.context.as_ref() == Some(&item.uri) {
                toggle(s);
                return;
            }
            let index = number(&item.uri);
            s.player.context = Some(item.uri.clone());
            s.panel.context = Some(item.clone());
            play(
                s,
                track(if item.kind() == "Playlist" {
                    7 * index
                } else {
                    index
                }),
            );
        }
        Command::Toggle => toggle(s),
        Command::Next => {
            if !s.panel.queue.is_empty() {
                let t = s.panel.queue.remove(0);
                s.panel.version += 1;
                play(s, t);
            }
        }
        Command::Previous => {
            if let Some(t) = s.panel.history.first() {
                play(s, t.clone());
            }
        }
        Command::Play {
            source,
            id,
            restart,
        } => {
            let list = match source.as_str() {
                "queue" => &s.panel.queue,
                "history" => &s.panel.history,
                "table" => &s.catalog.tracks,
                other => match s.albums.get(other) {
                    Some(a) => &a.tracks,
                    None => return,
                },
            };
            if let Some(t) = list.iter().find(|t| t.id == id) {
                if !restart && s.current_track(&t.uri) {
                    toggle(s);
                } else {
                    play(s, t.clone());
                }
            }
        }
        Command::Shuffle => s.player.shuffle = !s.player.shuffle,
        Command::Repeat => {
            s.player.repeat = match s.player.repeat.as_str() {
                "off" => "context",
                "context" => "track",
                _ => "off",
            }
            .into()
        }
        Command::Seek { fraction } => {
            s.timeline.sample.position = s.timeline.sample.duration * fraction;
            s.timeline.received = s.clock;
        }
        Command::Transfer { id } => {
            for device in &mut s.panel.devices {
                device.active = device.id == id;
                if device.active {
                    s.player.remote = (!device.local).then(|| device.name.clone());
                }
            }
            s.player.token += 1;
        }
        Command::CanRemove { .. } => s.removable = s.player.remote.is_some(),
        Command::RemoveQueue { ids }
            if s.player.remote.is_some()
                && ids == s.queue_selected()
                && !ids.iter().any(|id| id == "current") =>
        {
            s.panel.queue.retain(|t| !ids.contains(&t.id));
            s.panel.version += 1;
            s.queue_selection = Default::default();
            s.removable = false;
            feedback(s, "Removed from queue");
        }
        Command::Remove { ids } if s.catalog.editable => {
            let ids: HashSet<_> = ids.into_iter().collect();
            if let Some(tracks) = s.demo.as_mut().unwrap().playlists.get_mut(&s.catalog.uri) {
                tracks.retain(|t| !ids.contains(&t.id));
                s.load(true);
                feedback(s, "Removed from playlist");
            }
        }
        Command::Enqueue {
            ref ids,
            ref source,
        }
        | Command::Add {
            ref ids,
            ref source,
            ..
        } => {
            let source = match source.as_str() {
                "table" => &s.catalog,
                uri => match s.albums.get(uri) {
                    Some(page) => page,
                    None => return,
                },
            };
            let fixture = s.demo.as_mut().unwrap();
            let mut rows = vec![];
            for id in ids {
                if let Some(t) = source.tracks.iter().find(|t| &t.id == id) {
                    let mut row = t.clone();
                    fixture.serial += 1;
                    row.id = format!("extra-{}", fixture.serial);
                    row.uid = Some(row.id.clone());
                    rows.push(row);
                }
            }
            if rows.len() != ids.len() || rows.is_empty() {
                return;
            }
            if let Command::Add { target, .. } = command {
                let i = number(&target);
                fixture
                    .playlists
                    .entry(target.clone())
                    .or_insert_with(|| (0..1000).map(|j| track(j + 7 * i)).collect())
                    .extend(rows);
                if s.catalog.uri == target {
                    s.load(true);
                }
                feedback(s, "Added to playlist");
            } else {
                s.panel.queue.extend(rows);
                s.panel.version += 1;
                feedback(s, "Added to queue");
            }
        }
        Command::Dismiss { .. } => s.player.notice = None,
        _ => {}
    }
}
