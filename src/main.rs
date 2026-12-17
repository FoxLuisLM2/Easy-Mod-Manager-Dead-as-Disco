#![windows_subsystem = "windows"]
mod base_mods;
mod i18n;
mod mod_classifier;
mod music_player;
mod paths;
mod song_manager;
mod theme;

use base_mods::{
    install_from_extracted_folder, is_installed, prepare_archive_or_folder, remove_base_mod,
    BaseModKind,
};
use eframe::egui;
use i18n::{texts_for, Language};
use mod_classifier::{classify_mod, ModCategory};
use music_player::{BgmPlayer, TitleAnimation, TitleFxMode};
use paths::{copy_dir_recursive, AppPaths};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use theme::{clamp_dark_rgb, BannerTextureCache, ListStyle, ThemeConfig};

const NEXUS_DEAD_AS_DISCO_URL: &str = "https://www.nexusmods.com/games/deadasdisco";
const MM_SONG_MARKER_FILE: &str = ".modmanager_song";

#[allow(non_snake_case)]
#[derive(Clone, Debug, Serialize, Deserialize)]
struct SongMetaJson {
    #[serde(default)]
    songName: String,
    #[serde(default)]
    tempo: f64,
    #[serde(default)]
    beatOffset: f64,
    #[serde(default)]
    startSongOffset: f64,
    #[serde(default)]
    endSongOffset: f64,
    #[serde(flatten)]
    extra: BTreeMap<String, serde_json::Value>,
}

impl Default for SongMetaJson {
    fn default() -> Self {
        Self {
            songName: String::new(),
            tempo: 120.0,
            beatOffset: 0.0,
            startSongOffset: 0.0,
            endSongOffset: 0.0,
            extra: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug)]
struct SongEntry {
    folder_name: String,
    folder_path: PathBuf,
    meta_path: PathBuf,
    audio_path: Option<PathBuf>,
    meta: SongMetaJson,
    from_mod_manager: bool,
}

#[derive(Clone, Debug)]
struct LooseFileGroup {
    folder_name: String,
    files: Vec<PathBuf>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum CustomizeTab {
    Visual,
    ListAndThemes,
    MusicAndBeat,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum SettingsTab {
    Paths,
    Credits,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ModsFilterTab {
    DisabledAll,
    VanillaMods,
    SlotMods,
    AllEnabled,
}

#[derive(Clone, Debug)]
struct PendingModDelete {
    name: String,
    is_enabled: bool,
    path: PathBuf,
}

struct DiscoManagerApp {
    paths: AppPaths,
    status_msg: String,
    confirm_delete_ue4ss: bool,
    pending_mod_delete: Option<PendingModDelete>,
    dont_ask_delete_mod_again: bool,
    selected_base_target: Option<(BaseModKind, PathBuf)>,
    disabled_mods: Vec<String>,
    enabled_mods: Vec<String>,
    mods_filter_tab: ModsFilterTab,
    theme_cfg: ThemeConfig,
    banner_cache: BannerTextureCache,
    icon_texture: Option<egui::TextureHandle>,
    vanilla_icon_texture: Option<egui::TextureHandle>,
    arena_icon_texture: Option<egui::TextureHandle>,
    customize_open: bool,
    customize_tab: CustomizeTab,
    settings_open: bool,
    settings_tab: SettingsTab,
    songs_dir: PathBuf,
    imported_songs: Vec<SongEntry>,
    songs_manager_open: bool,
    song_search_query: String,
    editing_song_idx: Option<usize>,
    editor_bpm_input: f32,
    editor_offset_input: f32,
    editor_start_input: f32,
    editor_end_input: f32,
    loose_groups: Vec<LooseFileGroup>,
    pending_nexus_url: Option<String>,
    dont_show_nexus_warning_again: bool,
    launch_spinner_until: Option<Instant>,
    language: Language,
    bgm: BgmPlayer,
    manual_bpm_input: f32,
}

impl DiscoManagerApp {
    fn tr4(&self, en: &str, es: &str, fr: &str, ru: &str) -> String {
        match self.language {
            Language::En => en.to_string(),
            Language::Es => es.to_string(),
            Language::Fr => fr.to_string(),
            Language::Ru => ru.to_string(),
        }
    }

    fn default_songs_dir() -> PathBuf {
        if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
            return PathBuf::from(local_app_data)
                .join("Pagoda")
                .join("Saved")
                .join("ImportedSongs");
        }
        if let Ok(user_profile) = std::env::var("USERPROFILE") {
            return PathBuf::from(user_profile)
                .join("AppData")
                .join("Local")
                .join("Pagoda")
                .join("Saved")
                .join("ImportedSongs");
        }
        PathBuf::from("ImportedSongs")
    }

    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let paths = AppPaths::detect_or_default();
        let songs_dir = Self::default_songs_dir();
        let icon_texture = Self::load_beat_icon_texture(&cc.egui_ctx);
        let vanilla_icon_texture = Self::load_vanilla_icon_texture(&cc.egui_ctx);
        let arena_icon_texture = Self::load_arena_icon_texture(&cc.egui_ctx);

        let mut app = Self {
            paths,
            status_msg: "Ready. Check game location and your mods.".into(),
            confirm_delete_ue4ss: false,
            pending_mod_delete: None,
            dont_ask_delete_mod_again: false,
            selected_base_target: None,
            disabled_mods: Vec::new(),
            enabled_mods: Vec::new(),
            mods_filter_tab: ModsFilterTab::DisabledAll,
            theme_cfg: ThemeConfig::default(),
            banner_cache: BannerTextureCache::new(),
            icon_texture,
            vanilla_icon_texture,
            arena_icon_texture,
            customize_open: false,
            customize_tab: CustomizeTab::MusicAndBeat,
            settings_open: false,
            settings_tab: SettingsTab::Paths,
            songs_dir,
            imported_songs: Vec::new(),
            songs_manager_open: false,
            song_search_query: String::new(),
            editing_song_idx: None,
            editor_bpm_input: 120.0,
            editor_offset_input: 0.0,
            editor_start_input: 0.0,
            editor_end_input: 0.0,
            loose_groups: Vec::new(),
            pending_nexus_url: None,
            dont_show_nexus_warning_again: false,
            launch_spinner_until: None,
            language: Language::En,
            bgm: BgmPlayer::default(),
            manual_bpm_input: 120.0,
        };
        if let Err(e) = app.paths.ensure_essential_dirs() {
            app.status_msg = e;
        }
        app.refresh_all();
        app.refresh_imported_songs();
        app
    }

    fn mark_folder_as_mod_manager(folder: &Path) {
        let _ = fs::create_dir_all(folder);
        let marker = folder.join(MM_SONG_MARKER_FILE);
        if !marker.exists() {
            let _ = fs::write(marker, "created_by=EasyModManager\n");
        }
    }

    fn scan_songs_folder(songs_dir: &Path) -> Vec<SongEntry> {
        let mut list = Vec::new();
        let Ok(entries) = fs::read_dir(songs_dir) else {
            return list;
        };

        for item in entries.flatten() {
            let folder_path = item.path();
            if !folder_path.is_dir() {
                continue;
            }
            let folder_name = folder_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("Song")
                .to_string();

            let meta_path = folder_path.join("Meta.json");
            let mut meta = SongMetaJson {
                songName: folder_name.clone(),
                ..Default::default()
            };

            if let Ok(raw) = fs::read_to_string(&meta_path) {
                if let Ok(parsed) = serde_json::from_str::<SongMetaJson>(&raw) {
                    meta = parsed;
                    if meta.songName.trim().is_empty() {
                        meta.songName = folder_name.clone();
                    }
                }
            }

            let mut audio_path: Option<PathBuf> = None;
            if let Ok(sub_entries) = fs::read_dir(&folder_path) {
                for sub in sub_entries.flatten() {
                    let sp = sub.path();
                    if sp.is_file() {
                        let ext = sp
                            .extension()
                            .and_then(|e| e.to_str())
                            .map(|e| e.to_lowercase())
                            .unwrap_or_default();
                        if matches!(ext.as_str(), "mp3" | "wav" | "ogg" | "flac") {
                            audio_path = Some(sp);
                            break;
                        }
                    }
                }
            }

            let from_mod_manager = folder_path.join(MM_SONG_MARKER_FILE).exists();

            list.push(SongEntry {
                folder_name,
                folder_path,
                meta_path,
                audio_path,
                meta,
                from_mod_manager,
            });
        }

        list.sort_by(|a, b| {
            a.meta
                .songName
                .to_lowercase()
                .cmp(&b.meta.songName.to_lowercase())
        });
        list
    }

    fn save_song_meta_file(entry: &SongEntry) -> Result<(), String> {
        if let Some(parent) = entry.meta_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Error creando carpeta de canción: {e}"))?;
        }
        let json = serde_json::to_string_pretty(&entry.meta)
            .map_err(|e| format!("Error serializando Meta.json: {e}"))?;
        fs::write(&entry.meta_path, json).map_err(|e| format!("Error guardando Meta.json: {e}"))
    }

    fn sanitize_folder_name(raw: &str) -> String {
        let mut out = String::new();
        for ch in raw.chars() {
            if matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
                out.push('_');
            } else {
                out.push(ch);
            }
        }
        let trimmed = out.trim().trim_matches('.');
        if trimmed.is_empty() {
            "CustomSong".to_string()
        } else {
            trimmed.to_string()
        }
    }

    fn load_beat_icon_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
        let bytes = include_bytes!("../assets/icon.ico");
        let img = image::load_from_memory(bytes).ok()?.into_rgba8();
        let (w, h) = img.dimensions();
        let color_image = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &img);
        Some(ctx.load_texture(
            "dead_as_disco_beat_icon",
            color_image,
            egui::TextureOptions::LINEAR,
        ))
    }

    fn load_vanilla_icon_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
        let bytes = include_bytes!("../assets/VanillaMods.ico");
        let img = image::load_from_memory(bytes).ok()?.into_rgba8();
        let (w, h) = img.dimensions();
        let color_image = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &img);
        Some(ctx.load_texture(
            "dead_as_disco_vanilla_icon",
            color_image,
            egui::TextureOptions::LINEAR,
        ))
    }

    fn load_arena_icon_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
        let bytes = include_bytes!("../assets/ArenaSlot.ico");
        let img = image::load_from_memory(bytes).ok()?.into_rgba8();
        let (w, h) = img.dimensions();
        let color_image = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &img);
        Some(ctx.load_texture(
            "dead_as_disco_arena_icon",
            color_image,
            egui::TextureOptions::LINEAR,
        ))
    }

    fn render_square_icon(ui: &mut egui::Ui, tex: &egui::TextureHandle, size: f32) {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
        ui.painter().image(
            tex.id(),
            rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );
    }

    fn icon_for_mod(&self, mod_name: &str, is_enabled: bool) -> Option<&egui::TextureHandle> {
        let base_dir = if is_enabled {
            &self.paths.tilde_mods_dir
        } else {
            &self.paths.local_mods_dir
        };
        let mod_path = base_dir.join(mod_name);
        match classify_mod(&mod_path) {
            ModCategory::VanillaReplace => self
                .vanilla_icon_texture
                .as_ref()
                .or(self.icon_texture.as_ref()),
            ModCategory::CharacterSlotLoader => self.icon_texture.as_ref(),
            ModCategory::ArenaSlotLoader => self
                .arena_icon_texture
                .as_ref()
                .or(self.icon_texture.as_ref()),
        }
    }

    fn open_song_editor_for(&mut self, idx: usize) {
        let audio_to_play = if let Some(song) = self.imported_songs.get(idx) {
            self.editing_song_idx = Some(idx);
            self.editor_bpm_input = if song.meta.tempo > 0.0 {
                song.meta.tempo as f32
            } else {
                120.0
            };
            self.editor_offset_input = song.meta.beatOffset as f32;
            self.editor_start_input = song.meta.startSongOffset as f32;
            self.editor_end_input = song.meta.endSongOffset as f32;
            song.audio_path.clone()
        } else {
            None
        };

        if let Some(audio) = audio_to_play {
            if let Ok(Some(bpm)) = self.bgm.play_file(&audio) {
                self.manual_bpm_input = bpm;
            }
        }
    }

    fn apply_auto_bpm_in_editor(&mut self, idx: usize) {
        if let Some(detected) = self.bgm.detected_bpm {
            self.editor_bpm_input = detected.clamp(50.0, 240.0);
            self.status_msg = format!("Auto BPM detected: {:.1}", self.editor_bpm_input);
            return;
        }

        let audio_opt = self
            .imported_songs
            .get(idx)
            .and_then(|song| song.audio_path.clone());

        if let Some(audio) = audio_opt {
            if let Ok(Some(bpm)) = self.bgm.play_file(&audio) {
                self.editor_bpm_input = bpm.clamp(50.0, 240.0);
                self.status_msg = format!("Auto BPM detected: {:.1}", self.editor_bpm_input);
                return;
            }
        }

        let fallback = if self.manual_bpm_input > 0.0 {
            self.manual_bpm_input.clamp(50.0, 240.0)
        } else {
            120.0
        };
        self.editor_bpm_input = fallback;
        self.status_msg = format!("Auto BPM estimate set to {:.1}.", self.editor_bpm_input);
    }

    fn refresh_imported_songs(&mut self) {
        self.imported_songs = Self::scan_songs_folder(&self.songs_dir);
    }

    fn add_song_to_game(&mut self) {
        let Some(file) = rfd::FileDialog::new()
            .set_title("Select song to import into Dead as Disco")
            .add_filter("Audio", &["mp3", "wav", "ogg", "flac"])
            .pick_file()
        else {
            return;
        };

        let stem = file
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("CustomSong");
        let safe_name = Self::sanitize_folder_name(stem);
        let dest_folder = self.songs_dir.join(&safe_name);

        if let Err(e) = fs::create_dir_all(&dest_folder) {
            self.status_msg = format!("Error creando carpeta de canción: {e}");
            return;
        }

        let ext = file
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("mp3");
        let dest_audio = dest_folder.join(format!("{safe_name}.{ext}"));
        if let Err(e) = fs::copy(&file, &dest_audio) {
            self.status_msg = format!("Error copiando audio: {e}");
            return;
        }

        let meta_path = dest_folder.join("Meta.json");
        if !meta_path.exists() {
            let meta = SongMetaJson {
                songName: stem.to_string(),
                tempo: 120.0,
                beatOffset: 0.0,
                startSongOffset: 0.0,
                endSongOffset: 0.0,
                extra: BTreeMap::new(),
            };
            if let Ok(json) = serde_json::to_string_pretty(&meta) {
                let _ = fs::write(&meta_path, json);
            }
        }

        Self::mark_folder_as_mod_manager(&dest_folder);
        self.refresh_imported_songs();

        let target_idx = self
            .imported_songs
            .iter()
            .position(|s| s.folder_path == dest_folder || s.folder_name == safe_name);

        if let Some(idx) = target_idx {
            self.open_song_editor_for(idx);
        }
        self.status_msg = format!("Song added to ImportedSongs: '{stem}' [Mod Manager].");
    }

    fn cycle_language(&mut self) {
        self.language = self.language.next();
        self.status_msg = format!(
            "{} ({})",
            self.language.display_name(),
            self.language.code()
        );
    }

    fn open_game_location(&mut self) {
        if !self.paths.game_root.exists() {
            self.status_msg = format!("Folder not found: {}", self.paths.game_root.display());
            return;
        }
        match std::process::Command::new("explorer")
            .arg(&self.paths.game_root)
            .spawn()
        {
            Ok(_) => {
                self.status_msg = format!("Opened: {}", self.paths.game_root.display());
            }
            Err(e) => {
                self.status_msg = format!("Error opening folder: {e}");
            }
        }
    }

    fn pick_custom_music(&mut self) {
        let Some(file) = rfd::FileDialog::new()
            .set_title("Select audio file")
            .add_filter("Audio", &["mp3", "wav", "ogg", "flac"])
            .add_filter("All files", &["*"])
            .pick_file()
        else {
            return;
        };

        match self.bgm.play_file(&file) {
            Ok(bpm) => {
                if let Some(val) = bpm {
                    self.manual_bpm_input = val;
                    self.editor_bpm_input = val.clamp(50.0, 240.0);
                    self.status_msg = format!("Playing audio | Auto BPM: {val:.1}");
                } else {
                    self.status_msg =
                        "Playing audio (BPM not detected, using manual BPM).".into();
                }
            }
            Err(err) => {
                self.status_msg = err;
            }
        }
    }

    fn move_across_drives_if_needed(src: &Path, dst: &Path) -> Result<(), String> {
        if fs::rename(src, dst).is_ok() {
            return Ok(());
        }

        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Error creando carpeta destino: {e}"))?;
        }

        if src.is_dir() {
            copy_dir_recursive(src, dst)?;
            fs::remove_dir_all(src)
                .map_err(|e| format!("Copiado, pero error borrando origen: {e}"))?;
            Ok(())
        } else if src.is_file() {
            fs::copy(src, dst).map_err(|e| format!("Error copiando archivo: {e}"))?;
            fs::remove_file(src)
                .map_err(|e| format!("Copiado, pero error borrando archivo origen: {e}"))?;
            Ok(())
        } else {
            Err(format!("No existe el origen: {}", src.display()))
        }
    }

    fn open_url_in_browser(&mut self, url: &str) {
        match std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn()
        {
            Ok(_) => self.status_msg = format!("Opening link: {url}"),
            Err(e) => self.status_msg = format!("Error opening link: {e}"),
        }
    }

    fn open_nexus_with_login_prompt(&mut self, url: &str) {
        if !self.dont_show_nexus_warning_again {
            self.pending_nexus_url = Some(url.to_string());
        } else {
            self.open_url_in_browser(url);
        }
    }

    fn trigger_base_mod_download(&mut self, kind: BaseModKind) {
        let url = kind.download_url();
        if kind.requires_nexus_login_notice() {
            self.open_nexus_with_login_prompt(url);
        } else {
            self.open_url_in_browser(url);
        }
    }

    fn strip_mod_extensions(file_name: &str) -> String {
        let lower = file_name.to_lowercase();
        for ext in [".ucas", ".utoc", ".pak"] {
            if lower.ends_with(ext) {
                return file_name[..file_name.len() - ext.len()].to_string();
            }
        }
        Path::new(file_name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(file_name)
            .to_string()
    }

    fn scan_loose_files_in_dir(dir: &Path, groups: &mut BTreeMap<String, Vec<PathBuf>>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let lower = name.to_lowercase();
            if lower.ends_with(".pak") || lower.ends_with(".ucas") || lower.ends_with(".utoc") {
                let base = Self::strip_mod_extensions(name);
                groups.entry(base).or_default().push(path);
            }
        }
    }

    fn refresh_all(&mut self) {
        self.disabled_mods.clear();
        self.enabled_mods.clear();

        if let Ok(entries) = fs::read_dir(&self.paths.local_mods_dir) {
            for entry in entries.flatten() {
                if let Some(name) = entry.file_name().to_str() {
                    self.disabled_mods.push(name.to_string());
                }
            }
            self.disabled_mods.sort();
        }

        if let Ok(entries) = fs::read_dir(&self.paths.tilde_mods_dir) {
            for entry in entries.flatten() {
                if let Some(name) = entry.file_name().to_str() {
                    self.enabled_mods.push(name.to_string());
                }
            }
            self.enabled_mods.sort();
        }

        let mut map: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
        Self::scan_loose_files_in_dir(&self.paths.local_mods_dir, &mut map);
        Self::scan_loose_files_in_dir(&self.paths.tilde_mods_dir, &mut map);

        self.loose_groups = map
            .into_iter()
            .map(|(folder_name, mut files)| {
                files.sort();
                LooseFileGroup { folder_name, files }
            })
            .collect();
    }

    fn organize_loose_group(&mut self, idx: usize) {
        let Some(group) = self.loose_groups.get(idx).cloned() else {
            return;
        };
        let Some(first_file) = group.files.first() else {
            return;
        };
        let Some(parent_dir) = first_file.parent() else {
            return;
        };

        let target_folder = parent_dir.join(&group.folder_name);
        if let Err(e) = fs::create_dir_all(&target_folder) {
            self.status_msg = format!("Error creando carpeta '{}': {e}", group.folder_name);
            return;
        }

        let mut moved = 0;
        for file in &group.files {
            if let Some(fname) = file.file_name() {
                let dst = target_folder.join(fname);
                if Self::move_across_drives_if_needed(file, &dst).is_ok() {
                    moved += 1;
                }
            }
        }

        self.status_msg = format!("Moved {moved} file(s) to '{}'.", group.folder_name);
        self.refresh_all();
    }

    fn toggle_mod(&mut self, name: &str, enable: bool) {
        if let Err(e) = self.paths.ensure_essential_dirs() {
            self.status_msg = e;
            return;
        }

        let (src, dst) = if enable {
            (
                self.paths.local_mods_dir.join(name),
                self.paths.tilde_mods_dir.join(name),
            )
        } else {
            (
                self.paths.tilde_mods_dir.join(name),
                self.paths.local_mods_dir.join(name),
            )
        };

        if !src.exists() {
            self.status_msg = format!("Not found: '{}'.", src.display());
            return;
        }

        match Self::move_across_drives_if_needed(&src, &dst) {
            Ok(_) => {
                self.status_msg = if enable {
                    format!("Enabled '{}' -> ~mods", name)
                } else {
                    format!("Disabled '{}' -> mods/", name)
                };
                self.refresh_all();
            }
            Err(e) => {
                self.status_msg = format!("Error moving '{}': {e}", name);
            }
        }
    }

    fn request_delete_mod(&mut self, name: &str, is_enabled: bool) {
        let base_dir = if is_enabled {
            &self.paths.tilde_mods_dir
        } else {
            &self.paths.local_mods_dir
        };
        let target_path = base_dir.join(name);

        if !target_path.exists() {
            self.status_msg = format!("Not found: '{}'.", target_path.display());
            self.refresh_all();
            return;
        }

        let pending = PendingModDelete {
            name: name.to_string(),
            is_enabled,
            path: target_path,
        };

        if self.dont_ask_delete_mod_again {
            self.execute_mod_delete(pending);
        } else {
            self.pending_mod_delete = Some(pending);
        }
    }

    fn execute_mod_delete(&mut self, item: PendingModDelete) {
        let res = if item.path.is_dir() {
            fs::remove_dir_all(&item.path)
        } else {
            fs::remove_file(&item.path)
        };

        match res {
            Ok(_) => {
                self.status_msg = format!("Deleted mod '{}'.", item.name);
                self.refresh_all();
            }
            Err(e) => {
                self.status_msg = format!("Error deleting '{}': {e}", item.name);
            }
        }
    }

    fn render_delete_mod_modal(&mut self, ctx: &egui::Context) {
        let Some(pending) = self.pending_mod_delete.clone() else {
            return;
        };

        let mut close_modal = false;
        let mut confirm_delete = false;

        let title = self.tr4(
            "Confirm Mod Deletion",
            "Confirmar borrado de mod",
            "Confirmer la suppression du mod",
            "Подтверждение удаления мода",
        );
        let question = self.tr4(
            "Are you sure you want to permanently delete this mod?",
            "¿Estás seguro de que deseas borrar este mod de forma permanente?",
            "Voulez-vous vraiment supprimer définitivement ce mod ?",
            "Вы уверены, что хотите навсегда удалить этот мод?",
        );
        let dont_ask_lbl = self.tr4(
            "Don't show this confirmation again",
            "No volver a mostrar esta confirmación",
            "Ne plus afficher cette confirmation",
            "Больше не показывать это подтверждение",
        );
        let cancel_lbl = self.tr4("Cancel", "Cancelar", "Annuler", "Отмена");
        let delete_lbl = self.tr4("Delete", "Borrar", "Supprimer", "Удалить");

        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .frame(
                egui::Frame::window(&ctx.style())
                    .fill(egui::Color32::from_rgb(16, 15, 22))
                    .stroke(egui::Stroke::new(1.5, egui::Color32::from_rgb(235, 85, 85))),
            )
            .show(ctx, |ui| {
                ui.colored_label(egui::Color32::from_rgb(245, 115, 115), question);
                ui.add_space(6.0);
                ui.strong(&pending.name);
                ui.monospace(pending.path.display().to_string());
                ui.add_space(8.0);
                ui.checkbox(&mut self.dont_ask_delete_mod_again, dont_ask_lbl);
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button(cancel_lbl).clicked() {
                        close_modal = true;
                    }
                    let del_btn = egui::Button::new(
                        egui::RichText::new(delete_lbl)
                            .strong()
                            .color(egui::Color32::WHITE),
                    )
                    .fill(egui::Color32::from_rgb(205, 45, 45));
                    if ui.add(del_btn).clicked() {
                        confirm_delete = true;
                        close_modal = true;
                    }
                });
            });

        if confirm_delete {
            self.execute_mod_delete(pending);
        }
        if close_modal {
            self.pending_mod_delete = None;
        }
    }

    fn set_all_mods(&mut self, enable: bool) {
        if enable {
            let list = self.disabled_mods.clone();
            for m in list {
                self.toggle_mod(&m, true);
            }
            self.status_msg = "All available mods enabled.".into();
        } else {
            let list = self.enabled_mods.clone();
            for m in list {
                self.toggle_mod(&m, false);
            }
            self.status_msg = "All active mods disabled.".into();
        }
    }

    fn extract_archive_to_dir(archive_path: &Path, dest_dir: &Path) -> Result<(), String> {
        fs::create_dir_all(dest_dir)
            .map_err(|e| format!("No se pudo crear carpeta de extracción: {e}"))?;

        let ext = archive_path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_lowercase())
            .unwrap_or_default();

        if ext == "zip" {
            let ps_cmd = format!(
                "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
                archive_path.display().to_string().replace('\'', "''"),
                dest_dir.display().to_string().replace('\'', "''")
            );
            let out = std::process::Command::new("powershell")
                .args(["-NoProfile", "-Command", &ps_cmd])
                .output()
                .map_err(|e| format!("Error ejecutando PowerShell para .zip: {e}"))?;
            if out.status.success() {
                return Ok(());
            }
        }

        let seven_zip_candidates = [
            "7z",
            r"C:\Program Files\7-Zip\7z.exe",
            r"C:\Program Files (x86)\7-Zip\7z.exe",
        ];
        for bin in seven_zip_candidates {
            if let Ok(out) = std::process::Command::new(bin)
                .args([
                    "x",
                    &archive_path.display().to_string(),
                    &format!("-o{}", dest_dir.display()),
                    "-y",
                ])
                .output()
            {
                if out.status.success() {
                    return Ok(());
                }
            }
        }

        let winrar_candidates = [
            r"C:\Program Files\WinRAR\UnRAR.exe",
            r"C:\Program Files\WinRAR\WinRAR.exe",
            r"C:\Program Files (x86)\WinRAR\UnRAR.exe",
            r"C:\Program Files (x86)\WinRAR\WinRAR.exe",
        ];
        for bin in winrar_candidates {
            if Path::new(bin).exists() {
                if let Ok(out) = std::process::Command::new(bin)
                    .args([
                        "x",
                        "-y",
                        &archive_path.display().to_string(),
                        &format!("{}\\", dest_dir.display()),
                    ])
                    .output()
                {
                    if out.status.success() {
                        return Ok(());
                    }
                }
            }
        }

        if let Ok(out) = std::process::Command::new("tar")
            .args([
                "-xf",
                &archive_path.display().to_string(),
                "-C",
                &dest_dir.display().to_string(),
            ])
            .output()
        {
            if out.status.success() {
                return Ok(());
            }
        }

        Err(format!(
            "No se pudo extraer '{}'. Si es .rar o .7z, instala 7-Zip o WinRAR, o extráelo a carpeta.",
            archive_path.display()
        ))
    }

    fn add_mods_dialog(&mut self) {
        if let Err(e) = self.paths.ensure_essential_dirs() {
            self.status_msg = e;
            return;
        }
        let Some(files) = rfd::FileDialog::new()
            .set_title("Select mods (.zip, .rar, .7z, .pak, .ucas, .utoc)")
            .add_filter(
                "Mod archives & files",
                &["zip", "rar", "7z", "pak", "ucas", "utoc"],
            )
            .add_filter("Archives (.zip, .rar, .7z)", &["zip", "rar", "7z"])
            .add_filter("Mod files (.pak, .ucas, .utoc)", &["pak", "ucas", "utoc"])
            .add_filter("All files", &["*"])
            .pick_files()
        else {
            return;
        };

        let mut added = 0;
        let mut errors = Vec::new();

        for file in files {
            let ext = file
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_lowercase())
                .unwrap_or_default();

            if matches!(ext.as_str(), "zip" | "rar" | "7z") {
                let stem = file
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("imported_mod");
                let temp_extract = std::env::temp_dir().join(format!(
                    "discomanager_mod_{}_{}",
                    stem,
                    SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|d| d.as_millis())
                        .unwrap_or(0)
                ));

                if let Err(err) = Self::extract_archive_to_dir(&file, &temp_extract) {
                    errors.push(err);
                    continue;
                }

                let mut source_to_copy = temp_extract.clone();
                if let Ok(entries) = fs::read_dir(&temp_extract) {
                    let items: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
                    if items.len() == 1 && items[0].is_dir() {
                        source_to_copy = items[0].clone();
                    }
                }

                let dst_folder = self.paths.local_mods_dir.join(stem);
                match copy_dir_recursive(&source_to_copy, &dst_folder) {
                    Ok(_) => {
                        added += 1;
                        let _ = fs::remove_dir_all(&temp_extract);
                    }
                    Err(err) => errors.push(err),
                }
            } else if let Some(fname) = file.file_name() {
                let dst = self.paths.local_mods_dir.join(fname);
                if fs::copy(&file, &dst).is_ok() {
                    added += 1;
                } else {
                    errors.push(format!("No se pudo copiar '{}'", file.display()));
                }
            }
        }

        if errors.is_empty() {
            self.status_msg = format!("Added {added} mod(s) to mods/.");
        } else {
            self.status_msg = format!("Added {added} mod(s). {}", errors.join(" | "));
        }
        self.refresh_all();
    }

    fn launch_game(&mut self) {
        let t = texts_for(self.language);
        if self.bgm.mute_on_launch && self.bgm.is_playing {
            self.bgm.pause();
        }

        self.launch_spinner_until = Some(Instant::now() + std::time::Duration::from_secs(4));

        let exe_candidates = [
            self.paths
                .game_root
                .join("Pagoda")
                .join("Binaries")
                .join("Win64")
                .join("PagodaSteam-Win64-Shipping.exe"),
            self.paths.game_root.join("Pagoda.exe"),
        ];

        if let Some(exe) = exe_candidates.into_iter().find(|p| p.exists()) {
            match std::process::Command::new(&exe).spawn() {
                Ok(_) => self.status_msg = format!("{} ({})", t.launching_game, exe.display()),
                Err(e) => self.status_msg = format!("Error launching game: {e}"),
            }
        } else {
            let _ = std::process::Command::new("cmd")
                .args(["/C", "start", "", "steam://rungameid/3763830"])
                .spawn();
            self.status_msg = format!("{} (Steam)", t.launching_game);
        }
    }

    fn activate_button(ui: &mut egui::Ui, label: &str) -> bool {
        let green_text = egui::Color32::from_rgb(95, 235, 130);
        ui.add(egui::Button::new(egui::RichText::new(label).color(green_text)))
            .clicked()
    }

    fn deactivate_button(ui: &mut egui::Ui, label: &str) -> bool {
        let red_text = egui::Color32::from_rgb(245, 95, 95);
        ui.add(egui::Button::new(egui::RichText::new(label).color(red_text)))
            .clicked()
    }

    fn pick_base_mod_archive(&mut self, kind: BaseModKind) {
        let t = texts_for(self.language);
        let Some(picked) = rfd::FileDialog::new()
            .set_title(&format!("{} - {}", t.browse_btn, kind.label()))
            .add_filter("Archives", &["zip", "rar", "7z"])
            .add_filter("All files", &["*"])
            .pick_file()
        else {
            return;
        };

        match prepare_archive_or_folder(&picked, &self.paths) {
            Ok(ready_dir) => {
                self.selected_base_target = Some((kind, ready_dir));
                self.status_msg = format!("{} -> {}", kind.label(), t.install_btn);
            }
            Err(err) => {
                self.status_msg = err;
            }
        }
    }

    fn render_base_mod_control(&mut self, ui: &mut egui::Ui, kind: BaseModKind) {
        let t = texts_for(self.language);
        let installed = is_installed(kind, &self.paths);
        ui.group(|ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.strong(kind.label());
                if installed {
                    ui.colored_label(egui::Color32::from_rgb(90, 220, 130), t.installed_badge);
                } else {
                    ui.colored_label(egui::Color32::from_rgb(235, 95, 95), t.missing_badge);
                }
            });

            ui.horizontal(|ui| {
                if ui.small_button(t.download_btn).clicked() {
                    self.trigger_base_mod_download(kind);
                }

                if installed {
                    if ui.small_button(t.update_btn).clicked() {
                        self.pick_base_mod_archive(kind);
                    }
                    if ui.small_button(t.delete_btn).clicked() {
                        if kind == BaseModKind::Ue4ss {
                            self.confirm_delete_ue4ss = true;
                        } else if let Err(err) = remove_base_mod(kind, &self.paths) {
                            self.status_msg = err;
                        } else {
                            self.status_msg = format!("{} - {}", kind.label(), t.delete_btn);
                        }
                    }
                } else {
                    let has_picked = self
                        .selected_base_target
                        .as_ref()
                        .map(|(k, _)| *k == kind)
                        .unwrap_or(false);
                    if ui.small_button(t.browse_btn).clicked() {
                        self.pick_base_mod_archive(kind);
                    }
                    if has_picked && ui.small_button(t.install_btn).clicked() {
                        if let Some((_, folder)) = self.selected_base_target.take() {
                            match install_from_extracted_folder(kind, &folder, &self.paths) {
                                Ok(msg) => self.status_msg = msg,
                                Err(err) => self.status_msg = err,
                            }
                        }
                    }
                }
            });
        });
    }

    fn render_nexus_warning_window(&mut self, ctx: &egui::Context) {
        let Some(url) = self.pending_nexus_url.clone() else {
            return;
        };

        let mut close_window = false;
        let mut proceed_url: Option<String> = None;

        let title = self.tr4(
            "Nexus Mods — Sign-in Required",
            "Nexus Mods — Sesión requerida",
            "Nexus Mods — Connexion requise",
            "Nexus Mods — Требуется вход",
        );
        let body_msg = self.tr4(
            "If it's your first time or you aren't signed in yet, make sure you're logged into your Nexus Mods account to download or view mods.",
            "Si es tu primera vez o no has iniciado sesión, recuerda iniciar sesión en tu cuenta de Nexus Mods para descargar o ver mods.",
            "Si c'est votre première visite ou que vous n'êtes pas connecté, connectez-vous à votre compte Nexus Mods pour télécharger ou voir les mods.",
            "Если вы здесь впервые или ещё не вошли в аккаунт, убедитесь, что вы авторизованы в Nexus Mods для скачивания и просмотра модов.",
        );
        let dont_show_lbl = self.tr4(
            "Don't show again",
            "No volver a mostrar este aviso",
            "Ne plus afficher cet avertissement",
            "Больше не показывать это уведомление",
        );
        let cancel_lbl = self.tr4("Cancel", "Cancelar", "Annuler", "Отмена");
        let open_lbl = self.tr4(
            "Open Nexus Mods",
            "Abrir Nexus Mods",
            "Ouvrir Nexus Mods",
            "Открыть Nexus Mods",
        );

        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .frame(
                egui::Frame::window(&ctx.style())
                    .fill(egui::Color32::from_rgb(16, 15, 22))
                    .stroke(egui::Stroke::new(1.5, egui::Color32::from_rgb(215, 105, 20))),
            )
            .show(ctx, |ui| {
                ui.colored_label(egui::Color32::from_rgb(245, 165, 75), body_msg);
                ui.add_space(6.0);
                ui.monospace(url.clone());
                ui.add_space(8.0);
                ui.checkbox(&mut self.dont_show_nexus_warning_again, dont_show_lbl);
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button(cancel_lbl).clicked() {
                        close_window = true;
                    }
                    let open_btn = egui::Button::new(
                        egui::RichText::new(open_lbl)
                            .strong()
                            .color(egui::Color32::WHITE),
                    )
                    .fill(egui::Color32::from_rgb(215, 105, 20));
                    if ui.add(open_btn).clicked() {
                        proceed_url = Some(url);
                        close_window = true;
                    }
                });
            });

        if close_window {
            self.pending_nexus_url = None;
        }
        if let Some(target_url) = proceed_url {
            self.open_url_in_browser(&target_url);
        }
    }

    fn render_songs_manager_window(&mut self, ctx: &egui::Context) {
        if !self.songs_manager_open {
            return;
        }
        let t = texts_for(self.language);
        let mut open = self.songs_manager_open;
        let mut open_editor_idx: Option<usize> = None;
        let mut delete_idx: Option<usize> = None;
        let mut reload_clicked = false;
        let query = self.song_search_query.trim().to_lowercase();
        let no_matches_lbl = self.tr4(
            "No matching songs.",
            "No hay canciones que coincidan.",
            "Aucune chanson correspondante.",
            "Подходящих песен нет.",
        );

        egui::Window::new(t.songs_manager_title)
            .open(&mut open)
            .default_width(560.0)
            .max_height(520.0)
            .resizable(true)
            .frame(
                egui::Frame::window(&ctx.style())
                    .fill(egui::Color32::from_rgb(14, 14, 20))
                    .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(135, 55, 220))),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label("🔎");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.song_search_query)
                            .hint_text(t.search_song_placeholder)
                            .desired_width(260.0),
                    );
                    if !self.song_search_query.is_empty() && ui.small_button("X").clicked() {
                        self.song_search_query.clear();
                    }
                    if ui.small_button(t.refresh_btn).clicked() {
                        reload_clicked = true;
                    }
                });

                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.colored_label(
                        egui::Color32::from_rgb(195, 110, 255),
                        "■ Mod Manager",
                    );
                    ui.weak("  |  ");
                    ui.label("■ Dead as Disco (Base)");
                });
                ui.monospace(self.songs_dir.display().to_string());
                ui.add_space(4.0);

                let filtered_indices: Vec<usize> = (0..self.imported_songs.len())
                    .filter(|&idx| {
                        if query.is_empty() {
                            return true;
                        }
                        let s = &self.imported_songs[idx];
                        s.meta.songName.to_lowercase().contains(&query)
                            || s.folder_name.to_lowercase().contains(&query)
                    })
                    .collect();

                if filtered_indices.is_empty() {
                    ui.weak(&no_matches_lbl);
                } else {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for idx in filtered_indices {
                            let song = &self.imported_songs[idx];
                            ui.group(|ui| {
                                ui.horizontal(|ui| {
                                    if song.from_mod_manager {
                                        ui.colored_label(
                                            egui::Color32::from_rgb(195, 110, 255),
                                            egui::RichText::new(&song.meta.songName).strong(),
                                        );
                                        ui.colored_label(
                                            egui::Color32::from_rgb(175, 95, 245),
                                            "[Mod Manager]",
                                        );
                                    } else {
                                        ui.strong(&song.meta.songName);
                                        ui.weak("[Base]");
                                    }

                                    ui.weak(format!("BPM: {:.1}", song.meta.tempo));
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui
                                                .small_button(
                                                    egui::RichText::new(t.delete_song_btn)
                                                        .color(egui::Color32::from_rgb(245, 95, 95)),
                                                )
                                                .clicked()
                                            {
                                                delete_idx = Some(idx);
                                            }
                                            if ui.small_button(t.edit_song_btn).clicked() {
                                                open_editor_idx = Some(idx);
                                            }
                                        },
                                    );
                                });
                            });
                            ui.add_space(2.0);
                        }
                    });
                }
            });

        self.songs_manager_open = open;

        if reload_clicked {
            self.refresh_imported_songs();
        }
        if let Some(idx) = open_editor_idx {
            self.open_song_editor_for(idx);
        }
        if let Some(idx) = delete_idx {
            if let Some(target) = self.imported_songs.get(idx).cloned() {
                let name = target.meta.songName.clone();
                let res = if target.folder_path.exists() {
                    fs::remove_dir_all(&target.folder_path)
                        .map_err(|e| format!("Error borrando canción: {e}"))
                } else {
                    Ok(())
                };
                match res {
                    Ok(_) => {
                        if self.editing_song_idx == Some(idx) {
                            self.editing_song_idx = None;
                        }
                        self.refresh_imported_songs();
                        self.status_msg = format!("Deleted song '{name}'.");
                    }
                    Err(e) => self.status_msg = e,
                }
            }
        }
    }

    fn beat_pulse_value(bpm: f32) -> f32 {
        let safe_bpm = bpm.clamp(40.0, 300.0);
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);
        let beat_len = 60.0 / (safe_bpm as f64);
        let phase = (secs % beat_len) / beat_len;
        ((1.0 - phase) as f32).powi(3)
    }

    fn format_mm_ss(secs: f32) -> String {
        let total = secs.max(0.0).round() as u32;
        format!("{:02}:{:02}", total / 60, total % 60)
    }

    fn render_song_editor_window(&mut self, ctx: &egui::Context) {
        let Some(idx) = self.editing_song_idx else {
            return;
        };
        if idx >= self.imported_songs.len() {
            self.editing_song_idx = None;
            return;
        }

        ctx.request_repaint();

        let t = texts_for(self.language);
        let mut keep_open = true;
        let mut save_and_exit = false;
        let mut auto_bpm_clicked = false;
        let mut pick_audio_clicked = false;
        let mut seek_target_progress: Option<f32> = None;
        let mut seek_delta_secs: Option<f32> = None;

        let pulse = Self::beat_pulse_value(self.editor_bpm_input);
        let mut scrub = self.bgm.progress();
        let cur_time_str = Self::format_mm_ss(self.bgm.current_pos_secs);
        let dur_time_str = Self::format_mm_ss(self.bgm.duration_secs);
        let name_lbl = self.tr4("Name:", "Nombre:", "Nom :", "Название:");

        egui::Window::new(t.song_editor_title)
            .open(&mut keep_open)
            .default_width(540.0)
            .min_width(490.0)
            .resizable(true)
            .frame(
                egui::Frame::window(&ctx.style())
                    .fill(egui::Color32::from_rgb(12, 12, 18))
                    .stroke(egui::Stroke::new(1.5, egui::Color32::from_rgb(145, 55, 235))),
            )
            .show(ctx, |ui| {
                let entry = &mut self.imported_songs[idx];

                ui.horizontal(|ui| {
                    if let Some(ref tex) = self.icon_texture {
                        let base_size = 44.0;
                        let size = base_size + pulse * 10.0;
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(56.0, 56.0), egui::Sense::hover());
                        let draw_rect = egui::Rect::from_center_size(
                            rect.center(),
                            egui::vec2(size, size),
                        );
                        ui.painter().image(
                            tex.id(),
                            draw_rect,
                            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                            egui::Color32::WHITE,
                        );
                    }

                    ui.vertical(|ui| {
                        ui.colored_label(
                            egui::Color32::from_rgb(185, 95, 255),
                            egui::RichText::new(&entry.meta.songName).strong().size(18.0),
                        );
                        ui.weak(t.beginner_tip_songs);
                    });
                });

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(&name_lbl);
                    ui.text_edit_singleline(&mut entry.meta.songName);
                });

                ui.add_space(8.0);
                egui::Grid::new("song_editor_metrics_grid")
                    .num_columns(4)
                    .spacing([12.0, 6.0])
                    .show(ui, |ui| {
                        ui.weak("TEMPO (BPM)");
                        ui.weak("BEAT OFFSET");
                        ui.weak("START TIME");
                        ui.weak("END TIME");
                        ui.end_row();

                        ui.colored_label(
                            egui::Color32::from_rgb(65, 235, 255),
                            egui::RichText::new(format!("{:.1}", self.editor_bpm_input))
                                .strong()
                                .size(16.0),
                        );
                        ui.label(
                            egui::RichText::new(format!("{:.0}", self.editor_offset_input))
                                .strong()
                                .size(16.0),
                        );
                        ui.label(
                            egui::RichText::new(format!("{:.2}", self.editor_start_input))
                                .strong()
                                .size(16.0),
                        );
                        ui.label(
                            egui::RichText::new(format!("{:.2}", self.editor_end_input))
                                .strong()
                                .size(16.0),
                        );
                        ui.end_row();
                    });

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add(
                        egui::Slider::new(&mut self.editor_bpm_input, 50.0..=240.0)
                            .text("BPM"),
                    );
                    if ui.button(t.auto_detect_bpm_btn).clicked() {
                        auto_bpm_clicked = true;
                    }
                });

                ui.add(
                    egui::Slider::new(&mut self.editor_offset_input, -2000.0..=2000.0)
                        .text("Beat Offset"),
                );
                ui.add(
                    egui::Slider::new(&mut self.editor_start_input, 0.0..=180.0)
                        .text("Start Time (s)"),
                );
                ui.add(
                    egui::Slider::new(&mut self.editor_end_input, 0.0..=360.0)
                        .text("End Time (s)"),
                );

                ui.add_space(6.0);
                let (bar_rect, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 22.0),
                    egui::Sense::hover(),
                );
                ui.painter().rect_filled(
                    bar_rect,
                    3.0,
                    egui::Color32::from_rgb(24, 24, 34),
                );
                let beat_w = (bar_rect.width() * (0.18 + pulse * 0.65)).min(bar_rect.width());
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(
                        bar_rect.left_top(),
                        egui::vec2(beat_w, bar_rect.height()),
                    ),
                    3.0,
                    egui::Color32::from_rgb(155, 65, 245),
                );

                ui.add_space(8.0);
                ui.group(|ui| {
                    ui.horizontal(|ui| {
                        if ui.small_button("<< -5s").clicked() {
                            seek_delta_secs = Some(-5.0);
                        }
                        let slider_resp = ui.add(
                            egui::Slider::new(&mut scrub, 0.0..=1.0).show_value(false),
                        );
                        if slider_resp.dragged() || slider_resp.changed() {
                            seek_target_progress = Some(scrub);
                        }
                        if ui.small_button("+5s >>").clicked() {
                            seek_delta_secs = Some(5.0);
                        }
                        ui.monospace(format!("{cur_time_str} / {dur_time_str}"));
                    });

                    ui.horizontal(|ui| {
                        if self.bgm.track_path.is_some() {
                            let play_lbl = if self.bgm.is_playing {
                                t.pause_btn
                            } else {
                                t.resume_btn
                            };
                            if ui.button(play_lbl).clicked() {
                                self.bgm.toggle_play_pause();
                            }
                            if ui.button(t.stop_btn).clicked() {
                                self.bgm.stop();
                            }
                        }
                        if ui.small_button(t.choose_audio_btn).clicked() {
                            pick_audio_clicked = true;
                        }
                    });
                });

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let disabled_btn = egui::Button::new(
                        egui::RichText::new(t.create_bpm_disabled_btn)
                            .color(egui::Color32::from_rgb(130, 130, 138)),
                    )
                    .fill(egui::Color32::from_rgb(48, 48, 54));
                    ui.add_enabled(false, disabled_btn)
                        .on_disabled_hover_text(t.create_bpm_soon_hint);

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let save_btn = egui::Button::new(
                            egui::RichText::new(t.save_meta_btn)
                                .strong()
                                .color(egui::Color32::from_rgb(10, 12, 16)),
                        )
                        .fill(egui::Color32::from_rgb(45, 225, 245));
                        if ui.add(save_btn).clicked() {
                            save_and_exit = true;
                        }
                    });
                });
            });

        if let Some(target_p) = seek_target_progress {
            if let Err(err) = self.bgm.seek_to_progress(target_p) {
                self.status_msg = err;
            }
        }
        if let Some(delta) = seek_delta_secs {
            if let Err(err) = self.bgm.seek_by_seconds(delta) {
                self.status_msg = err;
            }
        }
        if auto_bpm_clicked {
            self.apply_auto_bpm_in_editor(idx);
        }
        if pick_audio_clicked {
            self.pick_custom_music();
        }

        if save_and_exit {
            let entry = &mut self.imported_songs[idx];
            entry.meta.tempo = self.editor_bpm_input as f64;
            entry.meta.beatOffset = self.editor_offset_input as f64;
            entry.meta.startSongOffset = self.editor_start_input as f64;
            entry.meta.endSongOffset = self.editor_end_input as f64;

            if let Err(err) = Self::save_song_meta_file(entry) {
                self.status_msg = err;
            } else {
                Self::mark_folder_as_mod_manager(&entry.folder_path);
                entry.from_mod_manager = true;
                self.status_msg = format!("Saved Meta.json for '{}'.", entry.meta.songName);
                self.editing_song_idx = None;
            }
        } else if !keep_open {
            self.editing_song_idx = None;
        }
    }

    fn render_customize_window(&mut self, ctx: &egui::Context) {
        if !self.customize_open {
            return;
        }

        let t = texts_for(self.language);
        let mut open = self.customize_open;

        egui::Window::new(t.customize_btn)
            .open(&mut open)
            .default_width(470.0)
            .min_width(420.0)
            .max_height(520.0)
            .resizable(true)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(
                        &mut self.customize_tab,
                        CustomizeTab::Visual,
                        t.tab_visual,
                    );
                    ui.selectable_value(
                        &mut self.customize_tab,
                        CustomizeTab::ListAndThemes,
                        t.tab_list,
                    );
                    ui.selectable_value(
                        &mut self.customize_tab,
                        CustomizeTab::MusicAndBeat,
                        t.tab_music,
                    );
                });
                ui.add_space(6.0);

                egui::ScrollArea::vertical().show(ui, |ui| match self.customize_tab {
                    CustomizeTab::Visual => {
                        ui.strong(t.bg_color_label);
                        ui.weak(t.bg_color_hint);
                        let mut color = egui::Color32::from_rgb(
                            self.theme_cfg.dark_color[0],
                            self.theme_cfg.dark_color[1],
                            self.theme_cfg.dark_color[2],
                        );
                        if ui.color_edit_button_srgba(&mut color).changed() {
                            self.theme_cfg.dark_color =
                                clamp_dark_rgb([color.r(), color.g(), color.b()]);
                        }
                    }
                    CustomizeTab::ListAndThemes => {
                        ui.strong(t.themes_label);
                        ui.weak(t.soon_label);
                        ui.add_space(10.0);
                        ui.add_space(8.0);
                        ui.strong(t.list_style_label);
                        ui.radio_value(
                            &mut self.theme_cfg.list_style,
                            ListStyle::Vertical,
                            t.list_vertical,
                        );
                        ui.radio_value(
                            &mut self.theme_cfg.list_style,
                            ListStyle::HorizontalExperimental,
                            t.list_horizontal,
                        );
                    }
                    CustomizeTab::MusicAndBeat => {
                        ui.horizontal(|ui| {
                            if ui.button(t.choose_audio_btn).clicked() {
                                self.pick_custom_music();
                            }
                            if self.bgm.track_path.is_some() {
                                let label = if self.bgm.is_playing {
                                    t.pause_btn
                                } else {
                                    t.resume_btn
                                };
                                if ui.button(label).clicked() {
                                    self.bgm.toggle_play_pause();
                                }
                                if ui.button(t.stop_btn).clicked() {
                                    self.bgm.stop();
                                }
                            }
                        });

                        if let Some(ref track) = self.bgm.track_path {
                            let fname = Path::new(track)
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or(track);
                            ui.monospace(fname);
                        }

                        ui.add_space(6.0);
                        let mut vol = self.bgm.volume;
                        if ui
                            .add(egui::Slider::new(&mut vol, 0.0..=1.5).text(t.volume_label))
                            .changed()
                        {
                            self.bgm.set_volume(vol);
                        }

                        ui.checkbox(&mut self.bgm.mute_on_launch, t.mute_on_launch_label);
                        ui.checkbox(
                            &mut self.bgm.beat_bg_brightness,
                            t.beat_bg_brightness_label,
                        );

                        ui.add_space(8.0);
                        ui.add_space(6.0);

                        match self.bgm.detected_bpm {
                            Some(bpm) => {
                                ui.label(format!("{} {bpm:.1}", t.auto_bpm_label));
                            }
                            None => {
                                ui.weak(t.auto_bpm_none);
                            }
                        }

                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    egui::Slider::new(&mut self.manual_bpm_input, 60.0..=200.0)
                                        .text(t.manual_bpm_label),
                                )
                                .changed()
                            {
                                self.bgm.manual_bpm_override = Some(self.manual_bpm_input);
                            }
                            if self.bgm.manual_bpm_override.is_some()
                                && ui.small_button(t.auto_btn).clicked()
                            {
                                self.bgm.manual_bpm_override = None;
                                if let Some(d) = self.bgm.detected_bpm {
                                    self.manual_bpm_input = d;
                                }
                            }
                        });

                        ui.add_space(8.0);
                        ui.label(t.title_anim_label);
                        ui.horizontal(|ui| {
                            for anim in [
                                TitleAnimation::Bounce,
                                TitleAnimation::Wave,
                                TitleAnimation::Pulse,
                                TitleAnimation::Static,
                            ] {
                                ui.selectable_value(&mut self.bgm.title_anim, anim, anim.label());
                            }
                        });

                        ui.add_space(8.0);
                        ui.label(t.title_fx_label);
                        ui.horizontal(|ui| {
                            for fx in [
                                TitleFxMode::None,
                                TitleFxMode::Ghost,
                                TitleFxMode::Neon,
                                TitleFxMode::RgbSplit,
                            ] {
                                ui.selectable_value(&mut self.bgm.title_fx, fx, fx.label());
                            }
                        });

                        if self.bgm.title_fx != TitleFxMode::None {
                            ui.add_space(4.0);
                            ui.colored_label(
                                egui::Color32::from_rgb(245, 175, 65),
                                t.perf_warning_label,
                            );
                        }
                    }
                });
            });
        self.customize_open = open;
    }

    fn render_title_with_fx(
        &self,
        ui: &mut egui::Ui,
        pos: egui::Pos2,
        text: &str,
        font: egui::FontId,
    ) {
        let imp = self.bgm.beat_impulse();
        match self.bgm.title_fx {
            TitleFxMode::None => {}
            TitleFxMode::Ghost => {
                for (dx, dy, alpha) in [(-6.0, 1.5, 85u8), (-12.0, 3.0, 45u8)] {
                    ui.painter().text(
                        pos + egui::vec2(dx, dy),
                        egui::Align2::LEFT_CENTER,
                        text,
                        font.clone(),
                        egui::Color32::from_rgba_unmultiplied(210, 140, 255, alpha),
                    );
                }
            }
            TitleFxMode::Neon => {
                let glow_alpha = (55.0 + imp * 55.0).clamp(0.0, 140.0) as u8;
                let glow_color = egui::Color32::from_rgba_unmultiplied(185, 85, 255, glow_alpha);
                for offset in [
                    egui::vec2(-2.0, 0.0),
                    egui::vec2(2.0, 0.0),
                    egui::vec2(0.0, -2.0),
                    egui::vec2(0.0, 2.0),
                ] {
                    ui.painter().text(
                        pos + offset,
                        egui::Align2::LEFT_CENTER,
                        text,
                        font.clone(),
                        glow_color,
                    );
                }
            }
            TitleFxMode::RgbSplit => {
                let shift = 2.0 + imp * 3.5;
                ui.painter().text(
                    pos + egui::vec2(-shift, 0.0),
                    egui::Align2::LEFT_CENTER,
                    text,
                    font.clone(),
                    egui::Color32::from_rgba_unmultiplied(255, 70, 110, 140),
                );
                ui.painter().text(
                    pos + egui::vec2(shift, 0.0),
                    egui::Align2::LEFT_CENTER,
                    text,
                    font.clone(),
                    egui::Color32::from_rgba_unmultiplied(70, 235, 255, 140),
                );
            }
        }

        ui.painter().text(
            pos,
            egui::Align2::LEFT_CENTER,
            text,
            font,
            egui::Color32::WHITE,
        );
    }

    fn render_settings_window(&mut self, ctx: &egui::Context) {
        if !self.settings_open {
            return;
        }
        let t = texts_for(self.language);
        let mut open = self.settings_open;

        let tab_paths_lbl = self.tr4(
            "Paths & Folders",
            "Rutas y carpetas",
            "Chemins et dossiers",
            "Пути и папки",
        );
        let tab_credits_lbl = self.tr4("Credits", "Créditos", "Crédits", "Авторы");
        let folder_paths_hdr = self.tr4(
            "Folder Paths",
            "Rutas de carpetas",
            "Chemins des dossiers",
            "Пути к папкам",
        );
        let open_songs_lbl = self.tr4(
            "Open ImportedSongs",
            "Abrir ImportedSongs",
            "Ouvrir ImportedSongs",
            "Открыть ImportedSongs",
        );
        let creator_role = self.tr4(
            "Creator / Author",
            "Creador / Autor",
            "Créateur / Auteur",
            "Создатель / Автор",
        );
        let creator_desc = self.tr4(
            "Idea, design, testing, and mod manager direction.",
            "Idea, diseño, pruebas y gestión del mod manager.",
            "Idée, design, tests et direction du mod manager.",
            "Идея, дизайн, тестирование и развитие mod manager.",
        );
        let assist_role = self.tr4(
            "Assistance & Development",
            "Asistencia y desarrollo",
            "Assistance et développement",
            "Помощь и разработка",
        );
        let assist_desc = self.tr4(
            "Support with Rust/egui code, structure, dialogs, and improvements :3",
            "Apoyo en código Rust/egui, estructura, diálogos y mejoras :3",
            "Aide sur le code Rust/egui, la structure, les boîtes de dialogue et les améliorations :3",
            "Помощь с кодом Rust/egui, структурой, окнами и улучшениями :3",
        );
        let community_note = self.tr4(
            "Made for the Dead as Disco modding community.",
            "Hecho con cariño para la comunidad de Dead as Disco.",
            "Créé pour la communauté de mods de Dead as Disco.",
            "Создано для сообщества модов Dead as Disco.",
        );

        egui::Window::new(t.settings_btn)
            .open(&mut open)
            .default_width(480.0)
            .min_width(420.0)
            .max_height(450.0)
            .resizable(true)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(
                        &mut self.settings_tab,
                        SettingsTab::Paths,
                        &tab_paths_lbl,
                    );
                    ui.selectable_value(
                        &mut self.settings_tab,
                        SettingsTab::Credits,
                        &tab_credits_lbl,
                    );
                });
                ui.add_space(6.0);

                match self.settings_tab {
                    SettingsTab::Paths => {
                        ui.strong(&folder_paths_hdr);
                        ui.add_space(6.0);

                        ui.label("mods/:");
                        ui.monospace(self.paths.local_mods_dir.display().to_string());
                        ui.add_space(6.0);

                        ui.label("~mods:");
                        ui.monospace(self.paths.tilde_mods_dir.display().to_string());
                        ui.add_space(6.0);

                        ui.label("ImportedSongs:");
                        ui.monospace(self.songs_dir.display().to_string());

                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            if ui.button(t.refresh_btn).clicked() {
                                match self.paths.ensure_essential_dirs() {
                                    Ok(_) => self.status_msg = "OK".into(),
                                    Err(e) => self.status_msg = e,
                                }
                            }
                            if ui.button(&open_songs_lbl).clicked() {
                                let _ = fs::create_dir_all(&self.songs_dir);
                                let _ = std::process::Command::new("explorer")
                                    .arg(&self.songs_dir)
                                    .spawn();
                            }
                        });
                    }
                    SettingsTab::Credits => {
                        ui.colored_label(
                            egui::Color32::from_rgb(195, 110, 255),
                            egui::RichText::new("Easy Mod Manager - Dead as Disco")
                                .strong()
                                .size(16.0),
                        );
                        ui.add_space(8.0);

                        ui.group(|ui| {
                            ui.set_width(ui.available_width());
                            ui.strong(&creator_role);
                            ui.add_space(2.0);
                            ui.label("FoxLuisLM2");
                            ui.weak(&creator_desc);
                        });

                        ui.add_space(6.0);

                        ui.group(|ui| {
                            ui.set_width(ui.available_width());
                            ui.strong(&assist_role);
                            ui.add_space(2.0);
                            ui.label("Gemini");
                            ui.weak(&assist_desc);
                        });

                        ui.add_space(8.0);
                        ui.weak(&community_note);
                    }
                }
            });
        self.settings_open = open;
    }

    fn render_mod_card_vertical(&mut self, ui: &mut egui::Ui, mod_name: &str, is_enabled: bool) {
        let t = texts_for(self.language);
        let green = egui::Color32::from_rgb(95, 235, 130);
        let red = egui::Color32::from_rgb(245, 95, 95);
        let mod_icon = self.icon_for_mod(mod_name, is_enabled).cloned();

        egui::Frame::group(ui.style())
            .fill(egui::Color32::from_rgb(20, 19, 29))
            .stroke(egui::Stroke::new(
                1.0,
                if is_enabled {
                    egui::Color32::from_rgb(75, 175, 105)
                } else {
                    egui::Color32::from_rgb(65, 63, 84)
                },
            ))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.add_space(2.0);

                ui.horizontal(|ui| {
                    if let Some(ref tex) = mod_icon {
                        Self::render_square_icon(ui, tex, 22.0);
                        ui.add_space(4.0);
                    }
                    ui.strong(mod_name);
                });

                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(t.status_prefix);
                    if is_enabled {
                        ui.colored_label(green, t.status_activated);
                    } else {
                        ui.colored_label(red, t.status_deactivated);
                    }
                });

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if is_enabled {
                        if Self::deactivate_button(ui, t.deactivate_btn) {
                            self.toggle_mod(mod_name, false);
                        }
                    } else if Self::activate_button(ui, t.activate_btn) {
                        self.toggle_mod(mod_name, true);
                    }

                    let del_btn = egui::Button::new(
                        egui::RichText::new(t.delete_btn)
                            .color(egui::Color32::from_rgb(245, 95, 95)),
                    );
                    if ui.add(del_btn).clicked() {
                        self.request_delete_mod(mod_name, is_enabled);
                    }
                });
                ui.add_space(2.0);
            });
    }

    fn render_mod_card_icon_cell(
        &mut self,
        ui: &mut egui::Ui,
        mod_name: &str,
        is_enabled: bool,
        cell_w: f32,
        cell_h: f32,
    ) {
        let t = texts_for(self.language);
        let green = egui::Color32::from_rgb(95, 235, 130);
        let red = egui::Color32::from_rgb(245, 95, 95);
        let mod_icon = self.icon_for_mod(mod_name, is_enabled).cloned();

        ui.allocate_ui_with_layout(
            egui::vec2(cell_w, cell_h),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                egui::Frame::group(ui.style())
                    .fill(egui::Color32::from_rgb(20, 19, 29))
                    .stroke(egui::Stroke::new(
                        1.0,
                        if is_enabled {
                            egui::Color32::from_rgb(75, 175, 105)
                        } else {
                            egui::Color32::from_rgb(72, 70, 92)
                        },
                    ))
                    .show(ui, |ui| {
                        let inner_w = (cell_w - 22.0).max(80.0);
                        ui.set_min_width(inner_w);
                        ui.set_max_width(inner_w);

                        ui.horizontal(|ui| {
                            if let Some(ref tex) = mod_icon {
                                Self::render_square_icon(ui, tex, 22.0);
                            }
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(mod_name).strong().size(13.0),
                                )
                                .truncate(),
                            );
                        });

                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label(t.status_prefix);
                            if is_enabled {
                                ui.colored_label(green, t.status_activated);
                            } else {
                                ui.colored_label(red, t.status_deactivated);
                            }
                        });

                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if is_enabled {
                                if Self::deactivate_button(ui, t.deactivate_btn) {
                                    self.toggle_mod(mod_name, false);
                                }
                            } else if Self::activate_button(ui, t.activate_btn) {
                                self.toggle_mod(mod_name, true);
                            }

                            let del_btn = egui::Button::new(
                                egui::RichText::new(t.delete_btn)
                                    .color(egui::Color32::from_rgb(245, 95, 95)),
                            );
                            if ui.add(del_btn).clicked() {
                                self.request_delete_mod(mod_name, is_enabled);
                            }
                        });
                    });
            },
        );
    }

    fn render_mod_list_items(
        &mut self,
        ui: &mut egui::Ui,
        items: &[(String, bool)],
        _scroll_id: &str,
    ) {
        let t = texts_for(self.language);
        if items.is_empty() {
            ui.weak(t.empty_category);
            return;
        }

        match self.theme_cfg.list_style {
            ListStyle::Vertical => {
                for (name, is_enabled) in items {
                    self.render_mod_card_vertical(ui, name, *is_enabled);
                    ui.add_space(6.0);
                }
            }
            ListStyle::HorizontalExperimental => {
                let cols = 3usize;
                let gap = 10.0;
                let total_w = ui.available_width();
                let cell_w = ((total_w - gap * (cols as f32 - 1.0)) / (cols as f32)).max(110.0);
                let cell_h = 118.0;

                for row in items.chunks(cols) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for (name, is_enabled) in row {
                            self.render_mod_card_icon_cell(ui, name, *is_enabled, cell_w, cell_h);
                        }
                    });
                    ui.add_space(gap);
                }
            }
        }
    }

    fn render_category_separator(
        &mut self,
        ui: &mut egui::Ui,
        title: &str,
        count: usize,
        accent_color: egui::Color32,
        icon: Option<&egui::TextureHandle>,
    ) {
        ui.horizontal(|ui| {
            if let Some(tex) = icon {
                Self::render_square_icon(ui, tex, 20.0);
                ui.add_space(4.0);
            }
            ui.colored_label(
                accent_color,
                egui::RichText::new(format!("{title} ({count})")).strong().size(15.0),
            );
        });
        ui.add_space(3.0);
        ui.separator();
        ui.add_space(6.0);
    }

    fn matches_mods_filter(&self, mod_path: &Path, tab: ModsFilterTab) -> bool {
        match tab {
            ModsFilterTab::DisabledAll => true,
            ModsFilterTab::VanillaMods => matches!(classify_mod(mod_path), ModCategory::VanillaReplace),
            ModsFilterTab::SlotMods => matches!(
                classify_mod(mod_path),
                ModCategory::CharacterSlotLoader | ModCategory::ArenaSlotLoader
            ),
            ModsFilterTab::AllEnabled => true,
        }
    }

    fn render_mods_v2_section(&mut self, ui: &mut egui::Ui) {
        let t = texts_for(self.language);

        let lbl_disabled_all = self.tr4(
            "Disabled Mods",
            "Mods desactivados",
            "Mods désactivés",
            "Отключённые моды",
        );
        let lbl_vanilla_mods = self.tr4(
            "Vanilla Mods",
            "Mods Vanillas",
            "Mods Vanilla",
            "Ванильные моды",
        );
        let lbl_slot_mods = self.tr4(
            "Slot Mods",
            "Mods Slot",
            "Mods Slot",
            "Слот-моды",
        );
        let lbl_all_enabled = self.tr4(
            "All",
            "Todos",
            "Tous",
            "Все",
        );
        let lbl_char_slot = self.tr4(
            "Character Slot Mods",
            "Slot de personajes",
            "Mods Slot Personnages",
            "Слот персонажей",
        );
        let lbl_arena_slot = self.tr4(
            "Arena Slot Mods",
            "Slot de arenas",
            "Mods Slot Arènes",
            "Слот арен",
        );

        let spacing = 6.0;
        let total_w = ui.available_width();
        let btn_w = ((total_w - spacing * 3.0) / 4.0).max(75.0);
        let btn_h = 30.0;

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = spacing;

            let tabs = [
                (ModsFilterTab::DisabledAll, lbl_disabled_all),
                (ModsFilterTab::VanillaMods, lbl_vanilla_mods.clone()),
                (ModsFilterTab::SlotMods, lbl_slot_mods),
                (ModsFilterTab::AllEnabled, lbl_all_enabled),
            ];

            for (tab, label) in tabs {
                let selected = self.mods_filter_tab == tab;
                let fill = if selected {
                    egui::Color32::from_rgb(130, 52, 225)
                } else {
                    egui::Color32::from_rgb(28, 28, 38)
                };
                let stroke_color = if selected {
                    egui::Color32::from_rgb(195, 120, 255)
                } else {
                    egui::Color32::from_rgb(65, 65, 85)
                };
                let btn = egui::Button::new(
                    egui::RichText::new(label)
                        .strong()
                        .color(egui::Color32::WHITE),
                )
                .fill(fill)
                .stroke(egui::Stroke::new(1.0, stroke_color));

                if ui.add_sized([btn_w, btn_h], btn).clicked() {
                    self.mods_filter_tab = tab;
                }
            }
        });

        ui.add_space(10.0);

        let vanilla_color = egui::Color32::from_rgb(232, 168, 255);
        let slot_color = egui::Color32::from_rgb(185, 95, 255);
        let arena_color = egui::Color32::from_rgb(250, 215, 75);
        let vanilla_icon = self
            .vanilla_icon_texture
            .as_ref()
            .or(self.icon_texture.as_ref())
            .cloned();
        let slot_icon = self.icon_texture.clone();
        let arena_icon = self
            .arena_icon_texture
            .as_ref()
            .or(self.icon_texture.as_ref())
            .cloned();

        match self.mods_filter_tab {
            ModsFilterTab::DisabledAll => {
                let mut disabled_vanilla: Vec<(String, bool)> = Vec::new();
                let mut disabled_char_slot: Vec<(String, bool)> = Vec::new();
                let mut disabled_arena_slot: Vec<(String, bool)> = Vec::new();

                for name in &self.disabled_mods {
                    let mod_path = self.paths.local_mods_dir.join(name);
                    match classify_mod(&mod_path) {
                        ModCategory::VanillaReplace => disabled_vanilla.push((name.clone(), false)),
                        ModCategory::CharacterSlotLoader => {
                            disabled_char_slot.push((name.clone(), false))
                        }
                        ModCategory::ArenaSlotLoader => {
                            disabled_arena_slot.push((name.clone(), false))
                        }
                    }
                }

                self.render_category_separator(
                    ui,
                    &lbl_vanilla_mods,
                    disabled_vanilla.len(),
                    vanilla_color,
                    vanilla_icon.as_ref(),
                );
                self.render_mod_list_items(ui, &disabled_vanilla, "v2_disabled_vanilla");

                ui.add_space(12.0);

                self.render_category_separator(
                    ui,
                    &lbl_char_slot,
                    disabled_char_slot.len(),
                    slot_color,
                    slot_icon.as_ref(),
                );
                self.render_mod_list_items(ui, &disabled_char_slot, "v2_disabled_char_slot");

                ui.add_space(12.0);

                self.render_category_separator(
                    ui,
                    &lbl_arena_slot,
                    disabled_arena_slot.len(),
                    arena_color,
                    arena_icon.as_ref(),
                );
                self.render_mod_list_items(ui, &disabled_arena_slot, "v2_disabled_arena_slot");
            }
            ModsFilterTab::VanillaMods => {
                let mut entries: Vec<(String, bool)> = Vec::new();
                for name in &self.disabled_mods {
                    if self.matches_mods_filter(
                        &self.paths.local_mods_dir.join(name),
                        ModsFilterTab::VanillaMods,
                    ) {
                        entries.push((name.clone(), false));
                    }
                }
                for name in &self.enabled_mods {
                    if self.matches_mods_filter(
                        &self.paths.tilde_mods_dir.join(name),
                        ModsFilterTab::VanillaMods,
                    ) {
                        entries.push((name.clone(), true));
                    }
                }
                ui.weak(t.vanilla_desc);
                ui.add_space(4.0);
                self.render_mod_list_items(ui, &entries, "v2_vanilla_mods");
            }
            ModsFilterTab::SlotMods => {
                let mut char_slot_entries: Vec<(String, bool)> = Vec::new();
                let mut arena_slot_entries: Vec<(String, bool)> = Vec::new();

                for name in &self.disabled_mods {
                    let mod_path = self.paths.local_mods_dir.join(name);
                    match classify_mod(&mod_path) {
                        ModCategory::CharacterSlotLoader => {
                            char_slot_entries.push((name.clone(), false))
                        }
                        ModCategory::ArenaSlotLoader => {
                            arena_slot_entries.push((name.clone(), false))
                        }
                        ModCategory::VanillaReplace => {}
                    }
                }
                for name in &self.enabled_mods {
                    let mod_path = self.paths.tilde_mods_dir.join(name);
                    match classify_mod(&mod_path) {
                        ModCategory::CharacterSlotLoader => {
                            char_slot_entries.push((name.clone(), true))
                        }
                        ModCategory::ArenaSlotLoader => {
                            arena_slot_entries.push((name.clone(), true))
                        }
                        ModCategory::VanillaReplace => {}
                    }
                }

                self.render_category_separator(
                    ui,
                    &lbl_char_slot,
                    char_slot_entries.len(),
                    slot_color,
                    slot_icon.as_ref(),
                );
                self.render_mod_list_items(ui, &char_slot_entries, "v2_slot_chars");

                ui.add_space(12.0);

                self.render_category_separator(
                    ui,
                    &lbl_arena_slot,
                    arena_slot_entries.len(),
                    arena_color,
                    arena_icon.as_ref(),
                );
                self.render_mod_list_items(ui, &arena_slot_entries, "v2_slot_arenas");
            }
            ModsFilterTab::AllEnabled => {
                let mut enabled_vanilla: Vec<(String, bool)> = Vec::new();
                let mut enabled_char_slot: Vec<(String, bool)> = Vec::new();
                let mut enabled_arena_slot: Vec<(String, bool)> = Vec::new();

                for name in &self.enabled_mods {
                    let mod_path = self.paths.tilde_mods_dir.join(name);
                    match classify_mod(&mod_path) {
                        ModCategory::VanillaReplace => enabled_vanilla.push((name.clone(), true)),
                        ModCategory::CharacterSlotLoader => {
                            enabled_char_slot.push((name.clone(), true))
                        }
                        ModCategory::ArenaSlotLoader => {
                            enabled_arena_slot.push((name.clone(), true))
                        }
                    }
                }

                self.render_category_separator(
                    ui,
                    &lbl_vanilla_mods,
                    enabled_vanilla.len(),
                    vanilla_color,
                    vanilla_icon.as_ref(),
                );
                self.render_mod_list_items(ui, &enabled_vanilla, "v2_all_enabled_vanilla");

                ui.add_space(12.0);

                self.render_category_separator(
                    ui,
                    &lbl_char_slot,
                    enabled_char_slot.len(),
                    slot_color,
                    slot_icon.as_ref(),
                );
                self.render_mod_list_items(ui, &enabled_char_slot, "v2_all_enabled_char_slot");

                ui.add_space(12.0);

                self.render_category_separator(
                    ui,
                    &lbl_arena_slot,
                    enabled_arena_slot.len(),
                    arena_color,
                    arena_icon.as_ref(),
                );
                self.render_mod_list_items(ui, &enabled_arena_slot, "v2_all_enabled_arena_slot");
            }
        }
    }
}

impl eframe::App for DiscoManagerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.bgm.tick_playback();
        let t = texts_for(self.language);

        if self.bgm.is_playing {
            ctx.request_repaint();
        }

        if let Some(until) = self.launch_spinner_until {
            if Instant::now() < until {
                ctx.request_repaint();
            } else {
                self.launch_spinner_until = None;
            }
        }

        if self.confirm_delete_ue4ss {
            let cancel_lbl = self.tr4("Cancel", "Cancelar", "Annuler", "Отмена");
            let ue4ss_warn = self.tr4(
                "Deleting UE4SS removes internal mods inside ue4ss\\Mods (CSL, ASL, CharacterSlotsReEquip).",
                "Borrar UE4SS elimina los mods internos dentro de ue4ss\\Mods (CSL, ASL, CharacterSlotsReEquip).",
                "Supprimer UE4SS retire les mods internes dans ue4ss\\Mods (CSL, ASL, CharacterSlotsReEquip).",
                "Удаление UE4SS удалит внутренние моды в папке ue4ss\\Mods (CSL, ASL, CharacterSlotsReEquip).",
            );
            egui::Window::new("⚠ UE4SS")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .frame(
                    egui::Frame::window(&ctx.style())
                        .fill(egui::Color32::from_rgb(16, 15, 22))
                        .stroke(egui::Stroke::new(1.5, egui::Color32::from_rgb(235, 85, 85))),
                )
                .show(ctx, |ui| {
                    ui.colored_label(egui::Color32::from_rgb(245, 110, 110), ue4ss_warn);
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button(&cancel_lbl).clicked() {
                            self.confirm_delete_ue4ss = false;
                        }
                        if ui.button(t.delete_btn).clicked() {
                            self.confirm_delete_ue4ss = false;
                            match remove_base_mod(BaseModKind::Ue4ss, &self.paths) {
                                Ok(msg) => self.status_msg = msg,
                                Err(err) => self.status_msg = err,
                            }
                        }
                    });
                });
        }

        self.render_delete_mod_modal(ctx);
        self.render_nexus_warning_window(ctx);
        self.render_customize_window(ctx);
        self.render_settings_window(ctx);
        self.render_songs_manager_window(ctx);
        self.render_song_editor_window(ctx);

        let dark_rgb = clamp_dark_rgb(self.theme_cfg.dark_color);
        let bg_factor = self.bgm.bg_brightness_factor();
        let bg_color = egui::Color32::from_rgb(
            ((dark_rgb[0] as f32) * bg_factor).round().clamp(0.0, 255.0) as u8,
            ((dark_rgb[1] as f32) * bg_factor).round().clamp(0.0, 255.0) as u8,
            ((dark_rgb[2] as f32) * bg_factor).round().clamp(0.0, 255.0) as u8,
        );
        let right_panel_color = egui::Color32::from_rgb(10, 10, 12);

        egui::SidePanel::right("right_control_panel")
            .resizable(false)
            .exact_width(260.0)
            .frame(egui::Frame::side_top_panel(&ctx.style()).fill(right_panel_color))
            .show(ctx, |ui| {
                let inner_w = 236.0;
                let half_w = (inner_w - 6.0) / 2.0;

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui
                        .add_sized([half_w, 26.0], egui::Button::new(t.settings_btn))
                        .clicked()
                    {
                        self.settings_open = true;
                    }
                    if ui
                        .add_sized(
                            [half_w, 26.0],
                            egui::Button::new(format!("🌐 {}", self.language.code())),
                        )
                        .clicked()
                    {
                        self.cycle_language();
                    }
                });
                ui.add_space(4.0);
                if ui
                    .add_sized([inner_w, 26.0], egui::Button::new(t.customize_btn))
                    .clicked()
                {
                    self.customize_open = true;
                }

                ui.add_space(6.0);
                ui.strong(t.base_mods_title);
                self.render_base_mod_control(ui, BaseModKind::Ue4ss);
                self.render_base_mod_control(ui, BaseModKind::CharacterSlotLoader);
                self.render_base_mod_control(ui, BaseModKind::CharacterSlotsReEquip);
                self.render_base_mod_control(ui, BaseModKind::ArenaSlotLoader);

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui
                        .add_sized([half_w, 26.0], egui::Button::new(t.enable_all_btn))
                        .clicked()
                    {
                        self.set_all_mods(true);
                    }
                    if ui
                        .add_sized([half_w, 26.0], egui::Button::new(t.disable_all_btn))
                        .clicked()
                    {
                        self.set_all_mods(false);
                    }
                });

                ui.add_space(4.0);
                if ui
                    .add_sized([inner_w, 26.0], egui::Button::new(t.add_mods_btn))
                    .clicked()
                {
                    self.add_mods_dialog();
                }

                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if ui
                        .add_sized([half_w, 26.0], egui::Button::new(t.add_song_btn))
                        .clicked()
                    {
                        self.add_song_to_game();
                    }
                    if ui
                        .add_sized([half_w, 26.0], egui::Button::new(t.my_songs_btn))
                        .clicked()
                    {
                        self.refresh_imported_songs();
                        self.songs_manager_open = true;
                    }
                });

                ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                    ui.add_space(6.0);
                    let is_launching = self.launch_spinner_until.is_some();
                    if is_launching {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(t.launching_game);
                        });
                        ui.add_space(4.0);
                    }

                    let green_play_btn = egui::Button::new(
                        egui::RichText::new(t.play_btn)
                            .strong()
                            .color(egui::Color32::WHITE),
                    )
                    .fill(egui::Color32::from_rgb(45, 175, 85));
                    if ui.add_sized([235.0, 34.0], green_play_btn).clicked() {
                        self.launch_game();
                    }

                    ui.add_space(6.0);
                    let orange_btn = egui::Button::new(
                        egui::RichText::new(t.nexus_search_btn)
                            .strong()
                            .color(egui::Color32::WHITE),
                    )
                    .fill(egui::Color32::from_rgb(215, 105, 20));
                    if ui.add_sized([235.0, 34.0], orange_btn).clicked() {
                        self.open_nexus_with_login_prompt(NEXUS_DEAD_AS_DISCO_URL);
                    }

                    if self.bgm.track_path.is_some() {
                        ui.add_space(8.0);
                        ui.group(|ui| {
                            ui.set_width(223.0);
                            if let Some(ref track) = self.bgm.track_path {
                                let fname = Path::new(track)
                                    .file_name()
                                    .and_then(|n| n.to_str())
                                    .unwrap_or(track);
                                ui.add(
                                    egui::Label::new(egui::RichText::new(fname).monospace())
                                        .truncate(),
                                );
                            }
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                let btn_txt = if self.bgm.is_playing {
                                    t.pause_btn
                                } else {
                                    t.resume_btn
                                };
                                if ui.small_button(btn_txt).clicked() {
                                    self.bgm.toggle_play_pause();
                                }
                                let mut vol = self.bgm.volume;
                                let slider = egui::Slider::new(&mut vol, 0.0..=1.5)
                                    .show_value(false)
                                    .text("Vol");
                                if ui.add(slider).changed() {
                                    self.bgm.set_volume(vol);
                                }
                            });
                        });
                    }
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(&ctx.style()).fill(bg_color))
            .show(ctx, |ui| {
                let (ox, oy, pulse_size) = self.bgm.title_motion();
                let title_text = "Easy Mod Manager - Dead as Disco";

                if let Some(tex) = self.banner_cache.get_or_load(ctx, &self.theme_cfg) {
                    let banner_width = ui.available_width();
                    let banner_height = 96.0;
                    let (rect, _) = ui.allocate_exact_size(
                        egui::vec2(banner_width, banner_height),
                        egui::Sense::hover(),
                    );
                    ui.painter().image(
                        tex.id(),
                        rect,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        egui::Color32::WHITE,
                    );
                    ui.painter().rect_filled(
                        rect,
                        4.0,
                        egui::Color32::from_rgba_unmultiplied(10, 8, 16, 65),
                    );
                    let pos = rect.left_center() + egui::vec2(14.0 + ox, oy);
                    let font = egui::FontId::proportional(22.0 + pulse_size);
                    self.render_title_with_fx(ui, pos, title_text, font);
                } else {
                    let (rect, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 36.0),
                        egui::Sense::hover(),
                    );
                    let pos = rect.left_center() + egui::vec2(ox, oy);
                    let font = egui::FontId::proportional(24.0 + pulse_size);
                    self.render_title_with_fx(ui, pos, title_text, font);
                }

                ui.add_space(6.0);

                ui.vertical_centered(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(t.game_location);
                        ui.monospace(self.paths.game_root.display().to_string());
                        if ui.button(t.change_btn).clicked() {
                            if let Some(picked) = rfd::FileDialog::new()
                                .set_title("Dead as Disco")
                                .pick_folder()
                            {
                                self.paths = AppPaths::from_game_root(picked);
                                let _ = self.paths.ensure_essential_dirs();
                                self.refresh_all();
                            }
                        }
                        if ui.button(t.open_location_btn).clicked() {
                            self.open_game_location();
                        }
                    });
                });

                if !self.loose_groups.is_empty() {
                    ui.add_space(4.0);
                    for idx in 0..self.loose_groups.len() {
                        let group = self.loose_groups[idx].clone();
                        ui.group(|ui| {
                            ui.colored_label(
                                egui::Color32::from_rgb(245, 190, 75),
                                format!("Loose files for '{}'", group.folder_name),
                            );
                            if ui
                                .button(format!("{} -> '{}'", t.refresh_btn, group.folder_name))
                                .clicked()
                            {
                                self.organize_loose_group(idx);
                            }
                        });
                    }
                }

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.heading(t.mods_list_title);
                    if ui.small_button(t.refresh_btn).clicked() {
                        self.refresh_all();
                    }
                });
                ui.add_space(6.0);

                let status_reserve_h = 30.0;
                let scroll_h = (ui.available_height() - status_reserve_h).max(120.0);
                egui::ScrollArea::vertical()
                    .max_height(scroll_h)
                    .show(ui, |ui| {
                        self.render_mods_v2_section(ui);
                    });

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if let Some(until) = self.launch_spinner_until {
                        if Instant::now() < until {
                            ui.spinner();
                        }
                    }
                    ui.label(format!("{} {}", t.status_prefix, self.status_msg));
                });
            });
    }
}

fn load_window_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../assets/icon.ico");
    let img = image::load_from_memory(bytes).ok()?.into_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default().with_inner_size([940.0, 620.0]);
    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Easy Mod Manager - Dead as Disco",
        options,
        Box::new(|cc| Ok(Box::new(DiscoManagerApp::new(cc)))),
    )
}