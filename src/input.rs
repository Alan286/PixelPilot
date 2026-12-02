//! Captura global de teclado y mouse con hooks de Windows.
//! Fuera de Windows no hace nada (solo informa en la ventana).

use crate::state::SharedState;

#[cfg(windows)]
mod imp {
    use super::SharedState;
    use crate::keys::vk_name;
    use crate::state::with;
    use std::sync::OnceLock;
    use windows::Win32::Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, GetMessageW, SetWindowsHookExW, TranslateMessage,
        KBDLLHOOKSTRUCT, MSG, MSLLHOOKSTRUCT, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN, WM_KEYUP,
        WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEWHEEL,
        WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_XBUTTONDOWN, WM_XBUTTONUP,
    };

    static STATE: OnceLock<SharedState> = OnceLock::new();

    unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 {
            let info = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
            let msg = wparam.0 as u32;
            if let Some(state) = STATE.get() {
                let name = vk_name(info.vkCode);
                match msg {
                    WM_KEYDOWN | WM_SYSKEYDOWN => with(state, |s| s.press(&name)),
                    WM_KEYUP | WM_SYSKEYUP => with(state, |s| s.release(&name)),
                    _ => {}
                }
            }
        }
        CallNextHookEx(None, code, wparam, lparam)
    }

    unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 {
            let info = &*(lparam.0 as *const MSLLHOOKSTRUCT);
            let msg = wparam.0 as u32;
            // En los botones X (4 y 5), la parte alta de mouseData dice cuál es.
            let x_button = (info.mouseData >> 16) as u16;
            if let Some(state) = STATE.get() {
                let button = match msg {
                    WM_LBUTTONDOWN => Some(("MOUSE L", true)),
                    WM_LBUTTONUP => Some(("MOUSE L", false)),
                    WM_RBUTTONDOWN => Some(("MOUSE R", true)),
                    WM_RBUTTONUP => Some(("MOUSE R", false)),
                    WM_MBUTTONDOWN => Some(("MOUSE M", true)),
                    WM_MBUTTONUP => Some(("MOUSE M", false)),
                    WM_XBUTTONDOWN => Some((x_name(x_button), true)),
                    WM_XBUTTONUP => Some((x_name(x_button), false)),
                    _ => None,
                };
                if let Some((name, pressed)) = button {
                    with(state, |s| {
                        if pressed {
                            s.press(name)
                        } else {
                            s.release(name)
                        }
                    });
                }
                if msg == WM_MOUSEWHEEL {
                    let delta = x_button as i16;
                    let name = if delta > 0 { "WHEEL UP" } else { "WHEEL DOWN" };
                    with(state, |s| s.flash(name));
                }
            }
        }
        CallNextHookEx(None, code, wparam, lparam)
    }

    fn x_name(x_button: u16) -> &'static str {
        if x_button == 1 {
            "MOUSE 4"
        } else {
            "MOUSE 5"
        }
    }

    pub fn start(state: SharedState) {
        let _ = STATE.set(state.clone());
        std::thread::spawn(move || unsafe {
            let module = match GetModuleHandleW(None) {
                Ok(m) => m,
                Err(e) => {
                    with(&state, |s| {
                        s.status_keyboard = format!("Teclado y mouse: ERROR ({e})")
                    });
                    return;
                }
            };
            let hinstance = HINSTANCE(module.0);
            let kb = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), hinstance, 0);
            let mouse = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), hinstance, 0);
            let text = match (kb.is_ok(), mouse.is_ok()) {
                (true, true) => "Teclado y mouse: activos".to_string(),
                _ => "Teclado y mouse: ERROR al instalar los hooks".to_string(),
            };
            with(&state, |s| s.status_keyboard = text);

            // Los hooks de bajo nivel necesitan este bucle de mensajes para funcionar.
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        });
    }
}

#[cfg(windows)]
pub use imp::start;

#[cfg(not(windows))]
pub fn start(state: SharedState) {
    crate::state::with(&state, |s| {
        s.status_keyboard = "Teclado y mouse: solo disponible en Windows".into()
    });
}
