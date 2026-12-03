//! Opciones del overlay: tipo, colores, efectos, qué teclas y elementos se ven.
//! Se guardan en %APPDATA%\PixelPilot\config.json y el overlay las lee en /config.

use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::PathBuf;

/// Filas del teclado: (texto, ancho en unidades de tecla).
pub const ROWS: &[&[(&str, f32)]] = &[
    &[("`", 1.0), ("1", 1.0), ("2", 1.0), ("3", 1.0), ("4", 1.0), ("5", 1.0)],
    &[("TAB", 1.5), ("Q", 1.0), ("W", 1.0), ("E", 1.0), ("R", 1.0), ("T", 1.0)],
    &[("CAPS", 1.75), ("A", 1.0), ("S", 1.0), ("D", 1.0), ("F", 1.0), ("G", 1.0)],
    &[("SHIFT", 2.25), ("Z", 1.0), ("X", 1.0), ("C", 1.0), ("V", 1.0), ("B", 1.0)],
    &[("CTRL", 1.25), ("ALT", 1.25), ("SPACE", 5.0)],
];

/// Separación entre teclas, en unidades de tecla.
pub const GAP: f32 = 0.12;

pub const KEYS_WASD: &[&str] = &["W", "A", "S", "D", "SHIFT", "CTRL", "SPACE"];
pub const KEYS_FPS: &[&str] = &[
    "1", "2", "3", "4", "5", "TAB", "Q", "W", "E", "R", "A", "S", "D", "F", "SHIFT", "C",
    "CTRL", "SPACE",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    Neon,
    Minimal,
    Mono,
    Pixel,
    Glass,
    Arcade,
}

impl Theme {
    pub const ALL: [Theme; 6] = [
        Theme::Neon,
        Theme::Minimal,
        Theme::Mono,
        Theme::Pixel,
        Theme::Glass,
        Theme::Arcade,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Theme::Neon => "Cyber HUD",
            Theme::Minimal => "Elegante",
            Theme::Mono => "Carbono RGB",
            Theme::Pixel => "Pixel Retro",
            Theme::Glass => "Cristal Aurora",
            Theme::Arcade => "Arcade",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Theme::Neon => "Cuadrícula animada, escaneo y borde de luz giratorio",
            Theme::Minimal => "Teclas oscuras pulidas con línea indicadora",
            Theme::Mono => "Fibra de carbono, tira RGB y teclas arcoíris",
            Theme::Pixel => "Marco pixelado, pantalla CRT y fuente de 8 bits",
            Theme::Glass => "Vidrio con auroras de color y borde iridiscente",
            Theme::Arcade => "Estrellas, luces de marquesina y chispas",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KeyStyle {
    Solid,
    Flat,
    Outline,
    Pixel,
    Glass,
}

impl KeyStyle {
    pub const ALL: [(KeyStyle, &'static str); 5] = [
        (KeyStyle::Solid, "Tecla 3D"),
        (KeyStyle::Flat, "Plana"),
        (KeyStyle::Outline, "Contorno"),
        (KeyStyle::Pixel, "Pixel"),
        (KeyStyle::Glass, "Cristal"),
    ];
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Panel {
    Hud,
    Soft,
    #[serde(rename = "none")]
    NoPanel,
}

impl Panel {
    pub const ALL: [(Panel, &'static str); 3] = [
        (Panel::Hud, "HUD con esquinas"),
        (Panel::Soft, "Fondo suave"),
        (Panel::NoPanel, "Sin fondo"),
    ];
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effect {
    Ripple,
    Pop,
    Glow,
    Burst,
    #[serde(rename = "none")]
    NoEffect,
}

impl Effect {
    pub const ALL: [(Effect, &'static str); 5] = [
        (Effect::Ripple, "Anillo"),
        (Effect::Pop, "Rebote"),
        (Effect::Glow, "Destello"),
        (Effect::Burst, "Partículas"),
        (Effect::NoEffect, "Ninguno"),
    ];
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub enabled: bool,
    pub theme: Theme,
    pub key_style: KeyStyle,
    pub panel: Panel,
    pub accent: [u8; 3],
    pub accent2: [u8; 3],
    pub key_color: [u8; 3],
    pub text_color: [u8; 3],
    pub effect: Effect,
    /// Intensidad del brillo: 0 = sin brillo.
    pub glow: f32,
    /// Tamaño del overlay: 1 = normal.
    pub scale: f32,
    pub panel_opacity: f32,
    pub show_keyboard: bool,
    pub show_mouse: bool,
    pub show_joystick: bool,
    pub show_header: bool,
    pub hidden_keys: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        let mut cfg = Config {
            enabled: true,
            theme: Theme::Neon,
            key_style: KeyStyle::Solid,
            panel: Panel::Hud,
            accent: [0, 0, 0],
            accent2: [0, 0, 0],
            key_color: [0, 0, 0],
            text_color: [0, 0, 0],
            effect: Effect::Ripple,
            glow: 1.0,
            scale: 1.0,
            panel_opacity: 0.75,
            show_keyboard: true,
            show_mouse: true,
            show_joystick: true,
            show_header: true,
            hidden_keys: Vec::new(),
        };
        cfg.apply_theme(Theme::Neon);
        cfg
    }
}

impl Config {
    /// Aplica el estilo de un tipo de overlay. No toca qué teclas o elementos se ven.
    pub fn apply_theme(&mut self, theme: Theme) {
        self.theme = theme;
        let (key_style, panel, accent, accent2, key_color, text_color, effect, glow, opacity) =
            match theme {
                Theme::Neon => (
                    KeyStyle::Solid,
                    Panel::Hud,
                    [0, 229, 255],
                    [190, 75, 255],
                    [22, 27, 52],
                    [210, 225, 245],
                    Effect::Ripple,
                    1.1,
                    0.82,
                ),
                Theme::Minimal => (
                    KeyStyle::Flat,
                    Panel::Soft,
                    [245, 245, 250],
                    [148, 163, 184],
                    [30, 32, 40],
                    [226, 232, 240],
                    Effect::Pop,
                    0.5,
                    0.75,
                ),
                Theme::Mono => (
                    KeyStyle::Solid,
                    Panel::Soft,
                    [255, 40, 90],
                    [40, 120, 255],
                    [28, 28, 31],
                    [205, 205, 212],
                    Effect::Ripple,
                    1.0,
                    0.95,
                ),
                Theme::Pixel => (
                    KeyStyle::Pixel,
                    Panel::Soft,
                    [255, 214, 10],
                    [255, 95, 31],
                    [30, 24, 56],
                    [240, 240, 240],
                    Effect::Burst,
                    0.4,
                    0.9,
                ),
                Theme::Glass => (
                    KeyStyle::Glass,
                    Panel::Soft,
                    [255, 255, 255],
                    [255, 140, 230],
                    [255, 255, 255],
                    [255, 255, 255],
                    Effect::Glow,
                    0.9,
                    0.4,
                ),
                Theme::Arcade => (
                    KeyStyle::Solid,
                    Panel::Hud,
                    [255, 46, 136],
                    [255, 200, 40],
                    [44, 18, 64],
                    [255, 236, 170],
                    Effect::Burst,
                    1.3,
                    0.88,
                ),
            };
        self.key_style = key_style;
        self.panel = panel;
        self.accent = accent;
        self.accent2 = accent2;
        self.key_color = key_color;
        self.text_color = text_color;
        self.effect = effect;
        self.glow = glow;
        self.panel_opacity = opacity;
    }

    pub fn is_key_visible(&self, label: &str) -> bool {
        !self.hidden_keys.iter().any(|k| k == label)
    }

    pub fn toggle_key(&mut self, label: &str) {
        if self.is_key_visible(label) {
            self.hidden_keys.push(label.to_string());
        } else {
            self.hidden_keys.retain(|k| k != label);
        }
    }

    /// Deja visibles solo las teclas indicadas.
    pub fn show_only(&mut self, visible: &[&str]) {
        self.hidden_keys = all_labels()
            .filter(|label| !visible.contains(label))
            .map(String::from)
            .collect();
    }
}

pub fn all_labels() -> impl Iterator<Item = &'static str> {
    ROWS.iter().flat_map(|row| row.iter().map(|(label, _)| *label))
}

pub struct KeyPos {
    pub label: &'static str,
    pub x: f32,
    pub y: f32,
    pub w: f32,
}

/// Posición de las teclas visibles, en unidades de tecla. Las filas vacías se quitan y
/// el teclado se corre a la izquierda, así WASD solo no deja huecos.
/// Devuelve (teclas, ancho, alto). Es el mismo cálculo que hace el overlay en JavaScript.
pub fn layout(hidden: &[String]) -> (Vec<KeyPos>, f32, f32) {
    let mut keys = Vec::new();
    let mut y = 0.0;
    for row in ROWS {
        let mut x = 0.0;
        let mut any = false;
        for (label, w) in row.iter() {
            if !hidden.iter().any(|h| h == label) {
                keys.push(KeyPos { label, x, y, w: *w });
                any = true;
            }
            x += w + GAP;
        }
        if any {
            y += 1.0 + GAP;
        }
    }
    if keys.is_empty() {
        return (keys, 0.0, 0.0);
    }
    let min_x = keys.iter().map(|k| k.x).fold(f32::MAX, f32::min);
    let max_x = keys.iter().map(|k| k.x + k.w).fold(0.0, f32::max);
    for k in &mut keys {
        k.x -= min_x;
    }
    (keys, max_x - min_x, y - GAP)
}

pub fn rows_json() -> serde_json::Value {
    serde_json::Value::Array(
        ROWS.iter()
            .map(|row| {
                serde_json::Value::Array(
                    row.iter()
                        .map(|(label, w)| serde_json::json!([label, w]))
                        .collect(),
                )
            })
            .collect(),
    )
}

pub fn path() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("PixelPilot").join("config.json")
}

pub fn load() -> Config {
    fs::read_to_string(path())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn save(cfg: &Config) -> io::Result<()> {
    let path = path();
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let text = serde_json::to_string_pretty(cfg).map_err(io::Error::other)?;
    fs::write(path, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_neon() {
        let cfg = Config::default();
        assert_eq!(cfg.theme, Theme::Neon);
        assert_eq!(cfg.accent, [0, 229, 255]);
    }

    #[test]
    fn theme_keeps_visibility_options() {
        let mut cfg = Config::default();
        cfg.show_mouse = false;
        cfg.show_only(KEYS_WASD);
        cfg.apply_theme(Theme::Pixel);
        assert_eq!(cfg.key_style, KeyStyle::Pixel);
        assert!(!cfg.show_mouse);
        assert!(!cfg.is_key_visible("Q"));
        assert!(cfg.is_key_visible("W"));
    }

    #[test]
    fn toggle_key_hides_and_shows() {
        let mut cfg = Config::default();
        cfg.toggle_key("Q");
        assert!(!cfg.is_key_visible("Q"));
        cfg.toggle_key("Q");
        assert!(cfg.is_key_visible("Q"));
    }

    #[test]
    fn layout_compacts_hidden_keys() {
        let mut cfg = Config::default();
        cfg.show_only(&["W"]);
        let (keys, w, h) = layout(&cfg.hidden_keys);
        assert_eq!(keys.len(), 1);
        assert_eq!(keys[0].x, 0.0);
        assert_eq!(keys[0].y, 0.0);
        assert_eq!(w, 1.0);
        assert_eq!(h, 1.0);
    }

    #[test]
    fn layout_all_keys_has_five_rows() {
        let (keys, _, h) = layout(&[]);
        assert_eq!(keys.len(), all_labels().count());
        assert!((h - (5.0 + 4.0 * GAP)).abs() < 1e-4);
    }

    #[test]
    fn json_uses_names_the_overlay_expects() {
        let mut cfg = Config::default();
        cfg.panel = Panel::NoPanel;
        cfg.effect = Effect::NoEffect;
        let v = serde_json::to_value(&cfg).unwrap();
        assert_eq!(v["panel"], "none");
        assert_eq!(v["effect"], "none");
        assert_eq!(v["key_style"], "solid");
        assert_eq!(v["theme"], "neon");
        let mut burst = Config::default();
        burst.effect = Effect::Burst;
        assert_eq!(serde_json::to_value(&burst).unwrap()["effect"], "burst");
    }

    #[test]
    fn missing_fields_use_defaults() {
        let cfg: Config = serde_json::from_str(r#"{"show_mouse": false}"#).unwrap();
        assert!(!cfg.show_mouse);
        assert!(cfg.enabled);
        assert_eq!(cfg.theme, Theme::Neon);
    }
}
