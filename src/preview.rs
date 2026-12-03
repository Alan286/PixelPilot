//! Vista previa del overlay dentro de la app, dibujada con egui.
//! Usa la misma configuración y el mismo cálculo de posiciones que el overlay de OBS e
//! imita sus temas (degradados, decoraciones animadas, efectos). Es aproximada: la
//! versión exacta se ve en el navegador.

use crate::config::{self, Config, Effect, KeyStyle, Panel, Theme};
use eframe::egui::{
    ecolor::Hsva,
    epaint::{CubicBezierShape, Mesh},
    pos2, vec2, Align2, Color32, FontId, Painter, Pos2, Rect, Rounding, Sense, Shape, Stroke, Ui,
};
use std::collections::{HashMap, HashSet, VecDeque};

const MIN_HOLD: f64 = 0.08;
const EFFECT_SECONDS: f64 = 0.35;
const BURST_SECONDS: f64 = 0.65;
const KPM_WINDOW: f64 = 10.0;
const MOUSE_W: f32 = 2.5;
const MOUSE_H: f32 = 3.75;
const MOUSE_GAP: f32 = 0.85;

#[derive(Default)]
pub struct Anim {
    prev: Option<HashMap<String, u64>>,
    hits: HashMap<String, f64>,
    presses: VecDeque<f64>,
}

/// Estado visual de una parte: encendida y hace cuánto se presionó (segundos).
#[derive(Clone, Copy)]
struct Look {
    lit: bool,
    age: Option<f64>,
}

impl Look {
    /// Avance del efecto (0..1) si todavía está en curso.
    fn progress(self, seconds: f64) -> Option<f32> {
        self.age.map(|a| (a / seconds) as f32).filter(|p| *p < 1.0)
    }
}

// ---------- Colores ----------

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

/// Aclara (f > 0) u oscurece (f < 0) un color.
fn shade(c: [u8; 3], f: f32) -> Color32 {
    let ch = |v: u8| {
        let v = v as f32;
        let out = if f >= 0.0 { v + (255.0 - v) * f } else { v * (1.0 + f) };
        out.clamp(0.0, 255.0) as u8
    };
    Color32::from_rgb(ch(c[0]), ch(c[1]), ch(c[2]))
}

fn white(alpha: u8) -> Color32 {
    Color32::from_white_alpha(alpha)
}

fn black(alpha: u8) -> Color32 {
    Color32::from_black_alpha(alpha)
}

pub fn lit_text(accent: [u8; 3]) -> Color32 {
    let l = 0.299 * accent[0] as f32 + 0.587 * accent[1] as f32 + 0.114 * accent[2] as f32;
    if l > 140.0 {
        Color32::from_rgb(7, 9, 20)
    } else {
        Color32::WHITE
    }
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

// ---------- Formas ----------

fn rounded_points(rect: Rect, radius: f32) -> Vec<Pos2> {
    let r = radius.min(rect.width() / 2.0).min(rect.height() / 2.0).max(0.0);
    if r < 0.5 {
        return vec![rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom()];
    }
    let corners = [
        (pos2(rect.left() + r, rect.top() + r), 180.0_f32),
        (pos2(rect.right() - r, rect.top() + r), 270.0),
        (pos2(rect.right() - r, rect.bottom() - r), 0.0),
        (pos2(rect.left() + r, rect.bottom() - r), 90.0),
    ];
    let mut points = Vec::with_capacity(28);
    for (center, start) in corners {
        for i in 0..=6 {
            let a = (start + i as f32 * 15.0).to_radians();
            points.push(center + vec2(a.cos(), a.sin()) * r);
        }
    }
    points
}

/// Rectángulo redondeado con degradado vertical.
fn gradient_rrect(p: &Painter, rect: Rect, radius: f32, top: Color32, bottom: Color32) {
    let points = rounded_points(rect, radius);
    let color_at = |y: f32| lerp_color(top, bottom, (y - rect.top()) / rect.height().max(1.0));
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.center(), color_at(rect.center().y));
    for pt in &points {
        mesh.colored_vertex(*pt, color_at(pt.y));
    }
    let n = points.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    p.add(Shape::mesh(mesh));
}

/// Mancha de luz circular que se desvanece hacia el borde.
fn radial_glow(p: &Painter, center: Pos2, radius: f32, color: Color32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, color);
    let n = 32;
    for i in 0..n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        mesh.colored_vertex(center + vec2(a.cos(), a.sin()) * radius, Color32::TRANSPARENT);
    }
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    p.add(Shape::mesh(mesh));
}

fn top_part(r: Rect, fraction: f32) -> Rect {
    Rect::from_min_max(r.min, pos2(r.right(), r.top() + r.height() * fraction))
}

fn scaled(r: Rect, factor: f32) -> Rect {
    Rect::from_center_size(r.center(), r.size() * factor)
}

/// Halo de luz alrededor de una forma encendida.
fn draw_glow(p: &Painter, color: [u8; 3], rect: Rect, radius: f32, u: f32, strength: f32) {
    if strength <= 0.02 {
        return;
    }
    for i in 1..=5 {
        let e = i as f32 * 0.08 * u * strength;
        p.rect_filled(rect.expand(e), radius + e, rgba(color, 0.17 / i as f32));
    }
}

/// Borde escalonado estilo pixel (esquinas recortadas).
fn pixel_frame(p: &Painter, r: Rect, px: f32, color: Color32) {
    p.rect_filled(Rect::from_min_max(pos2(r.left(), r.top() - px), pos2(r.right(), r.top())), 0.0, color);
    p.rect_filled(Rect::from_min_max(pos2(r.left(), r.bottom()), pos2(r.right(), r.bottom() + px)), 0.0, color);
    p.rect_filled(Rect::from_min_max(pos2(r.left() - px, r.top()), pos2(r.left(), r.bottom())), 0.0, color);
    p.rect_filled(Rect::from_min_max(pos2(r.right(), r.top()), pos2(r.right() + px, r.bottom())), 0.0, color);
}

fn hash_str(s: &str) -> u64 {
    s.bytes().fold(0xcbf29ce484222325, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

fn rand01(seed: u64) -> f32 {
    let mut x = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51afd7ed558ccd);
    x ^= x >> 33;
    (x % 10_000) as f32 / 10_000.0
}

// ---------- Vista previa ----------

#[allow(clippy::too_many_arguments)]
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
            let before = prev.get(name).copied().unwrap_or(0);
            if *count > before {
                anim.hits.insert(norm(name), now);
                for _ in 0..(count - before).min(50) {
                    anim.presses.push_back(now);
                }
            }
        }
    }
    anim.prev = Some(counts.clone());
    anim.hits.retain(|_, t| now - *t < 1.0);
    while anim.presses.front().is_some_and(|t| now - t > KPM_WINDOW) {
        anim.presses.pop_front();
    }
    let kpm = (anim.presses.len() as f64 * 60.0 / KPM_WINDOW).round() as u64;
    let total: u64 = counts.values().sum();

    let mut on: HashSet<String> = pressed.iter().map(|n| norm(n)).collect();
    for (name, t) in &anim.hits {
        if now - t < MIN_HOLD {
            on.insert(name.clone());
        }
    }
    let hits = &anim.hits;
    let look = |id: &str| Look {
        lit: on.contains(id),
        age: hits.get(id).map(|t| now - t),
    };

    let (response, painter) = ui.allocate_painter(vec2(ui.available_width(), height), Sense::hover());
    let area = response.rect;
    draw_scene(&painter, area);

    let muted = Color32::from_gray(200);
    if !cfg.enabled {
        painter.text(area.center(), Align2::CENTER_CENTER, "Overlay desactivado", FontId::proportional(20.0), muted);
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

    let pad = 0.65;
    let header = if cfg.show_header { 0.9 } else { 0.0 };
    let margin = 18.0;
    let u = ((area.width() - 2.0 * margin) / (w_units + 2.0 * pad))
        .min((area.height() - 2.0 * margin) / (h_units + header + 2.0 * pad + 0.4))
        .min(44.0 * cfg.scale)
        .max(6.0);

    let panel_size = vec2((w_units + 2.0 * pad) * u, (h_units + header + 2.0 * pad) * u);
    let panel = Rect::from_min_size(
        pos2(area.left() + margin, area.bottom() - margin - panel_size.y),
        panel_size,
    );
    draw_panel(&painter, cfg, panel, u, now);

    if cfg.show_header {
        draw_header(&painter, cfg, panel, pad, u, now, kpm, total);
    }

    let top = panel.top() + (pad + header) * u;
    let mut x = panel.left() + pad * u;

    if show_kb {
        let kb_top = top + (h_units - kb_h) * u;
        for k in &keys {
            let rect = Rect::from_min_size(pos2(x + k.x * u, kb_top + k.y * u), vec2(k.w * u, u));
            draw_key(&painter, cfg, rect, k.label, look(k.label), u, now);
        }
        x += (kb_w + MOUSE_GAP) * u;
    }

    if cfg.show_mouse {
        let mouse = Rect::from_min_size(pos2(x, top + (h_units - MOUSE_H) * u), vec2(MOUSE_W * u, MOUSE_H * u));
        draw_mouse(&painter, cfg, mouse, u, now, &look);
    }

    if cfg.show_joystick {
        let mut names: Vec<&String> = on.iter().filter(|n| n.starts_with("JOY")).collect();
        names.sort();
        let mut y = panel.bottom();
        for name in names {
            let galley = painter.layout_no_wrap(name.clone(), FontId::proportional(0.24 * u), lit_text(cfg.accent));
            let size = galley.size() + vec2(0.4 * u, 0.14 * u);
            let chip = Rect::from_min_size(pos2(panel.right() + 0.3 * u, y - size.y), size);
            draw_glow(&painter, cfg.accent2, chip, size.y / 2.0, u, cfg.glow);
            gradient_rrect(&painter, chip, size.y / 2.0, rgb(cfg.accent), rgb(cfg.accent2));
            painter.galley(chip.center() - galley.size() / 2.0, galley, Color32::WHITE);
            y -= size.y + 0.12 * u;
        }
    }
}

/// Fondo que imita una escena de juego, para juzgar el overlay como en OBS.
fn draw_scene(p: &Painter, area: Rect) {
    let sky = Rect::from_min_max(area.min, pos2(area.right(), area.top() + area.height() * 0.62));
    p.rect_filled(area, 8.0, Color32::from_rgb(51, 64, 47));
    gradient_rrect(p, sky, 8.0, Color32::from_rgb(58, 90, 122), Color32::from_rgb(98, 118, 96));
    let hills = Rect::from_min_max(pos2(area.left(), sky.bottom() - 6.0), area.max);
    gradient_rrect(p, hills, 8.0, Color32::from_rgb(70, 85, 63), Color32::from_rgb(40, 50, 37));
}

fn draw_panel(p: &Painter, cfg: &Config, panel: Rect, u: f32, now: f64) {
    let a = cfg.panel_opacity;
    let clip = p.with_clip_rect(panel.expand(1.0));
    let t = now as f32;

    match (cfg.panel, cfg.theme) {
        (Panel::NoPanel, _) => return,
        (_, Theme::Pixel) => {
            let px = 0.09 * u;
            p.rect_filled(panel.translate(vec2(px * 2.5, px * 2.5)), 0.0, black(128));
            p.rect_filled(panel, 0.0, Color32::from_rgba_unmultiplied(18, 14, 34, (a * 255.0) as u8));
            pixel_frame(p, panel, px, rgb(cfg.text_color));
        }
        (_, Theme::Glass) => {
            p.rect_filled(panel.translate(vec2(0.0, 0.3 * u)).expand(0.1 * u), 0.4 * u, black(60));
            p.rect_filled(panel, 0.4 * u, Color32::from_rgba_unmultiplied(22, 26, 48, (a * 0.9 * 255.0).min(200.0) as u8));
            // Auroras: manchas de color suaves que se mueven.
            let blobs = [
                (0.3, 0.4, cfg.accent2, 0.0_f32),
                (0.68, 0.58, [110, 200, 255], 2.0),
                (0.48, 0.8, [160, 110, 255], 4.0),
            ];
            for (bx, by, color, phase) in blobs {
                let c = pos2(
                    panel.left() + panel.width() * (bx + 0.06 * (t * 0.4 + phase).sin()),
                    panel.top() + panel.height() * (by + 0.05 * (t * 0.3 + phase).cos()),
                );
                radial_glow(&clip, c, panel.height() * 0.5, rgba(color, 0.32));
            }
            gradient_rrect(
                p,
                panel,
                0.4 * u,
                white((a * 0.2 * 255.0) as u8),
                white((a * 0.04 * 255.0) as u8),
            );
            p.rect_stroke(panel, 0.4 * u, Stroke::new(1.0_f32, white(90)));
            draw_ring(p, cfg, panel, 0.4 * u, now, true);
            return;
        }
        (Panel::Hud, _) => {
            p.rect_filled(panel.translate(vec2(0.0, 0.3 * u)).expand(0.1 * u), 0.32 * u, black(70));
            draw_glow(p, cfg.accent, panel, 0.32 * u, u, cfg.glow * 0.35);
            gradient_rrect(
                p,
                panel,
                0.32 * u,
                Color32::from_rgba_unmultiplied(16, 20, 46, (a * 255.0) as u8),
                Color32::from_rgba_unmultiplied(5, 6, 18, (a * 255.0) as u8),
            );
            p.rect_stroke(panel, 0.32 * u, Stroke::new(1.0_f32, rgba(cfg.accent, 0.35)));
        }
        (Panel::Soft, _) => {
            p.rect_filled(panel.translate(vec2(0.0, 0.3 * u)).expand(0.1 * u), 0.4 * u, black(70));
            gradient_rrect(
                p,
                panel,
                0.4 * u,
                Color32::from_rgba_unmultiplied(34, 36, 46, (a * 255.0) as u8),
                Color32::from_rgba_unmultiplied(12, 12, 17, (a * 255.0) as u8),
            );
            p.rect_stroke(panel, 0.4 * u, Stroke::new(1.0_f32, white(18)));
        }
    }

    match cfg.theme {
        Theme::Neon => {
            // Cuadrícula que avanza.
            let step = 0.5 * u;
            let offset = (t * step / 6.0) % step;
            let mut y = panel.top() + offset;
            while y < panel.bottom() {
                clip.line_segment([pos2(panel.left(), y), pos2(panel.right(), y)], Stroke::new(1.0_f32, rgba(cfg.accent, 0.045)));
                y += step;
            }
            let mut x = panel.left();
            while x < panel.right() {
                clip.line_segment([pos2(x, panel.top()), pos2(x, panel.bottom())], Stroke::new(1.0_f32, rgba(cfg.accent, 0.045)));
                x += step;
            }
            draw_scanlines(&clip, panel);
            // Línea de escaneo que baja.
            let band_h = panel.height() * 0.35;
            let y = panel.top() - band_h + ((t / 3.5) % 1.0) * (panel.height() + band_h);
            let band = Rect::from_min_size(pos2(panel.left(), y), vec2(panel.width(), band_h / 2.0));
            gradient_rrect(&clip, band, 0.0, rgba(cfg.accent, 0.0), rgba(cfg.accent, 0.12));
            gradient_rrect(&clip, band.translate(vec2(0.0, band_h / 2.0)), 0.0, rgba(cfg.accent, 0.12), rgba(cfg.accent, 0.0));
            draw_brackets(p, cfg, panel, u);
            draw_ring(p, cfg, panel, 0.32 * u, now, false);
        }
        Theme::Mono => {
            // Fibra de carbono.
            let cell = 10.0;
            let mut row = 0;
            let mut y = panel.top();
            while y < panel.bottom() {
                let mut col = 0;
                let mut x = panel.left();
                while x < panel.right() {
                    let light = (row + col) % 2 == 0;
                    let alpha = (a * if light { 70.0 } else { 25.0 }) as u8;
                    clip.rect_filled(Rect::from_min_size(pos2(x, y), vec2(cell * 0.5, cell)), 0.0, Color32::from_rgba_unmultiplied(48, 48, 52, alpha));
                    clip.rect_filled(Rect::from_min_size(pos2(x + cell * 0.5, y), vec2(cell * 0.5, cell)), 0.0, Color32::from_rgba_unmultiplied(48, 48, 52, alpha / 3));
                    x += cell;
                    col += 1;
                }
                y += cell;
                row += 1;
            }
            // Tira RGB animada.
            let strip = Rect::from_min_max(
                pos2(panel.left() + panel.width() * 0.07, panel.bottom() - 2.0),
                pos2(panel.right() - panel.width() * 0.07, panel.bottom() + 2.0),
            );
            let segments = 48;
            for i in 0..segments {
                let f = i as f32 / segments as f32;
                let hue = (f + t / 2.5).fract();
                let color: Color32 = Hsva::new(hue, 1.0, 1.0, 1.0).into();
                let seg = Rect::from_min_size(
                    pos2(strip.left() + strip.width() * f, strip.top()),
                    vec2(strip.width() / segments as f32 + 0.5, strip.height()),
                );
                p.rect_filled(seg.expand(3.0), 3.0, color.gamma_multiply(0.15));
                p.rect_filled(seg, 0.0, color);
            }
        }
        Theme::Pixel => draw_scanlines(&clip, panel),
        Theme::Arcade => {
            // Estrellas que se desplazan.
            for i in 0..40 {
                let seed = i as u64 * 7919;
                let sx = (rand01(seed) - t / 30.0).rem_euclid(1.0);
                let sy = rand01(seed + 1);
                let pos = pos2(panel.left() + sx * panel.width(), panel.top() + sy * panel.height());
                clip.circle_filled(pos, 0.6 + rand01(seed + 2) * 1.0, white((90.0 + rand01(seed + 3) * 120.0) as u8));
            }
            // Luces de marquesina que se persiguen.
            let spacing = 16.0;
            let phase = ((t / 0.3) as i64 % 2) as usize;
            let mut x = panel.left() + 12.0;
            let mut i = 0;
            while x < panel.right() - 8.0 {
                let on = (i + phase) % 2 == 0;
                let color = if on { rgb(cfg.accent2) } else { rgba(cfg.accent2, 0.25) };
                for y in [panel.top() + 9.0, panel.bottom() - 9.0] {
                    if on {
                        p.circle_filled(pos2(x, y), 5.0, rgba(cfg.accent2, 0.25));
                    }
                    p.circle_filled(pos2(x, y), 2.3, color);
                }
                x += spacing;
                i += 1;
            }
            draw_brackets(p, cfg, panel, u);
        }
        Theme::Minimal | Theme::Glass => {}
    }
}

fn draw_scanlines(p: &Painter, panel: Rect) {
    let mut y = panel.top();
    while y < panel.bottom() {
        p.line_segment([pos2(panel.left(), y), pos2(panel.right(), y)], Stroke::new(1.0_f32, black(45)));
        y += 3.0;
    }
}

fn draw_brackets(p: &Painter, cfg: &Config, panel: Rect, u: f32) {
    if cfg.panel != Panel::Hud {
        return;
    }
    let len = 0.9 * u;
    let a = Stroke::new(3.0_f32, rgb(cfg.accent));
    let b = Stroke::new(3.0_f32, rgb(cfg.accent2));
    let (l, t, r, btm) = (panel.left() - 2.0, panel.top() - 2.0, panel.right() + 2.0, panel.bottom() + 2.0);
    p.line_segment([pos2(l, t + len), pos2(l, t)], a);
    p.line_segment([pos2(l, t), pos2(l + len, t)], a);
    p.line_segment([pos2(r, btm - len), pos2(r, btm)], b);
    p.line_segment([pos2(r, btm), pos2(r - len, btm)], b);
}

/// Destello que recorre el borde del panel.
fn draw_ring(p: &Painter, cfg: &Config, panel: Rect, radius: f32, now: f64, iridescent: bool) {
    let points = rounded_points(panel, radius);
    let n = points.len();
    let head = ((now / 5.0).fract() * n as f64) as usize;
    let tail = n / 5;
    for k in 0..tail {
        let i = (head + n - k) % n;
        let j = (i + 1) % n;
        let fade = 1.0 - k as f32 / tail as f32;
        let color = if iridescent {
            Color32::from(Hsva::new((i as f32 / n as f32 + now as f32 / 5.0).fract(), 0.45, 1.0, fade))
        } else {
            rgba(cfg.accent, fade)
        };
        p.line_segment([points[i], points[j]], Stroke::new(2.0_f32, color));
        // Segundo destello del color secundario, en el lado opuesto.
        let i2 = (i + n / 2) % n;
        let j2 = (i2 + 1) % n;
        let color2 = if iridescent { color } else { rgba(cfg.accent2, fade) };
        p.line_segment([points[i2], points[j2]], Stroke::new(2.0_f32, color2));
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_header(p: &Painter, cfg: &Config, panel: Rect, pad: f32, u: f32, now: f64, kpm: u64, total: u64) {
    let y = panel.top() + pad * u + 0.2 * u;
    let x0 = panel.left() + pad * u;
    let text = rgb(cfg.text_color);
    let pixel = cfg.theme == Theme::Pixel;

    // Logo: rombo que gira (cuadrado en Pixel, círculo en Elegante).
    let c = pos2(x0 + 0.16 * u, y);
    match cfg.theme {
        Theme::Minimal => {
            p.circle_filled(c, 0.1 * u, rgb(cfg.accent));
        }
        Theme::Pixel => {
            p.rect_filled(Rect::from_center_size(c, vec2(0.28 * u, 0.28 * u)), 0.0, rgb(cfg.accent));
        }
        _ => {
            let angle = (now as f32 / 6.0) * std::f32::consts::TAU + std::f32::consts::FRAC_PI_4;
            let r = 0.17 * u;
            p.circle_filled(c, 0.3 * u, rgba(cfg.accent, 0.12 * cfg.glow));
            let pts: Vec<Pos2> = (0..4)
                .map(|i| {
                    let a = angle + i as f32 * std::f32::consts::FRAC_PI_2;
                    c + vec2(a.cos(), a.sin()) * r
                })
                .collect();
            p.add(Shape::convex_polygon(pts, rgb(cfg.accent), Stroke::new(1.0_f32, rgb(cfg.accent2))));
        }
    }

    let name_font = if pixel { FontId::monospace(0.24 * u) } else { FontId::proportional(0.3 * u) };
    let name_color = match cfg.theme {
        Theme::Neon | Theme::Arcade => rgb(cfg.accent),
        _ => text,
    };
    let name_rect = p.text(pos2(x0 + 0.42 * u, y), Align2::LEFT_CENTER, "PIXELPILOT", name_font, name_color);

    // Insignia LIVE que pulsa.
    let pulse = 0.75 + 0.25 * (now as f32 * 4.5).sin();
    let badge_font = FontId::proportional(0.17 * u);
    let galley = p.layout_no_wrap("LIVE".to_string(), badge_font, Color32::WHITE);
    let badge = Rect::from_min_size(
        pos2(name_rect.right() + 0.2 * u, y - (galley.size().y + 0.08 * u) / 2.0),
        galley.size() + vec2(0.24 * u, 0.08 * u),
    );
    if cfg.theme == Theme::Minimal {
        p.rect_stroke(badge, 0.08 * u, Stroke::new(1.0_f32, rgba(cfg.text_color, 0.4)));
        p.galley(badge.center() - galley.size() / 2.0, galley, text);
    } else {
        let red = Color32::from_rgb(255, 45, 85);
        let fill = if pixel { rgb(cfg.accent2) } else { red.gamma_multiply(pulse) };
        if !pixel {
            draw_glow(p, [255, 45, 85], badge, 0.08 * u, u, 0.5 * pulse);
        }
        p.rect_filled(badge, if pixel { 0.0 } else { 0.08 * u }, fill);
        let color = if pixel { Color32::BLACK } else { Color32::WHITE };
        p.galley(badge.center() - galley.size() / 2.0, galley, color);
    }

    // Estadísticas: KPM y TOTAL.
    let value_font = if pixel { FontId::monospace(0.24 * u) } else { FontId::proportional(0.32 * u) };
    let label_font = FontId::proportional(0.14 * u);
    let right = panel.right() - pad * u;
    let total_rect = p.text(pos2(right, y + 0.08 * u), Align2::RIGHT_CENTER, format!("{total:04}"), value_font.clone(), rgb(cfg.accent2));
    p.text(pos2(right, total_rect.top() - 0.02 * u), Align2::RIGHT_BOTTOM, "TOTAL", label_font.clone(), rgba(cfg.text_color, 0.6));
    let kpm_right = total_rect.left() - 0.4 * u;
    let kpm_rect = p.text(pos2(kpm_right, y + 0.08 * u), Align2::RIGHT_CENTER, kpm.to_string(), value_font, rgb(cfg.accent));
    p.text(pos2(kpm_right, kpm_rect.top() - 0.02 * u), Align2::RIGHT_BOTTOM, "KPM", label_font, rgba(cfg.text_color, 0.6));

    if cfg.theme == Theme::Minimal {
        let line_y = y + 0.42 * u;
        p.line_segment([pos2(x0, line_y), pos2(right, line_y)], Stroke::new(1.0_f32, rgba(cfg.text_color, 0.12)));
    }
}

fn key_rounding(style: KeyStyle, u: f32) -> f32 {
    match style {
        KeyStyle::Solid => 0.18 * u,
        KeyStyle::Flat => 0.22 * u,
        KeyStyle::Outline => 0.2 * u,
        KeyStyle::Pixel => 0.0,
        KeyStyle::Glass => 0.26 * u,
    }
}

fn draw_key(p: &Painter, cfg: &Config, rect: Rect, label: &str, look: Look, u: f32, now: f64) {
    let style = cfg.key_style;
    let lit = look.lit;
    let progress = look.progress(EFFECT_SECONDS);
    let mut r = rect;
    if let (Effect::Pop, Some(t)) = (cfg.effect, progress) {
        r = scaled(r, 1.0 + 0.25 * (1.0 - t));
    }
    if lit && style == KeyStyle::Flat {
        r = scaled(r, 0.96);
    }
    let round = key_rounding(style, u);
    let key = cfg.key_color;

    if lit {
        let extra = match (cfg.effect, progress) {
            (Effect::Glow, Some(t)) => 1.3 * (1.0 - t),
            _ => 0.0,
        };
        let glow_rect = if style == KeyStyle::Solid { r.translate(vec2(0.0, 0.07 * u)) } else { r };
        draw_glow(p, cfg.accent, glow_rect, round, u, cfg.glow + extra);
    }

    match style {
        KeyStyle::Solid => {
            if lit {
                r = r.translate(vec2(0.0, 0.07 * u));
                p.rect_filled(r.translate(vec2(0.0, 0.02 * u)), round, black(150));
                gradient_rrect(p, r, round, rgb(cfg.accent), rgb(cfg.accent2));
                gradient_rrect(p, top_part(r, 0.45), round, white(95), white(0));
            } else {
                p.rect_filled(r.translate(vec2(0.0, 0.16 * u)).expand(0.03 * u), round, black(60));
                p.rect_filled(r.translate(vec2(0.0, 0.09 * u)), round, black(155));
                gradient_rrect(p, r, round, shade(key, 0.12), shade(key, -0.32));
            }
            let inner = if cfg.theme == Theme::Arcade {
                // Brillo de botón laqueado.
                Rect::from_min_max(
                    pos2(r.left() + r.width() * 0.1, r.top() + r.height() * 0.06),
                    pos2(r.right() - r.width() * 0.1, r.top() + r.height() * 0.48),
                )
            } else {
                Rect::from_min_max(
                    pos2(r.left() + r.width() * 0.09, r.top() + r.height() * 0.07),
                    pos2(r.right() - r.width() * 0.09, r.bottom() - r.height() * 0.2),
                )
            };
            let (a, b) = match (cfg.theme == Theme::Arcade, lit) {
                (true, _) => (white(85), white(0)),
                (false, true) => (white(70), white(0)),
                (false, false) => (shade(key, 0.2), shade(key, -0.06)),
            };
            gradient_rrect(p, inner, round * 0.72, a, b);
            p.line_segment(
                [pos2(r.left() + round, r.top() + 0.6), pos2(r.right() - round, r.top() + 0.6)],
                Stroke::new(1.0_f32, white(if lit { 160 } else { 55 })),
            );
        }
        KeyStyle::Flat => {
            p.rect_filled(r.translate(vec2(0.0, 0.08 * u)).expand(0.02 * u), round, black(90));
            if lit {
                gradient_rrect(p, r, round, rgb(cfg.accent), rgb(cfg.accent2));
                gradient_rrect(p, top_part(r, 0.5), round, white(64), white(0));
                p.rect_stroke(r, round, Stroke::new(1.0_f32, white(115)));
            } else {
                gradient_rrect(p, r, round, shade(key, 0.08), shade(key, -0.22));
                p.rect_stroke(r, round, Stroke::new(1.0_f32, white(20)));
            }
        }
        KeyStyle::Outline => {
            if lit {
                gradient_rrect(p, r, round, rgb(cfg.accent), rgb(cfg.accent2));
            } else {
                gradient_rrect(p, r, round, rgba(cfg.text_color, 0.07), rgba(cfg.text_color, 0.0));
            }
            let stroke = if lit { rgb(cfg.accent) } else { rgba(cfg.text_color, 0.55) };
            p.rect_stroke(r, round, Stroke::new(1.5_f32, stroke));
        }
        KeyStyle::Pixel => {
            let px = 0.07 * u;
            if lit {
                r = r.translate(vec2(px, px));
            }
            let shadow = if lit { vec2(px * 0.8, px * 1.2) } else { vec2(px * 2.0, px * 2.6) };
            p.rect_filled(r.translate(shadow).expand(px), 0.0, black(150));
            if lit {
                let split = r.top() + r.height() * 0.58;
                p.rect_filled(Rect::from_min_max(r.min, pos2(r.right(), split)), 0.0, rgb(cfg.accent));
                p.rect_filled(Rect::from_min_max(pos2(r.left(), split), r.max), 0.0, rgb(cfg.accent2));
            } else {
                p.rect_filled(r, 0.0, rgb(key));
            }
            pixel_frame(p, r, px, rgb(cfg.text_color));
            p.rect_filled(
                Rect::from_min_size(pos2(r.left() + px, r.top() + px), vec2(px * 2.0, px * 2.0)),
                0.0,
                white(if lit { 150 } else { 70 }),
            );
        }
        KeyStyle::Glass => {
            p.rect_filled(r.translate(vec2(0.0, 0.12 * u)).expand(0.04 * u), round, black(45));
            if lit {
                gradient_rrect(p, r, round, rgba(cfg.accent, 0.95), rgba(cfg.accent2, 0.85));
            } else {
                gradient_rrect(p, r, round, white(34), white(8));
            }
            let sheen = Rect::from_min_max(
                pos2(r.left() + r.width() * 0.07, r.top() + r.height() * 0.05),
                pos2(r.right() - r.width() * 0.07, r.top() + r.height() * 0.47),
            );
            gradient_rrect(p, sheen, round * 0.8, white(96), white(0));
            p.rect_stroke(r, round, Stroke::new(1.0_f32, white(if lit { 215 } else { 102 })));
        }
    }

    if cfg.theme == Theme::Minimal {
        let (inset, color) = if lit { (0.2, lit_text(cfg.accent)) } else { (0.3, rgba(cfg.text_color, 0.2)) };
        let y = r.bottom() - r.height() * 0.11;
        p.line_segment(
            [pos2(r.left() + r.width() * inset, y), pos2(r.right() - r.width() * inset, y)],
            Stroke::new(2.0_f32, color),
        );
    }

    if let (Effect::Ripple, Some(t)) = (cfg.effect, progress) {
        let e = t * 0.22 * u;
        p.rect_stroke(r.expand(e), round + e, Stroke::new(2.0_f32, rgba(cfg.accent2, 1.0 - t)));
    }

    if let (Effect::Burst, Some(t), Some(age)) = (cfg.effect, look.progress(BURST_SECONDS), look.age) {
        let seed = hash_str(label) ^ ((now - age) * 1000.0) as u64;
        let eased = 1.0 - (1.0 - t).powi(2);
        let alpha = if t < 0.6 { 1.0 } else { 1.0 - (t - 0.6) / 0.4 };
        for i in 0..9 {
            let angle = (i as f32 / 9.0) * std::f32::consts::TAU + rand01(seed + i) * 0.5;
            let dist = (0.85 + rand01(seed + 100 + i) * 0.6) * u * eased;
            let c = r.center() + vec2(angle.cos(), angle.sin()) * dist;
            let color = if i % 2 == 1 { cfg.accent } else { cfg.accent2 };
            let size = 0.09 * u * (0.7 - 0.25 * t);
            if style == KeyStyle::Pixel {
                p.rect_filled(Rect::from_center_size(c, vec2(size * 2.2, size * 2.2)), 0.0, rgba(color, alpha));
            } else {
                p.circle_filled(c, size * 2.0, rgba(color, alpha * 0.25));
                p.circle_filled(c, size, rgba(color, alpha));
            }
        }
    }

    let font = match (style, cfg.theme) {
        (KeyStyle::Pixel, _) | (_, Theme::Pixel) => FontId::monospace(0.24 * u),
        (_, Theme::Mono) => FontId::proportional(0.36 * u),
        _ => FontId::proportional(0.3 * u),
    };
    let color = if lit { lit_text(cfg.accent) } else { rgb(cfg.text_color) };
    if style == KeyStyle::Glass && !lit {
        p.text(r.center() + vec2(0.0, 1.0), Align2::CENTER_CENTER, label, font.clone(), black(90));
    }
    p.text(r.center(), Align2::CENTER_CENTER, label, font, color);
}

fn draw_mouse(p: &Painter, cfg: &Config, m: Rect, u: f32, now: f64, look: &dyn Fn(&str) -> Look) {
    let style = cfg.key_style;
    let key = cfg.key_color;
    let body_radius = 1.15 * u;
    let line = rgba(cfg.text_color, 0.45);

    // Cable.
    let start = pos2(m.center().x, m.top() + 0.05 * u);
    p.add(CubicBezierShape::from_points_stroke(
        [
            start,
            pos2(start.x, start.y - 0.25 * u),
            pos2(start.x + 0.15 * u, start.y - 0.45 * u),
            pos2(start.x + 0.45 * u, start.y - 0.62 * u),
        ],
        false,
        Color32::TRANSPARENT,
        Stroke::new(0.07 * u, rgba(cfg.text_color, 0.35)),
    ));

    // Cuerpo con sombra y sombreado.
    p.rect_filled(m.translate(vec2(0.0, 0.15 * u)), body_radius, black(90));
    match style {
        KeyStyle::Outline => {}
        KeyStyle::Glass => gradient_rrect(p, m, body_radius, white(45), white(15)),
        KeyStyle::Pixel => {
            p.rect_filled(m, body_radius, rgb(key));
        }
        _ => gradient_rrect(p, m, body_radius, shade(key, 0.16), shade(key, -0.4)),
    }
    let body_stroke = if style == KeyStyle::Pixel { Stroke::new(3.5_f32, rgb(cfg.text_color)) } else { Stroke::new(1.5_f32, line) };
    p.rect_stroke(m, body_radius, body_stroke);

    // Agarres laterales.
    let grip = Stroke::new(1.2_f32, rgba(cfg.text_color, 0.22));
    for (x0, dx) in [(m.left() + 0.12 * u, -0.08 * u), (m.right() - 0.12 * u, 0.08 * u)] {
        p.add(CubicBezierShape::from_points_stroke(
            [
                pos2(x0, m.top() + 1.9 * u),
                pos2(x0 + dx, m.top() + 2.3 * u),
                pos2(x0 + dx, m.top() + 2.75 * u),
                pos2(x0 - dx * 0.5, m.top() + 3.1 * u),
            ],
            false,
            Color32::TRANSPARENT,
            grip,
        ));
    }

    let part = |rect: Rect, rounding: Rounding, id: &str| {
        let l = look(id);
        if l.lit {
            draw_glow(p, cfg.accent, rect, rounding.nw.max(rounding.ne), u, cfg.glow);
            p.rect_filled(rect, rounding, rgb(cfg.accent));
            let lower = Rect::from_min_max(pos2(rect.left(), rect.center().y), rect.max);
            p.rect_filled(lower, Rounding { nw: 0.0, ne: 0.0, sw: rounding.sw, se: rounding.se }, rgba(cfg.accent2, 0.85));
            p.rect_stroke(rect, rounding, Stroke::new(1.0_f32, Color32::WHITE));
        } else {
            p.rect_filled(rect, rounding, white(6));
            p.rect_stroke(rect, rounding, Stroke::new(1.0_f32, rgba(cfg.text_color, 0.3)));
        }
    };

    let inset = 0.12 * u;
    let mid = m.center().x;
    let split = m.top() + 0.41 * m.height();
    part(
        Rect::from_min_max(pos2(m.left() + inset, m.top() + inset), pos2(mid - 0.06 * u, split)),
        Rounding { nw: 1.05 * u, ne: 0.0, sw: 0.0, se: 0.0 },
        "MOUSE L",
    );
    part(
        Rect::from_min_max(pos2(mid + 0.06 * u, m.top() + inset), pos2(m.right() - inset, split)),
        Rounding { nw: 0.0, ne: 1.05 * u, sw: 0.0, se: 0.0 },
        "MOUSE R",
    );

    // Rueda: subir / clic / bajar, con estrías.
    let ww = 0.36 * u;
    let wheel_top = m.top() + 0.33 * u;
    let up = Rect::from_min_size(pos2(mid - ww / 2.0, wheel_top), vec2(ww, 0.38 * u));
    let click = Rect::from_min_size(pos2(mid - ww / 2.0, wheel_top + 0.38 * u), vec2(ww, 0.26 * u));
    let down = Rect::from_min_size(pos2(mid - ww / 2.0, wheel_top + 0.64 * u), vec2(ww, 0.38 * u));
    part(up, Rounding { nw: ww / 2.0, ne: ww / 2.0, sw: 0.0, se: 0.0 }, "WHEEL UP");
    part(down, Rounding { nw: 0.0, ne: 0.0, sw: ww / 2.0, se: ww / 2.0 }, "WHEEL DOWN");
    part(click, Rounding::ZERO, "MOUSE M");
    for f in [0.35, 0.65] {
        let y = click.top() + click.height() * f;
        p.line_segment([pos2(click.left() + 2.0, y), pos2(click.right() - 2.0, y)], Stroke::new(1.0_f32, rgba(cfg.text_color, 0.35)));
    }
    let arrow = |rect: Rect, pointing_up: bool, id: &str| {
        let c = rect.center();
        let s = 0.09 * u;
        let pts: Vec<Pos2> = if pointing_up {
            vec![pos2(c.x, c.y - s), pos2(c.x + s, c.y + s * 0.7), pos2(c.x - s, c.y + s * 0.7)]
        } else {
            vec![pos2(c.x, c.y + s), pos2(c.x + s, c.y - s * 0.7), pos2(c.x - s, c.y - s * 0.7)]
        };
        let color = if look(id).lit { Color32::WHITE } else { rgba(cfg.text_color, 0.55) };
        p.add(Shape::convex_polygon(pts, color, Stroke::NONE));
    };
    arrow(up, true, "WHEEL UP");
    arrow(down, false, "WHEEL DOWN");

    // Botones laterales 4 y 5.
    let side_w = 0.24 * u;
    let side_h = 0.55 * u;
    let side_round = Rounding { nw: side_w / 2.0, ne: side_w / 2.0, sw: side_w / 2.0, se: side_w / 2.0 };
    part(
        Rect::from_min_size(pos2(m.left() - 0.12 * u, m.top() + 1.8 * u), vec2(side_w, side_h)),
        side_round,
        "MOUSE 4",
    );
    part(
        Rect::from_min_size(pos2(m.left() - 0.12 * u, m.top() + 2.45 * u), vec2(side_w, side_h)),
        side_round,
        "MOUSE 5",
    );

    // LED que pulsa.
    let pulse = 0.65 + 0.35 * (now as f32 * std::f32::consts::TAU / 2.4).cos();
    let led = Rect::from_center_size(pos2(mid, m.top() + 3.07 * u), vec2(0.46 * u, 0.13 * u));
    draw_glow(p, cfg.accent, led, 0.07 * u, u, 0.8 * pulse * cfg.glow.max(0.3));
    p.rect_filled(led, 0.07 * u, rgba(cfg.accent, pulse));
}
