//! Default audio endpoint control through the Core Audio COM API.

use shell_core::models::AudioInfo;
use windows::core::{PCWSTR, PWSTR, Result as WinResult};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL, STGM_READ};

/// Keeps the default render endpoint open for fast volume updates. All calls
/// must happen on the COM-initialized UI thread.
pub struct AudioController {
    endpoint: Option<IAudioEndpointVolume>,
    device_name: String,
}

impl AudioController {
    pub fn new() -> Self {
        let mut c = Self { endpoint: None, device_name: "No output device".into() };
        c.refresh_endpoint();
        c
    }

    fn refresh_endpoint(&mut self) {
        self.endpoint = None;
        self.device_name = "No output device".into();
        let result: WinResult<()> = (|| {
            unsafe {
                let enumerator: IMMDeviceEnumerator =
                    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
                let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?;
                if let Ok(store) = device.OpenPropertyStore(STGM_READ) {
                    if let Ok(value) = store.GetValue(&PKEY_Device_FriendlyName) {
                        let s = match PropVariantToStringAlloc(&value) {
                            Ok(pw) if !pw.is_null() => {
                                let text = pw.to_string().unwrap_or_default();
                                let _ = windows::Win32::Foundation::LocalFree(windows::Win32::Foundation::HLOCAL(pw.0 as *mut core::ffi::c_void));
                                text
                            }
                            _ => String::new(),
                        };
                        let _ = (PCWSTR::null(), PWSTR::null());
                        if !s.is_empty() {
                            self.device_name = s;
                        }
                    }
                }
                let endpoint: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
                self.endpoint = Some(endpoint);
            }
            Ok(())
        })();
        if result.is_err() && self.device_name == "No output device" {
            // Keep the friendly fallback; some systems have no active render endpoint.
        }
    }

    pub fn info(&self) -> AudioInfo {
        match &self.endpoint {
            Some(ep) => unsafe {
                let volume = ep.GetMasterVolumeLevelScalar().unwrap_or(0.0);
                let muted = ep.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                AudioInfo { volume: volume.clamp(0.0, 1.0), muted, device_name: self.device_name.clone() }
            },
            None => AudioInfo { volume: 0.0, muted: false, device_name: self.device_name.clone() },
        }
    }

    /// Re-queries the endpoint, then returns its state. Useful after a device change.
    pub fn refresh(&mut self) -> AudioInfo {
        let before = self.device_name.clone();
        let _ = before;
        if self.endpoint.is_none() {
            self.refresh_endpoint();
        }
        self.info()
    }

    pub fn set_volume(&mut self, volume: f32) -> AudioInfo {
        let v = volume.clamp(0.0, 1.0);
        if let Some(ep) = &self.endpoint {
            unsafe {
                let _ = ep.SetMasterVolumeLevelScalar(v, std::ptr::null());
            }
        }
        self.info()
    }

    pub fn set_muted(&mut self, muted: bool) -> AudioInfo {
        if let Some(ep) = &self.endpoint {
            unsafe {
                let _ = ep.SetMute(muted, std::ptr::null());
            }
        }
        self.info()
    }

    pub fn toggle_mute(&mut self) -> AudioInfo {
        let m = !self.info().muted;
        self.set_muted(m)
    }

    /// Changes the volume by `delta` (e.g. 0.05) and unmutes if needed.
    pub fn step_volume(&mut self, delta: f32) -> AudioInfo {
        let info = self.info();
        let v = (info.volume + delta).clamp(0.0, 1.0);
        if info.muted && delta > 0.0 {
            self.set_muted(false);
        }
        self.set_volume(v)
    }
}
