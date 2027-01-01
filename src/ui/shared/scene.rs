//! Las imágenes de cristal de una ventana: se fabrican una vez por tema y se reutilizan.

use std::collections::HashMap;
use std::sync::Arc;

use gpui::{RenderImage, Window};
use image::{DynamicImage, Frame, RgbImage, RgbaImage};

use crate::domain::glass::{self, Backdrop, Coverage, Piece};
use crate::domain::layout::{BAR_HEIGHT, HAZE_RADIUS, Layout, Rect};
use crate::domain::theme::{Appearance, BarStyle, ThemeKind, Tokens, Veil};
use crate::domain::unfold::Shape;
use crate::domain::wallpaper;

mod bare;
#[cfg(test)]
mod tests;
mod windows;

use windows::WindowImage;

type Look = (ThemeKind, Appearance);

/// Dónde va una pieza y con qué radio, en px físicos: la llave de su cristal ya fabricado.
type Place = [i64; 5];

/// Un fondo de pantalla en pequeño: la imagen de la que salió, su tamaño en px físicos y él.
type Miniature = (Arc<RgbImage>, (u32, u32), Arc<RenderImage>);

/// De qué material es una pieza grande.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Part {
    /// Lleva texto: el buscador y el menú del sistema.
    Sheet,
    /// El fondo desenfocado del panel de control.
    Haze,
}

pub struct Scene {
    /// Lo que hay detrás del cristal, y el tamaño de pantalla (px físicos) y la escala para los
    /// que se fabricó todo.
    source: Arc<RgbImage>,
    size: (u32, u32),
    scale: f32,
    backdrop: Backdrop,
    background: Option<Arc<RenderImage>>,
    tiles: HashMap<Look, Vec<Arc<RenderImage>>>,
    /// Las piezas grandes, por lo que son, el sitio que ocupan y su radio: el buscador cambia de
    /// alto.
    sheets: HashMap<(Look, Part, Place), Arc<RenderImage>>,
    /// El cristal de la pieza que crece, tal como va en este fotograma: por dónde va y por la
    /// pieza entera que será. Se fabrica uno por fotograma y solo se guarda el último.
    growing: Option<((Look, Place, Place), Arc<RenderImage>)>,
    /// El tinte parejo que pide una pieza entera, para darle el mismo mientras crece. `None`:
    /// su material tiñe punto a punto.
    evens: HashMap<(Look, Place), Option<f32>>,
    bars: HashMap<(Look, BarStyle), Bar>,
    /// De qué modo es la tinta de lo que va suelto en un sitio, y el velo que pide ahí un texto
    /// de una tinta para leerse, si pide alguno.
    inks: HashMap<(Look, Place), Appearance>,
    mists: HashMap<Place, Loose>,
    shades: HashMap<(ThemeKind, Appearance, Place), Option<Loose>>,
    /// Los fondos de pantalla en pequeño ya fabricados.
    miniatures: Vec<Miniature>,
    /// Las imágenes de las ventanas ya a su tamaño, por la ventana que son.
    windows: HashMap<String, WindowImage>,
    /// Las imágenes que se cambiaron por otra y esperan a que se suelte su textura.
    stale: Vec<Arc<RenderImage>>,
}

/// El velo de un texto que va suelto sobre el escritorio, sin pieza debajo, y dónde va.
pub type Loose = (Arc<RenderImage>, Rect);

/// La barra de menús de un tema en un modo, con fondo o sin él.
#[derive(Clone)]
pub struct Bar {
    /// Lo que la barra pinta detrás de sus elementos. Sin fondo, casi siempre nada: solo un velo
    /// si el texto no se leería sobre el fondo de pantalla.
    pub image: Option<Arc<RenderImage>>,
    /// Dónde va la imagen: en la cápsula si lleva fondo y, si no, en la franja entera.
    pub place: Rect,
    /// De qué modo es su tinta. Sin fondo no siempre es el de la pantalla: ver [`bar_veil`].
    pub ink: Appearance,
}

impl Scene {
    /// La escena de una pantalla de `stage` px lógicos con `source` detrás del cristal. Si algo
    /// de eso cambió, tira la anterior.
    pub fn ensure<'a>(
        slot: &'a mut Option<Scene>,
        source: &Arc<RgbImage>,
        stage: (f32, f32),
        scale: f32,
        window: &mut Window,
    ) -> &'a mut Scene {
        let physical = |length: f32| (length * scale).round().max(1.0) as u32;
        let size = (physical(stage.0), physical(stage.1));
        let stale = |scene: &Scene| {
            scene.size != size || scene.scale != scale || !Arc::ptr_eq(&scene.source, source)
        };
        if slot.as_ref().is_some_and(stale)
            && let Some(stale) = slot.take()
        {
            stale.release(window);
        }
        slot.get_or_insert_with(|| Scene::new(source.clone(), size, scale))
    }

    fn new(source: Arc<RgbImage>, size: (u32, u32), scale: f32) -> Self {
        let fitted = wallpaper::cover(&source, size.0, size.1);
        Self {
            source,
            size,
            scale,
            backdrop: Backdrop::new(fitted, scale),
            background: None,
            tiles: HashMap::new(),
            sheets: HashMap::new(),
            growing: None,
            evens: HashMap::new(),
            bars: HashMap::new(),
            inks: HashMap::new(),
            mists: HashMap::new(),
            shades: HashMap::new(),
            miniatures: Vec::new(),
            windows: HashMap::new(),
            stale: Vec::new(),
        }
    }

    /// Lo que hay detrás del cristal, ajustado a la pantalla.
    pub fn background(&mut self) -> Arc<RenderImage> {
        let sharp = self.backdrop.sharp();
        self.background
            .get_or_insert_with(|| {
                render_image(DynamicImage::ImageRgb8(sharp.clone()).into_rgba8())
            })
            .clone()
    }

    /// Un cristal por control, en el orden de `Layout::controls`.
    pub fn tiles(&mut self, tokens: &Tokens, layout: &Layout) -> Vec<Arc<RenderImage>> {
        let (backdrop, scale) = (&self.backdrop, self.scale);
        self.tiles
            .entry((tokens.kind, tokens.appearance))
            .or_insert_with(|| tiles(backdrop, tokens, layout, scale))
            .clone()
    }

    /// El cristal de una pieza grande, con texto, que ocupa `rect`.
    pub fn sheet(&mut self, tokens: &Tokens, rect: Rect, radius: f32) -> Arc<RenderImage> {
        self.part(Part::Sheet, tokens, rect, radius)
    }

    /// El fondo desenfocado de detrás de un grupo de controles, que ocupa `rect`. Hacia la barra,
    /// de la que cuelga, se va como hacia sus bordes.
    pub fn haze(&mut self, tokens: &Tokens, rect: Rect) -> Arc<RenderImage> {
        self.part(Part::Haze, tokens, rect, HAZE_RADIUS)
    }

    /// El cristal de una pieza grande que aún va camino de ser `whole`: lleva el tinte de la
    /// pieza entera, para no cambiar de tono mientras crece. Es justo del tamaño de `now`: el del
    /// fotograma anterior se deja para soltar.
    pub fn growing(&mut self, tokens: &Tokens, now: Shape, whole: Shape) -> Arc<RenderImage> {
        let (now_piece, whole_piece) = (
            piece(now.rect, now.radius, self.scale),
            piece(whole.rect, whole.radius, self.scale),
        );
        if now_piece == whole_piece {
            return self.sheet(tokens, whole.rect, whole.radius);
        }
        let look = (tokens.kind, tokens.appearance);
        let (backdrop, scale) = (&self.backdrop, self.scale);
        let veil = Veil::new(&tokens.sheet, &tokens.sheet_legends());
        let even = *self
            .evens
            .entry((look, place(whole_piece)))
            .or_insert_with(|| {
                match Coverage::for_pieces(backdrop, &[whole_piece], &veil, scale) {
                    Coverage::Even(alpha) => Some(alpha),
                    Coverage::Each(_) => None,
                }
            });
        let key = (look, place(now_piece), place(whole_piece));
        if let Some((made, image)) = &self.growing
            && *made == key
        {
            return image.clone();
        }
        let coverage = even.map_or(Coverage::Each(&veil), Coverage::Even);
        let image = render_image(glass::render(
            backdrop,
            now_piece,
            &tokens.sheet,
            coverage,
            scale,
        ));
        if let Some((_, old)) = self.growing.replace((key, image.clone())) {
            self.stale.push(old);
        }
        image
    }

    /// Suelta el cristal de la pieza a medio crecer: ya llegó, y no hace falta hasta la próxima
    /// vez.
    pub fn forget_growing(&mut self, window: &mut Window) {
        if let Some((_, image)) = self.growing.take()
            && let Err(error) = window.drop_image(image)
        {
            eprintln!("linux-control-panel: no se pudo liberar una textura: {error:#}");
        }
    }

    fn part(&mut self, part: Part, tokens: &Tokens, rect: Rect, radius: f32) -> Arc<RenderImage> {
        let (backdrop, scale) = (&self.backdrop, self.scale);
        let piece = piece(rect, radius, scale);
        self.sheets
            .entry(((tokens.kind, tokens.appearance), part, place(piece)))
            .or_insert_with(|| match part {
                Part::Sheet => {
                    let legends = tokens.sheet_legends();
                    let veil = Veil::new(&tokens.sheet, &legends);
                    let coverage = Coverage::for_pieces(backdrop, &[piece], &veil, scale);
                    render_image(glass::render(
                        backdrop,
                        piece,
                        &tokens.sheet,
                        coverage,
                        scale,
                    ))
                }
                Part::Haze => render_image(glass::haze(
                    backdrop,
                    piece,
                    &tokens.haze,
                    BAR_HEIGHT * scale,
                    scale,
                )),
            })
            .clone()
    }

    /// El fondo de pantalla `wallpaper` en pequeño, del tamaño de `rect`: el suelo de las
    /// miniaturas de los espacios. No es lo que hay detrás del cristal, que puede ser una captura.
    pub fn miniature(&mut self, wallpaper: &Arc<RgbImage>, rect: Rect) -> Arc<RenderImage> {
        let scale = self.scale;
        let physical = |length: f32| (length * scale).round().max(1.0) as u32;
        let size = (physical(rect.width), physical(rect.height));
        let made = self
            .miniatures
            .iter()
            .find(|(source, made, _)| Arc::ptr_eq(source, wallpaper) && *made == size);
        if let Some((_, _, image)) = made {
            return image.clone();
        }
        let small = wallpaper::cover(wallpaper, size.0, size.1);
        let image = render_image(DynamicImage::ImageRgb8(small).into_rgba8());
        self.miniatures
            .push((wallpaper.clone(), size, image.clone()));
        image
    }

    pub fn bar(&mut self, tokens: &Tokens, style: BarStyle, layout: &Layout) -> Bar {
        let (backdrop, scale) = (&self.backdrop, self.scale);
        self.bars
            .entry(((tokens.kind, tokens.appearance), style))
            .or_insert_with(|| bare::bar(backdrop, tokens, style, layout, scale))
            .clone()
    }

    /// Lo que pide un texto que va suelto en `rect`, sin pieza debajo: de qué modo es su tinta
    /// y lo que se pinta detrás, de abajo arriba. Como en la barra sin fondo, la tinta es la que
    /// menos obliga a tapar lo que hay; detrás va siempre un desenfoque corto y, solo si aun así
    /// no se leería, un velo.
    pub fn loose(&mut self, tokens: &Tokens, rect: Rect) -> (Appearance, Vec<Loose>) {
        let (backdrop, scale) = (&self.backdrop, self.scale);
        let piece = piece(rect, 0.0, scale);
        let at = place(piece);
        let ink = *self
            .inks
            .entry(((tokens.kind, tokens.appearance), at))
            .or_insert_with(|| bare::ink(backdrop, piece, tokens, scale));
        let mist = self
            .mists
            .entry(at)
            .or_insert_with(|| bare::mist(backdrop, rect, scale))
            .clone();
        let shade = self
            .shades
            .entry((tokens.kind, ink, at))
            .or_insert_with(|| bare::shade(backdrop, rect, tokens.kind, ink, scale))
            .clone();
        (ink, std::iter::once(mist).chain(shade).collect())
    }

    /// Libera las texturas: GPUI las guarda hasta que se le pide soltarlas.
    pub fn release(self, window: &mut Window) {
        let images = self
            .tiles
            .into_values()
            .flatten()
            .chain(self.sheets.into_values())
            .chain(self.growing.map(|(_, image)| image))
            .chain(self.bars.into_values().filter_map(|bar| bar.image))
            .chain(self.mists.into_values().map(|(image, _)| image))
            .chain(self.shades.into_values().flatten().map(|(image, _)| image))
            .chain(self.miniatures.into_iter().map(|(_, _, image)| image))
            .chain(self.windows.into_values().map(|made| made.image))
            .chain(self.stale)
            .chain(self.background);
        for image in images {
            if let Err(error) = window.drop_image(image) {
                eprintln!("linux-control-panel: no se pudo liberar una textura: {error:#}");
            }
        }
    }
}

/// Un cristal por control, todos del mismo material y con el mismo criterio de tinte.
fn tiles(
    backdrop: &Backdrop,
    tokens: &Tokens,
    layout: &Layout,
    scale: f32,
) -> Vec<Arc<RenderImage>> {
    let veil = Veil::new(&tokens.tile, &tokens.tile_legends());
    let pieces = layout
        .controls
        .map(|(slot, rect)| piece(rect, slot.radius(), scale));
    let coverage = Coverage::for_pieces(backdrop, &pieces, &veil, scale);
    pieces
        .into_iter()
        .map(|piece| {
            render_image(glass::render(
                backdrop,
                piece,
                &tokens.tile,
                coverage,
                scale,
            ))
        })
        .collect()
}

fn piece(rect: Rect, radius: f32, scale: f32) -> Piece {
    Piece {
        x: (rect.x * scale).round() as i32,
        y: (rect.y * scale).round() as i32,
        width: (rect.width * scale).round().max(1.0) as u32,
        height: (rect.height * scale).round().max(1.0) as u32,
        radius: radius * scale,
    }
}

fn place(piece: Piece) -> Place {
    [
        i64::from(piece.x),
        i64::from(piece.y),
        i64::from(piece.width),
        i64::from(piece.height),
        piece.radius.round() as i64,
    ]
}

/// GPUI quiere los píxeles en BGRA, con el alfa sin premultiplicar.
fn render_image(mut image: RgbaImage) -> Arc<RenderImage> {
    for pixel in image.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Arc::new(RenderImage::new(vec![Frame::new(image)]))
}
