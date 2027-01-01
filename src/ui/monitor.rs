//! El monitor del equipo: cuelga de sus cifras en la barra y las cuenta con más detalle. Lo que
//! han trabajado el procesador y la gráfica y lo llena que ha ido la memoria en los dos últimos
//! minutos, cada hilo del procesador y cada disco.

use std::sync::Arc;

use gpui::{Div, RenderImage, SharedString, Stateful, div, prelude::*, px};

use crate::domain::layout::{Layout, MONITOR_PAD, MONITOR_RADIUS, MonitorLine, Rect};
use crate::domain::theme::{Color, Tokens};
use crate::domain::vitals::{self, History, Vitals, percent};
use crate::ui::shared::widgets::glass;
use crate::ui::shell::Shell;

mod chart;
mod rows;

/// Barras de hilos que se pintan, como mucho: con más hilos, cada barra junta varios.
const BARS: usize = 64;

/// La constante que cuenta una gráfica: de ella sale su color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Vital {
    Processor,
    Memory,
    Graphics,
}

impl Vital {
    fn color(self, tokens: &Tokens) -> Color {
        match self {
            Self::Processor => tokens.series.processor,
            Self::Memory => tokens.series.memory,
            Self::Graphics => tokens.series.graphics,
        }
    }

    /// Cómo se llama su gráfica para quien la busca en lo pintado.
    fn selector(self) -> &'static str {
        match self {
            Self::Processor => "monitor-chart-cpu",
            Self::Memory => "monitor-chart-memory",
            Self::Graphics => "monitor-chart-gpu",
        }
    }
}

/// Un renglón del monitor.
enum Entry {
    /// El nombre de una constante y, a la derecha, su cifra.
    Title {
        name: SharedString,
        value: SharedString,
    },
    /// Lo que ha ido diciendo una constante, de 0 a 1 y de lo más viejo a lo más nuevo.
    Chart {
        vital: Vital,
        samples: Vec<f32>,
        tall: bool,
    },
    /// De cuándo a cuándo va la gráfica de encima.
    Axis,
    /// Qué es cada barra de las de debajo y, a la derecha, cuál es la más alta.
    Legend {
        name: SharedString,
        note: SharedString,
    },
    /// Cuánto trabaja cada hilo, de 0 a 1.
    Cores(Vec<f32>),
    /// El nombre de un disco y, a la derecha, lo lleno que va.
    Name {
        name: SharedString,
        value: SharedString,
    },
    /// Cuánto de lleno va un disco, de 0 a 1.
    Meter(f32),
    Note(SharedString),
    Separator,
}

impl Entry {
    fn line(&self) -> MonitorLine {
        match self {
            Self::Title { .. } => MonitorLine::Title,
            Self::Chart { tall, .. } => MonitorLine::Chart { tall: *tall },
            Self::Axis => MonitorLine::Axis,
            Self::Legend { .. } => MonitorLine::Legend,
            Self::Cores(_) => MonitorLine::Cores,
            Self::Name { .. } => MonitorLine::Name,
            Self::Meter(_) => MonitorLine::Meter,
            Self::Note(_) => MonitorLine::Note,
            Self::Separator => MonitorLine::Separator,
        }
    }
}

fn share(share: f32) -> SharedString {
    format!("{} %", percent(share)).into()
}

/// Los renglones del monitor, de arriba abajo: un grupo por cada cosa que se pudo leer.
fn entries(vitals: &Vitals, history: &History) -> Vec<Entry> {
    let title = |name: &'static str, value: SharedString| Entry::Title {
        name: name.into(),
        value,
    };
    // Una constante con su gráfica y, debajo, de cuándo a cuándo va.
    let charted = |name: &'static str, now: f32, vital: Vital, samples: Vec<f32>| {
        vec![
            title(name, share(now)),
            Entry::Chart {
                vital,
                samples,
                tall: vital == Vital::Processor,
            },
            Entry::Axis,
        ]
    };
    let mut groups: Vec<Vec<Entry>> = Vec::new();
    if let Some(cpu) = &vitals.cpu {
        let samples = history.cpu.samples();
        let mut entries = charted("Procesador", cpu.busy, Vital::Processor, samples);
        if !cpu.cores.is_empty() {
            let bars = vitals::bars(&cpu.cores, BARS);
            entries.push(Entry::Legend {
                name: cpu.breakdown(bars.len()).into(),
                note: cpu.busiest_note().unwrap_or_default().into(),
            });
            entries.push(Entry::Cores(bars));
        }
        entries.extend(cpu.note().map(|note| Entry::Note(note.into())));
        groups.push(entries);
    }
    if let Some(memory) = &vitals.memory {
        let samples = history.memory.samples();
        let mut entries = charted("Memoria", memory.share(), Vital::Memory, samples);
        entries.push(Entry::Note(memory.note().into()));
        groups.push(entries);
    }
    if let Some(gpu) = &vitals.gpu {
        let samples = history.gpu.samples();
        let mut entries = charted("Gráfica", gpu.busy, Vital::Graphics, samples);
        entries.extend(gpu.note().map(|note| Entry::Note(note.into())));
        groups.push(entries);
    }
    if !vitals.disks.is_empty() {
        let mut entries = vec![title("Almacenamiento", "".into())];
        for disk in &vitals.disks {
            entries.extend([
                Entry::Name {
                    name: disk.mount.clone().into(),
                    value: share(disk.share()),
                },
                Entry::Meter(disk.share()),
                Entry::Note(disk.note().into()),
            ]);
        }
        groups.push(entries);
    }
    if groups.is_empty() {
        // Recién puesto, antes de la primera lectura.
        return vec![Entry::Note("Mirando el equipo…".into())];
    }
    let mut entries = Vec::new();
    for (index, group) in groups.into_iter().enumerate() {
        if index > 0 {
            entries.push(Entry::Separator);
        }
        entries.extend(group);
    }
    entries
}

/// Qué renglones lleva el monitor ahora: de ellos sale su alto.
pub fn lines(shell: &Shell) -> Vec<MonitorLine> {
    entries(shell.vitals(), shell.history())
        .iter()
        .map(Entry::line)
        .collect()
}

/// Lo que ocupa el monitor en la pantalla.
pub fn body(shell: &Shell, layout: &Layout) -> Rect {
    layout.monitor(shell.monitor_spot(), &lines(shell))
}

pub fn render(
    shell: &Shell,
    tokens: &Tokens,
    rect: Rect,
    image: Arc<RenderImage>,
) -> Stateful<Div> {
    let width = rect.width - 2.0 * MONITOR_PAD.1;
    let rows = entries(shell.vitals(), shell.history())
        .into_iter()
        .map(|entry| rows::row(entry, tokens, width));
    glass(rect, MONITOR_RADIUS, image, tokens.shadow)
        .id("monitor")
        .debug_selector(|| "monitor".to_string())
        .occlude()
        .child(
            div()
                .size_full()
                .flex()
                .flex_col()
                .py(px(MONITOR_PAD.0))
                .px(px(MONITOR_PAD.1))
                .children(rows),
        )
}
