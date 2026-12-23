use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Item {
    pub uri: String,
    pub title: String,
    pub subtitle: String,
    #[serde(rename = "artworkURL")]
    pub artwork: Option<String>,
}

impl Item {
    pub fn kind(&self) -> &str {
        match self.uri.split(':').nth(1) {
            Some("album") => "Album",
            Some("artist") => "Artist",
            Some("track") => "Track",
            Some("playlist") => "Playlist",
            _ => "Spotify",
        }
    }
}

#[derive(Default, Clone, Debug, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Track {
    pub id: String,
    pub uri: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: f64,
    #[serde(rename = "artworkURL")]
    pub artwork: Option<String>,
    pub added_at: Option<f64>,
    pub played_at: Option<String>,
    pub artists: Vec<Item>,
    pub album_item: Option<Item>,
    #[serde(rename = "occurrenceUID")]
    pub uid: Option<String>,
}

#[derive(Default, Clone, Debug, Deserialize)]
#[serde(default)]
pub struct Node {
    pub id: String,
    pub title: String,
    pub playlist: Option<Item>,
    pub children: Vec<Node>,
}

#[derive(Default, Clone, Debug, Deserialize)]
#[serde(default)]
pub struct Section {
    pub title: String,
    pub items: Vec<Item>,
}

#[derive(Default, Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Status {
    pub loading: bool,
    pub loaded: bool,
    pub cached: bool,
    pub error: Option<String>,
}

#[derive(Default, Debug, Deserialize)]
#[serde(default)]
pub struct Library {
    pub status: Status,
    pub nodes: Vec<Node>,
    pub editable: Vec<Item>,
}

#[derive(Default, Debug, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Catalog {
    pub uri: String,
    pub request: u64,
    pub version: String,
    pub item: Option<Item>,
    pub status: Status,
    pub description: String,
    pub greeting: String,
    pub sections: Vec<Section>,
    pub errors: HashMap<String, String>,
    pub tracks: Vec<Track>,
    pub editable: bool,
    pub play_counts: HashMap<String, u64>,
    pub unavailable: HashSet<String>,
    pub artists: Vec<Item>,
    pub release_date: String,
    pub releases: Vec<Item>,
    pub popular_releases: Vec<Item>,
    pub release_kinds: HashMap<String, String>,
    pub release_dates: HashMap<String, String>,
    pub biography: String,
    pub banner: Option<String>,
    pub portrait: Option<String>,
    pub verified: bool,
    pub listeners: Option<u64>,
    pub followers: Option<u64>,
}

#[derive(Default, Clone, Debug, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Session {
    pub revision: u64,
    pub phase: String,
    pub status: String,
    pub connected: bool,
    pub catalog: bool,
    pub reauthorize: bool,
    pub can_update: bool,
    pub can_sign_out: bool,
}

#[derive(Default, Debug, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Player {
    pub token: u64,
    pub current: Option<Track>,
    pub context: Option<String>,
    pub playing: bool,
    pub shuffle: bool,
    pub repeat: String,
    pub can_start: bool,
    pub can_skip: bool,
    pub can_toggle: bool,
    pub can_seek: bool,
    pub can_change_modes: bool,
    pub can_transfer: bool,
    pub pending: bool,
    pub refused: bool,
    pub remote: Option<String>,
    pub notice: Option<String>,
    pub notice_id: Option<String>,
    pub feedback: Option<String>,
}

#[derive(Default, Debug, Deserialize)]
#[serde(default)]
pub struct Clock {
    pub token: u64,
    pub position: f64,
    pub duration: f64,
}

#[derive(Default, Clone, Debug, Deserialize)]
#[serde(default)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub active: bool,
    pub local: bool,
    pub ready: bool,
}

#[derive(Default, Debug, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Panel {
    pub version: u64,
    pub queue: Vec<Track>,
    pub queue_headings: HashMap<String, String>,
    pub history: Vec<Track>,
    pub devices: Vec<Device>,
    pub context: Option<Item>,
}

#[derive(Debug, Deserialize)]
pub struct Message {
    pub account: u64,
    pub event: Event,
}

// External tagging lets Serde decode the payload directly into its model.
// Flattening the event buffers the entire playlist before parsing the rows.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Event {
    Session(Session),
    Library(Library),
    Catalog(Box<Catalog>),
    Player(Box<Player>),
    Clock(Clock),
    Panel(Panel),
    EvictAlbum { request: u64, uri: String },
    Album(Box<Catalog>),
}

#[derive(Serialize, Debug, Clone)]
pub struct Request {
    pub account: u64,
    pub revision: u64,
    pub player: u64,
    pub queue: u64,
    pub route: u64,
    pub version: String,
    pub command: Command,
}

#[derive(Serialize, Debug, Clone)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum Command {
    Restore,
    Connect,
    Cancel,
    Logout,
    Shutdown,
    Update,
    Load {
        request: u64,
        uri: String,
        query: String,
        item: Option<Item>,
        force: bool,
    },
    LoadAlbum {
        request: u64,
        item: Item,
    },
    RetryLibrary,
    Artwork {
        key: u64,
        url: String,
        size: u32,
    },
    Activate {
        item: Item,
    },
    Play {
        source: String,
        id: String,
        restart: bool,
    },
    Toggle,
    Previous,
    Next,
    Repeat,
    Shuffle,
    Seek {
        fraction: f64,
    },
    Transfer {
        id: String,
    },
    Dismiss {
        id: String,
    },
    Inspect {
        open: bool,
    },
    CanRemove {
        ids: Vec<String>,
    },
    RemoveQueue {
        ids: Vec<String>,
    },
    Enqueue {
        ids: Vec<String>,
        source: String,
    },
    Add {
        ids: Vec<String>,
        target: String,
        source: String,
    },
    Remove {
        ids: Vec<String>,
    },
}
