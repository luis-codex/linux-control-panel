//! Lo que se lee contra el escritorio tal cual, sin cristal debajo: la barra sin fondo y los
//! textos que van sueltos. Su tinta sigue a lo que hay detrás y no al modo, y solo donde no se
//! leería llevan un velo.

use super::{Bar, Loose, piece, render_image};
use crate::domain::glass::{self, Backdrop, Coverage, Piece};
use crate::domain::layout::{Layout, Rect};
use crate::domain::theme::{
    self, Appearance, BarStyle, Blur, Color, Haze, Legend, ThemeKind, Tokens, Veil,
};

/// Filas, en px lógicos, en las que el velo de la barra sin fondo se va hasta nada.
const BAR_FADE: f32 = 8.0;
/// Lo que el velo de un texto suelto sobresale de él por cada lado, que es también lo que tarda
/// en irse hasta nada: bajo el texto está entero.
const SHADE_REACH: f32 = 14.0;

/// Con fondo, la barra es una cápsula de cristal. Sin fondo no pinta nada de lo que hay detrás:
/// se ve el escritorio tal cual, con la sombra de las ventanas que asomen. Solo si su texto no
/// se leería lleva un velo de su tinte, que se va antes de acabar la franja.
pub(super) fn bar(
    backdrop: &Backdrop,
    tokens: &Tokens,
    style: BarStyle,
    layout: &Layout,
    scale: f32,
) -> Bar {
    if style == BarStyle::WithBackground {
        let capsule = piece(layout.capsule, layout.capsule.height / 2.0, scale);
        let (ink, veil) = bar_veil(backdrop, capsule, tokens, style, scale);
        let coverage = Coverage::for_pieces(backdrop, &[capsule], &veil, scale);
        let image = glass::render(backdrop, capsule, veil.material(), coverage, scale);
        return Bar {
            image: Some(render_image(image)),
            place: layout.capsule,
            ink,
        };
    }
    let strip = piece(layout.bar, 0.0, scale);
    let (ink, veil) = bar_veil(backdrop, strip, tokens, style, scale);
    let alpha = glass::needed_coverage(backdrop, strip, &veil, scale);
    let image = (alpha > 1.0 / 255.0).then(|| {
        let fade = (BAR_FADE * scale).round() as u32;
        let tint = veil.material().tint;
        render_image(glass::wash(strip.width, strip.height, tint, alpha, fade))
    });
    Bar {
        image,
        place: layout.bar,
        ink,
    }
}

/// De qué modo es la tinta de la barra, y su material con el tinte que pide ese texto.
///
/// Con fondo lleva el material del tema y la tinta del modo. Sin fondo se lee contra el fondo de
/// pantalla: toma la tinta, clara u oscura, que menos obliga a taparlo, y si da igual, la del
/// modo. En macOS la barra sin fondo también sigue al fondo de pantalla y no al modo.
pub(super) fn bar_veil(
    backdrop: &Backdrop,
    piece: Piece,
    tokens: &Tokens,
    style: BarStyle,
    scale: f32,
) -> (Appearance, Veil) {
    if style == BarStyle::WithBackground {
        let veil = Veil::new(&tokens.bar, &tokens.bar_legends());
        return (tokens.appearance, veil);
    }
    let bare = |appearance: Appearance| {
        let palette = theme::tokens(tokens.kind, appearance);
        let veil = Veil::new(&palette.bar.bared(), &palette.bar_legends());
        let needed = glass::needed_coverage(backdrop, piece, &veil, scale);
        (appearance, veil, needed)
    };
    let own = bare(tokens.appearance);
    let other = bare(tokens.appearance.opposite());
    let (ink, veil, _) = if other.2 < own.2 { other } else { own };
    (ink, veil)
}

/// La regla de un texto suelto de tinta `ink`: el material de la barra, desnudo, y su rótulo.
fn loose_veil(kind: ThemeKind, ink: Appearance) -> Veil {
    let palette = theme::tokens(kind, ink);
    // El más apagado de los dos textos: si ese se lee, el otro también.
    let legend = Legend {
        ink: palette.label_dim,
        fill: Color::TRANSPARENT,
    };
    Veil::new(&palette.bar.bared(), &[legend])
}

/// De qué modo es la tinta de lo que va suelto en `piece`: la que menos pide tapar lo que hay
/// detrás y, si da igual, la del modo.
pub(super) fn ink(backdrop: &Backdrop, piece: Piece, tokens: &Tokens, scale: f32) -> Appearance {
    let needed = |ink: Appearance| {
        glass::needed_coverage(backdrop, piece, &loose_veil(tokens.kind, ink), scale)
    };
    let (own, other) = (tokens.appearance, tokens.appearance.opposite());
    if needed(other) < needed(own) {
        other
    } else {
        own
    }
}

/// El desenfoque de detrás de un texto suelto, con dónde va: lo que haya ahí deja de tener
/// filos que se confundan con las letras. No tiñe ni tiene borde: sobre un fondo liso no se ve.
pub(super) fn mist(backdrop: &Backdrop, rect: Rect, scale: f32) -> Loose {
    let around = rect.grown(SHADE_REACH);
    let whole = piece(around, around.height / 2.0, scale);
    let haze = Haze {
        blur: Blur::Soft,
        feather: SHADE_REACH,
        body: 1.0,
    };
    let image = glass::haze(backdrop, whole, &haze, f32::NEG_INFINITY, scale);
    (render_image(image), around)
}

/// El velo que pide un texto suelto de tinta `ink` en `rect`, con dónde va. `None`: se lee
/// tal cual.
pub(super) fn shade(
    backdrop: &Backdrop,
    rect: Rect,
    kind: ThemeKind,
    ink: Appearance,
    scale: f32,
) -> Option<Loose> {
    let veil = loose_veil(kind, ink);
    let alpha = glass::needed_coverage(backdrop, piece(rect, 0.0, scale), &veil, scale);
    if alpha <= 1.0 / 255.0 {
        return None;
    }
    let around = rect.grown(SHADE_REACH);
    let whole = piece(around, around.height / 2.0, scale);
    let image = glass::shade(whole, veil.material().tint, alpha, SHADE_REACH * scale);
    Some((render_image(image), around))
}
