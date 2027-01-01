use gpui::{AppContext as _, TestAppContext};
use image::{Rgb, RgbImage, Rgba};

use super::bare::bar_veil;
use super::*;
use crate::domain::layout;
use crate::domain::memory::MemoryWorkspaces;
use crate::domain::previews::{PreviewsPort, Wanted};
use crate::domain::settings::Settings;
use crate::domain::shared::service::ServiceError;
use crate::domain::theme::{self, Color, Legend, MIN_CONTRAST};
use crate::domain::workspaces::{WindowBox, Workspace, Workspaces};
use crate::ui::shell::{Mode, Panel, Services, Shell, State};
use crate::ui::spaces;

const WHITE: [u8; 3] = [255, 255, 255];
const BLACK: [u8; 3] = [0, 0, 0];
const PINK: [u8; 3] = [250, 205, 210];
const NAVY: [u8; 3] = [30, 28, 70];
/// Un gris sobre el que ni el blanco ni el negro llegan a 4,5:1.
const GRAY: [u8; 3] = [125, 125, 125];

/// Cómo queda la barra sobre un fondo liso.
struct Painted {
    ink: Appearance,
    /// Cobertura del tinte: en un fondo liso es la misma en toda la barra.
    coverage: f32,
    /// Contraste del texto que peor se lee. Vale donde el material no cambia el color del fondo:
    /// sin saturación, o sobre grises.
    contrast: f32,
}

fn bar_over(
    wallpaper: [u8; 3],
    kind: ThemeKind,
    appearance: Appearance,
    style: BarStyle,
) -> Painted {
    let backdrop = Backdrop::new(RgbImage::from_pixel(640, 360, Rgb(wallpaper)), 1.0);
    let bar = piece(layout::layout(640.0, 360.0).bar, 0.0, 1.0);
    let tokens = theme::tokens(kind, appearance);
    let (ink, veil) = bar_veil(&backdrop, bar, &tokens, style, 1.0);
    let [r, g, b] = wallpaper.map(|channel| f32::from(channel) / 255.0);
    let flat = Color { r, g, b, a: 1.0 };
    let coverage = Coverage::for_pieces(&backdrop, &[bar], &veil, 1.0).at(flat);
    let legends = theme::tokens(kind, ink).bar_legends();
    Painted {
        ink,
        coverage,
        contrast: theme::contrast_at(veil.material(), coverage, flat, &legends),
    }
}

#[test]
fn a_bar_without_background_takes_its_ink_from_the_wallpaper_not_from_the_mode() {
    for kind in ThemeKind::ALL {
        for appearance in Appearance::ALL {
            let bar = bar_over(PINK, kind, appearance, BarStyle::Transparent);
            assert_eq!(bar.ink, Appearance::Light, "fondo claro, tinta oscura");
            assert_eq!(bar.coverage, 0.0, "y la barra no tapa nada");

            let bar = bar_over(NAVY, kind, appearance, BarStyle::Transparent);
            assert_eq!(bar.ink, Appearance::Dark, "fondo oscuro, tinta clara");
            assert_eq!(bar.coverage, 0.0);
        }
    }
}

#[test]
fn a_bar_with_background_keeps_the_ink_of_the_mode() {
    for kind in ThemeKind::ALL {
        for appearance in Appearance::ALL {
            for wallpaper in [WHITE, BLACK, GRAY] {
                let bar = bar_over(wallpaper, kind, appearance, BarStyle::WithBackground);
                assert_eq!(bar.ink, appearance, "{kind:?} sobre {wallpaper:?}");
                assert!(bar.coverage > 0.0, "lleva su material");
                assert!(bar.contrast >= MIN_CONTRAST - 0.01);
            }
        }
    }
}

#[test]
fn a_bar_without_background_gets_just_enough_tint_when_neither_ink_reads() {
    for kind in ThemeKind::ALL {
        for appearance in Appearance::ALL {
            let bar = bar_over(GRAY, kind, appearance, BarStyle::Transparent);
            assert!(
                bar.coverage > 0.0 && bar.coverage < 0.5,
                "cobertura {}",
                bar.coverage
            );
            assert!(bar.contrast >= MIN_CONTRAST - 0.01);
        }
    }
}

/// Elija la tinta que elija, el texto de una barra sin fondo se lee sobre cualquier color.
#[test]
fn a_bar_without_background_reads_over_any_flat_wallpaper() {
    let wallpapers = [
        WHITE,
        BLACK,
        PINK,
        NAVY,
        GRAY,
        [255, 0, 0],
        [0, 255, 0],
        [0, 0, 255],
        [255, 255, 0],
    ];
    for kind in ThemeKind::ALL {
        for appearance in Appearance::ALL {
            for wallpaper in wallpapers {
                let bar = bar_over(wallpaper, kind, appearance, BarStyle::Transparent);
                assert!(
                    bar.contrast >= MIN_CONTRAST - 0.01,
                    "{kind:?} {appearance:?} sobre {wallpaper:?}: {:.2}:1",
                    bar.contrast
                );
            }
        }
    }
}

fn scene(scale: f32) -> Scene {
    let wallpaper = Arc::new(RgbImage::from_pixel(64, 36, Rgb(NAVY)));
    Scene::new(wallpaper, (64, 36), scale)
}

/// Una ventana que se ve entera en un sitio de ese tamaño.
fn spot(width: f32, height: f32) -> layout::Visible {
    layout::Visible::whole(Rect {
        x: 0.0,
        y: 0.0,
        width,
        height,
    })
}

/// La imagen de una ventana sale del tamaño exacto, en px de la pantalla, al que se pinta: así
/// no la tiene que encoger la tarjeta gráfica.
#[test]
fn a_window_image_is_made_at_the_exact_size_it_is_painted() {
    let preview = Arc::new(crate::domain::memory::picture("a", (474, 256)));
    let mut one = scene(1.0);
    let image = one.window("a", &preview, spot(98.0, 53.0));
    let size = image.size(0);
    assert_eq!((size.width.0, size.height.0), (98, 53));
    let mut double = scene(2.0);
    let size = double.window("a", &preview, spot(98.0, 53.0)).size(0);
    assert_eq!((size.width.0, size.height.0), (196, 106));
    // Si se pinta más grande de lo que es, va tal cual: agrandarla aquí no la haría más nítida.
    let size = one.window("b", &preview, spot(600.0, 300.0)).size(0);
    assert_eq!((size.width.0, size.height.0), (474, 256));
}

/// Se fabrica una vez por imagen y tamaño. La que se cambia por otra espera a que se suelte su
/// textura.
#[test]
fn a_window_image_is_made_once_and_the_replaced_one_is_let_go() {
    let preview = Arc::new(crate::domain::memory::picture("a", (474, 256)));
    let mut scene = scene(1.0);
    let first = scene.window("a", &preview, spot(98.0, 53.0));
    assert!(Arc::ptr_eq(
        &first,
        &scene.window("a", &preview, spot(98.0, 53.0))
    ));
    assert!(scene.stale.is_empty());
    let newer = Arc::new(crate::domain::memory::picture("a2", (474, 256)));
    let second = scene.window("a", &newer, spot(98.0, 53.0));
    assert!(!Arc::ptr_eq(&first, &second));
    assert_eq!((scene.windows.len(), scene.stale.len()), (1, 1));
    assert!(Arc::ptr_eq(&scene.stale[0], &first));
}

/// Mientras una pieza crece, su cristal es en cada fotograma del tamaño que tiene en pantalla, y
/// solo se guarda el último: el anterior queda para soltar su textura.
#[test]
fn a_growing_piece_gets_glass_of_its_exact_size_and_keeps_only_the_last() {
    let source = Arc::new(RgbImage::from_pixel(320, 240, Rgb(NAVY)));
    let mut scene = Scene::new(source, (320, 240), 1.0);
    let tokens = theme::tokens(ThemeKind::LiquidGlass, Appearance::Dark);
    let whole = Shape {
        rect: Rect {
            x: 20.0,
            y: 20.0,
            width: 200.0,
            height: 160.0,
        },
        radius: 24.0,
    };
    let at = |height: f32| Shape {
        rect: Rect {
            height,
            ..whole.rect
        },
        ..whole
    };
    let height = |image: &Arc<RenderImage>| image.size(0).height.0;

    let first = scene.growing(&tokens, at(80.0), whole);
    assert_eq!(height(&first), 80);
    let again = scene.growing(&tokens, at(80.0), whole);
    assert!(
        Arc::ptr_eq(&first, &again),
        "en el mismo sitio no se rehace"
    );
    assert!(scene.stale.is_empty());

    let second = scene.growing(&tokens, at(81.0), whole);
    assert_eq!(
        height(&second),
        81,
        "un px más alta, un cristal un px más alto"
    );
    assert_eq!(scene.stale.len(), 1);
    assert!(Arc::ptr_eq(&scene.stale[0], &first));

    // Al llegar es la pieza en reposo, que se guarda como las demás.
    let done = scene.growing(&tokens, whole, whole);
    let rest = scene.sheet(&tokens, whole.rect, whole.radius);
    assert!(Arc::ptr_eq(&done, &rest));
}

/// Lo que pide un texto suelto sobre un fondo liso: de qué modo es su tinta y cuántas cosas
/// lleva detrás.
fn loose_over(wallpaper: [u8; 3], kind: ThemeKind, appearance: Appearance) -> (Appearance, usize) {
    let source = Arc::new(RgbImage::from_pixel(320, 240, Rgb(wallpaper)));
    let mut scene = Scene::new(source, (320, 240), 1.0);
    let tokens = theme::tokens(kind, appearance);
    let rect = Rect {
        x: 40.0,
        y: 40.0,
        width: 180.0,
        height: 32.0,
    };
    let (ink, behind) = scene.loose(&tokens, rect);
    let again = scene.loose(&tokens, rect).1;
    assert!(
        behind
            .iter()
            .zip(&again)
            .all(|(first, second)| Arc::ptr_eq(&first.0, &second.0)),
        "lo de detrás se fabrica una vez"
    );
    (ink, behind.len())
}

/// Un texto suelto toma la tinta que se lee sobre lo que tiene detrás, sea cual sea el modo.
/// Detrás lleva siempre el desenfoque, que sobre un fondo liso no se ve, y solo donde ninguna
/// tinta se leería, además un velo.
#[test]
fn loose_text_takes_the_ink_that_reads_and_a_veil_only_when_none_does() {
    for kind in ThemeKind::ALL {
        for appearance in Appearance::ALL {
            assert_eq!(
                loose_over(WHITE, kind, appearance),
                (Appearance::Light, 1),
                "fondo claro, tinta oscura y nada más"
            );
            assert_eq!(loose_over(BLACK, kind, appearance), (Appearance::Dark, 1));
            assert_eq!(
                loose_over(GRAY, kind, appearance).1,
                2,
                "sobre gris ninguna se lee: lleva velo"
            );
        }
    }
}

/// Lo que pintan las fichas de los espacios en el centro de la barra (`ui::menu_bar::spaces`)
/// con la tinta `ink` de la barra: el número de un espacio que no está en pantalla, ese número
/// con el puntero encima, y el del espacio en pantalla sobre su marca, que es la tinta al 20 %.
fn chip_legends(ink: &Tokens) -> [(&'static str, Legend); 3] {
    [
        (
            "el número de otro espacio",
            Legend {
                ink: ink.label,
                fill: Color::TRANSPARENT,
            },
        ),
        (
            "ese número con el puntero encima",
            Legend {
                ink: ink.label,
                fill: ink.selection,
            },
        ),
        (
            "el número del espacio en pantalla",
            Legend {
                ink: ink.label,
                fill: ink.space_marker(),
            },
        ),
    ]
}

/// Sobre la barra tal como queda encima de un fondo liso: el contraste del texto que su velo
/// tiene en cuenta y el de cada texto de las fichas de los espacios.
fn chips_over(
    wallpaper: [u8; 3],
    kind: ThemeKind,
    appearance: Appearance,
    style: BarStyle,
) -> (f32, [(&'static str, f32); 3]) {
    let backdrop = Backdrop::new(RgbImage::from_pixel(640, 360, Rgb(wallpaper)), 1.0);
    let bar = piece(layout::layout(640.0, 360.0).bar, 0.0, 1.0);
    let tokens = theme::tokens(kind, appearance);
    let (ink, veil) = bar_veil(&backdrop, bar, &tokens, style, 1.0);
    let [r, g, b] = wallpaper.map(|channel| f32::from(channel) / 255.0);
    let flat = Color { r, g, b, a: 1.0 };
    let coverage = Coverage::for_pieces(&backdrop, &[bar], &veil, 1.0).at(flat);
    let ink = theme::tokens(kind, ink);
    let contrast =
        |legends: &[Legend]| theme::contrast_at(veil.material(), coverage, flat, legends);
    (
        contrast(&ink.bar_legends()),
        chip_legends(&ink).map(|(what, legend)| (what, contrast(&[legend]))),
    )
}

/// Los números de los espacios son texto de la barra como el demás: con fondo o sin él, se leen
/// sobre cualquier fondo de pantalla. Se mira sobre grises, que ningún material cambia de color.
#[test]
fn the_numbers_of_the_spaces_read_on_the_bar_like_the_rest_of_its_text() {
    let mut unread = Vec::new();
    for style in BarStyle::ALL {
        for kind in ThemeKind::ALL {
            for appearance in Appearance::ALL {
                // El gris sobre el que peor se lee cada texto de las fichas.
                let mut worst = chip_legends(&theme::tokens(kind, appearance))
                    .map(|(what, _)| (what, f32::INFINITY, 0_u8));
                for gray in (0..=255_u8).step_by(5) {
                    let (listed, chips) = chips_over([gray; 3], kind, appearance, style);
                    assert!(
                        listed >= MIN_CONTRAST - 0.01,
                        "el resto del texto de la barra: {listed:.2}:1 sobre el gris {gray}"
                    );
                    for (slot, (_, contrast)) in worst.iter_mut().zip(chips) {
                        if contrast < slot.1 {
                            (slot.1, slot.2) = (contrast, gray);
                        }
                    }
                }
                for (what, contrast, gray) in worst {
                    if contrast < MIN_CONTRAST - 0.01 {
                        unread.push(format!(
                            "{style:?}, {kind:?} {appearance:?}, {what}: {contrast:.2}:1 sobre el \
                             gris {gray}"
                        ));
                    }
                }
            }
        }
    }
    assert!(unread.is_empty(), "no llegan a 4,5:1: {unread:#?}");
}

/// Lo que la barra escribe va con la tinta que su velo tiene en cuenta (`Tokens::bar_legends`).
/// Con la tenue de los paneles, el nombre de cada cifra del monitor se quedaba en 3,45:1 con el
/// resalte debajo y en 4,21:1 suelto, sobre los fondos de tono medio. El color de un texto no se
/// ve al pintar en una prueba: se mira que el código de la barra no nombre esa tinta.
#[test]
fn the_bar_writes_nothing_with_the_dim_ink_its_veil_does_not_count() {
    let ui = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ui");
    let mut files = vec![ui.join("menu_bar.rs")];
    let folder = std::fs::read_dir(ui.join("menu_bar")).expect("la carpeta de la barra");
    files.extend(folder.map(|entry| entry.expect("una entrada de la carpeta").path()));
    assert!(files.len() > 1, "no se encontró el código de la barra");
    let dim: Vec<_> = files
        .into_iter()
        .filter(|path| path.extension().is_some_and(|kind| kind == "rs"))
        .filter(|path| {
            std::fs::read_to_string(path)
                .expect("un archivo de la barra")
                .contains("label_dim")
        })
        .collect();
    assert!(dim.is_empty(), "escriben con la tinta tenue: {dim:?}");
}

/// Al reducir la imagen de una ventana, lo que no se ve no presta su color a lo que sí: junto a
/// una zona transparente, el blanco sigue siendo blanco, solo que a medio ver.
#[test]
fn shrinking_a_window_image_keeps_the_colour_next_to_what_is_see_through() {
    // Tres columnas transparentes y cinco blancas. Reducida a la mitad, la segunda columna junta
    // una transparente y una blanca.
    let preview = Arc::new(RgbaImage::from_fn(8, 8, |x, _| {
        if x < 3 {
            Rgba([0, 0, 0, 0])
        } else {
            Rgba([255, 255, 255, 255])
        }
    }));
    let image = scene(1.0).window("a", &preview, spot(4.0, 4.0));
    let size = image.size(0);
    assert_eq!((size.width.0, size.height.0), (4, 4));
    let bytes = image.as_bytes(0).expect("un fotograma");
    let row = &bytes.as_chunks::<4>().0[..4];
    assert_eq!(row[0], [0, 0, 0, 0], "lo que no se ve, nada");
    assert_eq!(
        row[3],
        [255, 255, 255, 255],
        "lo que se ve entero, tal cual"
    );
    let [blue, green, red, alpha] = row[1];
    assert!((120..=135).contains(&alpha), "a medio ver: {alpha}");
    assert!(
        blue.min(green).min(red) >= 250,
        "un blanco a medio ver, no un gris: {:?}",
        row[1]
    );
}

/// Un escritorio que retrata cada ventana como una regla: el rojo de cada px dice a qué altura
/// de su ancho está, de 0 a 255, y el verde, a qué altura de su alto. En la imagen que se pinta
/// se lee así cuánto se encogió el retrato a lo ancho y cuánto a lo alto.
struct Ruled;

impl PreviewsPort for Ruled {
    fn capture(&self, wanted: &[Wanted]) -> Result<Vec<(String, RgbaImage)>, ServiceError> {
        let mark = |at: u32, length: u32| (at * 255 / length.saturating_sub(1).max(1)) as u8;
        Ok(wanted
            .iter()
            .map(|want| {
                let (width, height) = want.fit;
                let ruled = RgbaImage::from_fn(width, height, |x, y| {
                    Rgba([mark(x, width), mark(y, height), 0, 255])
                });
                (want.id.clone(), ruled)
            })
            .collect())
    }
}

fn window(id: &str, x: f32, y: f32, width: f32, height: f32) -> WindowBox {
    WindowBox {
        id: id.to_string(),
        class: "visor".to_string(),
        rect: Rect {
            x,
            y,
            width,
            height,
        },
    }
}

/// La escena con la que `ui::spaces::render` pinta la vista de los espacios de una pantalla de
/// `stage` px lógicos a `scale`, con `windows` en su único espacio. Las imágenes se piden como en
/// el escritorio: al abrir la vista.
fn spaces_painted(
    cx: &mut TestAppContext,
    stage: (f32, f32),
    scale: f32,
    windows: Vec<WindowBox>,
) -> Scene {
    let wallpaper = Arc::new(RgbImage::from_pixel(64, 36, Rgb(NAVY)));
    let count = windows.len();
    let open = Workspaces::new(vec![Workspace { id: 1, windows }], Some(1));
    let services = Services {
        workspaces: Arc::new(MemoryWorkspaces::new(open)),
        previews: Arc::new(Ruled),
        ..Services::demo(wallpaper.clone(), Settings::default(), Appearance::Dark)
    };
    let (state, _) = State::read(&services);
    let shell = cx.new(|cx| Shell::new(services, state, Mode::Desktop, cx));
    let layout = layout::layout(stage.0, stage.1);
    // Lo que hace la barra en cuanto se pinta: decir a cuántos px se ven las ventanas aquí.
    shell.update(cx, |shell, cx| {
        shell.paint_windows_at(layout.window_density(scale), cx);
        shell.toggle_panel(Panel::Workspaces, cx);
    });
    cx.run_until_parked();
    let physical = |length: f32| (length * scale).round() as u32;
    let mut scene = Scene::new(wallpaper, (physical(stage.0), physical(stage.1)), scale);
    shell.read_with(cx, |desk, _| {
        assert_eq!(desk.previews().len(), count, "cada ventana, con su imagen");
        let state = desk.state();
        let tokens = theme::tokens(state.settings.theme, state.appearance);
        let _ = spaces::render(desk, &shell, &tokens, &layout, &mut scene);
    });
    scene
}

/// Cuánto encoge a su retrato la imagen que se pinta de la ventana `id`: px del retrato por cada
/// px pintado, a lo ancho y a lo alto.
fn shrunk(scene: &Scene, id: &str) -> (f32, f32) {
    let made = scene.windows.get(id).expect("se pinta con su imagen");
    let size = made.image.size(0);
    let (width, height) = (size.width.0 as usize, size.height.0 as usize);
    let bytes = made.image.as_bytes(0).expect("un fotograma");
    // Cada px va como B, G, R, A: el rojo dice la columna del retrato y el verde, la fila.
    let at = |x: usize, y: usize, channel: usize| f32::from(bytes[(y * width + x) * 4 + channel]);
    let span = |from: f32, to: f32, whole: u32, painted: usize| {
        (to - from) / 255.0 * (whole - 1) as f32 / (painted - 1) as f32
    };
    (
        span(at(0, 0, 2), at(width - 1, 0, 2), made.source.width(), width),
        span(
            at(0, 0, 1),
            at(0, height - 1, 1),
            made.source.height(),
            height,
        ),
    )
}

/// Una ventana que se sale de la pantalla ocupa en la miniatura el sitio de la parte que se ve.
/// Lo que se pinta ahí no es la ventana entera aplastada hasta caber: su imagen se encoge lo
/// mismo a lo ancho que a lo alto, como la de una ventana que está entera en la pantalla.
#[gpui::test]
fn a_window_half_off_the_screen_is_not_squeezed_into_the_half_that_shows(cx: &mut TestAppContext) {
    // La misma ventana flotante de 960 × 540: entera en la pantalla y con media fuera, por la
    // izquierda.
    let windows = vec![
        window("dentro", 480.0, 270.0, 960.0, 540.0),
        window("fuera", -480.0, 270.0, 960.0, 540.0),
    ];
    let scene = spaces_painted(cx, (1920.0, 1080.0), 1.0, windows);
    let (across, down) = shrunk(&scene, "dentro");
    assert!(
        (across / down - 1.0).abs() < 0.1,
        "entera en la pantalla se encoge {across:.2} a lo ancho y {down:.2} a lo alto"
    );
    let (across, down) = shrunk(&scene, "fuera");
    assert!(
        (across / down - 1.0).abs() < 0.1,
        "con media fuera se encoge {across:.2} a lo ancho y {down:.2} a lo alto: está aplastada \
         (se pinta a {:?} px)",
        scene.windows["fuera"].size
    );
}

/// La imagen que se guarda de una ventana da para pintarla sin agrandarla también en una
/// pantalla pequeña de doble densidad, donde la miniatura enseña la pantalla a bastante más de
/// un décimo.
#[gpui::test]
fn on_a_small_double_density_screen_a_window_image_is_as_big_as_its_place(cx: &mut TestAppContext) {
    let made = |cx: &mut TestAppContext, stage: (f32, f32)| {
        // Una ventana a media pantalla, bajo la barra.
        let half = window("media", 10.0, 44.0, stage.0 / 2.0 - 15.0, stage.1 - 54.0);
        let scene = spaces_painted(cx, stage, 2.0, vec![half]);
        let made = &scene.windows["media"];
        (made.source.dimensions(), made.size)
    };
    // 3840 × 2160 a escala 2.
    let (kept, painted) = made(cx, (1920.0, 1080.0));
    assert!(
        kept.0 >= painted.0 && kept.1 >= painted.1,
        "en 1920 × 1080 a escala 2 se guarda a {kept:?} px y se pinta a {painted:?}"
    );
    // 2560 × 1600 a escala 2: un portátil.
    let (kept, painted) = made(cx, (1280.0, 800.0));
    assert!(
        kept.0 >= painted.0 && kept.1 >= painted.1,
        "en 1280 × 800 a escala 2 se guarda a {kept:?} px y se pinta a {painted:?}: la agranda \
         la tarjeta gráfica"
    );
}
