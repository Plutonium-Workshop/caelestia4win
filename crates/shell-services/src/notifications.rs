//! Optional Windows notification mirroring via WinRT `UserNotificationListener`.
//! Unpackaged desktop apps are often denied access by Windows; the worker then
//! reports the denial once and the shell continues with its own event
//! notifications without pretending system notifications are available.

use std::sync::mpsc::Sender;
use std::time::Duration;
use windows::UI::Notifications::Management::{UserNotificationListener, UserNotificationListenerAccessStatus};
use windows::UI::Notifications::NotificationKinds;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SystemToast {
    pub win_id: u32,
    pub app: String,
    pub title: String,
    pub body: String,
    pub created_ms: u64,
}

#[derive(Clone, Debug)]
pub enum NotificationEvent {
    Access(Result<(), String>),
    Toasts(Vec<SystemToast>),
}

fn filetime_to_unix_ms(ticks: i64) -> u64 {
    let ms = ticks / 10_000 - 11_644_473_600_000;
    if ms > 0 {
        ms as u64
    } else {
        0
    }
}

fn read_toasts(listener: &UserNotificationListener) -> Result<Vec<SystemToast>, String> {
    let list = listener
        .GetNotificationsAsync(NotificationKinds::Toast)
        .map_err(|e| e.to_string())?
        .get()
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for un in list {
        let win_id = un.Id().unwrap_or(0);
        if win_id == 0 {
            continue;
        }
        let created_ms = un.CreationTime().map(|d| filetime_to_unix_ms(d.UniversalTime)).unwrap_or(0);
        let app = un
            .AppInfo()
            .ok()
            .and_then(|a| a.DisplayInfo().ok())
            .and_then(|d| d.DisplayName().ok())
            .map(|s| s.to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Notification".into());
        let mut texts: Vec<String> = Vec::new();
        if let Ok(notif) = un.Notification() {
            if let Ok(visual) = notif.Visual() {
                if let Ok(bindings) = visual.Bindings() {
                    for b in bindings {
                        if let Ok(elements) = b.GetTextElements() {
                            for t in elements {
                                if let Ok(text) = t.Text() {
                                    let s = text.to_string();
                                    if !s.trim().is_empty() {
                                        texts.push(s);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        if texts.is_empty() {
            continue;
        }
        let title = texts.remove(0);
        let body = texts.join("\n");
        out.push(SystemToast { win_id, app, title, body, created_ms });
    }
    // Newest first for stable merge order.
    out.sort_by(|a, b| b.created_ms.cmp(&a.created_ms));
    Ok(out)
}

/// Starts the notification mirroring worker. Sends `Access(Err(..))` and exits
/// when Windows denies access (typical for unpackaged Win32 apps).
pub fn spawn_notification_worker(tx: Sender<NotificationEvent>) {
    std::thread::Builder::new()
        .name("caelestia-notifs".into())
        .spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                let _ = RoInitialize(RO_INIT_MULTITHREADED);
            }
            let listener = match UserNotificationListener::Current() {
                Ok(l) => l,
                Err(e) => {
                    let _ = tx.send(NotificationEvent::Access(Err(format!("Windows notification listener unavailable: {e}"))));
                    return;
                }
            };
            let access = match listener.RequestAccessAsync().and_then(|a| a.get()) {
                Ok(a) => a,
                Err(e) => {
                    let _ = tx.send(NotificationEvent::Access(Err(format!("Notification access request failed: {e}"))));
                    return;
                }
            };
            if access != UserNotificationListenerAccessStatus::Allowed {
                let _ = tx.send(NotificationEvent::Access(Err(
                    "Windows did not grant notification-listener access to this unpackaged app. Showing Caelestia notifications only."
                        .into(),
                )));
                return;
            }
            let _ = tx.send(NotificationEvent::Access(Ok(())));
            let mut last_sig: Vec<(u32, String, String)> = Vec::new();
            loop {
                match read_toasts(&listener) {
                    Ok(toasts) => {
                        let sig: Vec<(u32, String, String)> =
                            toasts.iter().map(|t| (t.win_id, t.title.clone(), t.body.clone())).collect();
                        // Only publish when something new arrived; removals are handled as history.
                        if sig.iter().any(|s| !last_sig.contains(s)) || last_sig.is_empty() {
                            last_sig = sig.clone();
                            let _ = tx.send(NotificationEvent::Toasts(toasts));
                        }
                    }
                    Err(_) => {}
                }
                std::thread::sleep(Duration::from_millis(1800));
            }
        })
        .ok();
}
