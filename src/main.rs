//! PixelPilot: overlay para OBS que muestra teclas, mouse y joystick en vivo.
//!
//! Abre la app, copia la URL y agrégala en OBS como "Fuente de navegador".
//! Desde la ventana eliges el tipo de overlay, colores, efectos y qué se ve.

// En la versión final no aparece la ventana negra de consola.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod config;
mod input;
mod joystick;
mod keys;
mod preview;
mod server;
mod state;
mod update;

use config::{Config, Effect, KeyStyle, Panel, Theme};
use eframe::egui::{self, vec2, Color32, RichText};
use state::{with, Shared, SharedState};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Espera antes de guardar en disco, para no escribir en cada movimiento de un control.
const SAVE_DELAY: Duration = Duration::from_millis(600);

struct PixelPilotApp {
    state: SharedState,
    cfg: Config,
    dirty_since: Option<Instant>,
    anim: preview::Anim,
}

impl eframe::App for PixelPilotApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let before = self.cfg.clone();
        let (statuses, pressed, counts) = with(&self.state, |s| {
            let (pressed, counts) = s.input_snapshot();
            (
                [
                    s.status_server.clone(),
                    s.status_keyboard.clone(),
                    s.status_joystick.clone(),
                    s.status_update.clone(),
                ],
                pressed,
                counts,
            )
        });

        egui::TopBottomPanel::top("barra").show(ctx, |ui| {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.heading(RichText::new("PixelPilot").strong());
                ui.add_space(16.0);
                let (text, fill) = if self.cfg.enabled {
                    ("OVERLAY ACTIVADO", Color32::from_rgb(22, 163, 74))
                } else {
                    ("OVERLAY DESACTIVADO", Color32::from_rgb(82, 82, 91))
                };
                let button = egui::Button::new(RichText::new(text).strong().color(Color32::WHITE))
                    .fill(fill)
                    .min_size(vec2(220.0, 30.0));
                if ui.add(button).clicked() {
                    self.cfg.enabled = !self.cfg.enabled;
                }
                ui.add_space(16.0);
                ui.label("URL para OBS:");
                ui.monospace(server::URL);
                if ui.button("Copiar").clicked() {
                    ui.output_mut(|o| o.copied_text = server::URL.to_string());
                }
                if ui.button("Abrir en el navegador").clicked() {
                    open_in_browser(server::URL);
                }
            });
            ui.add_space(8.0);
        });

        egui::SidePanel::left("ajustes")
            .resizable(false)
            .exact_width(380.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    settings_ui(ui, &mut self.cfg);
                });
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Vista previa en vivo");
            ui.label(
                RichText::new(
                    "Presiona teclas, botones del mouse o del joystick para probarla. \
                     Es aproximada: para verla exacta usa \"Abrir en el navegador\".",
                )
                .color(Color32::GRAY),
            );
            ui.add_space(8.0);
            let now = ui.input(|i| i.time);
            let height = (ui.available_height() - 110.0).max(220.0);
            preview::draw(ui, &self.cfg, &pressed, &counts, &mut self.anim, now, height);
            ui.add_space(10.0);
            ui.separator();
            for status in &statuses {
                if !status.is_empty() {
                    ui.label(status);
                }
            }
        });

        if self.cfg != before {
            let cfg = self.cfg.clone();
            with(&self.state, |s| s.set_config(cfg));
            self.dirty_since = Some(Instant::now());
        }
        if let Some(since) = self.dirty_since {
            if since.elapsed() > SAVE_DELAY {
                if let Err(e) = config::save(&self.cfg) {
                    eprintln!("No se pudo guardar la configuración: {e}");
                }
                self.dirty_since = None;
            }
        }

        // ~30 cuadros por segundo para que la vista previa responda al instante.
        ctx.request_repaint_after(Duration::from_millis(33));
    }
}

fn section(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::CollapsingHeader::new(RichText::new(title).strong())
        .default_open(true)
        .show(ui, add);
    ui.add_space(4.0);
}

fn combo<T: PartialEq + Copy>(ui: &mut egui::Ui, label: &str, value: &mut T, options: &[(T, &str)]) {
    let current = options
        .iter()
        .find(|(v, _)| v == value)
        .map(|(_, l)| *l)
        .unwrap_or("");
    egui::ComboBox::from_label(label)
        .selected_text(current)
        .show_ui(ui, |ui| {
            for (v, l) in options {
                ui.selectable_value(value, *v, *l);
            }
        });
}

fn settings_ui(ui: &mut egui::Ui, cfg: &mut Config) {
    ui.add_space(6.0);

    section(ui, "Tipo de overlay", |ui| {
        egui::Grid::new("temas").num_columns(2).spacing(vec2(8.0, 8.0)).show(ui, |ui| {
            for (i, theme) in Theme::ALL.iter().enumerate() {
                let selected = cfg.theme == *theme;
                let text = RichText::new(theme.label()).strong();
                let response = ui
                    .add_sized(vec2(170.0, 34.0), egui::SelectableLabel::new(selected, text))
                    .on_hover_text(theme.description());
                if response.clicked() {
                    cfg.apply_theme(*theme);
                }
                if i % 2 == 1 {
                    ui.end_row();
                }
            }
        });
        ui.label(RichText::new(cfg.theme.description()).color(Color32::GRAY));
        if ui.button("Restablecer colores y efectos de este tipo").clicked() {
            cfg.apply_theme(cfg.theme);
        }
    });

    section(ui, "Qué mostrar", |ui| {
        ui.checkbox(&mut cfg.show_keyboard, "Teclado");
        ui.checkbox(&mut cfg.show_mouse, "Mouse");
        ui.checkbox(&mut cfg.show_joystick, "Botones del joystick");
        ui.checkbox(&mut cfg.show_header, "Encabezado (nombre y contador)");
    });

    section(ui, "Teclas visibles", |ui| {
        ui.horizontal_wrapped(|ui| {
            if ui.button("Todas").clicked() {
                cfg.hidden_keys.clear();
            }
            if ui.button("Solo WASD").clicked() {
                cfg.show_only(config::KEYS_WASD);
            }
            if ui.button("FPS").clicked() {
                cfg.show_only(config::KEYS_FPS);
            }
            if ui.button("Ninguna").clicked() {
                cfg.show_only(&[]);
            }
        });
        ui.label(RichText::new("Haz clic en una tecla para mostrarla u ocultarla.").color(Color32::GRAY));
        ui.add_space(4.0);
        for row in config::ROWS {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (label, width) in row.iter() {
                    let visible = cfg.is_key_visible(label);
                    let button = egui::SelectableLabel::new(visible, *label);
                    if ui.add_sized(vec2(28.0 * width, 26.0), button).clicked() {
                        cfg.toggle_key(label);
                    }
                }
            });
        }
    });

    section(ui, "Colores", |ui| {
        egui::Grid::new("colores").num_columns(2).spacing(vec2(12.0, 6.0)).show(ui, |ui| {
            ui.label("Color principal");
            ui.color_edit_button_srgb(&mut cfg.accent);
            ui.end_row();
            ui.label("Color secundario");
            ui.color_edit_button_srgb(&mut cfg.accent2);
            ui.end_row();
            ui.label("Fondo de las teclas");
            ui.color_edit_button_srgb(&mut cfg.key_color);
            ui.end_row();
            ui.label("Texto");
            ui.color_edit_button_srgb(&mut cfg.text_color);
            ui.end_row();
        });
    });

    section(ui, "Estilo y efectos", |ui| {
        combo(ui, "Forma de las teclas", &mut cfg.key_style, &KeyStyle::ALL);
        combo(ui, "Fondo del overlay", &mut cfg.panel, &Panel::ALL);
        combo(ui, "Efecto al presionar", &mut cfg.effect, &Effect::ALL);
        ui.add(egui::Slider::new(&mut cfg.glow, 0.0..=2.0).text("Brillo"));
        ui.add(egui::Slider::new(&mut cfg.panel_opacity, 0.0..=1.0).text("Opacidad del fondo"));
        ui.add(egui::Slider::new(&mut cfg.scale, 0.5..=2.0).text("Tamaño"));
    });
}

fn open_in_browser(url: &str) {
    // "explorer" abre la URL en el navegador predeterminado sin mostrar una consola.
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer").arg(url).spawn();
    #[cfg(not(windows))]
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
}

fn main() -> eframe::Result {
    let state: SharedState = Arc::new(Mutex::new(Shared::default()));
    let cfg = config::load();
    with(&state, |s| s.set_config(cfg.clone()));

    server::start(state.clone());
    input::start(state.clone());
    joystick::start(state.clone());
    update::start(state.clone());

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("PixelPilot")
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([900.0, 600.0]),
        ..Default::default()
    };

    eframe::run_native(
        "PixelPilot",
        options,
        Box::new(move |cc| {
            cc.egui_ctx.set_visuals(egui::Visuals::dark());
            Ok(Box::new(PixelPilotApp {
                state,
                cfg,
                dirty_since: None,
                anim: preview::Anim::default(),
            }))
        }),
    )
}
