use crate::{model::Command, state::State};
use rune::{Color, El, Pixels, SurfaceFit, Tx, el};
use std::collections::{HashMap, VecDeque};

/// The native provider produces premultiplied sRGB. Rune expects straight
/// alpha. JPEG artwork is opaque and needs no per-channel conversion.
#[cfg(any(not(feature = "demo"), test))]
pub fn straight_alpha(rgba: &mut [u8]) {
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let a = u16::from(pixel[3]);
        if a != 255 && a != 0 {
            for ch in &mut pixel[..3] {
                *ch = ((u16::from(*ch) * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
}

const MAX_BYTES: usize = 40 * 1024 * 1024;
const MAX_ENTRIES: usize = 320;
const CONCURRENCY: usize = 6;

struct Tile {
    pixels: Pixels,
    bytes: usize,
    tint: Color,
}

#[derive(Default)]
pub struct Artwork {
    tiles: HashMap<(String, u32), Tile>,
    order: VecDeque<(String, u32)>,
    pub pending: HashMap<u64, (String, u32)>,
    waiting: VecDeque<(String, u32)>,
    next: u64,
    bytes: usize,
}

impl Artwork {
    pub fn insert(&mut self, url: String, size: u32, w: u32, h: u32, pixels: Vec<u8>, tint: Color) {
        if w == 0 || h == 0 || w > 1024 || h > 1024 || pixels.len() != (w * h * 4) as usize {
            return;
        }
        let id = (url, size);
        if self.tiles.contains_key(&id) {
            return;
        }
        while self.bytes + pixels.len() > MAX_BYTES || self.tiles.len() >= MAX_ENTRIES {
            let Some(victim) = self.order.pop_front() else {
                break;
            };
            if let Some(tile) = self.tiles.remove(&victim) {
                self.bytes -= tile.bytes;
            }
        }
        self.order.push_back(id.clone());
        self.bytes += pixels.len();
        self.tiles.insert(
            id,
            Tile {
                bytes: pixels.len(),
                pixels: Pixels::from_rgba(w, h, pixels),
                tint,
            },
        );
    }

    pub fn tint(&self, url: Option<&str>) -> Color {
        let default = Color::srgb(0x27272b);
        let Some(url) = url else {
            return default;
        };
        self.get(url, 512).map_or(default, |tile| tile.tint)
    }

    fn get(&self, url: &str, size: u32) -> Option<&Tile> {
        let key = (url.to_string(), size);
        self.tiles
            .get(&key)
            .or_else(|| self.tiles.get(&(key.0, 512)))
    }
}

impl State {
    pub fn request_art(&mut self, url: String, size: u32) {
        let art = &mut self.artwork;
        if art.get(&url, size).is_some() {
            return;
        }
        let target = (url, size);
        if art.pending.values().any(|a| a == &target) || art.waiting.contains(&target) {
            return;
        }
        if art.waiting.len() >= MAX_ENTRIES {
            art.waiting.pop_front();
        }
        art.waiting.push_back(target);
        self.fetch_next();
    }

    pub fn fetch_next(&mut self) {
        while self.artwork.pending.len() < CONCURRENCY {
            let Some((url, size)) = self.artwork.waiting.pop_front() else {
                break;
            };
            self.artwork.next += 1;
            let key = self.artwork.next;
            self.artwork.pending.insert(key, (url.clone(), size));
            self.command(Command::Artwork { key, url, size });
        }
    }

    pub fn image(&self, url: Option<&str>, w: f32, h: f32, radius: f32) -> El {
        let base = el().size(w, h).radius(radius).clip_rounded(radius);
        let placeholder = || Color::srgb(0x313134);
        let Some(url) = url else {
            return base.fill(placeholder());
        };
        let size = if w.max(h) > 300. {
            1024
        } else if w.max(h) > 64. {
            512
        } else {
            112
        };
        if let Some(tile) = self.artwork.get(url, size) {
            return base.pixels_fit(&tile.pixels, SurfaceFit::Fill);
        }
        let epoch = self.account;
        let url = url.to_owned();
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut hash = DefaultHasher::new();
        url.hash(&mut hash);
        let tile = format!("cover-{epoch}-{size}-{}", hash.finish());
        // Buttons add their own key to the outer container. Give the
        // request its own identity so refreshed artwork on the same row
        // still receives a new visibility notification.
        base.fill(placeholder())
            .child(el().key(tile).absolute(0., 0.).size(w, h).on_visible(
                move |s: &mut State, visible, tx: &mut Tx| {
                    // The host publishes finished artwork in a separate update.
                    tx.live_only();
                    if visible && s.account == epoch {
                        s.request_art(url.clone(), size);
                    }
                },
            ))
    }
}
