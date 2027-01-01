//! Adaptadores de entrada: lo que se ve y se toca, hecho con GPUI.

pub mod control_center;
pub mod demo;
pub mod desktop;
pub mod hud;
pub mod menu_bar;
pub mod monitor;
pub mod notifications;
pub mod panels;
pub mod shared;
pub mod shell;
pub mod spaces;
pub mod spotlight;
pub mod system_menu;
#[cfg(test)]
mod tests;

/// La letra de la interfaz, y su corte óptico para texto grande.
pub const FONT: &str = "Inter";
pub const FONT_DISPLAY: &str = "Inter Display";
