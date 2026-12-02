//! Lectura de joysticks y gamepads con gilrs (XInput / DirectInput en Windows).

use crate::state::{with, SharedState};
use gilrs::{EventType, Gilrs};
use std::time::Duration;

pub fn start(state: SharedState) {
    std::thread::spawn(move || {
        let mut gilrs = match Gilrs::new() {
            Ok(g) => g,
            Err(e) => {
                with(&state, |s| s.status_joystick = format!("Joystick: ERROR ({e})"));
                return;
            }
        };

        let mut last_count = usize::MAX;
        loop {
            while let Some(event) = gilrs.next_event() {
                match event.event {
                    EventType::ButtonPressed(button, _) => {
                        let name = format!("JOY {button:?}");
                        with(&state, |s| s.press(&name));
                    }
                    EventType::ButtonReleased(button, _) => {
                        let name = format!("JOY {button:?}");
                        with(&state, |s| s.release(&name));
                    }
                    _ => {}
                }
            }

            let count = gilrs.gamepads().count();
            if count != last_count {
                last_count = count;
                let text = if count == 0 {
                    "Joystick: ninguno conectado".to_string()
                } else {
                    format!("Joystick: {count} detectado(s)")
                };
                with(&state, |s| s.status_joystick = text);
            }

            std::thread::sleep(Duration::from_millis(4));
        }
    });
}
