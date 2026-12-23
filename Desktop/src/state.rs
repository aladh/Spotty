//! One window. The runtime publishes independently changing facts. A clock
//! update must never sort a table, load a route, or change queue membership.
use crate::{
    artwork::Artwork,
    core::{self, Activation, Index, Modifiers, Selection, Stamp, Window},
    model::*,
};
use rune::{TextEdit, Tx};
use std::collections::{HashMap, HashSet};

pub type Dispatch = extern "C" fn(*const u8, usize) -> bool;

#[derive(Clone, Default)]
pub struct Interaction {
    pub selection: Selection,
    pub scroll: f32,
    pub song_edges: Option<[u32; 2]>,
    pub album_selection: HashMap<String, Selection>,
    pub shelves: HashMap<usize, f32>,
}

#[derive(Clone)]
pub struct LibraryRow {
    pub id: String,
    pub title: String,
    pub caption: String,
    pub item: Option<Item>,
    pub depth: usize,
}

#[derive(Default)]
pub struct Timeline {
    pub display: crate::ui::Playhead,
    pub sample: Clock,
    pub received: f64,
    correction: f64,
    snap: bool,
    pub seek: Option<(Stamp, f64)>,
    pub hover: bool,
    pub focused: bool,
}

#[derive(Default)]
pub struct State {
    pub dispatch: Option<Dispatch>,
    pub account: u64,
    pub session: Session,
    pub player: Player,
    pub timeline: Timeline,
    pub panel: Panel,
    pub queue_selection: Selection,
    pub history_selection: Selection,
    pub removable: bool,
    pub library: Library,
    pub library_rows: Vec<LibraryRow>,
    pub library_focus: Option<String>,
    pub catalog: Catalog,
    pub releases: Vec<Item>,
    pub albums: HashMap<String, Catalog>,
    pub album_loads: HashSet<String>,
    pub request: u64,
    pub window: Window,
    pub search: TextEdit,
    pub filter: TextEdit,
    pub order: Vec<usize>,
    pub projection: u64,
    pub total: u64,
    pub index: Index,
    pub interaction: Interaction,
    saved: HashMap<String, Interaction>,
    items: HashMap<String, Item>,
    pub artwork: Artwork,
    pub clock: f64,
    pub sidebar: f32,
    pub inspector: f32,
    pub restore_scroll: bool,
    pub about: bool,
    pub error: Option<&'static str>,
    pending_uri: Option<String>,
    pub prepared: bool,
    pub menu: crate::shell::Menu,
    pub last_panel: String,
    #[cfg(feature = "demo")]
    pub demo: Option<crate::demo::Fixture>,
}

impl State {
    pub fn new(dispatch: Option<Dispatch>) -> Self {
        Self {
            dispatch,
            sidebar: 230.,
            inspector: 280.,
            ..Self::default()
        }
    }

    pub fn stamp(&self) -> Stamp {
        Stamp {
            account: self.account,
            revision: self.session.revision,
            player: self.player.token,
            request: self.request,
        }
    }

    pub fn current(&self, stamp: Stamp) -> bool {
        self.admit(stamp, true)
    }

    pub fn admit(&self, displayed: Stamp, enabled: bool) -> bool {
        core::admit(displayed, self.stamp(), enabled)
    }

    fn command_version(&self, command: &Command) -> String {
        match command {
            Command::Play { source, .. }
            | Command::Enqueue { source, .. }
            | Command::Add { source, .. }
                if source.starts_with("spotify:album:") =>
            {
                self.albums
                    .get(source)
                    .map(|c| c.version.clone())
                    .unwrap_or_default()
            }
            _ => self.catalog.version.clone(),
        }
    }

    pub fn command(&mut self, command: Command) {
        if matches!(command, Command::Seek { .. }) {
            self.timeline.snap = true;
        }
        #[cfg(feature = "demo")]
        if self.demo.is_some() {
            crate::demo::dispatch(self, command);
            return;
        }
        let Some(dispatch) = self.dispatch else {
            return;
        };
        let request = Request {
            account: self.account,
            revision: self.session.revision,
            player: self.player.token,
            queue: self.panel.version,
            route: self.request,
            version: self.command_version(&command),
            command,
        };
        match serde_json::to_vec(&request) {
            Ok(data) => {
                let accepted = dispatch(data.as_ptr(), data.len());
                match request.command {
                    Command::CanRemove { .. } => self.removable = accepted,
                    Command::Load { request, .. } if !accepted && request == self.request => {
                        self.catalog.status.loading = false;
                        self.catalog.status.error = Some("Couldn’t open this page.".into());
                    }
                    Command::LoadAlbum { request, item }
                        if !accepted && request == self.request =>
                    {
                        let page = self.albums.entry(item.uri).or_default();
                        page.status.loading = false;
                        page.status.error = Some("Couldn’t load the tracks.".into());
                    }
                    Command::Artwork { key, .. } if !accepted => {
                        self.artwork.pending.remove(&key);
                    }
                    _ => {}
                }
            }
            Err(_) => self.error = Some("That action couldn’t be sent."),
        }
    }

    fn retire(&mut self, account: u64) {
        let mut replacement = Self::new(self.dispatch);
        replacement.account = account;
        replacement.clock = self.clock;
        replacement.sidebar = self.sidebar;
        replacement.inspector = self.inspector;
        replacement.prepared = self.prepared;
        // The native menu outlives the account. Compare the next set of
        // enabled items against the installed menu, even when all turn off.
        replacement.menu = self.menu;
        // Only a launch URL may precede the first account publication.
        // Recovery and sign-out can both make the catalog unavailable.
        if self.account == 0 {
            replacement.pending_uri = self.pending_uri.take();
        }
        #[cfg(feature = "demo")]
        {
            replacement.demo = self.demo.take();
        }
        *self = replacement;
    }

    pub fn receive(&mut self, message: Message) {
        if message.account != self.account {
            if message.account < self.account || !matches!(message.event, Event::Session(_)) {
                return;
            }
            self.retire(message.account);
        }
        match message.event {
            Event::Session(session) => {
                if session.revision < self.session.revision {
                    return;
                }
                let reload = session.catalog
                    && (!self.session.catalog || session.revision != self.session.revision);
                self.session = session;
                if !self.session.catalog {
                    self.catalog.editable = false;
                    self.library.editable.clear();
                    self.removable = false;
                    self.timeline.seek = None;
                }
                if reload {
                    self.albums.clear();
                    self.album_loads.clear();
                    let previous = self.request;
                    if let Some(uri) = self.pending_uri.take() {
                        self.navigate("open", &uri);
                    }
                    if previous == self.request {
                        self.load(false);
                    }
                }
            }
            Event::Library(library) => {
                self.library = library;
                self.rebuild_library();
            }
            Event::Catalog(catalog) => {
                if catalog.request != self.request || catalog.uri != self.window.page.uri {
                    return;
                }
                let should_update = catalog.status.loaded
                    || (!catalog.status.loading && catalog.status.error.is_some());
                self.catalog = *catalog;
                self.project_releases();
                if let Some(item) = self.catalog.item.as_ref() {
                    self.items.insert(item.uri.clone(), item.clone());
                }
                self.index = Index::build(&self.catalog.tracks, &self.catalog.play_counts);
                self.project(should_update);
                if should_update
                    && !self.catalog.status.loaded
                    && self.catalog.status.error.is_some()
                {
                    self.albums.clear();
                    self.album_loads.clear();
                }
            }
            Event::Player(player) => {
                let changed = self.player.token != player.token;
                if changed || self.player.playing != player.playing {
                    self.timeline.snap = true;
                    self.timeline.correction = 0.;
                }
                // A pending command can disable dragging without replacing the
                // track. The disabled slider will no longer receive Up.
                if changed || !player.can_seek {
                    self.timeline.seek = None;
                }
                if changed {
                    self.timeline.sample = Clock::default();
                    self.removable = false;
                }
                self.player = *player;
                if changed {
                    self.validate_queue();
                }
            }
            Event::Clock(clock) if clock.token == self.player.token => {
                self.observe_clock(clock);
            }
            Event::Panel(panel) => {
                self.panel = panel;
                let mut selected = std::mem::take(&mut self.queue_selection);
                selected.retain(&self.queue_ids().into_iter().collect());
                self.queue_selection = selected;
                self.history_selection
                    .retain(&self.panel.history.iter().map(|t| t.id.as_str()).collect());
                self.validate_queue();
            }
            Event::EvictAlbum { request, uri } if request == self.request => {
                self.albums.remove(&uri);
                self.album_loads.remove(&uri);
            }
            Event::Album(album)
                if album.request == self.request && self.album_loads.contains(&album.uri) =>
            {
                self.albums.insert(album.uri.clone(), *album);
            }
            _ => {}
        }
    }

    pub fn open_link(&mut self, link: &str) {
        // Let Blood resolve the link before changing navigation or replacing
        // a pending destination. Never retain query strings or fragments.
        let mut target = Window::default();
        if !target.step("link", link) || target.page.uri == "home" {
            return;
        }
        if self.session.catalog {
            self.navigate("open", &target.page.uri);
        } else {
            self.pending_uri = Some(target.page.uri);
        }
    }

    pub fn open(&mut self, item: Item) {
        if item.kind() == "Track" {
            self.command(Command::Activate { item });
            return;
        }
        if item.kind() == "Spotify" {
            return;
        }
        let uri = item.uri.clone();
        self.items.insert(uri.clone(), item);
        self.navigate("open", &uri);
    }

    pub fn navigate(&mut self, event: &str, value: &str) {
        let old = self.window.page.uri.clone();
        let old_panel = self.window.panel.clone();
        let new_query = event == "search" && self.window.search != value;
        if !self.window.step(event, value) {
            self.error = Some("Couldn’t update this view.");
            return;
        }
        self.error = None;
        if old_panel != self.window.panel {
            if !old_panel.is_empty() {
                self.last_panel = old_panel;
            }
            self.command(Command::Inspect {
                open: self.window.panel == "queue",
            });
        }
        if event == "folder" {
            self.rebuild_library();
        }
        let uri = self.window.page.uri.clone();
        if uri != old || new_query {
            if old != uri {
                self.saved
                    .insert(old, std::mem::take(&mut self.interaction));
                self.interaction = self.saved.remove(&uri).unwrap_or_default();
            }
            if new_query {
                self.interaction = Interaction::default();
            }
            self.saved
                .retain(|k, _| self.window.saved.iter().any(|page| &page.uri == k));
            self.items.retain(|k, _| {
                self.saved.contains_key(k)
                    || k == &uri
                    || uri.strip_prefix("discography:") == Some(k)
            });
            self.filter = TextEdit::new(self.window.page.filter.clone());
            self.about = false;
            self.library_focus = None;
            self.restore_scroll = true;
            self.catalog = Catalog::default();
            self.catalog.uri = uri;
            self.catalog.status.loading = true;
            self.albums.clear();
            self.album_loads.clear();
            self.index = Index::default();
            self.order.clear();
            self.releases.clear();
            self.total = 0;
            self.load(false);
        } else if matches!(event, "release" | "grid" | "by_name") {
            self.project_releases();
            if self.window.page.uri.starts_with("discography:") {
                self.interaction.scroll = 0.;
                self.restore_scroll = true;
            }
        } else if matches!(event, "sort" | "filter" | "escape" | "expand" | "category") {
            if self.filter.text != self.window.page.filter {
                self.filter.replace_text(&self.window.page.filter);
            }
            self.project(true);
            if matches!(event, "filter" | "category") {
                self.interaction.scroll = 0.;
                self.restore_scroll = true;
            }
        }
    }

    pub fn load(&mut self, force: bool) {
        if !self.session.catalog {
            return;
        }
        self.request += 1;
        // Requests are part of the input stamp. Retire the preview too, so
        // a new page cannot leave interpolation suspended until pointer-up.
        self.timeline.seek = None;
        let uri = self.window.page.uri.clone();
        let item = self
            .items
            .get(uri.strip_prefix("discography:").unwrap_or(&uri))
            .cloned();
        self.command(Command::Load {
            request: self.request,
            uri,
            query: self.window.search.clone(),
            item,
            force,
        });
    }

    fn rebuild_library(&mut self) {
        fn append(out: &mut Vec<LibraryRow>, nodes: &[Node], folders: &[String], depth: usize) {
            for node in nodes {
                let caption = node.playlist.as_ref().map_or_else(
                    || {
                        let playlists = node
                            .children
                            .iter()
                            .filter(|n| n.playlist.is_some())
                            .count();
                        let folders = node.children.len() - playlists;
                        let mut label = format!(
                            "{playlists} playlist{}",
                            if playlists == 1 { "" } else { "s" }
                        );
                        if folders > 0 {
                            label.push_str(&format!(
                                ", {folders} folder{}",
                                if folders == 1 { "" } else { "s" }
                            ));
                        }
                        label
                    },
                    |p| {
                        if p.subtitle.is_empty() {
                            "Playlist".into()
                        } else {
                            p.subtitle.clone()
                        }
                    },
                );
                out.push(LibraryRow {
                    id: node.id.clone(),
                    title: node.title.clone(),
                    caption,
                    item: node.playlist.clone(),
                    depth,
                });
                if folders.contains(&node.id) {
                    append(out, &node.children, folders, depth + 1);
                }
            }
        }
        self.library_rows.clear();
        append(
            &mut self.library_rows,
            &self.library.nodes,
            &self.window.folders,
            0,
        );
    }

    fn project_releases(&mut self) {
        let c = &self.catalog;
        let page = &self.window.page;
        let mut seen = HashSet::new();
        let full = page.uri.starts_with("discography:");
        let source = if !full && page.release == "All" && !c.popular_releases.is_empty() {
            &c.popular_releases
        } else {
            &c.releases
        };
        self.releases = source
            .iter()
            .filter_map(|item| {
                if !seen.insert(&item.uri) {
                    return None;
                }
                let kind = c
                    .release_kinds
                    .get(&item.uri)
                    .map(String::as_str)
                    .unwrap_or("");
                if !matches!(
                    (page.release.as_str(), kind),
                    ("All", _)
                        | ("Albums", "Album")
                        | ("Singles and EPs", "Single" | "EP")
                        | ("Compilations", "Compilation")
                ) {
                    return None;
                }
                let mut item = item.clone();
                let year = c
                    .release_dates
                    .get(&item.uri)
                    .and_then(|date| date.get(..4))
                    .unwrap_or("");
                let caption = [year, kind]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(" • ");
                if !caption.is_empty() {
                    item.subtitle = caption;
                }
                Some(item)
            })
            .collect();
        if full && page.by_name {
            self.releases
                .sort_by_cached_key(|release| core::folded(&release.title));
        } else if full {
            self.releases.sort_by(|a, b| {
                c.release_dates
                    .get(&b.uri)
                    .cmp(&c.release_dates.get(&a.uri))
            });
        }
    }

    fn project(&mut self, prune: bool) {
        self.projection = self.projection.wrapping_add(1);
        let page = &self.window.page;
        self.order = self.index.project(page).unwrap_or_else(|| {
            self.error = Some("Couldn’t prepare the track list.");
            vec![]
        });
        if page.uri.starts_with("spotify:artist:") && !page.expanded {
            self.order.truncate(5);
        }
        if page.uri == "search" && page.category == "All" {
            self.order.truncate(4);
        }
        self.total = if page.uri.starts_with("spotify:album:") {
            self.order
                .iter()
                .map(|&i| self.catalog.tracks[i].duration)
                .sum::<f64>() as u64
        } else {
            self.order
                .iter()
                .map(|&i| self.catalog.tracks[i].duration.round() as u64)
                .sum()
        };
        if prune {
            let visible = self
                .order
                .iter()
                .map(|&i| self.catalog.tracks[i].id.as_str())
                .collect();
            self.interaction.selection.retain(&visible);
        }
    }

    pub fn track(&self, i: usize) -> &Track {
        &self.catalog.tracks[self.order[i]]
    }

    pub fn select(&mut self, i: usize, mods: Modifiers) {
        let ids: Vec<_> = self
            .order
            .iter()
            .map(|&j| self.catalog.tracks[j].id.as_str())
            .collect();
        self.interaction.selection.update(&ids, i, mods);
    }

    pub fn selected(&self) -> Vec<String> {
        self.order
            .iter()
            .map(|&i| &self.catalog.tracks[i].id)
            .filter(|id| self.interaction.selection.ids.contains(*id))
            .cloned()
            .collect()
    }

    pub fn current_track(&self, uri: &str) -> bool {
        self.session.connected && self.player.current.as_ref().is_some_and(|t| t.uri == uri)
    }

    pub fn activation(&self, uri: &str, playable: bool, restart: bool) -> Activation {
        let current = !self.player.refused
            && self.player.current.is_some()
            && if uri.starts_with("spotify:track:") {
                self.current_track(uri)
            } else {
                self.player.context.as_deref() == Some(uri)
            };
        core::activation(core::Intent {
            connected: self.session.connected,
            can_start: self.player.can_start,
            playable,
            current,
            playing: self.player.playing,
            restart,
        })
    }

    pub fn activate_row(&mut self, i: usize, restart: bool) {
        if i >= self.order.len() {
            return;
        }
        let t = self.track(i);
        if self
            .activation(&t.uri, !self.catalog.unavailable.contains(&t.uri), restart)
            .enabled
        {
            self.command(Command::Play {
                source: "table".into(),
                id: t.id.clone(),
                restart,
            });
        }
    }

    pub fn queue_ids(&self) -> Vec<&str> {
        self.player
            .current
            .iter()
            .map(|_| "current")
            .chain(self.panel.queue.iter().map(|t| t.id.as_str()))
            .collect()
    }

    pub fn queue_selected(&self) -> Vec<String> {
        self.queue_ids()
            .into_iter()
            .filter(|id| self.queue_selection.ids.contains(*id))
            .map(String::from)
            .collect()
    }

    pub fn validate_queue(&mut self) {
        self.removable = false;
        let ids = self.queue_selected();
        if !ids.is_empty() && !ids.iter().any(|id| id == "current") {
            self.command(Command::CanRemove { ids });
        }
    }

    // Keep the stable path within a quarter second of the service clock.
    // Ease a moderate correction, but honor a seek or new owner immediately.
    // Drag preview is never an anchor for interpolation.
    fn observe_clock(&mut self, clock: Clock) {
        let drift = self.playhead() - clock.position;
        let t = &mut self.timeline;
        let running = self.player.playing
            && !t.snap
            && t.sample.token == clock.token
            && t.sample.duration == clock.duration
            && clock.position < clock.duration;
        if running && drift.abs() <= 0.25 {
            return;
        }
        t.correction = if running && drift.abs() <= 2. {
            drift
        } else {
            0.
        };
        t.snap = false;
        t.sample = clock;
        t.received = self.clock;
    }

    fn playhead(&self) -> f64 {
        let t = &self.timeline;
        let elapsed = (self.clock - t.received).max(0.);
        let target = core::position(
            t.sample.position,
            elapsed,
            t.sample.duration,
            self.player.playing,
        );
        let weight = (1. - elapsed / 0.6).clamp(0., 1.);
        (target + weight * weight * t.correction).clamp(0., t.sample.duration.max(0.))
    }

    pub fn position(&self) -> f64 {
        let t = &self.timeline;
        if let Some((stamp, fraction)) = t.seek
            && self.current(stamp)
        {
            return t.sample.duration * fraction;
        }
        self.playhead()
    }

    pub fn poll(&mut self, now: f64, tx: &mut Tx) -> bool {
        #[cfg(feature = "demo")]
        let changed = crate::demo::poll(self, now, tx);
        #[cfg(not(feature = "demo"))]
        let changed = false;
        // Inline links and external URLs can navigate without moving focus.
        // A keystroke on the destination must not reopen Search.
        if self.window.page.uri != "search" && tx.focused() == Some("search") {
            tx.blur();
        }
        let animate = self.player.playing
            && self.timeline.seek.is_none()
            && self.timeline.sample.duration > 0.;
        let update_description = if !animate || now - self.clock >= 0.249 {
            self.clock = now;
            self.refresh_progress() && tx.assistive_technology()
        } else {
            false
        };
        if animate && self.position() < self.timeline.sample.duration {
            tx.wake_at(self.clock + 0.25);
        }
        if self.restore_scroll
            && (self.catalog.status.loaded || self.catalog.status.error.is_some())
        {
            tx.scroll_to_instant("catalog", 0., self.interaction.scroll);
            for (&i, &x) in &self.interaction.shelves {
                tx.scroll_to_instant(format!("shelf-{i}"), x, 0.);
            }
            self.restore_scroll = false;
            return true;
        }
        changed || update_description
    }

    pub fn refresh_progress(&self) -> bool {
        self.timeline
            .display
            .set(self.position(), self.timeline.sample.duration)
    }
}
