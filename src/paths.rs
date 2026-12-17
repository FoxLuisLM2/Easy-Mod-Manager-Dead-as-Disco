use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct AppPaths {
    pub game_root: PathBuf,
    pub win64_dir: PathBuf,
    pub ue4ss_dir: PathBuf,
    pub ue4ss_mods_dir: PathBuf,
    pub ue4ss_sigs_dir: PathBuf,
    pub logic_mods_dir: PathBuf,
    pub tilde_mods_dir: PathBuf,
    pub local_mods_dir: PathBuf,
    pub backups_dir: PathBuf,
}

impl AppPaths {
    pub fn detect_or_default() -> Self {
        let candidates = [
            PathBuf::from(r"D:\SteamLibrary\steamapps\common\Dead as Disco"),
            PathBuf::from(r"C:\Program Files (x86)\Steam\steamapps\common\Dead as Disco"),
            PathBuf::from(r"C:\SteamLibrary\steamapps\common\Dead as Disco"),
        ];

        let found = candidates
            .into_iter()
            .find(|p| p.join("Pagoda").exists())
            .unwrap_or_else(|| PathBuf::from(r"D:\SteamLibrary\steamapps\common\Dead as Disco"));

        Self::from_game_root(found)
    }

    pub fn from_game_root(game_root: PathBuf) -> Self {
        let pagoda = game_root.join("Pagoda");
        let win64_dir = pagoda.join("Binaries").join("Win64");
        let ue4ss_dir = win64_dir.join("ue4ss");
        let ue4ss_mods_dir = ue4ss_dir.join("Mods");
        let ue4ss_sigs_dir = ue4ss_dir.join("UE4SS_Signatures");
        let logic_mods_dir = pagoda.join("Content").join("Paks").join("LogicMods");
        let tilde_mods_dir = pagoda.join("Content").join("Paks").join("~mods");

        let exe_parent = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."));

        let local_mods_dir = exe_parent.join("mods");
        let backups_dir = exe_parent.join("discomanager_backups");

        Self {
            game_root,
            win64_dir,
            ue4ss_dir,
            ue4ss_mods_dir,
            ue4ss_sigs_dir,
            logic_mods_dir,
            tilde_mods_dir,
            local_mods_dir,
            backups_dir,
        }
    }

    pub fn ensure_essential_dirs(&self) -> Result<(), String> {
        fs::create_dir_all(&self.local_mods_dir)
            .map_err(|e| format!("No se pudo crear la carpeta 'mods': {e}"))?;
        fs::create_dir_all(&self.backups_dir)
            .map_err(|e| format!("No se pudo crear la carpeta de respaldos: {e}"))?;

        if self.game_root.join("Pagoda").exists() {
            fs::create_dir_all(&self.tilde_mods_dir)
                .map_err(|e| format!("No se pudo crear la carpeta '~mods': {e}"))?;
        }
        Ok(())
    }

    pub fn game_detected(&self) -> bool {
        self.game_root.join("Pagoda").exists()
    }
}

pub fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    if !src.exists() {
        return Err(format!("No existe la carpeta de origen: {}", src.display()));
    }
    fs::create_dir_all(dst).map_err(|e| format!("Error creando {}: {e}", dst.display()))?;

    for entry in fs::read_dir(src).map_err(|e| format!("Error leyendo {}: {e}", src.display()))? {
        let entry = entry.map_err(|e| format!("Error de entrada: {e}"))?;
        let file_type = entry
            .file_type()
            .map_err(|e| format!("Error leyendo tipo: {e}"))?;
        let target_path = dst.join(entry.file_name());

        if file_type.is_dir() {
            copy_dir_recursive(&entry.path(), &target_path)?;
        } else {
            if let Some(parent) = target_path.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Error creando carpeta padre: {e}"))?;
            }
            fs::copy(entry.path(), &target_path)
                .map_err(|e| format!("Error copiando {}: {e}", entry.path().display()))?;
        }
    }
    Ok(())
}