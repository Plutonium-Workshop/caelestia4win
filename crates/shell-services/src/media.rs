//! Global media controls via the WinRT
//! `GlobalSystemMediaTransportControlsSessionManager` API. One worker thread
//! owns the manager; the UI sends commands and receives snapshots over channels.

use shell_core::models::MediaInfo;
use shell_core::ImageData;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::Duration;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession, GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Storage::Streams::{DataReader, IRandomAccessStreamReference};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

#[derive(Clone, Debug)]
pub enum MediaCommand {
    Toggle,
    Next,
    Previous,
    Seek(u64),
    Refresh,
}

fn ticks_to_ms(t: i64) -> u64 {
    (t / 10_000).max(0) as u64
}

fn read_thumbnail(thumb: &IRandomAccessStreamReference) -> Option<ImageData> {
    let stream = thumb.OpenReadAsync().ok()?.get().ok()?;
    let size = stream.Size().ok()? as usize;
    if size == 0 || size > 8 * 1024 * 1024 {
        return None;
    }
    let _ = stream.Seek(0);
    let reader = DataReader::CreateDataReader(&stream).ok()?;
    reader.LoadAsync(size as u32).ok()?.get().ok()?;
    let mut buf = vec![0u8; size];
    reader.ReadBytes(&mut buf).ok()?;
    ImageData::decode(&buf, Some(512)).ok()
}

fn snapshot(session: &GlobalSystemMediaTransportControlsSession, prev_art: &mut Option<(String, Option<ImageData>)>) -> MediaInfo {
    let mut info = MediaInfo { source_app: "Media".into(), ..Default::default() };
    let Ok(props) = session.TryGetMediaPropertiesAsync().and_then(|a| a.get()) else {
        return info;
    };
    info.title = props.Title().map(|s| s.to_string()).unwrap_or_default();
    info.artist = props.Artist().map(|s| s.to_string()).unwrap_or_default();
    info.album = props.AlbumTitle().map(|s| s.to_string()).unwrap_or_default();
    if info.artist.is_empty() {
        info.artist = props.Subtitle().map(|s| s.to_string()).unwrap_or_default();
    }
    info.source_app = session
        .SourceAppUserModelId()
        .map(|s| app_alias(&s.to_string()))
        .unwrap_or_else(|_| "Media".into());
    if let Ok(pb) = session.GetPlaybackInfo() {
        if let Ok(status) = pb.PlaybackStatus() {
            info.playing = status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
            info.can_play = true;
        }
        // ControlsChanged / IsEnabled properties if present.
        if let Ok(enabled) = pb.Controls() {
            // Leave capability flags at their optimistic defaults; failed calls are harmless.
            let _ = enabled;
        }
    }
    if let Ok(tl) = session.GetTimelineProperties() {
        let start = tl.StartTime().map(|t| t.Duration).unwrap_or(0);
        let end = tl.EndTime().map(|t| t.Duration).unwrap_or(0);
        let pos = tl.Position().map(|t| t.Duration).unwrap_or(0);
        info.duration_ms = ticks_to_ms((end - start).max(0));
        info.position_ms = ticks_to_ms((pos - start).max(0)).min(info.duration_ms.max(u64::MAX / 2));
        info.can_next = info.can_play;
        info.can_prev = info.can_play;
    }
    info.art_key = format!("{}|{}|{}", info.title, info.artist, info.album);
    let key = info.art_key.clone();
    let need_fetch = match prev_art {
        Some((k, _)) => k != &key,
        None => true,
    };
    if need_fetch {
        let art = props.Thumbnail().ok().and_then(|t| read_thumbnail(&t));
        *prev_art = Some((key, art));
    }
    if let Some((_, art)) = prev_art.as_ref() {
        info.art = art.clone();
    }
    info
}

fn app_alias(aumid: &str) -> String {
    let low = aumid.to_lowercase();
    if low.contains("spotify") {
        "Spotify".into()
    } else if low.contains("zune") || low.contains("media player") {
        "Media Player".into()
    } else if low.contains("chrome") {
        "Chrome".into()
    } else if low.contains("msedge") {
        "Edge".into()
    } else if low.contains("firefox") {
        "Firefox".into()
    } else if low.contains("music") {
        "Music".into()
    } else {
        aumid.split('!').next().unwrap_or("Media").to_string()
    }
}

/// Spawns the media worker and returns the command sender.
pub fn spawn_media_worker(tx: Sender<MediaInfo>) -> Sender<MediaCommand> {
    let (cmd_tx, cmd_rx) = std::sync::mpsc::channel::<MediaCommand>();
    std::thread::Builder::new()
        .name("caelestia-media".into())
        .spawn(move || media_thread(tx, cmd_rx))
        .ok();
    cmd_tx
}

fn media_thread(tx: Sender<MediaInfo>, cmd_rx: Receiver<MediaCommand>) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
    let mut manager: Option<GlobalSystemMediaTransportControlsSessionManager> = None;
    let mut art_cache: Option<(String, Option<ImageData>)> = None;
    let mut last_sent: Option<MediaInfo> = None;
    let mut session_id = String::new();

    loop {
        // Lazily (re)acquire the session manager. Failures are retried at a low rate.
        if manager.is_none() {
            match GlobalSystemMediaTransportControlsSessionManager::RequestAsync().and_then(|a| a.get()) {
                Ok(m) => manager = Some(m),
                Err(_) => {
                    let _ = tx.send(MediaInfo::default());
                    std::thread::sleep(Duration::from_secs(3));
                    continue;
                }
            }
        }
        let mut info = match manager.as_ref().map(|m| m.GetCurrentSession()) {
            Some(Ok(session)) => {
                let id = session.SourceAppUserModelId().map(|s| s.to_string()).unwrap_or_default();
                if id != session_id {
                    session_id = id;
                    art_cache = None;
                }
                let s = snapshot(&session, &mut art_cache);
                // Drain pending commands before publishing the next snapshot.
                while let Ok(cmd) = cmd_rx.try_recv() {
                    match cmd {
                        MediaCommand::Toggle => {
                            if s.playing {
                                let _ = session.TryPauseAsync().and_then(|a| a.get());
                            } else {
                                let _ = session.TryPlayAsync().and_then(|a| a.get());
                            }
                        }
                        MediaCommand::Next => {
                            let _ = session.TrySkipNextAsync().and_then(|a| a.get());
                        }
                        MediaCommand::Previous => {
                            let _ = session.TrySkipPreviousAsync().and_then(|a| a.get());
                        }
                        MediaCommand::Seek(ms) => {
                            let ticks = (ms.min(i64::MAX as u64 / 20_000) as i64) * 10_000;
                            let _ = session.TryChangePlaybackPositionAsync(ticks).and_then(|a| a.get());
                        }
                        MediaCommand::Refresh => {}
                    }
                }
                s
            }
            _ => {
                session_id.clear();
                art_cache = None;
                MediaInfo::default()
            }
        };
        // If we just toggled, refresh once more so the UI reflects the new state quickly.
        if let Some(m) = manager.as_ref() {
            if let Ok(session) = m.GetCurrentSession() {
                if let Ok(tl) = session.GetTimelineProperties() {
                    let _ = tl;
                }
            }
        }
        let changed = match &last_sent {
            Some(prev) => {
                prev.title != info.title
                    || prev.artist != info.artist
                    || prev.album != info.album
                    || prev.playing != info.playing
                    || prev.position_ms.abs_diff(info.position_ms) > 900
                    || prev.duration_ms != info.duration_ms
                    || prev.art_key != info.art_key
            }
            None => true,
        };
        if changed {
            info.art = info.art.take();
            let _ = tx.send(info.clone());
            last_sent = Some(info);
        }
        match cmd_rx.recv_timeout(Duration::from_millis(500)) {
            Ok(cmd) => {
                // Put the command back logically by handling it inline through a zero-timeout channel is
                // awkward; instead handle here with a direct call.
                if let Some(m) = manager.as_ref() {
                    if let Ok(session) = m.GetCurrentSession() {
                        match cmd {
                            MediaCommand::Toggle => {
                                if last_sent.as_ref().map(|i| i.playing).unwrap_or(false) {
                                    let _ = session.TryPauseAsync().and_then(|a| a.get());
                                } else {
                                    let _ = session.TryPlayAsync().and_then(|a| a.get());
                                }
                            }
                            MediaCommand::Next => {
                                let _ = session.TrySkipNextAsync().and_then(|a| a.get());
                            }
                            MediaCommand::Previous => {
                                let _ = session.TrySkipPreviousAsync().and_then(|a| a.get());
                            }
                            MediaCommand::Seek(ms) => {
                                let ticks = (ms.min(i64::MAX as u64 / 20_000) as i64) * 10_000;
                                let _ = session.TryChangePlaybackPositionAsync(ticks).and_then(|a| a.get());
                            }
                            MediaCommand::Refresh => {}
                        }
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
}
