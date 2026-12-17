use crate::paths::{copy_dir_recursive, AppPaths};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BaseModKind {
    Ue4ss,
    CharacterSlotLoader,
    CharacterSlotsReEquip,
    ArenaSlotLoader,
}

impl BaseModKind {
    pub fn label(&self) -> &'static str {
        match self {
            BaseModKind::Ue4ss => "UE4SS",
            BaseModKind::CharacterSlotLoader => "Character Slot Loader",
            BaseModKind::CharacterSlotsReEquip => "Character Slots Re-Equip (Opcional)",
            BaseModKind::ArenaSlotLoader => "Arena Slot Loader (ASL)",
        }
    }

    pub fn download_url(&self) -> &'static str {
        match self {
            BaseModKind::Ue4ss => {
                "https://github.com/UE4SS-RE/RE-UE4SS/releases/tag/experimental-latest"
            }
            BaseModKind::CharacterSlotLoader => {
                "https://www.nexusmods.com/deadasdisco/mods/965?tab=description"
            }
            BaseModKind::CharacterSlotsReEquip => {
                "https://www.nexusmods.com/deadasdisco/mods/1519"
            }
            BaseModKind::ArenaSlotLoader => {
                "https://www.nexusmods.com/deadasdisco/mods/1643"
            }
        }
    }

    pub fn requires_nexus_login_notice(&self) -> bool {
        matches!(
            self,
            BaseModKind::CharacterSlotLoader
                | BaseModKind::CharacterSlotsReEquip
                | BaseModKind::ArenaSlotLoader
        )
    }
}

pub fn is_installed(kind: BaseModKind, paths: &AppPaths) -> bool {
    match kind {
        BaseModKind::Ue4ss => {
            paths.win64_dir.join("dwmapi.dll").exists() && paths.ue4ss_dir.exists()
        }
        BaseModKind::CharacterSlotLoader => {
            paths.ue4ss_mods_dir.join("CharacterModLoader").exists()
                && paths.logic_mods_dir.join("CharacterLoader.pak").exists()
        }
        BaseModKind::CharacterSlotsReEquip => {
            paths.ue4ss_mods_dir.join("CharacterSlotsReEquip").exists()
        }
        BaseModKind::ArenaSlotLoader => {
            paths.ue4ss_mods_dir.join("ArenaSlotLoader").exists()
                && paths.logic_mods_dir.join("ArenaSlotLoader.pak").exists()
        }
    }
}

fn extract_zip_to(archive_path: &Path, out_dir: &Path) -> Result<(), String> {
    let file = fs::File::open(archive_path)
        .map_err(|e| format!("No se pudo abrir el archivo ZIP: {e}"))?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|e| format!("Archivo ZIP inválido o dañado: {e}"))?;

    if out_dir.exists() {
        let _ = fs::remove_dir_all(out_dir);
    }
    fs::create_dir_all(out_dir)
        .map_err(|e| format!("No se pudo crear carpeta temporal: {e}"))?;

    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("Error leyendo entrada ZIP #{i}: {e}"))?;
        let Some(enclosed) = entry.enclosed_name() else {
            continue;
        };
        let target = out_dir.join(enclosed);

        if entry.is_dir() {
            fs::create_dir_all(&target)
                .map_err(|e| format!("Error creando subcarpeta ZIP: {e}"))?;
        } else {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Error creando carpeta padre ZIP: {e}"))?;
            }
            let mut out_file = fs::File::create(&target)
                .map_err(|e| format!("Error creando archivo extraído: {e}"))?;
            std::io::copy(&mut entry, &mut out_file)
                .map_err(|e| format!("Error extrayendo contenido ZIP: {e}"))?;
        }
    }
    Ok(())
}

/// Prepara un archivo comprimido (.zip, .rar, .7z o cualquiera) o carpeta y devuelve
/// la ruta de la carpeta lista para instalar.
pub fn prepare_archive_or_folder(selected: &Path, paths: &AppPaths) -> Result<PathBuf, String> {
    paths.ensure_essential_dirs()?;

    if selected.is_dir() {
        return Ok(selected.to_path_buf());
    }
    if !selected.is_file() {
        return Err(format!("No se encontró la ruta seleccionada: {}", selected.display()));
    }

    let stem = selected
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("extracted_mod");
    let temp_target = paths.backups_dir.join("temp_extract").join(stem);

    let ext = selected
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_lowercase())
        .unwrap_or_default();

    if ext == "zip" {
        extract_zip_to(selected, &temp_target)?;
        return Ok(temp_target);
    }

    // Si ya existe una carpeta con el mismo nombre junto al archivo, usarla
    if let Some(parent) = selected.parent() {
        let sibling_dir = parent.join(stem);
        if sibling_dir.is_dir() {
            return Ok(sibling_dir);
        }
    }

    // Intentar extraer con 7z o tar si están disponibles en el sistema
    if temp_target.exists() {
        let _ = fs::remove_dir_all(&temp_target);
    }
    fs::create_dir_all(&temp_target)
        .map_err(|e| format!("Error creando carpeta temporal: {e}"))?;

    if Command::new("7z")
        .args(["x", &selected.display().to_string(), &format!("-o{}", temp_target.display()), "-y"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
    {
        return Ok(temp_target);
    }

    if Command::new("tar")
        .args(["-xf", &selected.display().to_string(), "-C", &temp_target.display().to_string()])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
    {
        return Ok(temp_target);
    }

    let _ = fs::remove_dir_all(&temp_target);
    Err(format!(
        "No se pudo extraer '.{ext}' automáticamente (usa .zip para extracción directa o extrae el archivo con WinRAR/7-Zip y selecciona la carpeta)."
    ))
}

fn resolve_pagoda_source(selected: &Path) -> Option<PathBuf> {
    if selected.join("Pagoda").is_dir() {
        return Some(selected.join("Pagoda"));
    }
    if selected.file_name().and_then(|n| n.to_str()) == Some("Pagoda") {
        return Some(selected.to_path_buf());
    }
    if let Ok(entries) = fs::read_dir(selected) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                if p.join("Pagoda").is_dir() {
                    return Some(p.join("Pagoda"));
                }
                if p.file_name().and_then(|n| n.to_str()) == Some("Pagoda") {
                    return Some(p);
                }
            }
        }
    }
    None
}

fn find_folder_named(root: &Path, target_name: &str, depth: u8) -> Option<PathBuf> {
    if depth > 4 {
        return None;
    }
    if root.file_name().and_then(|n| n.to_str()) == Some(target_name) && root.is_dir() {
        return Some(root.to_path_buf());
    }
    let entries = fs::read_dir(root).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            if p.file_name().and_then(|n| n.to_str()) == Some(target_name) {
                return Some(p);
            }
            if let Some(found) = find_folder_named(&p, target_name, depth + 1) {
                return Some(found);
            }
        }
    }
    None
}

pub fn install_from_extracted_folder(
    kind: BaseModKind,
    selected_folder: &Path,
    paths: &AppPaths,
) -> Result<String, String> {
    paths.ensure_essential_dirs()?;

    match kind {
        BaseModKind::Ue4ss => {
            let dll_src = if selected_folder.join("dwmapi.dll").exists() {
                selected_folder.join("dwmapi.dll")
            } else if let Some(found_dll) = find_file_named(selected_folder, "dwmapi.dll", 3) {
                found_dll
            } else {
                return Err("No se encontró 'dwmapi.dll' dentro del archivo/carpeta de UE4SS.".into());
            };

            let ue4ss_src = if selected_folder.join("ue4ss").is_dir() {
                selected_folder.join("ue4ss")
            } else if let Some(found_ue4ss) = find_folder_named(selected_folder, "ue4ss", 3) {
                found_ue4ss
            } else {
                return Err("No se encontró la carpeta 'ue4ss' junto a dwmapi.dll.".into());
            };

            fs::create_dir_all(&paths.win64_dir)
                .map_err(|e| format!("Error creando Win64: {e}"))?;
            fs::copy(&dll_src, paths.win64_dir.join("dwmapi.dll"))
                .map_err(|e| format!("Error copiando dwmapi.dll: {e}"))?;
            copy_dir_recursive(&ue4ss_src, &paths.ue4ss_dir)?;
            Ok("UE4SS instalado correctamente en Pagoda\\Binaries\\Win64.".into())
        }

        BaseModKind::CharacterSlotsReEquip => {
            if !is_installed(BaseModKind::Ue4ss, paths) {
                return Err("Primero instala UE4SS antes de instalar Character Slots Re-Equip.".into());
            }
            let src_mod = if selected_folder.join("CharacterSlotsReEquip").is_dir() {
                selected_folder.join("CharacterSlotsReEquip")
            } else if let Some(found) =
                find_folder_named(selected_folder, "CharacterSlotsReEquip", 5)
            {
                found
            } else {
                return Err("No se encontró la carpeta 'CharacterSlotsReEquip' en el archivo.".into());
            };
            copy_dir_recursive(&src_mod, &paths.ue4ss_mods_dir.join("CharacterSlotsReEquip"))?;
            Ok("Character Slots Re-Equip instalado en ue4ss\\Mods.".into())
        }

        BaseModKind::CharacterSlotLoader => {
            if !is_installed(BaseModKind::Ue4ss, paths) {
                return Err("Primero instala UE4SS antes de instalar Character Slot Loader.".into());
            }
            let pagoda_src = resolve_pagoda_source(selected_folder)
                .ok_or_else(|| "No se encontró la carpeta 'Pagoda' dentro del archivo seleccionado.".to_string())?;

            let mod_folder = pagoda_src.join("Binaries/Win64/ue4ss/Mods/CharacterModLoader");
            if mod_folder.is_dir() {
                copy_dir_recursive(&mod_folder, &paths.ue4ss_mods_dir.join("CharacterModLoader"))?;
            }

            let sig_file = pagoda_src.join("Binaries/Win64/ue4ss/UE4SS_Signatures/ProcessLocalScriptFunction.lua");
            if sig_file.exists() {
                fs::create_dir_all(&paths.ue4ss_sigs_dir)
                    .map_err(|e| format!("Error creando UE4SS_Signatures: {e}"))?;
                fs::copy(&sig_file, paths.ue4ss_sigs_dir.join("ProcessLocalScriptFunction.lua"))
                    .map_err(|e| format!("Error copiando ProcessLocalScriptFunction.lua: {e}"))?;
            }

            let logic_src = pagoda_src.join("Content/Paks/LogicMods");
            if logic_src.is_dir() {
                fs::create_dir_all(&paths.logic_mods_dir)
                    .map_err(|e| format!("Error creando LogicMods: {e}"))?;
                for name in ["CharacterLoader.pak", "CharacterLoader.ucas", "CharacterLoader.utoc"] {
                    let f = logic_src.join(name);
                    if f.exists() {
                        fs::copy(&f, paths.logic_mods_dir.join(name))
                            .map_err(|e| format!("Error copiando {name}: {e}"))?;
                    }
                }
            }
            Ok("Character Slot Loader instalado limpiamente.".into())
        }

        BaseModKind::ArenaSlotLoader => {
            if !is_installed(BaseModKind::Ue4ss, paths) {
                return Err("Primero instala UE4SS antes de instalar Arena Slot Loader.".into());
            }
            let pagoda_src = resolve_pagoda_source(selected_folder)
                .ok_or_else(|| "No se encontró la carpeta 'Pagoda' dentro del archivo seleccionado.".to_string())?;

            let asl_mod = pagoda_src.join("Binaries/Win64/ue4ss/Mods/ArenaSlotLoader");
            if asl_mod.is_dir() {
                copy_dir_recursive(&asl_mod, &paths.ue4ss_mods_dir.join("ArenaSlotLoader"))?;
            }

            let bp_loader_dst = paths.ue4ss_mods_dir.join("BPModLoaderMod");
            let bp_backup = paths.backups_dir.join("asl_BPModLoaderMod_backup");
            if bp_loader_dst.is_dir() && !bp_backup.exists() {
                let _ = copy_dir_recursive(&bp_loader_dst, &bp_backup);
            }

            let bp_loader_src = pagoda_src.join("Binaries/Win64/ue4ss/Mods/BPModLoaderMod");
            if bp_loader_src.is_dir() {
                copy_dir_recursive(&bp_loader_src, &bp_loader_dst)?;
            }

            let sig_src = pagoda_src.join("Binaries/Win64/ue4ss/UE4SS_Signatures");
            if sig_src.is_dir() {
                fs::create_dir_all(&paths.ue4ss_sigs_dir)
                    .map_err(|e| format!("Error creando UE4SS_Signatures: {e}"))?;
                for name in ["FName_Constructor.lua", "StaticConstructObject.lua", "GNatives.lua"] {
                    let f = sig_src.join(name);
                    if f.exists() {
                        fs::copy(&f, paths.ue4ss_sigs_dir.join(name))
                            .map_err(|e| format!("Error copiando {name}: {e}"))?;
                    }
                }
            }

            let logic_src = pagoda_src.join("Content/Paks/LogicMods");
            if logic_src.is_dir() {
                fs::create_dir_all(&paths.logic_mods_dir)
                    .map_err(|e| format!("Error creando LogicMods: {e}"))?;
                for name in ["ArenaSlotLoader.pak", "ArenaSlotLoader.ucas", "ArenaSlotLoader.utoc"] {
                    let f = logic_src.join(name);
                    if f.exists() {
                        fs::copy(&f, paths.logic_mods_dir.join(name))
                            .map_err(|e| format!("Error copiando {name}: {e}"))?;
                    }
                }
            }

            Ok("Arena Slot Loader instalado y BPModLoaderMod respaldado.".into())
        }
    }
}

fn find_file_named(root: &Path, target_name: &str, depth: u8) -> Option<PathBuf> {
    if depth > 4 {
        return None;
    }
    let entries = fs::read_dir(root).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() {
            if p.file_name().and_then(|n| n.to_str()) == Some(target_name) {
                return Some(p);
            }
        } else if p.is_dir() {
            if let Some(found) = find_file_named(&p, target_name, depth + 1) {
                return Some(found);
            }
        }
    }
    None
}

pub fn remove_base_mod(kind: BaseModKind, paths: &AppPaths) -> Result<String, String> {
    match kind {
        BaseModKind::Ue4ss => {
            let dll = paths.win64_dir.join("dwmapi.dll");
            if dll.exists() {
                fs::remove_file(&dll).map_err(|e| format!("Error borrando dwmapi.dll: {e}"))?;
            }
            if paths.ue4ss_dir.exists() {
                fs::remove_dir_all(&paths.ue4ss_dir)
                    .map_err(|e| format!("Error borrando carpeta ue4ss: {e}"))?;
            }
            let bp_backup = paths.backups_dir.join("asl_BPModLoaderMod_backup");
            if bp_backup.exists() {
                let _ = fs::remove_dir_all(&bp_backup);
            }
            Ok("UE4SS y sus mods internos fueron eliminados.".into())
        }

        BaseModKind::CharacterSlotsReEquip => {
            let folder = paths.ue4ss_mods_dir.join("CharacterSlotsReEquip");
            if folder.exists() {
                fs::remove_dir_all(&folder)
                    .map_err(|e| format!("Error borrando CharacterSlotsReEquip: {e}"))?;
            }
            Ok("Character Slots Re-Equip eliminado.".into())
        }

        BaseModKind::CharacterSlotLoader => {
            let folder = paths.ue4ss_mods_dir.join("CharacterModLoader");
            if folder.exists() {
                fs::remove_dir_all(&folder)
                    .map_err(|e| format!("Error borrando CharacterModLoader: {e}"))?;
            }
            let sig = paths.ue4ss_sigs_dir.join("ProcessLocalScriptFunction.lua");
            if sig.exists() {
                let _ = fs::remove_file(&sig);
            }
            for name in ["CharacterLoader.pak", "CharacterLoader.ucas", "CharacterLoader.utoc"] {
                let p = paths.logic_mods_dir.join(name);
                if p.exists() {
                    let _ = fs::remove_file(&p);
                }
            }
            Ok("Character Slot Loader eliminado limpiamente.".into())
        }

        BaseModKind::ArenaSlotLoader => {
            let asl_folder = paths.ue4ss_mods_dir.join("ArenaSlotLoader");
            if asl_folder.exists() {
                fs::remove_dir_all(&asl_folder)
                    .map_err(|e| format!("Error borrando ArenaSlotLoader: {e}"))?;
            }

            let bp_backup = paths.backups_dir.join("asl_BPModLoaderMod_backup");
            let bp_dst = paths.ue4ss_mods_dir.join("BPModLoaderMod");
            if bp_backup.exists() {
                if bp_dst.exists() {
                    let _ = fs::remove_dir_all(&bp_dst);
                }
                copy_dir_recursive(&bp_backup, &bp_dst)?;
                let _ = fs::remove_dir_all(&bp_backup);
            }

            for name in ["FName_Constructor.lua", "StaticConstructObject.lua", "GNatives.lua"] {
                let p = paths.ue4ss_sigs_dir.join(name);
                if p.exists() {
                    let _ = fs::remove_file(&p);
                }
            }

            for name in ["ArenaSlotLoader.pak", "ArenaSlotLoader.ucas", "ArenaSlotLoader.utoc"] {
                let p = paths.logic_mods_dir.join(name);
                if p.exists() {
                    let _ = fs::remove_file(&p);
                }
            }

            Ok("Arena Slot Loader eliminado y BPModLoaderMod original restaurado.".into())
        }
    }
}