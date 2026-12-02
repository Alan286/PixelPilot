//! Estado compartido entre los hilos de captura, el servidor y la ventana.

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
    pub fn flash(&mut self, name: &str) {
        self.bump(name);
    }

    fn bump(&mut self, name: &str) {
        *self.counts.entry(name.to_string()).or_insert(0) += 1;
    }

    /// Estado en JSON para la página del overlay.
    pub fn snapshot_json(&self) -> String {
        let mut pressed: Vec<&String> = self.pressed.iter().collect();
        pressed.sort();
        serde_json::json!({
            "pressed": pressed,
            "counts": self.counts,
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
    fn snapshot_has_pressed_and_counts() {
        let mut s = Shared::default();
        s.press("W");
        let v: serde_json::Value = serde_json::from_str(&s.snapshot_json()).unwrap();
        assert_eq!(v["pressed"][0], "W");
        assert_eq!(v["counts"]["W"], 1);
    }
}
