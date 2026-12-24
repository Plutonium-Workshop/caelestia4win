//! Windows system services used by Caelestia for Windows.
//! Everything here reads or controls real OS state through documented APIs.

pub mod audio;
pub mod media;
pub mod metrics;
pub mod network;
pub mod notifications;
pub mod power;
pub mod weather;

pub use audio::AudioController;
pub use media::{spawn_media_worker, MediaCommand};
pub use metrics::MetricsCollector;
pub use notifications::NotificationEvent;
pub use weather::{spawn_weather_worker, WeatherRequest};
