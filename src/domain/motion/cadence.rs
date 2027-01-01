//! El ritmo de un movimiento ya pintado: cuántos fotogramas tuvo y cuánto se hizo esperar el que
//! más. Es la forma de saber, sin mirar la pantalla, si se vio fluido.

/// Un movimiento, de su primer fotograma al último.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cadence {
    /// Fotogramas pintados.
    pub frames: u32,
    /// Segundos del primero al último.
    pub span: f32,
    /// La espera más larga entre dos fotogramas seguidos, en segundos. En una pantalla de 100 Hz
    /// lo normal es una centésima: el doble es un fotograma perdido.
    pub worst: f32,
    /// Lo más que tardó en prepararse un fotograma, en segundos. Si la espera es larga y esto
    /// no, el retraso no lo puso quien pinta.
    pub busy: f32,
}

impl Cadence {
    /// Apunta un fotograma que llega `gap` segundos después del anterior. El primero de un
    /// movimiento no tiene anterior: llega con 0.
    pub fn frame(&mut self, gap: f32) {
        let gap = gap.max(0.0);
        self.frames += 1;
        self.span += gap;
        self.worst = self.worst.max(gap);
    }

    /// Apunta que preparar un fotograma llevó `seconds`.
    pub fn spent(&mut self, seconds: f32) {
        self.busy = self.busy.max(seconds.max(0.0));
    }
}
