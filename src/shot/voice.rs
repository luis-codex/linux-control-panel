//! La voz en las capturas: lo que enseñan el panel y la barra mientras Hex dicta y graba una
//! reunión. Hex es aquí de mentira, como todo en ellas.

use std::sync::Arc;

use anyhow::Result;
use gpui::{AnyWindowHandle, Entity, HeadlessAppContext};
use image::RgbaImage;
use linux_control_panel::domain::layout::{Control, Layout, Rect};
use linux_control_panel::domain::memory::{MemoryVoice, demo};
use linux_control_panel::domain::voice::{Dictation, EVERY, Meeting, Voice};
use linux_control_panel::ui::shell::Shell;

use super::{MARGIN, snap};

/// Ancho del recorte, en px lógicos: el panel de control y, en la barra, los dos indicadores.
pub const CROP: f32 = 600.0;
/// Recién paradas, las dos pasan a texto lo que oyeron: es lo más largo que dicen sus controles.
const WRITING_UP: Voice = Voice::Running {
    dictation: Dictation::Transcribing,
    meeting: Meeting::Transcribing,
};

/// El Hex de las capturas.
pub fn hex() -> Arc<MemoryVoice> {
    Arc::new(MemoryVoice::new(demo::voice()))
}

/// Lo que se recorta de cada captura: la columna del panel y la barra que tiene encima.
pub fn area(layout: &Layout) -> Rect {
    Rect {
        x: layout.panel.right() + MARGIN - CROP,
        y: 0.0,
        width: CROP,
        height: layout.panel.bottom() + MARGIN,
    }
}

/// Dos capturas, y lo deja todo como estaba. La primera, con el dictado y la reunión en marcha
/// y la pantalla grabándose a la vez, para ver juntos los dos indicadores de la barra: el del
/// dictado y el de la pantalla, que la reunión no lleva. La segunda, con las dos pasando a texto.
pub fn frames(
    cx: &mut HeadlessAppContext,
    shell: &Entity<Shell>,
    hex: &MemoryVoice,
    window: AnyWindowHandle,
    size: (u32, u32),
) -> Result<[RgbaImage; 2]> {
    for control in [Control::Dictation, Control::Meeting] {
        cx.update(|cx| shell.update(cx, |shell, cx| shell.flip(control, cx)));
        // Hex atiende una cosa cada vez: hasta que contesta no se le pide la siguiente.
        cx.run_until_parked();
    }
    cx.update(|cx| shell.update(cx, |shell, cx| shell.record(false, cx)));
    let running = snap(cx, window, size)?;
    cx.update(|cx| shell.update(cx, |shell, cx| shell.stop_recording(cx)));
    // De lo que Hex cambia por su cuenta la barra se entera a la siguiente pregunta.
    hex.set(WRITING_UP);
    cx.advance_clock(EVERY);
    let writing_up = snap(cx, window, size)?;
    hex.set(demo::voice());
    cx.advance_clock(EVERY);
    cx.run_until_parked();
    Ok([running, writing_up])
}
