//! Adaptadores de salida: hablan con el sistema e implementan los puertos de `domain`.
//!
//! Por ahora usan las herramientas de línea de órdenes que ya trae el escritorio (`wpctl`,
//! `nmcli`, `bluetoothctl`, `busctl`, `pactl`, `playerctl`, `gsettings`, `grim`,
//! `gpu-screen-recorder`, `hex`). Cada una va detrás de su puerto.

pub mod audio;
pub mod bluetooth;
pub mod clock;
pub mod color_scheme;
pub mod desktop;
pub mod devices;
pub mod hex;
pub mod launcher;
pub mod media;
pub mod motion;
pub mod networks;
pub mod notifications;
pub mod power;
pub mod previews;
pub mod recorder;
pub mod screen;
pub mod settings;
pub mod shared;
pub mod sound;
pub mod system;
pub mod vitals;
pub mod wifi;
pub mod workspaces;
