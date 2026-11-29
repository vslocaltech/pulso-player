pub mod icons;
pub mod player_bar;
pub mod queue_view;
pub mod sidebar;
pub mod theme;
pub mod track_list;

use crate::audio::AudioEngine;
use crate::library;
use crate::media_controls::{PlaybackState, SystemMediaControls};
use crate::models::{AppConfig, Playlist, Track};
use crate::queue::PlaybackQueue;
use crate::storage;
use crate::ui::player_bar::{PlayerBarAction, show_player_bar};
use crate::ui::queue_view::{QueueAction, show_queue_view};
use crate::ui::sidebar::{ActiveView, SidebarAction, show_sidebar};
use crate::ui::track_list::{TrackListAction, show_track_list};
use eframe::egui::{self, TextureHandle, TextureOptions};
use souvlaki::{MediaControlEvent, SeekDirection};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

/// Estado principal de la aplicación de escritorio.
pub struct MusicPlayerApp {
    config: AppConfig,
    audio: Option<AudioEngine>,
    media_controls: Option<SystemMediaControls>,
    queue: PlaybackQueue,

    /// Canciones descubiertas en las carpetas configuradas.
    library: Vec<Track>,
    /// Índice rápido `ruta -> posición en library`.
    tracks_by_path: HashMap<PathBuf, usize>,
    /// Caché de metadatos para archivos externos en playlists (ej. arrastrados fuera de carpetas).
    external_tracks: HashMap<PathBuf, Track>,
    /// Metadatos de respaldo para la canción actualmente en reproducción.
    current_track_fallback: Option<Track>,

    active_view: ActiveView,
    search_query: String,
    new_playlist_name: String,
    scrubbing_fraction: Option<f32>,

    /// Caché de texturas de carátulas (clave = ruta del archivo).
    cover_cache: HashMap<PathBuf, Option<TextureHandle>>,

    /// Canal para recibir resultados del escaneo en segundo plano.
    scan_rx: Option<Receiver<Vec<Track>>>,
    status_message: Option<String>,
}

impl MusicPlayerApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply_theme(&cc.egui_ctx);

        let config = storage::load_config();
        let queue = PlaybackQueue::new(config.shuffle, config.repeat_mode);

        let mut status_message = None;
        let audio = match AudioEngine::new(config.volume) {
            Ok(engine) => Some(engine),
            Err(err) => {
                status_message = Some(err);
                None
            }
        };

        let media_controls = SystemMediaControls::new(cc).ok();

        let mut app = Self {
            config,
            audio,
            media_controls,
            queue,
            library: Vec::new(),
            tracks_by_path: HashMap::new(),
            external_tracks: HashMap::new(),
            current_track_fallback: None,
            active_view: ActiveView::Library,
            search_query: String::new(),
            new_playlist_name: String::new(),
            scrubbing_fraction: None,
            cover_cache: HashMap::new(),
            scan_rx: None,
            status_message,
        };

        if !app.config.music_folders.is_empty() {
            app.start_library_scan(cc.egui_ctx.clone());
        }

        app
    }

    fn persist_config(&mut self) {
        if let Some(audio) = &self.audio {
            self.config.volume = audio.volume();
        }
        self.config.shuffle = self.queue.shuffle_enabled();
        self.config.repeat_mode = self.queue.repeat_mode();

        if let Err(err) = storage::save_config(&self.config) {
            self.status_message = Some(err);
        }
    }

    fn start_library_scan(&mut self, ctx: egui::Context) {
        let folders = self.config.music_folders.clone();
        let (tx, rx) = mpsc::channel();
        self.scan_rx = Some(rx);

        std::thread::spawn(move || {
            let tracks = library::scan_folders(&folders);
            let _ = tx.send(tracks);
            ctx.request_repaint();
        });
    }

    fn poll_background_scan(&mut self) {
        let recv_result = self.scan_rx.as_ref().map(Receiver::try_recv);

        match recv_result {
            Some(Ok(tracks)) => {
                self.scan_rx = None;
                self.set_library(tracks);
                self.status_message = None;
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.scan_rx = None;
                self.status_message =
                    Some("El escaneo de biblioteca se interrumpió inesperadamente.".to_string());
            }
            Some(Err(TryRecvError::Empty)) | None => {}
        }
    }

    fn set_library(&mut self, tracks: Vec<Track>) {
        self.tracks_by_path.clear();
        for (idx, t) in tracks.iter().enumerate() {
            self.tracks_by_path.insert(t.path.clone(), idx);
        }
        self.library = tracks;
    }

    fn get_track(&self, path: &Path) -> Option<&Track> {
        self.tracks_by_path
            .get(path)
            .and_then(|&idx| self.library.get(idx))
            .or_else(|| self.external_tracks.get(path))
            .or_else(|| {
                self.current_track_fallback
                    .as_ref()
                    .filter(|t| t.path == path)
            })
    }

    /// Garantiza que las rutas de una playlist que no estén en `library` pero sí existan en disco
    /// tengan metadatos cacheados para mostrarse correctamente.
    fn ensure_playlist_external_tracks(&mut self, playlist_idx: usize) {
        let missing_paths: Vec<PathBuf> = self
            .config
            .playlists
            .get(playlist_idx)
            .map(|pl| {
                pl.tracks
                    .iter()
                    .filter(|p| {
                        !self.tracks_by_path.contains_key(*p)
                            && !self.external_tracks.contains_key(*p)
                            && p.is_file()
                    })
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();

        for path in missing_paths {
            let meta = library::read_track_metadata(&path);
            self.external_tracks.insert(path, meta);
        }
    }

    fn play_path(&mut self, path: &Path) {
        let track_meta = self
            .get_track(path)
            .cloned()
            .unwrap_or_else(|| library::read_track_metadata(path));

        let known_duration = track_meta.duration_secs;
        self.scrubbing_fraction = None;

        if let Some(audio) = &mut self.audio {
            match audio.play_file(path, known_duration) {
                Ok(()) => {
                    let dur = audio.duration();
                    if let Some(mc) = &mut self.media_controls {
                        mc.update_track(&track_meta, dur);
                        mc.update_playback(PlaybackState::Playing, Duration::ZERO);
                    }
                    self.current_track_fallback = Some(track_meta);
                    self.status_message = None;
                }
                Err(err) => {
                    self.current_track_fallback = None;
                    self.sync_media_controls_now();
                    self.status_message = Some(err);
                }
            }
        } else {
            self.status_message = Some("No hay dispositivo de audio disponible.".to_string());
        }
    }

    fn current_playback_state(&self) -> PlaybackState {
        let Some(audio) = &self.audio else {
            return PlaybackState::Stopped;
        };
        if audio.current_path().is_none() {
            PlaybackState::Stopped
        } else if audio.is_playing() {
            PlaybackState::Playing
        } else {
            PlaybackState::Paused
        }
    }

    fn sync_media_controls_now(&mut self) {
        let state = self.current_playback_state();
        let pos = self
            .audio
            .as_ref()
            .map(AudioEngine::position)
            .unwrap_or(Duration::ZERO);
        if let Some(mc) = &mut self.media_controls {
            mc.update_playback(state, pos);
        }
    }

    fn poll_media_controls(&mut self) {
        let events = self
            .media_controls
            .as_ref()
            .map(SystemMediaControls::poll_events)
            .unwrap_or_default();

        for event in events {
            match event {
                MediaControlEvent::Play => self.resume_or_start_playback(),
                MediaControlEvent::Pause => self.pause_playback(),
                MediaControlEvent::Toggle => self.toggle_play_pause(),
                MediaControlEvent::Next => self.play_next_track(false),
                MediaControlEvent::Previous => self.play_previous_track(),
                MediaControlEvent::Stop => self.stop_playback(),
                MediaControlEvent::SetPosition(pos) => self.seek_to(pos.0),
                MediaControlEvent::Seek(dir) => {
                    self.seek_relative(dir, Duration::from_secs(10));
                }
                MediaControlEvent::SeekBy(dir, delta) => {
                    self.seek_relative(dir, delta);
                }
                _ => {}
            }
        }
    }

    fn pause_playback(&mut self) {
        if let Some(audio) = &mut self.audio {
            audio.pause();
        }
        self.sync_media_controls_now();
    }

    fn resume_or_start_playback(&mut self) {
        let has_loaded = self
            .audio
            .as_ref()
            .is_some_and(|a| a.current_path().is_some());

        if has_loaded {
            if let Some(audio) = &mut self.audio {
                audio.resume();
            }
            self.sync_media_controls_now();
        } else if let Some(current) = self.queue.current().cloned() {
            self.play_path(&current);
        } else if !self.library.is_empty() {
            let paths: Vec<PathBuf> = self.library.iter().map(|t| t.path.clone()).collect();
            if let Some(first) = self.queue.set_from_list(paths, 0) {
                self.play_path(&first);
            }
        }
    }

    fn stop_playback(&mut self) {
        if let Some(audio) = &mut self.audio {
            audio.stop();
        }
        self.current_track_fallback = None;
        self.sync_media_controls_now();
    }

    fn seek_to(&mut self, target: Duration) {
        if let Some(audio) = &mut self.audio
            && let Err(err) = audio.seek(target)
        {
            self.status_message = Some(err);
        }
        self.sync_media_controls_now();
    }

    fn seek_relative(&mut self, dir: SeekDirection, delta: Duration) {
        let current = self
            .audio
            .as_ref()
            .map(AudioEngine::position)
            .unwrap_or(Duration::ZERO);
        let target = match dir {
            SeekDirection::Forward => current.saturating_add(delta),
            SeekDirection::Backward => current.saturating_sub(delta),
        };
        self.seek_to(target);
    }

    fn ensure_cover_loaded(&mut self, ctx: &egui::Context, path: &Path) -> Option<&TextureHandle> {
        if !self.cover_cache.contains_key(path) {
            if self.cover_cache.len() >= 64 {
                self.cover_cache.clear();
            }
            let tex = library::load_cover_image(path, 256).map(|img| {
                ctx.load_texture(
                    format!("cover_{}", path.display()),
                    img,
                    TextureOptions::LINEAR,
                )
            });
            self.cover_cache.insert(path.to_path_buf(), tex);
        }
        self.cover_cache.get(path).and_then(Option::as_ref)
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });

        if dropped.is_empty() {
            return;
        }

        let mut added_folder = false;
        let mut single_audio_files = Vec::new();

        for path in dropped {
            if path.is_dir() {
                if !self.has_music_folder(&path) {
                    self.config.music_folders.push(path);
                    added_folder = true;
                }
            } else if library::is_audio_file(&path) {
                single_audio_files.push(path);
            }
        }

        if added_folder {
            self.active_view = ActiveView::Library;
            self.persist_config();
            self.start_library_scan(ctx.clone());
        }

        if !single_audio_files.is_empty() {
            for p in &single_audio_files {
                if !self.tracks_by_path.contains_key(p) {
                    let track = library::read_track_metadata(p);
                    let idx = self.library.len();
                    self.tracks_by_path.insert(track.path.clone(), idx);
                    self.library.push(track);
                }
            }
            if let Some(first) = self.queue.set_from_list(single_audio_files, 0) {
                self.play_path(&first);
            }
        }
    }

    fn handle_keyboard_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }

        let (space, ctrl_right, ctrl_left, ctrl_up, ctrl_down, key_m) = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::Space),
                i.modifiers.ctrl && i.key_pressed(egui::Key::ArrowRight),
                i.modifiers.ctrl && i.key_pressed(egui::Key::ArrowLeft),
                i.modifiers.ctrl && i.key_pressed(egui::Key::ArrowUp),
                i.modifiers.ctrl && i.key_pressed(egui::Key::ArrowDown),
                i.key_pressed(egui::Key::M),
            )
        });

        if space {
            self.toggle_play_pause();
        } else if ctrl_right {
            self.play_next_track(false);
        } else if ctrl_left {
            self.play_previous_track();
        } else if ctrl_up {
            if let Some(audio) = &mut self.audio {
                audio.set_volume(audio.volume() + 0.05);
            }
            self.persist_config();
        } else if ctrl_down {
            if let Some(audio) = &mut self.audio {
                audio.set_volume(audio.volume() - 0.05);
            }
            self.persist_config();
        } else if key_m
            && let Some(audio) = &mut self.audio
        {
            audio.toggle_mute();
        }
    }

    fn toggle_play_pause(&mut self) {
        let has_loaded = self
            .audio
            .as_ref()
            .is_some_and(|a| a.current_path().is_some());

        if has_loaded {
            if let Some(audio) = &mut self.audio {
                audio.toggle_pause();
            }
            self.sync_media_controls_now();
        } else if let Some(current) = self.queue.current().cloned() {
            self.play_path(&current);
        } else if !self.library.is_empty() {
            let paths: Vec<PathBuf> = self.library.iter().map(|t| t.path.clone()).collect();
            if let Some(first) = self.queue.set_from_list(paths, 0) {
                self.play_path(&first);
            }
        }
    }

    fn play_next_track(&mut self, auto_advance: bool) {
        if let Some(next_path) = self.queue.next(auto_advance) {
            self.play_path(&next_path);
        } else if auto_advance {
            self.stop_playback();
        }
    }

    fn play_previous_track(&mut self) {
        let pos_secs = self
            .audio
            .as_ref()
            .map(|a| a.position().as_secs_f64())
            .unwrap_or(0.0);

        if pos_secs > 3.0
            && let Some(audio) = &mut self.audio
            && audio.seek(Duration::ZERO).is_ok()
        {
            self.sync_media_controls_now();
            return;
        }

        if let Some(prev_path) = self.queue.previous() {
            self.play_path(&prev_path);
        }
    }

    fn has_music_folder(&self, candidate: &Path) -> bool {
        let norm_candidate = candidate
            .canonicalize()
            .unwrap_or_else(|_| candidate.to_path_buf());
        self.config.music_folders.iter().any(|existing| {
            let norm_existing = existing
                .canonicalize()
                .unwrap_or_else(|_| existing.clone());
            norm_existing == norm_candidate
        })
    }

    fn pick_and_add_folder(&mut self, ctx: &egui::Context) {
        if let Some(folder) = rfd::FileDialog::new()
            .set_title("Seleccioná tu carpeta de música")
            .pick_folder()
        {
            if !self.has_music_folder(&folder) {
                self.config.music_folders.push(folder);
                self.persist_config();
            }
            self.active_view = ActiveView::Library;
            self.search_query.clear();
            self.start_library_scan(ctx.clone());
        }
    }

    fn handle_sidebar_actions(&mut self, ctx: &egui::Context, actions: Vec<SidebarAction>) {
        for action in actions {
            match action {
                SidebarAction::SelectView(view) => {
                    if self.active_view != view {
                        self.search_query.clear();
                        self.active_view = view;
                    }
                }
                SidebarAction::AddFolder => {
                    self.pick_and_add_folder(ctx);
                }
                SidebarAction::RemoveFolder(idx) => {
                    if idx < self.config.music_folders.len() {
                        self.config.music_folders.remove(idx);
                        self.persist_config();
                        if self.config.music_folders.is_empty() {
                            self.set_library(Vec::new());
                        } else {
                            self.start_library_scan(ctx.clone());
                        }
                    }
                }
                SidebarAction::RescanLibrary => {
                    self.start_library_scan(ctx.clone());
                }
                SidebarAction::CreatePlaylist(name) => {
                    let lower = name.to_lowercase();
                    if let Some(existing_idx) = self
                        .config
                        .playlists
                        .iter()
                        .position(|p| p.name.to_lowercase() == lower)
                    {
                        self.active_view = ActiveView::Playlist(existing_idx);
                    } else {
                        self.config.playlists.push(Playlist::new(name));
                        let new_idx = self.config.playlists.len() - 1;
                        self.active_view = ActiveView::Playlist(new_idx);
                        self.persist_config();
                    }
                    self.search_query.clear();
                }
                SidebarAction::DeletePlaylist(idx) => {
                    if idx < self.config.playlists.len() {
                        self.config.playlists.remove(idx);
                        if self.active_view == ActiveView::Playlist(idx) {
                            self.active_view = ActiveView::Library;
                        } else if let ActiveView::Playlist(cur) = self.active_view
                            && cur > idx
                        {
                            self.active_view = ActiveView::Playlist(cur - 1);
                        }
                        self.persist_config();
                    }
                }
            }
        }
    }

    fn handle_track_list_actions(&mut self, ctx: &egui::Context, actions: Vec<TrackListAction>) {
        for action in actions {
            match action {
                TrackListAction::PlayListAt { tracks, index } => {
                    if let Some(path) = self.queue.set_from_list(tracks, index) {
                        self.play_path(&path);
                    }
                }
                TrackListAction::PlayShuffled(tracks) => {
                    if let Some(path) = self.queue.set_from_list_shuffled(tracks) {
                        self.play_path(&path);
                    }
                    self.persist_config();
                }
                TrackListAction::PlayNext(path) => {
                    let was_empty = self.queue.is_empty();
                    self.queue.play_next(path.clone());
                    if was_empty {
                        self.play_path(&path);
                    }
                }
                TrackListAction::AddToQueue(path) => {
                    let was_empty = self.queue.is_empty();
                    self.queue.push_back(path.clone());
                    if was_empty {
                        self.play_path(&path);
                    }
                }
                TrackListAction::AddToPlaylist { playlist_idx, path } => {
                    if let Some(pl) = self.config.playlists.get_mut(playlist_idx)
                        && !pl.tracks.contains(&path)
                    {
                        pl.tracks.push(path);
                        self.persist_config();
                    }
                }
                TrackListAction::RemoveFromPlaylist { playlist_idx, path } => {
                    if let Some(pl) = self.config.playlists.get_mut(playlist_idx)
                        && let Some(pos) = pl.tracks.iter().position(|p| p == &path)
                    {
                        pl.tracks.remove(pos);
                        self.persist_config();
                    }
                }
                TrackListAction::AddFolder => {
                    self.pick_and_add_folder(ctx);
                }
            }
        }
    }

    fn handle_queue_actions(&mut self, actions: Vec<QueueAction>) {
        for action in actions {
            match action {
                QueueAction::JumpTo(pos) => {
                    if let Some(path) = self.queue.jump_to_order_pos(pos) {
                        self.play_path(&path);
                    }
                }
                QueueAction::MoveUp(pos) => {
                    if pos > 0 {
                        self.queue.move_item(pos, pos - 1);
                    }
                }
                QueueAction::MoveDown(pos) => {
                    if pos + 1 < self.queue.len() {
                        self.queue.move_item(pos, pos + 1);
                    }
                }
                QueueAction::Remove(pos) => {
                    let removed_current = self.queue.remove_at_order_pos(pos);
                    if removed_current {
                        if let Some(next_path) = self.queue.current().cloned() {
                            self.play_path(&next_path);
                        } else {
                            self.stop_playback();
                        }
                    }
                }
                QueueAction::Clear => {
                    self.queue.clear();
                    self.stop_playback();
                }
            }
        }
    }

    fn handle_player_bar_actions(&mut self, actions: Vec<PlayerBarAction>) {
        for action in actions {
            match action {
                PlayerBarAction::TogglePlayPause => self.toggle_play_pause(),
                PlayerBarAction::Next => self.play_next_track(false),
                PlayerBarAction::Previous => self.play_previous_track(),
                PlayerBarAction::Seek(target) => self.seek_to(target),
                PlayerBarAction::SetVolume { volume, persist } => {
                    if let Some(audio) = &mut self.audio {
                        audio.set_volume(volume);
                    }
                    if persist {
                        self.persist_config();
                    }
                }
                PlayerBarAction::ToggleMute => {
                    if let Some(audio) = &mut self.audio {
                        audio.toggle_mute();
                    }
                }
                PlayerBarAction::ToggleShuffle => {
                    self.queue.toggle_shuffle();
                    self.persist_config();
                }
                PlayerBarAction::CycleRepeat => {
                    self.queue.cycle_repeat();
                    self.persist_config();
                }
            }
        }
    }
}

impl eframe::App for MusicPlayerApp {
    /// Se ejecuta antes de `ui` y también cuando la ventana está minimizada/oculta,
    /// asegurando que las teclas multimedia y el avance automático funcionen siempre en segundo plano.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_background_scan();
        self.poll_media_controls();

        if self
            .audio
            .as_ref()
            .is_some_and(AudioEngine::has_finished_track)
        {
            self.play_next_track(true);
        }

        let state = self.current_playback_state();
        let pos = self
            .audio
            .as_ref()
            .map(AudioEngine::position)
            .unwrap_or(Duration::ZERO);
        if let Some(mc) = &mut self.media_controls {
            mc.sync_position_if_needed(state, pos);
        }

        let is_playing = state == PlaybackState::Playing;
        let is_scanning = self.scan_rx.is_some();

        // Repintado suave mientras reproduce o escanea (0% CPU en reposo).
        if is_playing || is_scanning {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        // 1. Eventos interactivos de ventana: drag & drop y atajos de teclado locales
        self.handle_dropped_files(&ctx);
        self.handle_keyboard_shortcuts(&ctx);

        let is_playing = self.audio.as_ref().is_some_and(AudioEngine::is_playing);
        let is_scanning = self.scan_rx.is_some();

        // 2. Barra inferior del reproductor (siempre visible)
        let current_path_owned = self
            .audio
            .as_ref()
            .and_then(|a| a.current_path().map(Path::to_path_buf));

        if let Some(ref path) = current_path_owned {
            let _ = self.ensure_cover_loaded(&ctx, path);
        }

        let player_actions = egui::Panel::bottom("player_bar")
            .exact_size(90.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                egui::Frame::NONE
                    .fill(theme::BG_PLAYER_BAR)
                    .stroke(egui::Stroke::new(1.0, theme::BORDER_SUBTLE))
                    .inner_margin(egui::Margin::symmetric(16, 10)),
            )
            .show(ui, |ui| {
                let current_track = current_path_owned
                    .as_deref()
                    .and_then(|p| self.get_track(p))
                    .cloned();
                let cover_tex = current_path_owned
                    .as_ref()
                    .and_then(|p| self.cover_cache.get(p))
                    .and_then(Option::as_ref)
                    .cloned();

                let (pos, dur, vol, muted) = if let Some(audio) = &self.audio {
                    (
                        audio.position(),
                        audio.duration(),
                        audio.volume(),
                        audio.is_muted(),
                    )
                } else {
                    (Duration::ZERO, Duration::ZERO, self.config.volume, false)
                };

                show_player_bar(
                    ui,
                    current_track.as_ref(),
                    cover_tex.as_ref(),
                    is_playing,
                    pos,
                    dur,
                    &mut self.scrubbing_fraction,
                    vol,
                    muted,
                    self.queue.shuffle_enabled(),
                    self.queue.repeat_mode(),
                )
            })
            .inner;

        self.handle_player_bar_actions(player_actions);

        // 3. Barra lateral izquierda
        let sidebar_actions = egui::Panel::left("sidebar")
            .default_size(240.0)
            .min_size(200.0)
            .max_size(340.0)
            .resizable(true)
            .frame(
                egui::Frame::NONE
                    .fill(theme::BG_SIDEBAR)
                    .inner_margin(egui::Margin::symmetric(14, 12)),
            )
            .show(ui, |ui| {
                show_sidebar(
                    ui,
                    &self.active_view,
                    self.library.len(),
                    self.queue.len(),
                    &self.config.music_folders,
                    &self.config.playlists,
                    &mut self.new_playlist_name,
                    is_scanning,
                )
            })
            .inner;

        self.handle_sidebar_actions(&ctx, sidebar_actions);

        // 4. Panel central (Biblioteca, Playlist o Cola)
        let mut pending_track_actions = Vec::new();
        let mut pending_queue_actions = Vec::new();

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(theme::BG_CANVAS)
                    .inner_margin(egui::Margin::symmetric(20, 14)),
            )
            .show(ui, |ui| {
                if let Some(msg) = &self.status_message {
                    let msg_clone = msg.clone();
                    let mut dismiss = false;
                    egui::Frame::NONE
                        .fill(theme::DANGER_SOFT)
                        .stroke(egui::Stroke::new(1.0, theme::DANGER))
                        .corner_radius(egui::CornerRadius::same(8))
                        .inner_margin(egui::Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(msg_clone).color(theme::TEXT_PRIMARY));
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.button("×").clicked() {
                                            dismiss = true;
                                        }
                                    },
                                );
                            });
                        });
                    if dismiss {
                        self.status_message = None;
                    }
                    ui.add_space(8.0);
                }

                if let ActiveView::Playlist(p_idx) = self.active_view {
                    self.ensure_playlist_external_tracks(p_idx);
                }

                let current_path_ref = self.audio.as_ref().and_then(AudioEngine::current_path);

                match self.active_view.clone() {
                    ActiveView::Library => {
                        let refs: Vec<&Track> = self.library.iter().collect();
                        pending_track_actions = show_track_list(
                            ui,
                            "Biblioteca",
                            &refs,
                            None,
                            &self.config.playlists,
                            current_path_ref,
                            is_playing,
                            &mut self.search_query,
                            is_scanning,
                        );
                    }
                    ActiveView::Playlist(p_idx) => {
                        if let Some(pl) = self.config.playlists.get(p_idx) {
                            let pl_name = pl.name.clone();
                            let refs: Vec<&Track> = pl
                                .tracks
                                .iter()
                                .filter_map(|p| {
                                    self.tracks_by_path
                                        .get(p)
                                        .and_then(|&i| self.library.get(i))
                                        .or_else(|| self.external_tracks.get(p))
                                })
                                .collect();

                            pending_track_actions = show_track_list(
                                ui,
                                &pl_name,
                                &refs,
                                Some(p_idx),
                                &self.config.playlists,
                                current_path_ref,
                                is_playing,
                                &mut self.search_query,
                                is_scanning,
                            );
                        } else {
                            self.active_view = ActiveView::Library;
                        }
                    }
                    ActiveView::Queue => {
                        pending_queue_actions = show_queue_view(
                            ui,
                            &self.queue,
                            &self.tracks_by_path,
                            &self.library,
                            &self.external_tracks,
                            is_playing,
                        );
                    }
                }
            });

        self.handle_track_list_actions(&ctx, pending_track_actions);
        self.handle_queue_actions(pending_queue_actions);
    }

    fn on_exit(&mut self) {
        self.persist_config();
    }
}
