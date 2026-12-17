use std::fs;
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ModCategory {
    VanillaReplace,
    CharacterSlotLoader,
    ArenaSlotLoader,
}

impl ModCategory {
    pub fn title(&self) -> &'static str {
        match self {
            ModCategory::VanillaReplace => "1. Reemplazar mods vanilla (sin info.json)",
            ModCategory::CharacterSlotLoader => "1. Character Slot Loader (CharacterName)",
            ModCategory::ArenaSlotLoader => "2. Arena Slot Loader (ArenaName)",
        }
    }
}

fn find_info_json_recursive(dir: &Path, depth: u8) -> Option<String> {
    if depth > 3 {
        return None;
    }
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if name.eq_ignore_ascii_case("info.json") {
                    if let Ok(content) = fs::read_to_string(&path) {
                        return Some(content);
                    }
                }
            }
        } else if path.is_dir() {
            if let Some(found) = find_info_json_recursive(&path, depth + 1) {
                return Some(found);
            }
        }
    }
    None
}

/// Clasifica un mod ubicado en `mod_path` (carpeta o archivo) sin modificar sus archivos.
pub fn classify_mod(mod_path: &Path) -> ModCategory {
    if !mod_path.is_dir() {
        return ModCategory::VanillaReplace;
    }

    let Some(json_text) = find_info_json_recursive(mod_path, 0) else {
        return ModCategory::VanillaReplace;
    };

    if json_text.contains("\"ArenaName\"") {
        ModCategory::ArenaSlotLoader
    } else if json_text.contains("\"CharacterName\"") {
        ModCategory::CharacterSlotLoader
    } else {
        ModCategory::VanillaReplace
    }
}