//! El asignador de memoria de glibc, afinado para un programa que pasa días abierto.

/// A partir de este tamaño, un bloque se pide al sistema con `mmap` y vuelve a él al soltarlo.
#[cfg(target_env = "gnu")]
const MMAP_THRESHOLD: libc::c_int = 256 * 1024;

/// Hace que la memoria de las imágenes grandes vuelva al sistema en cuanto se sueltan.
///
/// Cada panel que se abre fabrica imágenes del tamaño de la pantalla, cada vez en un hilo
/// distinto. glibc sube por su cuenta el umbral de `mmap` y desde entonces guarda esos bloques
/// en la reserva de cada hilo: medido, la barra retenía más de 100 MB que no usaba. Con el
/// umbral fijo se devuelven al soltarlos.
pub fn return_large_blocks() {
    #[cfg(target_env = "gnu")]
    {
        // SAFETY: `mallopt` solo cambia un parámetro del asignador de glibc, que lo protege con
        // su propio candado. Recibe una opción que existe (`M_MMAP_THRESHOLD`) y un valor
        // dentro de su rango; no toca memoria de este programa.
        let accepted = unsafe { libc::mallopt(libc::M_MMAP_THRESHOLD, MMAP_THRESHOLD) };
        if accepted != 1 {
            eprintln!("linux-control-panel: no se pudo afinar el asignador de memoria");
        }
    }
}
