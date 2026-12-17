use rodio::{Decoder, OutputStream, Sink, Source};
use std::fs::File;
use std::io::BufReader;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TitleAnimation {
    Bounce,
    Wave,
    Pulse,
    Static,
}

impl TitleAnimation {
    pub fn label(self) -> &'static str {
        match self {
            TitleAnimation::Bounce => "Bounce",
            TitleAnimation::Wave => "Wave",
            TitleAnimation::Pulse => "Pulse",
            TitleAnimation::Static => "Static",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TitleFxMode {
    None,
    Ghost,
    Neon,
    RgbSplit,
}

impl TitleFxMode {
    pub fn label(self) -> &'static str {
        match self {
            TitleFxMode::None => "None",
            TitleFxMode::Ghost => "Ghost",
            TitleFxMode::Neon => "Neon",
            TitleFxMode::RgbSplit => "RGB Split",
        }
    }
}

pub struct BgmPlayer {
    _stream: Option<OutputStream>,
    sink: Option<Sink>,
    pub track_path: Option<String>,
    pub is_playing: bool,
    pub volume: f32,
    pub mute_on_launch: bool,
    pub beat_bg_brightness: bool,
    pub detected_bpm: Option<f32>,
    pub manual_bpm_override: Option<f32>,
    pub title_anim: TitleAnimation,
    pub title_fx: TitleFxMode,
    pub duration_secs: f32,
    pub current_pos_secs: f32,
    last_clock_tick: Instant,
    beat_start: Instant,
}

impl Default for BgmPlayer {
    fn default() -> Self {
        let (stream, sink) = Self::create_audio_output();
        Self {
            _stream: stream,
            sink,
            track_path: None,
            is_playing: false,
            volume: 0.7,
            mute_on_launch: true,
            beat_bg_brightness: false,
            detected_bpm: None,
            manual_bpm_override: None,
            title_anim: TitleAnimation::Bounce,
            title_fx: TitleFxMode::None,
            duration_secs: 180.0,
            current_pos_secs: 0.0,
            last_clock_tick: Instant::now(),
            beat_start: Instant::now(),
        }
    }
}

impl BgmPlayer {
    fn create_audio_output() -> (Option<OutputStream>, Option<Sink>) {
        match OutputStream::try_default() {
            Ok((stream, handle)) => match Sink::try_new(&handle) {
                Ok(sink) => (Some(stream), Some(sink)),
                Err(_) => (Some(stream), None),
            },
            Err(_) => (None, None),
        }
    }

    fn ensure_sink(&mut self) -> Result<&Sink, String> {
        if self._stream.is_none() || self.sink.is_none() {
            let (stream, sink) = Self::create_audio_output();
            self._stream = stream;
            self.sink = sink;
        }
        self.sink
            .as_ref()
            .ok_or_else(|| "No se pudo inicializar la salida de audio.".to_string())
    }

    fn estimate_bpm_from_file(path: &Path) -> Option<f32> {
        let res = catch_unwind(AssertUnwindSafe(|| {
            let file = File::open(path).ok()?;
            let source = Decoder::new(BufReader::new(file)).ok()?;
            let sample_rate = source.sample_rate() as f32;
            if sample_rate <= 0.0 {
                return None;
            }

            let mut prev_abs = 0.0_f32;
            let mut onset_times: Vec<f32> = Vec::new();
            let mut sample_idx: usize = 0;
            let max_samples = (sample_rate as usize).saturating_mul(25);
            let min_gap = 0.25_f32;
            let mut last_onset = -10.0_f32;

            for s in source.take(max_samples) {
                let v = (s as f32) / (i16::MAX as f32);
                let a = v.abs();
                let t = (sample_idx as f32) / sample_rate;
                if a > 0.22 && (a - prev_abs) > 0.14 && (t - last_onset) >= min_gap {
                    onset_times.push(t);
                    last_onset = t;
                }
                prev_abs = a;
                sample_idx += 1;
            }

            if onset_times.len() < 6 {
                return None;
            }

            let mut intervals = Vec::new();
            for w in onset_times.windows(2) {
                let dt = w[1] - w[0];
                if (0.30..=1.0).contains(&dt) {
                    let mut bpm = 60.0 / dt;
                    while bpm < 75.0 {
                        bpm *= 2.0;
                    }
                    while bpm > 185.0 {
                        bpm /= 2.0;
                    }
                    intervals.push(bpm);
                }
            }

            if intervals.is_empty() {
                return None;
            }

            intervals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let median = intervals[intervals.len() / 2];
            Some((median * 10.0).round() / 10.0)
        }));
        res.ok().flatten()
    }

    fn probe_duration_secs(path: &Path) -> f32 {
        let res = catch_unwind(AssertUnwindSafe(|| {
            let Ok(file) = File::open(path) else {
                return 180.0;
            };
            let Ok(source) = Decoder::new(BufReader::new(file)) else {
                return 180.0;
            };
            if let Some(total_dur) = source.total_duration() {
                let secs = total_dur.as_secs_f32();
                if secs > 1.0 && secs.is_finite() {
                    return secs;
                }
            }
            180.0
        }));
        res.unwrap_or(180.0)
    }

    fn load_and_start_at(&mut self, path: &Path, start_secs: f32) -> Result<(), String> {
        let max_dur = self.duration_secs.max(1.0);
        let vol = self.volume;
        let sink = self.ensure_sink()?;
        sink.stop();
        sink.set_volume(vol);

        let target = Duration::from_secs_f32(start_secs.clamp(0.0, max_dur));
        let path_owned = path.to_path_buf();

        let decode_res = catch_unwind(AssertUnwindSafe(|| -> Result<(), String> {
            let file = File::open(&path_owned).map_err(|e| format!("No se pudo abrir audio: {e}"))?;
            let source = Decoder::new(BufReader::new(file))
                .map_err(|e| format!("Formato no soportado: {e}"))?;

            if target > Duration::ZERO {
                if sink.try_seek(target).is_ok() {
                    sink.append(source);
                } else {
                    sink.append(source.skip_duration(target));
                }
            } else {
                sink.append(source);
            }
            Ok(())
        }));

        match decode_res {
            Ok(Ok(())) => {
                sink.play();
                self.current_pos_secs = target.as_secs_f32();
                self.last_clock_tick = Instant::now();
                self.beat_start = Instant::now();
                self.is_playing = true;
                Ok(())
            }
            Ok(Err(e)) => {
                self.is_playing = false;
                Err(e)
            }
            Err(_) => {
                self.is_playing = false;
                Err("El decodificador tuvo un error interno en este archivo de audio.".into())
            }
        }
    }

    pub fn play_file(&mut self, path: &Path) -> Result<Option<f32>, String> {
        if let Some(ref s) = self.sink {
            s.stop();
        }
        self.is_playing = false;

        let bpm = Self::estimate_bpm_from_file(path);
        self.duration_secs = Self::probe_duration_secs(path);
        self.track_path = Some(path.display().to_string());
        self.detected_bpm = bpm;
        self.load_and_start_at(path, 0.0)?;
        Ok(bpm)
    }

    pub fn seek_to_progress(&mut self, progress: f32) -> Result<(), String> {
        let Some(ref path_str) = self.track_path.clone() else {
            return Ok(());
        };
        let p = progress.clamp(0.0, 1.0);
        let target_secs = p * self.duration_secs.max(1.0);
        let was_playing = self.is_playing;
        self.load_and_start_at(Path::new(path_str), target_secs)?;
        if !was_playing {
            self.pause();
        }
        Ok(())
    }

    pub fn seek_by_seconds(&mut self, delta_secs: f32) -> Result<(), String> {
        let new_secs = (self.current_pos_secs + delta_secs).clamp(0.0, self.duration_secs.max(1.0));
        let progress = new_secs / self.duration_secs.max(1.0);
        self.seek_to_progress(progress)
    }

    pub fn progress(&self) -> f32 {
        if self.duration_secs <= 0.0 {
            0.0
        } else {
            (self.current_pos_secs / self.duration_secs).clamp(0.0, 1.0)
        }
    }

    pub fn tick_playback(&mut self) {
        let now = Instant::now();
        let dt = now.saturating_duration_since(self.last_clock_tick).as_secs_f32();
        self.last_clock_tick = now;

        if self.is_playing {
            self.current_pos_secs += dt;
            if self.current_pos_secs >= self.duration_secs {
                self.current_pos_secs = 0.0;
            }
        }
    }

    pub fn pause(&mut self) {
        self.tick_playback();
        if let Some(ref s) = self.sink {
            s.pause();
        }
        self.is_playing = false;
    }

    pub fn resume(&mut self) {
        if let Some(ref s) = self.sink {
            s.play();
        }
        self.last_clock_tick = Instant::now();
        self.is_playing = true;
    }

    pub fn toggle_play_pause(&mut self) {
        if self.track_path.is_none() {
            return;
        }
        if self.is_playing {
            self.pause();
        } else {
            self.resume();
        }
    }

    pub fn stop(&mut self) {
        if let Some(ref s) = self.sink {
            s.stop();
        }
        self.is_playing = false;
        self.current_pos_secs = 0.0;
        self.last_clock_tick = Instant::now();
    }

    pub fn set_volume(&mut self, vol: f32) {
        self.volume = vol.clamp(0.0, 1.5);
        if let Some(ref s) = self.sink {
            s.set_volume(self.volume);
        }
    }

    pub fn active_bpm(&self) -> Option<f32> {
        if let Some(m) = self.manual_bpm_override {
            return Some(m.clamp(40.0, 260.0));
        }
        self.detected_bpm
    }

    pub fn beat_impulse(&self) -> f32 {
        let Some(bpm) = self.active_bpm() else {
            return 0.0;
        };
        let beat_period = 60.0 / (bpm as f64);
        let elapsed = self.beat_start.elapsed().as_secs_f64();
        let phase = (elapsed % beat_period) / beat_period;
        ((1.0 - phase) as f32).powi(3)
    }

    pub fn bg_brightness_factor(&self) -> f32 {
        if !self.beat_bg_brightness || !self.is_playing {
            return 1.0;
        }
        let imp = self.beat_impulse();
        0.35 + 0.65 * imp
    }

    pub fn title_motion(&self) -> (f32, f32, f32) {
        if !self.is_playing {
            return (0.0, 0.0, 0.0);
        }
        let imp = self.beat_impulse();
        let t = self.beat_start.elapsed().as_secs_f32();
        match self.title_anim {
            TitleAnimation::Bounce => (0.0, -imp * 7.0, 0.0),
            TitleAnimation::Wave => ((t * 4.5).sin() * 4.0, (t * 6.5).cos() * 3.5, 0.0),
            TitleAnimation::Pulse => (0.0, 0.0, imp * 3.5),
            TitleAnimation::Static => (0.0, 0.0, 0.0),
        }
    }
}