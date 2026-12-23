//! In-process interface to the signed macOS host. No socket, disk interchange
//! or authentication material. All buffers are borrowed for one call only.
use crate::{
    core,
    model::{Command, Message},
    shell,
    state::{Dispatch, State},
    ui,
};
use rune::{AppSpec, Color, LiveRegion, QuitCleanup};
use std::{slice, sync::Mutex, time::Duration};

const MAX_MESSAGE: usize = 64 * 1024 * 1024;
static CLEANUP: Mutex<Option<QuitCleanup>> = Mutex::new(None);

/// Runs on the host's main thread. The host keeps `dispatch` callable until exit.
#[unsafe(no_mangle)]
pub extern "C" fn spotty_run(dispatch: Dispatch) -> i32 {
    let spec = AppSpec::without_init("Spotty", (1220., 780.), ui::view);
    let app = shell::app(spec)
        .with_state(State::new(Some(dispatch)))
        .args([])
        .keep_running()
        .release_gpu_when_closed()
        .on_ready(|_| {
            if let Some(app) = shell::APP.get() {
                app.update(|s, _| {
                    if !s.prepared {
                        s.prepared = true;
                        s.command(Command::Restore);
                    }
                });
            }
        })
        // Keep Spotty's ten-second outer deadline for the bounded engine drains.
        .on_quit_cleanup(Duration::from_secs(10), |s, cleanup, _| {
            if let Ok(mut slot) = CLEANUP.lock() {
                *slot = Some(cleanup);
            }
            s.command(Command::Shutdown);
        });
    if shell::APP.set(app.handle()).is_err() {
        return 1;
    }
    app.run();
    0
}

/// # Safety
/// `ptr` must reference `len` immutable, readable bytes until this call returns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn spotty_publish(ptr: *const u8, len: usize) -> bool {
    let Some(app) = shell::APP.get() else {
        return false;
    };
    if ptr.is_null() || len == 0 || len > MAX_MESSAGE {
        return false;
    }
    // SAFETY: host vends a Swift Data.withUnsafeBytes view for this call.
    let bytes = unsafe { slice::from_raw_parts(ptr, len) };
    let Ok(packet) = serde_json::from_slice::<Message>(bytes) else {
        return false;
    };
    app.update_if(move |s, tx| {
        if matches!(&packet.event, crate::model::Event::Clock(_)) {
            s.clock = tx.clock();
            let duration = s.timeline.sample.duration;
            s.receive(packet);
            let update_description = s.refresh_progress() && tx.assistive_technology();
            return update_description || duration != s.timeline.sample.duration;
        }
        let old = s.player.notice_id.clone();
        s.receive(packet);
        if s.player.notice_id != old
            && let Some(text) = &s.player.notice
        {
            tx.announce(text, LiveRegion::Assertive);
        }
        true
    });
    true
}

/// # Safety
/// `pixels` must be null on failure or point to `len` immutable RGBA bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn spotty_artwork(
    account: u64,
    key: u64,
    width: u32,
    height: u32,
    tint: u32,
    pixels: *const u8,
    len: usize,
) {
    let Some(app) = shell::APP.get() else { return };
    let data = if !pixels.is_null()
        && width > 0
        && height > 0
        && width <= 1024
        && height <= 1024
        && len == (width * height * 4) as usize
    {
        // SAFETY: the host lends a packed raster. Copy before queueing work.
        let mut raster = unsafe { slice::from_raw_parts(pixels, len) }.to_vec();
        super::artwork::straight_alpha(&mut raster);
        Some(raster)
    } else {
        None
    };
    app.update(move |s, _| {
        if s.account != account {
            return;
        }
        let Some((url, size)) = s.artwork.pending.remove(&key) else {
            return;
        };
        if let Some(pixels) = data {
            s.artwork.insert(
                url,
                size,
                width,
                height,
                pixels,
                Color::srgb(core::surface(tint)),
            );
        }
        s.fetch_next();
    });
}

/// May be called by asynchronous termination work after the window has closed.
#[unsafe(no_mangle)]
pub extern "C" fn spotty_did_shutdown() {
    if let Ok(mut slot) = CLEANUP.lock()
        && let Some(cleanup) = slot.take()
    {
        cleanup.finish();
    }
}
