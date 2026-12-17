use eframe::egui;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BackgroundMode {
    Image,
    DarkColor,
    Video,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ListStyle {
    Vertical,
    HorizontalExperimental,
}

#[derive(Clone, Debug)]
pub struct ThemeConfig {
    pub mode: BackgroundMode,
    pub list_style: ListStyle,
    pub fallback_to_default_banner: bool,
    pub custom_image_path: Option<PathBuf>,
    pub custom_video_path: Option<PathBuf>,
    pub dark_color: [u8; 3],
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self {
            mode: BackgroundMode::Image,
            list_style: ListStyle::Vertical,
            fallback_to_default_banner: true,
            custom_image_path: None,
            custom_video_path: None,
            dark_color: [16, 15, 24],
        }
    }
}

pub fn clamp_dark_rgb(rgb: [u8; 3]) -> [u8; 3] {
    const MAX_DARK_CHANNEL: u8 = 75;
    [
        rgb[0].min(MAX_DARK_CHANNEL),
        rgb[1].min(MAX_DARK_CHANNEL),
        rgb[2].min(MAX_DARK_CHANNEL),
    ]
}

pub struct BannerTextureCache {
    texture: Option<egui::TextureHandle>,
    loaded_key: String,
}

impl BannerTextureCache {
    pub fn new() -> Self {
        Self {
            texture: None,
            loaded_key: String::new(),
        }
    }

    pub fn clear(&mut self) {
        self.texture = None;
        self.loaded_key.clear();
    }

    pub fn get_or_load(
        &mut self,
        ctx: &egui::Context,
        config: &ThemeConfig,
    ) -> Option<egui::TextureHandle> {
        if config.mode != BackgroundMode::Image {
            self.clear();
            return None;
        }

        if let Some(ref path) = config.custom_image_path {
            let key = format!("custom:{}", path.display());
            if self.loaded_key == key {
                return self.texture.clone();
            }
            if let Ok(bytes) = std::fs::read(path) {
                if let Ok(img) = image::load_from_memory(&bytes) {
                    let rgba = img.to_rgba8();
                    let size = [rgba.width() as usize, rgba.height() as usize];
                    let color_image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                    let tex = ctx.load_texture(&key, color_image, egui::TextureOptions::LINEAR);
                    self.loaded_key = key;
                    self.texture = Some(tex.clone());
                    return Some(tex);
                }
            }
        }

        if !config.fallback_to_default_banner {
            self.clear();
            return None;
        }

        let default_key = "default_banner".to_string();
        if self.loaded_key == default_key {
            return self.texture.clone();
        }

        let default_bytes = include_bytes!("../assets/banner.png");
        let img = image::load_from_memory(default_bytes).ok()?;
        let rgba = img.to_rgba8();
        let size = [rgba.width() as usize, rgba.height() as usize];
        let color_image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
        let tex = ctx.load_texture(&default_key, color_image, egui::TextureOptions::LINEAR);
        self.loaded_key = default_key;
        self.texture = Some(tex.clone());
        Some(tex)
    }
}