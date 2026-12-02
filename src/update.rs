//! Actualización automática desde GitHub Releases.
//!
//! Al arrancar:
//! 1. Descarga la página del overlay más reciente desde el repositorio (diseño sin reinstalar).
//! 2. Compara el commit de esta compilación con el de la release "latest".
//! 3. Si hay una versión nueva, la baja junto al .exe. El .exe actual se renombra
//!    (Windows permite renombrar un programa en ejecución) y se usa la versión nueva
//!    la próxima vez que abras la app.
//!
//! Requiere que el repositorio sea público (las releases privadas piden login).

use crate::state::{with, SharedState};
use std::fs;
use std::io;
use std::path::PathBuf;
use std::time::Duration;

const REPO: &str = "Alan286/PixelPilot";
/// Commit de esta compilación. Lo fija el flujo de GitHub Actions; en desarrollo no existe.
const BUILD_COMMIT: Option<&str> = option_env!("PIXELPILOT_COMMIT");
const USER_AGENT: &str = "PixelPilot";

pub fn start(state: SharedState) {
    std::thread::spawn(move || {
        // Limpieza de la versión anterior (solo se puede borrar cuando ya no está en uso).
        if let Some(old) = old_exe_path() {
            let _ = fs::remove_file(old);
        }

        with(&state, |s| s.status_update = "Buscando actualizaciones…".into());

        match fetch_overlay() {
            Ok(html) => with(&state, |s| s.overlay_html = Some(html)),
            Err(e) => eprintln!("No se pudo actualizar el overlay: {e}"),
        }

        let text = match check_and_download() {
            Ok(Some(())) => "Versión nueva descargada: cierra y vuelve a abrir PixelPilot".to_string(),
            Ok(None) => "Actualizaciones: estás en la última versión".to_string(),
            Err(e) => format!("Actualizaciones: no se pudo revisar ({e})"),
        };
        with(&state, |s| s.status_update = text);
    });
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(20))
        .build()
}

fn get_text(url: &str) -> Result<String, String> {
    agent()
        .get(url)
        .set("User-Agent", USER_AGENT)
        .call()
        .map_err(|e| e.to_string())?
        .into_string()
        .map_err(|e| e.to_string())
}

/// Página del overlay desde la rama principal. Si falla, se usa la incluida en el .exe.
fn fetch_overlay() -> Result<String, String> {
    let html = get_text(&format!(
        "https://raw.githubusercontent.com/{REPO}/main/src/overlay.html"
    ))?;
    if html.contains("<html") && html.contains("</html>") {
        Ok(html)
    } else {
        Err("el archivo descargado no es válido".into())
    }
}

/// Devuelve Some(()) si descargó una versión nueva, None si ya está al día.
fn check_and_download() -> Result<Option<()>, String> {
    let Some(current) = BUILD_COMMIT else {
        return Ok(None); // compilación local de desarrollo: no se actualiza
    };

    let body = get_text(&format!(
        "https://api.github.com/repos/{REPO}/releases/tags/latest"
    ))?;
    let release: serde_json::Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;

    let remote_commit = release["target_commitish"].as_str().unwrap_or_default();
    if remote_commit.is_empty() || remote_commit == current {
        return Ok(None);
    }

    let url = release["assets"]
        .as_array()
        .and_then(|assets| {
            assets
                .iter()
                .find(|a| a["name"] == "PixelPilot.exe")
                .and_then(|a| a["browser_download_url"].as_str())
        })
        .ok_or("la release no tiene PixelPilot.exe")?
        .to_string();

    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = exe.parent().ok_or("no se encontró la carpeta del programa")?;
    let new_exe = dir.join("PixelPilot.new.exe");

    let mut reader = agent()
        .get(&url)
        .set("User-Agent", USER_AGENT)
        .call()
        .map_err(|e| e.to_string())?
        .into_reader();
    let mut file = fs::File::create(&new_exe).map_err(|e| e.to_string())?;
    io::copy(&mut reader, &mut file).map_err(|e| e.to_string())?;
    drop(file);

    let old = old_exe_path().ok_or("no se encontró el nombre del programa")?;
    fs::rename(&exe, &old).map_err(|e| e.to_string())?;
    if let Err(e) = fs::rename(&new_exe, &exe) {
        // Si falla, devolver la versión anterior para no dejar la app rota.
        let _ = fs::rename(&old, &exe);
        return Err(e.to_string());
    }
    Ok(Some(()))
}

fn old_exe_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    Some(exe.with_file_name("PixelPilot.old.exe"))
}
