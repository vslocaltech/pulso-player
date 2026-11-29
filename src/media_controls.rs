use crate::library;
use crate::models::Track;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use souvlaki::{MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PlaybackState {
    Stopped,
    Paused,
    Playing,
}

/// Integración nativa con las teclas multimedia del teclado y el overlay del sistema operativo
/// (Windows SMTC — la tarjeta flotante superior izquierda / centro multimedia).
pub struct SystemMediaControls {
    controls: MediaControls,
    events_rx: Receiver<MediaControlEvent>,
    cover_slot: u8,
    cover_files: [PathBuf; 2],
    last_state: PlaybackState,
    last_position_sync: Instant,
}

impl SystemMediaControls {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Result<Self, String> {
        #[cfg(target_os = "windows")]
        let hwnd = cc
            .window_handle()
            .ok()
            .and_then(|wh| match wh.as_raw() {
                RawWindowHandle::Win32(handle) => Some(handle.hwnd.get() as *mut std::ffi::c_void),
                _ => None,
            })
            .ok_or_else(|| "No se pudo obtener el HWND de la ventana para SMTC.".to_string())?;

        #[cfg(not(target_os = "windows"))]
        let hwnd = None;

        #[cfg(target_os = "windows")]
        let hwnd = Some(hwnd);

        let config = PlatformConfig {
            dbus_name: "pulso_reproductor",
            display_name: "Pulso",
            hwnd,
        };

        let mut controls = MediaControls::new(config)
            .map_err(|e| format!("No se pudieron iniciar los controles multimedia del sistema: {e}"))?;

        let (tx, rx) = mpsc::channel();
        let ctx = cc.egui_ctx.clone();

        controls
            .attach(move |event: MediaControlEvent| {
                let _ = tx.send(event);
                // Despierta `App::logic` de inmediato incluso si la ventana está minimizada.
                ctx.request_repaint();
            })
            .map_err(|e| format!("No se pudieron enlazar los eventos multimedia del sistema: {e}"))?;

        let temp_dir = std::env::temp_dir();
        let pid = std::process::id();
        let cover_files = [
            temp_dir.join(format!("pulso_smtc_cover_{pid}_0.png")),
            temp_dir.join(format!("pulso_smtc_cover_{pid}_1.png")),
        ];

        let _ = controls.set_playback(MediaPlayback::Stopped);

        Ok(Self {
            controls,
            events_rx: rx,
            cover_slot: 0,
            cover_files,
            last_state: PlaybackState::Stopped,
            last_position_sync: Instant::now(),
        })
    }

    /// Devuelve todos los eventos multimedia pendientes (teclas de teclado o botones del overlay).
    pub fn poll_events(&self) -> Vec<MediaControlEvent> {
        let mut events = Vec::new();
        while let Ok(ev) = self.events_rx.try_recv() {
            events.push(ev);
        }
        events
    }

    /// Publica título, artista, álbum, duración y carátula en el overlay del sistema operativo.
    pub fn update_track(&mut self, track: &Track, duration: Duration) {
        // Alternamos entre 2 rutas de archivo para forzar a Windows SMTC a refrescar la miniatura.
        self.cover_slot ^= 1;
        let cover_path = &self.cover_files[self.cover_slot as usize];
        let cover_ready = library::save_cover_png(&track.path, cover_path, 300)
            || library::save_placeholder_cover_png(cover_path);

        let cover_url = cover_ready.then(|| format_file_url(cover_path));

        let metadata = MediaMetadata {
            title: Some(&track.title),
            artist: Some(&track.artist),
            album: Some(&track.album),
            cover_url: cover_url.as_deref(),
            duration: (!duration.is_zero()).then_some(duration),
        };

        let _ = self.controls.set_metadata(metadata);
    }

    /// Actualiza el estado (reproduciendo/pausado/detenido) y posición en el overlay del sistema.
    pub fn update_playback(&mut self, state: PlaybackState, position: Duration) {
        let playback = match state {
            PlaybackState::Stopped => MediaPlayback::Stopped,
            PlaybackState::Paused => MediaPlayback::Paused {
                progress: Some(MediaPosition(position)),
            },
            PlaybackState::Playing => MediaPlayback::Playing {
                progress: Some(MediaPosition(position)),
            },
        };
        let _ = self.controls.set_playback(playback);
        self.last_state = state;
        self.last_position_sync = Instant::now();
    }

    /// Sincroniza la posición periódicamente (~1 vez/seg) mientras se reproduce.
    pub fn sync_position_if_needed(&mut self, state: PlaybackState, position: Duration) {
        if state != self.last_state
            || (state == PlaybackState::Playing
                && self.last_position_sync.elapsed() >= Duration::from_secs(1))
        {
            self.update_playback(state, position);
        }
    }
}

impl Drop for SystemMediaControls {
    fn drop(&mut self) {
        for path in &self.cover_files {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// Construye una URL `file://` compatible con el loader Windows de `souvlaki`
/// (`souvlaki` quita el prefijo `file://` y pasa la ruta a `StorageFile::GetFileFromPathAsync`).
fn format_file_url(path: &std::path::Path) -> String {
    format!("file://{}", path.display())
}
