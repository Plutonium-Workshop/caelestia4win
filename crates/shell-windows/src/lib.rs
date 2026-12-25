//! Windows API integrations for Caelestia for Windows: applications, monitors,
//! windows, virtual desktops, DWM thumbnails, clipboard, Explorer coexistence,
//! global hotkeys, session actions and screen capture.

pub mod apps;
pub mod clipboard;
pub mod desktop;
pub mod display;
pub mod hotkeys;
pub mod shell;
pub mod system;
pub mod tiling;
pub mod util;
pub mod window;

pub use display::{init_dpi_awareness, monitors, primary_monitor};
pub use window::{create_popup, register_class, PopupOptions};
