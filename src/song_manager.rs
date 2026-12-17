use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

pub const ORIGIN_MARKER_FILE: &str = ".discomanager_origin";

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ModManagerOriginMarker {
    pub created_by: String,
    pub tool: String,
}

/// Crea el archivo marcador dentro de la carpeta de la canción para identificar
/// que fue gestionada/creada con el Mod Manager.
pub fn write_mod_manager_origin_marker(song_folder: &Path) -> Result<(), String> {
    let marker_path = song_folder.join(ORIGIN_MARKER_FILE);
    let marker = ModManagerOriginMarker {
        created_by: "Easy Mod Manager".to_string(),
        tool: "DiscoManager".to_string(),
    };
    let json = serde_json::to_string_pretty(&marker)
        .map_err(|e| format!("Error serializando marcador de origen: {e}"))?;
    fs::write(&marker_path, json)
        .map_err(|e| format!("Error escribiendo {}: {e}", ORIGIN_MARKER_FILE))
}

/// Detecta si la canción tiene el archivo marcador del Mod Manager.
pub fn has_mod_manager_origin(song_folder: &Path) -> bool {
    song_folder.join(ORIGIN_MARKER_FILE).exists()
}