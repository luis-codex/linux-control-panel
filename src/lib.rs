//! Barra de menús, centro de control y buscador para Linux, al estilo de macOS Tahoe.
//!
//! Tres capas: `domain` no importa GPUI ni hace I/O; `infra` habla con el sistema e implementa
//! los puertos de `domain`; `ui` pinta con GPUI y solo conoce `domain`. El binario los une.

pub mod domain;
pub mod infra;
pub mod ui;
