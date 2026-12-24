//! Weather through WinHTTP (no extra TLS stack). With a configured location it
//! uses Open-Meteo geocoding + forecast; with no location it falls back to
//! wttr.in's auto-location report. Both are free services without API keys.

use shell_core::models::WeatherInfo;
use shell_core::now_ms;
use std::ffi::c_void;
use std::sync::mpsc::{Receiver, Sender};
use windows::core::PCWSTR;
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
    INTERNET_DEFAULT_HTTPS_PORT, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Formats a WinHTTP error without calling `Error::message()`. windows-core
/// 0.52 can panic in debug builds while formatting HRESULTs that have no
/// system message table entry (common for WinHTTP/WinINet errors).
fn werr(context: &str, e: windows::core::Error) -> String {
    let code = e.code().0 as u32;
    let hint = match code {
        0x80072EE7 | 0x80072EFD | 0x80072EE4 => " (server unreachable; check the internet connection)",
        0x80072EF3 | 0x80072F0D | 0x80072F8F => " (TLS handshake failed)",
        0x80072EE2 => " (request timed out)",
        _ => "",
    };
    format!("{context}: WinHTTP error 0x{code:08X}{hint}")
}

fn host_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// Performs an HTTPS GET using WinHTTP and returns the response body.
pub fn http_get(host: &str, path: &str, headers: Option<&str>) -> Result<String, String> {
    unsafe {
        let agent = wide("Caelestia4Win/0.1 (Windows desktop shell)");
        let session = WinHttpOpen(
            PCWSTR(agent.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if session.is_null() {
            return Err("WinHttpOpen failed".into());
        }
        let _ = WinHttpSetTimeouts(session, 5000, 5000, 5000, 10000);
        let host_w = host_wide(host);
        let connect = WinHttpConnect(session, PCWSTR(host_w.as_ptr()), INTERNET_DEFAULT_HTTPS_PORT, 0);
        if connect.is_null() {
            let _ = WinHttpCloseHandle(session);
            return Err("WinHttpConnect failed".into());
        }
        let verb = wide("GET");
        let path_w = wide(path);
        let request = WinHttpOpenRequest(
            connect,
            PCWSTR(verb.as_ptr()),
            PCWSTR(path_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if request.is_null() {
            let _ = WinHttpCloseHandle(connect);
            let _ = WinHttpCloseHandle(session);
            return Err("WinHttpOpenRequest failed".into());
        }
        let headers_w: Option<Vec<u16>> = headers.map(|h| h.encode_utf16().collect());
        let send = WinHttpSendRequest(request, headers_w.as_deref(), None, 0, 0, 0);
        let result: Result<String, String> = (|| {
            send.map_err(|e| werr("WinHttpSendRequest", e))?;
            WinHttpReceiveResponse(request, std::ptr::null_mut()).map_err(|e| werr("WinHttpReceiveResponse", e))?;
            let mut status: u32 = 0;
            let mut len = std::mem::size_of::<u32>() as u32;
            let _ = WinHttpQueryHeaders(
                request,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                Some(&mut status as *mut u32 as *mut c_void),
                &mut len,
                std::ptr::null_mut(),
            );
            if status != 0 && !(200..300).contains(&status) {
                return Err(format!("HTTP {status}"));
            }
            let mut out: Vec<u8> = Vec::new();
            let mut buf = [0u8; 8192];
            loop {
                let mut read = 0u32;
                match WinHttpReadData(request, buf.as_mut_ptr() as *mut c_void, buf.len() as u32, &mut read) {
                    Ok(()) => {
                        if read == 0 {
                            break;
                        }
                        out.extend_from_slice(&buf[..read as usize]);
                        if out.len() > 2 * 1024 * 1024 {
                            return Err("response too large".into());
                        }
                    }
                    Err(e) => return Err(werr("WinHttpReadData", e)),
                }
            }
            String::from_utf8(out).map_err(|e| e.to_string())
        })();
        let _ = WinHttpCloseHandle(request);
        let _ = WinHttpCloseHandle(connect);
        let _ = WinHttpCloseHandle(session);
        result
    }
}

fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn f(v: &serde_json::Value) -> f64 {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok())).unwrap_or(0.0)
}

fn fetch_wttr() -> Result<WeatherInfo, String> {
    let body = http_get("wttr.in", "/?format=j1", Some("Accept: application/json\r\nUser-Agent: curl/8.0\r\n"))?;
    let v: serde_json::Value = serde_json::from_str(&body).map_err(|e| format!("weather JSON: {e}"))?;
    let cur = v.get("current_condition").and_then(|c| c.get(0)).ok_or("weather: no current conditions")?;
    let area = v
        .get("nearest_area")
        .and_then(|a| a.get(0))
        .and_then(|a| a.get("areaName"))
        .and_then(|n| n.get(0))
        .and_then(|n| n.get("value"))
        .and_then(|s| s.as_str())
        .unwrap_or("Current location");
    let desc = cur
        .get("weatherDesc")
        .and_then(|d| d.get(0))
        .and_then(|d| d.get("value"))
        .and_then(|s| s.as_str())
        .unwrap_or("Current conditions");
    let day = v.get("weather").and_then(|w| w.get(0));
    let high = day.map(|d| f(&d["maxtempC"])).unwrap_or_else(|| f(&cur["temp_C"]));
    let low = day.map(|d| f(&d["mintempC"])).unwrap_or_else(|| f(&cur["temp_C"]));
    // Map WWO condition codes to the WMO buckets used for icons.
    let wwo = cur.get("weatherCode").and_then(|c| c.as_str()).and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
    let code = match wwo {
        113 => 0,
        116 => 2,
        119 | 122 => 3,
        143 | 248 | 260 => 45,
        200..=232 => 95,
        300..=321 | 500..=531 | 353..=359 => 61,
        326..=338 | 368..=377 | 179..=185 | 362..=365 => 71,
        _ => 3,
    };
    Ok(WeatherInfo {
        location: area.to_string(),
        temperature_c: f(&cur["temp_C"]) as f32,
        feels_like_c: f(&cur["FeelsLikeC"]) as f32,
        humidity: f(&cur["humidity"]).clamp(0.0, 100.0) as u8,
        description: desc.to_string(),
        code,
        high_c: high as f32,
        low_c: low as f32,
        updated_ms: now_ms(),
    })
}

fn fetch_open_meteo(location: &str) -> Result<WeatherInfo, String> {
    let q = url_encode(location);
    let geo_body = http_get(
        "geocoding-api.open-meteo.com",
        &format!("/v1/search?name={q}&count=1&language=en&format=json"),
        None,
    )?;
    let geo: serde_json::Value = serde_json::from_str(&geo_body).map_err(|e| format!("geocoding JSON: {e}"))?;
    let first = geo.get("results").and_then(|r| r.get(0)).ok_or_else(|| format!("Location '{location}' was not found"))?;
    let lat = first.get("latitude").and_then(|v| v.as_f64()).ok_or("geocoding: no latitude")?;
    let lon = first.get("longitude").and_then(|v| v.as_f64()).ok_or("geocoding: no longitude")?;
    let name = first.get("name").and_then(|v| v.as_str()).unwrap_or(location);
    let country = first.get("country_code").and_then(|v| v.as_str()).unwrap_or("");
    let display = if country.is_empty() { name.to_string() } else { format!("{name}, {country}") };
    let body = http_get(
        "api.open-meteo.com",
        &format!(
            "/v1/forecast?latitude={lat:.4}&longitude={lon:.4}&current=temperature_2m,relative_humidity_2m,apparent_temperature,weather_code&daily=temperature_2m_max,temperature_2m_min&forecast_days=1&timezone=auto"
        ),
        None,
    )?;
    let v: serde_json::Value = serde_json::from_str(&body).map_err(|e| format!("forecast JSON: {e}"))?;
    let cur = v.get("current").ok_or("forecast: no current block")?;
    let code = cur.get("weather_code").and_then(|c| c.as_u64()).unwrap_or(3) as u32;
    let daily = v.get("daily");
    let high = daily.and_then(|d| d.get("temperature_2m_max")).and_then(|a| a.get(0)).and_then(|v| v.as_f64()).unwrap_or(0.0);
    let low = daily.and_then(|d| d.get("temperature_2m_min")).and_then(|a| a.get(0)).and_then(|v| v.as_f64()).unwrap_or(0.0);
    Ok(WeatherInfo {
        location: display,
        temperature_c: cur.get("temperature_2m").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
        feels_like_c: cur.get("apparent_temperature").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
        humidity: cur.get("relative_humidity_2m").and_then(|v| v.as_u64()).unwrap_or(0) as u8,
        description: shell_core::format::weather_description(code).to_string(),
        code,
        high_c: high as f32,
        low_c: low as f32,
        updated_ms: now_ms(),
    })
}

pub fn fetch_weather(location: &str, _fahrenheit: bool) -> Result<WeatherInfo, String> {
    let loc = location.trim();
    if loc.is_empty() {
        fetch_wttr().or_else(|_| fetch_open_meteo("London"))
    } else {
        fetch_open_meteo(loc)
    }
}

#[derive(Clone, Debug)]
pub struct WeatherRequest {
    pub location: String,
    pub fahrenheit: bool,
}

/// Spawns a weather worker. Requests are coalesced: only the latest queued
/// location is fetched, so rapid Nexus edits do not cause request storms.
pub fn spawn_weather_worker(tx: Sender<Result<WeatherInfo, String>>) -> Sender<WeatherRequest> {
    let (req_tx, req_rx) = std::sync::mpsc::channel::<WeatherRequest>();
    std::thread::Builder::new()
        .name("caelestia-weather".into())
        .spawn(move || worker(tx, req_rx))
        .ok();
    req_tx
}

fn worker(tx: Sender<Result<WeatherInfo, String>>, rx: Receiver<WeatherRequest>) {
    while let Ok(mut req) = rx.recv() {
        // Coalesce: skip stale queued requests.
        while let Ok(newer) = rx.try_recv() {
            req = newer;
        }
        let result = fetch_weather(&req.location, req.fahrenheit);
        if tx.send(result).is_err() {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn url_encoding_is_safe() {
        assert_eq!(url_encode("New York"), "New+York");
        assert_eq!(url_encode("Zürich"), "Z%C3%BCrich");
    }
}
