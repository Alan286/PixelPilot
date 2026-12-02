//! Estado compartido entre los hilos de captura, el servidor y la ventana.

use crate::config::{self, Config};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard};

#[derive(Default)]
pub struct Shared {
    pressed: HashSet<String>,
    counts: HashMap<String, u64>,
    pub status_server: String,
    pub status_keyboard: String,
    pub status_joystick: String,
    pub status_update: String,
    /// Página del overlay descargada de GitHub; None = usar la incluida en el .exe.
    pub overlay_html: Option<String>,
    pub config: Config,
    /// Sube cada vez que cambia la configuración; el overlay la vuelve a pedir.
    pub config_version: u64,
}

pub type SharedState = Arc<Mutex<Shared>>;

impl Shared {
    /// Una tecla o botón presionado. La repetición automática del teclado no cuenta de nuevo.
    pub fn press(&mut self, name: &str) {
        if self.pressed.contains(name) {
            return;
        }
        self.pressed.insert(name.to_string());
        self.bump(name);
    }

    pub fn release(&mut self, name: &str) {
        self.pressed.remove(name);
    }

    /// Entradas sin "soltar", como cada tick de la rueda del mouse.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn flash(&mut self, name: &str) {
        self.bump(name);
    }

    fn bump(&mut self, name: &str) {
        *self.counts.entry(name.to_string()).or_insert(0) += 1;
    }

    pub fn set_config(&mut self, cfg: Config) {
        self.config = cfg;
        self.config_version += 1;
    }

    /// Copia de lo presionado y los contadores, para la vista previa.
    pub fn input_snapshot(&self) -> (HashSet<String>, HashMap<String, u64>) {
        (self.pressed.clone(), self.counts.clone())
    }

    /// Estado en JSON para la página del overlay.
    pub fn snapshot_json(&self) -> String {
        let mut pressed: Vec<&String> = self.pressed.iter().collect();
        pressed.sort();
        serde_json::json!({
            "pressed": pressed,
            "counts": self.counts,
            "v": self.config_version,
        })
        .to_string()
    }

    /// Configuración y filas del teclado para la página del overlay.
    pub fn config_json(&self) -> String {
        serde_json::json!({
            "config": self.config,
            "rows": config::rows_json(),
        })
        .to_string()
    }
}

/// Acceso al estado; si un hilo falló con el candado, se sigue usando el estado.
pub fn with<R>(state: &SharedState, f: impl FnOnce(&mut Shared) -> R) -> R {
    let mut guard: MutexGuard<'_, Shared> = state.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut guard)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn press_and_release() {
        let mut s = Shared::default();
        s.press("A");
        assert!(s.snapshot_json().contains("\"A\""));
        s.release("A");
        assert!(!s.pressed.contains("A"));
    }

    #[test]
    fn auto_repeat_is_not_counted() {
        let mut s = Shared::default();
        s.press("A");
        s.press("A");
        s.press("A");
        assert_eq!(s.counts["A"], 1);
    }

    #[test]
    fn every_real_press_is_counted_even_if_fast() {
        let mut s = Shared::default();
        for _ in 0..3 {
            s.press("A");
            s.release("A");
        }
        assert_eq!(s.counts["A"], 3);
    }

    #[test]
    fn wheel_flash_is_counted_but_not_pressed() {
        let mut s = Shared::default();
        s.flash("WHEEL UP");
        s.flash("WHEEL UP");
        assert_eq!(s.counts["WHEEL UP"], 2);
        assert!(s.pressed.is_empty());
    }

    #[test]
    fn snapshot_has_pressed_counts_and_version() {
        let mut s = Shared::default();
        s.press("W");
        let v: serde_json::Value = serde_json::from_str(&s.snapshot_json()).unwrap();
        assert_eq!(v["pressed"][0], "W");
        assert_eq!(v["counts"]["W"], 1);
        assert_eq!(v["v"], 0);
    }

    #[test]
    fn changing_config_bumps_version() {
        let mut s = Shared::default();
        let mut cfg = s.config.clone();
        cfg.show_mouse = false;
        s.set_config(cfg);
        assert_eq!(s.config_version, 1);
        let v: serde_json::Value = serde_json::from_str(&s.config_json()).unwrap();
        assert_eq!(v["config"]["show_mouse"], false);
        assert_eq!(v["rows"][0][0][0], "`");
    }
}
