//! El buscador: lo que se teclea, sus resultados y abrir el elegido.

use gpui::{AppContext as _, Context};

use super::{Mode, Shell};
use crate::domain::launcher::use_cases::{open, search};
use crate::domain::layout::SPOTLIGHT_ROWS;

impl Shell {
    pub fn type_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.query.push_str(text);
        self.search();
        cx.notify();
    }

    /// Borra la última letra del buscador.
    pub fn erase(&mut self, cx: &mut Context<Self>) {
        if self.query.pop().is_some() {
            self.search();
            cx.notify();
        }
    }

    /// Mueve la selección del buscador `step` filas, sin salirse de la lista.
    pub fn select(&mut self, step: isize, cx: &mut Context<Self>) {
        let last = self.hits.len().saturating_sub(1);
        let wanted = self.selected.saturating_add_signed(step).min(last);
        if wanted != self.selected {
            self.selected = wanted;
            cx.notify();
        }
    }

    pub fn open_selected(&mut self, cx: &mut Context<Self>) {
        self.open_hit(self.selected, cx);
    }

    /// Abre el resultado número `index` del buscador.
    pub fn open_hit(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(hit) = self.hits.get(index).cloned() else {
            return;
        };
        if self.mode == Mode::Desktop {
            self.close_panels(cx);
        }
        let desktop = self.services.desktop.clone();
        cx.spawn(async move |this, cx| {
            let done = cx
                .background_spawn(async move { open::execute(open::Command { hit }, &*desktop) })
                .await;
            if let Err(error) = done {
                eprintln!("linux-control-panel: {error}");
                // Si el escritorio ya se cerró no queda dónde avisar.
                this.update(cx, |shell, cx| {
                    shell.notice = Some(error.to_string().into());
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    pub(super) fn search(&mut self) {
        let command = search::Command {
            query: self.query.clone(),
            limit: SPOTLIGHT_ROWS,
        };
        self.hits = search::execute(command, &self.state.apps).hits;
        self.selected = 0;
    }
}
