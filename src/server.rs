//! Servidor local: la página del overlay en "/" y el estado en "/state".

use crate::state::{with, SharedState};
use tiny_http::{Header, Response, Server};

pub const PORT: u16 = 8765;
pub const URL: &str = "http://127.0.0.1:8765/";
const OVERLAY_HTML: &str = include_str!("overlay.html");

pub fn start(state: SharedState) {
    std::thread::spawn(move || {
        let server = match Server::http(("127.0.0.1", PORT)) {
            Ok(s) => s,
            Err(e) => {
                with(&state, |s| {
                    s.status_server = format!(
                        "Servidor del overlay: ERROR ({e}). ¿Ya hay otra copia de PixelPilot abierta?"
                    )
                });
                return;
            }
        };
        with(&state, |s| s.status_server = "Servidor del overlay: activo".into());

        for request in server.incoming_requests() {
            let path = request.url().split('?').next().unwrap_or("/").to_string();
            let (body, content_type, status): (String, &str, u16) = match path.as_str() {
                "/state" => (
                    with(&state, |s| s.snapshot_json()),
                    "application/json; charset=utf-8",
                    200,
                ),
                "/config" => (
                    with(&state, |s| s.config_json()),
                    "application/json; charset=utf-8",
                    200,
                ),
                "/" | "/overlay" | "/index.html" => {
                    let html = with(&state, |s| s.overlay_html.clone())
                        .unwrap_or_else(|| OVERLAY_HTML.to_string());
                    (html, "text/html; charset=utf-8", 200)
                }
                _ => ("No encontrado".to_string(), "text/plain; charset=utf-8", 404),
            };

            let response = Response::from_string(body)
                .with_status_code(status)
                .with_header(header("Content-Type", content_type))
                .with_header(header("Cache-Control", "no-store"));
            let _ = request.respond(response);
        }
    });
}

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name.as_bytes(), value.as_bytes()).expect("cabecera válida")
}
