//! Los valores de los dos temas. Punto de partida: se aprueban en la pantalla de prueba.
//!
//! La tinta y los colores de los controles dependen solo del modo, claro u oscuro. El tema
//! decide el material de las piezas y su sombra.

use super::{
    Appearance, Blur, Color, Haze, Lens, Material, Rim, Series, Shadow, ThemeKind, Tinting, Tokens,
};

const BLUE_DARK: Color = Color::hex(0x0a_84_ff);
const BLUE_LIGHT: Color = Color::hex(0x00_7a_ff);
const INK: Color = Color::hex(0x1d_1d_1f);
/// El fondo desenfocado de detrás de un grupo de controles, el mismo en los dos temas: no es
/// material. Como en Tahoe, desenfoca poco, no tiñe, se va a lo largo de una franja ancha y ni
/// donde está entero tapa del todo lo nítido. Con un desenfoque fuerte, con color, con una
/// franja corta o tapándolo todo se ve como una tarjeta gris.
const HAZE: Haze = Haze {
    blur: Blur::Soft,
    feather: 96.0,
    body: 0.55,
};

/// Lo que decide un tema.
struct Materials {
    tile: Material,
    sheet: Material,
    bar: Material,
    shadow: [Shadow; 2],
}

pub fn tokens(kind: ThemeKind, appearance: Appearance) -> Tokens {
    let Materials {
        tile,
        sheet,
        bar,
        shadow,
    } = match kind {
        ThemeKind::LiquidGlass => liquid_glass(appearance),
        ThemeKind::Vibrancy => vibrancy(appearance),
    };
    match appearance {
        Appearance::Dark => Tokens {
            kind,
            appearance,
            sheet,
            tile,
            bar,
            haze: HAZE,
            shadow,
            label: Color::WHITE,
            label_dim: Color::hex(0xe3_e3_e8),
            accent: BLUE_DARK,
            alert: Color::hex(0xff_45_3a),
            mic: Color::hex(0xff_9f_0a),
            series: Series {
                processor: BLUE_DARK,
                memory: Color::hex(0x30_d1_58),
                graphics: Color::hex(0xbf_5a_f2),
                storage: Color::hex(0xff_9f_0a),
            },
            toggle_on: Color::WHITE.with_alpha(0.96),
            toggle_on_glyph: BLUE_DARK,
            toggle_off: Color::WHITE.with_alpha(0.14),
            toggle_off_glyph: Color::WHITE,
            track: Color::WHITE.with_alpha(0.22),
            track_fill: Color::WHITE.with_alpha(0.95),
            track_glyph: Color::WHITE,
            on_track_fill: INK,
            selection: Color::WHITE.with_alpha(0.16),
            separator: Color::WHITE.with_alpha(0.12),
        },
        Appearance::Light => Tokens {
            kind,
            appearance,
            sheet,
            tile,
            bar,
            haze: HAZE,
            shadow,
            label: INK,
            label_dim: Color::hex(0x3a_3a_3f),
            accent: BLUE_LIGHT,
            alert: Color::hex(0xff_3b_30),
            mic: Color::hex(0xff_95_00),
            series: Series {
                processor: BLUE_LIGHT,
                memory: Color::hex(0x34_c7_59),
                graphics: Color::hex(0xaf_52_de),
                storage: Color::hex(0xff_95_00),
            },
            toggle_on: Color::WHITE.with_alpha(0.98),
            toggle_on_glyph: BLUE_LIGHT,
            toggle_off: Color::BLACK.with_alpha(0.10),
            toggle_off_glyph: INK,
            track: Color::BLACK.with_alpha(0.14),
            track_fill: Color::WHITE.with_alpha(0.97),
            track_glyph: INK,
            on_track_fill: INK,
            selection: Color::BLACK.with_alpha(0.10),
            separator: Color::BLACK.with_alpha(0.10),
        },
    }
}

/// Vidrio claro: se ve lo que hay detrás, apenas desenfocado; el borde lo dobla y lleva un
/// reflejo fino.
///
/// El tinte oscuro va parejo: oscurecer es multiplicar, como hace un cristal ahumado, y las
/// formas de detrás se siguen distinguiendo. El blanco, en cambio, las borra: por eso en claro
/// solo crece donde el texto no se leería.
fn liquid_glass(appearance: Appearance) -> Materials {
    let (tint, tinting, thinning, rim, shade) = match appearance {
        Appearance::Dark => (
            Color::hex(0x16_16_1a).with_alpha(0.24),
            Tinting::Even,
            0.5,
            Rim {
                width: 1.5,
                primary: 0.90,
                secondary: 0.50,
                ambient: 0.14,
            },
            0.28,
        ),
        // Con tinte blanco, un canto más fino se vería más oscuro que la cara: no se afina.
        Appearance::Light => (
            Color::WHITE.with_alpha(0.20),
            Tinting::Adaptive { knee: 0.6 },
            0.0,
            Rim {
                width: 1.5,
                primary: 1.0,
                secondary: 0.65,
                ambient: 0.40,
            },
            0.18,
        ),
    };
    let tile = Material {
        blur: Blur::Soft,
        clarity: 0.0,
        saturation: 1.25,
        tint,
        tint_ceiling: 0.82,
        tinting,
        lens: Some(Lens {
            bulb: 16.0,
            displacement: 18.0,
            aberration: 0.12,
            thinning,
        }),
        rim: Some(rim),
        hairline: None,
        noise: 0.0,
    };
    // Una pieza grande lleva más texto: algo más de tinte y un canto más ancho.
    let sheet = Material {
        tint: tint.with_alpha(tint.a + 0.12),
        lens: Some(Lens {
            bulb: 20.0,
            displacement: 22.0,
            aberration: 0.12,
            thinning,
        }),
        ..tile
    };
    // De la barra solo se ve el canto de abajo, y fino: es muy baja.
    let bar = Material {
        lens: Some(Lens {
            bulb: 6.0,
            displacement: 8.0,
            aberration: 0.12,
            thinning,
        }),
        rim: Some(Rim { width: 1.0, ..rim }),
        ..tile
    };
    Materials {
        tile,
        sheet,
        bar,
        shadow: [
            Shadow {
                y: 8.0,
                blur: 24.0,
                alpha: shade,
            },
            Shadow {
                y: 1.0,
                blur: 2.0,
                alpha: shade * 0.6,
            },
        ],
    }
}

/// Vidrio esmerilado mate: sin lente y sin reflejo. Es la receta de `NSVisualEffectView` medida
/// por terceros: saturación alta, desenfoque de unos 30 pt, tinte y un poco de grano.
fn vibrancy(appearance: Appearance) -> Materials {
    let (tint, saturation, hairline, noise, shade) = match appearance {
        Appearance::Dark => (
            Color::hex(0x1e_1e_20).with_alpha(0.70),
            1.7,
            0.14,
            0.025,
            0.30,
        ),
        Appearance::Light => (
            Color::hex(0xf2_f2_f5).with_alpha(0.66),
            1.8,
            0.60,
            0.020,
            0.16,
        ),
    };
    let frost = Material {
        blur: Blur::Strong,
        clarity: 0.0,
        saturation,
        tint,
        tint_ceiling: 0.86,
        tinting: Tinting::Even,
        lens: None,
        rim: None,
        hairline: Some(Color::WHITE.with_alpha(hairline)),
        noise,
    };
    Materials {
        tile: frost,
        sheet: frost,
        bar: frost,
        shadow: [
            Shadow {
                y: 10.0,
                blur: 30.0,
                alpha: shade,
            },
            Shadow {
                y: 0.0,
                blur: 1.0,
                alpha: shade,
            },
        ],
    }
}
