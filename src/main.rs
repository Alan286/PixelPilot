//! PixelPilot: overlay para OBS que muestra teclas, mouse y joystick en vivo.
//!
//! Abre la app, copia la URL y agrégala en OBS como "Fuente de navegador".

// En la versión final no aparece la ventana negra de consola.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod input;
mod joystick;
mod keys;
mod server;
mod state;
mod update;

use eframe::egui;
use state::{with, Shared, SharedState};
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct PixelPilotApp {
    state: SharedState,
}

impl eframe::App for PixelPilotApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let (server_text, keyboard_text, joystick_text, update_text) = with(&self.state, |s| {
            (
                s.status_server.clone(),
                s.status_keyboard.clone(),
                s.status_joystick.clone(),
                s.status_update.clone(),
            )
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("PixelPilot");
            ui.add_space(6.0);
            ui.label("Agrega esta URL en OBS como 'Fuente de navegador':");
            ui.horizontal(|ui| {
                ui.monospace(server::URL);
                if ui.button("Copiar URL").clicked() {
                    ui.output_mut(|o| o.copied_text = server::URL.to_string());
                }
            });
            ui.add_space(10.0);
            ui.separator();
            ui.label(server_text);
            ui.label(keyboard_text);
            ui.label(joystick_text);
            ui.add_space(6.0);
            ui.label(update_text);
        });

        // Refresca el estado de los hilos sin consumir CPU de sobra.
        ctx.request_repaint_after(Duration::from_millis(300));
    }
}

fn main() -> eframe::Result {
    let state: SharedState = Arc::new(Mutex::new(Shared::default()));
    server::start(state.clone());
    input::start(state.clone());
    joystick::start(state.clone());
    update::start(state.clone());

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("PixelPilot")
            .with_inner_size([640.0, 300.0]),
        ..Default::default()
    };

    eframe::run_native(
        "PixelPilot",
        options,
        Box::new(move |_cc| Ok(Box::new(PixelPilotApp { state }))),
    )
}
