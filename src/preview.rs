//! Vista previa del overlay dentro de la app, dibujada con egui.
//! Usa la misma configuración y el mismo cálculo de posiciones que el overlay de OBS;
//! el resultado es aproximado (la versión exacta se ve en el navegador).

use crate::config::{self, Config, Effect, KeyStyle, Panel};
use eframe::egui::{
    pos2, vec2, Align2, Color32, FontId, Painter, Pos2, Rect, Rounding, Sense, Shape, Stroke, Ui,
};
use std::collections::{HashMap, HashSet};

const MIN_HOLD: f64 = 0.08;
const EFFECT_SECONDS: f64 = 0.3;
const MOUSE_W: f32 = 2.5;
const MOUSE_H: f32 = 3.75;
const MOUSE_GAP: f32 = 0.8;

#[derive(Default)]
pub struct Anim {
    prev: Option<HashMap<String, u64>>,
    hits: HashMap<String, f64>,
}

fn norm(name: &str) -> String {
    if name == "~" {
        "`".to_string()
    } else {
        name.to_string()
    }
}

fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

fn rgba(c: [u8; 3], alpha: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], (alpha.clamp(0.0, 1.0) * 255.0) as u8)
}

pub fn lit_text(accent: [u8; 3]) -> Color32 {
    let l = 0.299 * accent[0] as f32 + 0.587 * accent[1] as f32 + 0.114 * accent[2] as f32;
    if l > 140.0 {
        Color32::from_rgb(7, 9, 20)
    } else {
        Color32::WHITE
    }
}

/// Estado visual de una parte: encendida y cuánto avanzó su efecto (0..1, None = sin efecto).
struct Look {
    lit: bool,
    progress: Option<f32>,
}

pub fn draw(
    ui: &mut Ui,
    cfg: &Config,
    pressed: &HashSet<String>,
    counts: &HashMap<String, u64>,
    anim: &mut Anim,
    now: f64,
    height: f32,
) {
    // Detectar pulsaciones nuevas, aunque hayan sido muy rápidas.
    if let Some(prev) = &anim.prev {
        for (name, count) in counts {
            if prev.get(name) != Some(count) {
                anim.hits.insert(norm(name), now);
            }
        }
    }
    anim.prev = Some(counts.clone());
    anim.hits.retain(|_, t| now - *t < 1.0);

    let mut on: HashSet<String> = pressed.iter().map(|n| norm(n)).collect();
    for (name, t) in &anim.hits {
        if now - t < MIN_HOLD {
            on.insert(name.clone());
        }
    }
    let look = |id: &str| Look {
        lit: on.contains(id),
        progress: anim
            .hits
            .get(id)
            .map(|t| ((now - t) / EFFECT_SECONDS) as f32)
            .filter(|p| *p < 1.0),
    };

    let (response, painter) = ui.allocate_painter(vec2(ui.available_width(), height), Sense::hover());
    let area = response.rect;
    // Fondo que simula la escena de OBS.
    painter.rect_filled(area, 8.0, Color32::from_rgb(27, 27, 31));

    let muted = Color32::from_gray(140);
    if !cfg.enabled {
        painter.text(area.center(), Align2::CENTER_CENTER, "Overlay desactivado", FontId::proportional(18.0), muted);
        return;
    }

    let (keys, kb_w, kb_h) = config::layout(&cfg.hidden_keys);
    let show_kb = cfg.show_keyboard && !keys.is_empty();
    let mut w_units = 0.0;
    let mut h_units: f32 = 0.0;
    if show_kb {
        w_units += kb_w;
        h_units = kb_h;
    }
    if cfg.show_mouse {
        if show_kb {
            w_units += MOUSE_GAP;
        }
        w_units += MOUSE_W;
        h_units = h_units.max(MOUSE_H);
    }
    if w_units == 0.0 {
        painter.text(area.center(), Align2::CENTER_CENTER, "No hay nada para mostrar", FontId::proportional(16.0), muted);
        return;
    }

    let pad = 0.6;
    let header = if cfg.show_header { 0.7 } else { 0.0 };
    let margin = 16.0;
    let u = ((area.width() - 2.0 * margin) / (w_units + 2.0 * pad))
        .min((area.height() - 2.0 * margin) / (h_units + header + 2.0 * pad))
        .min(44.0 * cfg.scale)
        .max(6.0);

    let panel_size = vec2((w_units + 2.0 * pad) * u, (h_units + header + 2.0 * pad) * u);
    let panel = Rect::from_min_size(
        pos2(area.left() + margin, area.bottom() - margin - panel_size.y),
        panel_size,
    );
    draw_panel(&painter, cfg, panel, u);

    if cfg.show_header {
        let y = panel.top() + pad * u * 0.75;
        painter.circle_filled(pos2(panel.left() + pad * u + 0.1 * u, y), 0.1 * u, Color32::from_rgb(255, 59, 107));
        painter.text(
            pos2(panel.left() + pad * u + 0.35 * u, y),
            Align2::LEFT_CENTER,
            "PIXELPILOT",
            FontId::proportional(0.28 * u),
            rgb(cfg.text_color),
        );
        let total: u64 = counts.values().sum();
        painter.text(
            pos2(panel.right() - pad * u, y),
            Align2::RIGHT_CENTER,
            format!("{total:04}"),
            FontId::proportional(0.28 * u),
            rgb(cfg.accent2),
        );
    }

    let top = panel.top() + (pad + header) * u;
    let mut x = panel.left() + pad * u;

    if show_kb {
        let kb_top = top + (h_units - kb_h) * u;
        for k in &keys {
            let rect = Rect::from_min_size(pos2(x + k.x * u, kb_top + k.y * u), vec2(k.w * u, u));
            draw_key(&painter, cfg, rect, k.label, look(k.label), u);
        }
        x += (kb_w + MOUSE_GAP) * u;
    }

    if cfg.show_mouse {
        let mouse = Rect::from_min_size(pos2(x, top + (h_units - MOUSE_H) * u), vec2(MOUSE_W * u, MOUSE_H * u));
        draw_mouse(&painter, cfg, mouse, u, &look);
    }

    if cfg.show_joystick {
        let mut names: Vec<&String> = on.iter().filter(|n| n.starts_with("JOY")).collect();
        names.sort();
        let mut y = panel.bottom();
        for name in names {
            let font = FontId::proportional(0.26 * u);
            let galley = painter.layout_no_wrap(name.clone(), font, lit_text(cfg.accent));
            let size = galley.size() + vec2(0.36 * u, 0.12 * u);
            let chip = Rect::from_min_size(pos2(panel.right() + 0.3 * u, y - size.y), size);
            painter.rect_filled(chip, size.y / 2.0, rgb(cfg.accent));
            painter.galley(chip.center() - galley.size() / 2.0, galley, Color32::WHITE);
            y -= size.y + 0.12 * u;
        }
    }
}

fn draw_panel(painter: &Painter, cfg: &Config, panel: Rect, u: f32) {
    match cfg.panel {
        Panel::Hud => {
            painter.rect(
                panel,
                0.3 * u,
                Color32::from_rgba_unmultiplied(10, 12, 30, (cfg.panel_opacity * 255.0) as u8),
                Stroke::new(1.0_f32, rgba(cfg.accent, 0.4)),
            );
            let len = 0.9 * u;
            let a = Stroke::new(3.0_f32, rgb(cfg.accent));
            let b = Stroke::new(3.0_f32, rgb(cfg.accent2));
            let (l, t, r, btm) = (panel.left(), panel.top(), panel.right(), panel.bottom());
            painter.line_segment([pos2(l, t + len), pos2(l, t)], a);
            painter.line_segment([pos2(l, t), pos2(l + len, t)], a);
            painter.line_segment([pos2(r, btm - len), pos2(r, btm)], b);
            painter.line_segment([pos2(r, btm), pos2(r - len, btm)], b);
        }
        Panel::Soft => {
            painter.rect_filled(panel, 0.35 * u, Color32::from_black_alpha((cfg.panel_opacity * 0.6 * 255.0) as u8));
        }
        Panel::NoPanel => {}
    }
}

fn key_rounding(style: KeyStyle, u: f32) -> f32 {
    match style {
        KeyStyle::Solid => 0.2 * u,
        KeyStyle::Flat => 0.14 * u,
        KeyStyle::Outline => 0.18 * u,
        KeyStyle::Pixel => 0.0,
        KeyStyle::Glass => 0.24 * u,
    }
}

/// Dibuja brillo alrededor de una forma encendida.
fn draw_glow(painter: &Painter, cfg: &Config, rect: Rect, rounding: f32, u: f32, extra: f32) {
    let strength = cfg.glow + extra;
    if strength <= 0.02 {
        return;
    }
    for i in 1..=4 {
        let e = i as f32 * 0.09 * u * strength;
        painter.rect_filled(rect.expand(e), rounding + e, rgba(cfg.accent, 0.18 / i as f32));
    }
}

fn draw_lit_fill(painter: &Painter, cfg: &Config, rect: Rect, rounding: f32) {
    painter.rect_filled(rect, rounding, rgb(cfg.accent));
    // Mitad inferior con el segundo color: imita el degradado del overlay.
    let lower = Rect::from_min_max(pos2(rect.left(), rect.center().y), rect.max);
    painter.rect_filled(
        lower,
        Rounding { nw: 0.0, ne: 0.0, sw: rounding, se: rounding },
        rgba(cfg.accent2, 0.85),
    );
}

fn draw_key(painter: &Painter, cfg: &Config, rect: Rect, label: &str, look: Look, u: f32) {
    let mut r = rect;
    if let (Effect::Pop, Some(p)) = (cfg.effect, look.progress) {
        r = Rect::from_center_size(r.center(), r.size() * (1.0 + 0.2 * (1.0 - p)));
    }
    let style = cfg.key_style;
    let rounding = key_rounding(style, u);

    if look.lit {
        let extra = match (cfg.effect, look.progress) {
            (Effect::Glow, Some(p)) => 1.2 * (1.0 - p),
            _ => 0.0,
        };
        draw_glow(painter, cfg, r, rounding, u, extra);
    }

    match style {
        KeyStyle::Solid => {
            if look.lit {
                r = r.translate(vec2(0.0, 0.06 * u));
            } else {
                painter.rect_filled(r.translate(vec2(0.0, 0.09 * u)), rounding, Color32::from_black_alpha(160));
            }
        }
        KeyStyle::Pixel => {
            let offset = if look.lit { 1.0 } else { 4.0 };
            if look.lit {
                r = r.translate(vec2(3.0, 3.0));
            }
            painter.rect_filled(r.translate(vec2(offset, offset)), 0.0, Color32::from_black_alpha(180));
        }
        _ => {}
    }

    if look.lit {
        draw_lit_fill(painter, cfg, r, rounding);
    } else {
        let fill = match style {
            KeyStyle::Solid | KeyStyle::Flat | KeyStyle::Pixel => rgb(cfg.key_color),
            KeyStyle::Outline => Color32::TRANSPARENT,
            KeyStyle::Glass => Color32::from_white_alpha(20),
        };
        painter.rect_filled(r, rounding, fill);
    }

    let stroke = match style {
        KeyStyle::Solid if !look.lit => Stroke::new(1.0_f32, rgba(cfg.text_color, 0.25)),
        KeyStyle::Outline => Stroke::new(1.5_f32, if look.lit { rgb(cfg.accent) } else { rgba(cfg.text_color, 0.6) }),
        KeyStyle::Pixel => Stroke::new(3.0_f32, rgba(cfg.text_color, 0.85)),
        KeyStyle::Glass => Stroke::new(1.0_f32, Color32::from_white_alpha(90)),
        _ => Stroke::NONE,
    };
    painter.rect_stroke(r, rounding, stroke);

    if let (Effect::Ripple, Some(p)) = (cfg.effect, look.progress) {
        let e = p * 0.22 * u;
        painter.rect_stroke(r.expand(e), rounding + e, Stroke::new(2.0_f32, rgba(cfg.accent2, 1.0 - p)));
    }

    let font = if style == KeyStyle::Pixel {
        FontId::monospace(0.34 * u)
    } else {
        FontId::proportional(0.34 * u)
    };
    let color = if look.lit { lit_text(cfg.accent) } else { rgb(cfg.text_color) };
    painter.text(r.center(), Align2::CENTER_CENTER, label, font, color);
}

fn draw_mouse(painter: &Painter, cfg: &Config, m: Rect, u: f32, look: &dyn Fn(&str) -> Look) {
    let body_fill = match cfg.key_style {
        KeyStyle::Outline => Color32::TRANSPARENT,
        KeyStyle::Glass => Color32::from_white_alpha(20),
        _ => rgb(cfg.key_color),
    };
    let body_stroke_width: f32 = if cfg.key_style == KeyStyle::Pixel { 3.0 } else { 1.5 };
    let body_round = Rounding { nw: 1.2 * u, ne: 1.2 * u, sw: 1.1 * u, se: 1.1 * u };
    painter.rect(m, body_round, body_fill, Stroke::new(body_stroke_width, rgba(cfg.text_color, 0.45)));

    let part = |rect: Rect, rounding: Rounding, id: &str| {
        let l = look(id);
        if l.lit {
            draw_glow(painter, cfg, rect, rounding.nw.max(rounding.se), u, 0.0);
            painter.rect(rect, rounding, rgb(cfg.accent), Stroke::new(1.0_f32, Color32::WHITE));
        } else {
            painter.rect(rect, rounding, Color32::from_white_alpha(12), Stroke::new(1.0_f32, rgba(cfg.text_color, 0.3)));
        }
    };

    let inset = 0.12 * u;
    let mid = m.center().x;
    let split = m.top() + 0.4 * m.height();
    part(
        Rect::from_min_max(pos2(m.left() + inset, m.top() + inset), pos2(mid - 0.05 * u, split)),
        Rounding { nw: 1.1 * u, ne: 0.0, sw: 0.0, se: 0.0 },
        "MOUSE L",
    );
    part(
        Rect::from_min_max(pos2(mid + 0.05 * u, m.top() + inset), pos2(m.right() - inset, split)),
        Rounding { nw: 0.0, ne: 1.1 * u, sw: 0.0, se: 0.0 },
        "MOUSE R",
    );

    // Rueda: subir / clic / bajar.
    let ww = 0.36 * u;
    let wheel_top = m.top() + 0.35 * u;
    let up = Rect::from_min_size(pos2(mid - ww / 2.0, wheel_top), vec2(ww, 0.36 * u));
    let click = Rect::from_min_size(pos2(mid - ww / 2.0, wheel_top + 0.36 * u), vec2(ww, 0.24 * u));
    let down = Rect::from_min_size(pos2(mid - ww / 2.0, wheel_top + 0.6 * u), vec2(ww, 0.36 * u));
    part(up, Rounding { nw: ww / 2.0, ne: ww / 2.0, sw: 0.0, se: 0.0 }, "WHEEL UP");
    part(click, Rounding::ZERO, "MOUSE M");
    part(down, Rounding { nw: 0.0, ne: 0.0, sw: ww / 2.0, se: ww / 2.0 }, "WHEEL DOWN");
    let arrow = |rect: Rect, pointing_up: bool, id: &str| {
        let c = rect.center();
        let s = 0.09 * u;
        let pts: Vec<Pos2> = if pointing_up {
            vec![pos2(c.x, c.y - s), pos2(c.x + s, c.y + s * 0.7), pos2(c.x - s, c.y + s * 0.7)]
        } else {
            vec![pos2(c.x, c.y + s), pos2(c.x + s, c.y - s * 0.7), pos2(c.x - s, c.y - s * 0.7)]
        };
        let color = if look(id).lit { Color32::WHITE } else { rgba(cfg.text_color, 0.5) };
        painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
    };
    arrow(up, true, "WHEEL UP");
    arrow(down, false, "WHEEL DOWN");

    // Botones laterales 4 y 5.
    let side_w = 0.24 * u;
    let side_h = 0.55 * u;
    let side_round = Rounding { nw: 0.0, ne: side_w / 2.0, sw: 0.0, se: side_w / 2.0 };
    part(
        Rect::from_min_size(pos2(m.left() - 0.02 * u, m.top() + 1.75 * u), vec2(side_w, side_h)),
        side_round,
        "MOUSE 4",
    );
    part(
        Rect::from_min_size(pos2(m.left() - 0.02 * u, m.top() + 2.4 * u), vec2(side_w, side_h)),
        side_round,
        "MOUSE 5",
    );
}
