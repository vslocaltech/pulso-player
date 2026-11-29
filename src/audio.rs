use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Player, Source};
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Motor de audio en Rust puro basado en `rodio`.
/// Mantiene vivo el dispositivo de salida y controla reproducción, pausa, seek y volumen.
pub struct AudioEngine {
    sink_handle: MixerDeviceSink,
    player: Option<Player>,
    current_path: Option<PathBuf>,
    volume: f32,
    muted: bool,
    duration: Duration,
    is_loaded: bool,
}

impl AudioEngine {
    /// Inicializa el dispositivo de salida de audio por defecto del sistema operativo.
    pub fn new(initial_volume: f32) -> Result<Self, String> {
        let sink_handle = DeviceSinkBuilder::open_default_sink()
            .map_err(|e| format!("No se pudo abrir el dispositivo de audio: {e}"))?;

        Ok(Self {
            sink_handle,
            player: None,
            current_path: None,
            volume: initial_volume.clamp(0.0, 1.0),
            muted: false,
            duration: Duration::ZERO,
            is_loaded: false,
        })
    }

    /// Carga y reproduce inmediatamente un archivo de audio desde el inicio.
    pub fn play_file(&mut self, path: &Path, known_duration_secs: f64) -> Result<(), String> {
        let source = match open_decoder(path, false) {
            Ok(src) => src,
            Err(err) => {
                // Evita que `has_finished_track()` quede en `true` y dispare un bucle infinito.
                self.stop();
                return Err(err);
            }
        };

        let decoded_duration = source.total_duration().unwrap_or_else(|| {
            if known_duration_secs > 0.0 {
                Duration::from_secs_f64(known_duration_secs)
            } else {
                Duration::ZERO
            }
        });

        // Al reemplazar el `Player`, el anterior se detiene automáticamente sin bloquear la UI.
        let player = Player::connect_new(self.sink_handle.mixer());
        player.set_volume(self.effective_volume());
        player.append(source);
        player.play();

        self.player = Some(player);
        self.current_path = Some(path.to_path_buf());
        self.duration = decoded_duration;
        self.is_loaded = true;
        Ok(())
    }

    pub fn toggle_pause(&mut self) {
        if let Some(player) = &self.player {
            if player.is_paused() {
                player.play();
            } else {
                player.pause();
            }
        }
    }

    pub fn pause(&mut self) {
        if let Some(player) = &self.player {
            player.pause();
        }
    }

    pub fn resume(&mut self) {
        if let Some(player) = &self.player {
            player.play();
        }
    }

    pub fn stop(&mut self) {
        if let Some(player) = self.player.take() {
            player.stop();
        }
        self.current_path = None;
        self.duration = Duration::ZERO;
        self.is_loaded = false;
    }

    /// Salta a una posición específica de la canción actual.
    pub fn seek(&mut self, target: Duration) -> Result<(), String> {
        let clamped = if !self.duration.is_zero() {
            target.min(self.duration)
        } else {
            target
        };

        let Some(player) = &self.player else {
            return Ok(());
        };

        if player.try_seek(clamped).is_ok() {
            return Ok(());
        }

        // Respaldo: algunos archivos MP3/VBR sin índice exacto fallan en seek preciso;
        // reabrimos en modo coarse seek y conservamos volumen y estado pausado/reproduciendo.
        let Some(path) = self.current_path.clone() else {
            return Err("No hay una canción activa para adelantar/retroceder.".to_string());
        };

        let was_paused = player.is_paused();
        let source = open_decoder(&path, true)?;

        let new_player = Player::connect_new(self.sink_handle.mixer());
        new_player.set_volume(self.effective_volume());
        new_player.append(source);
        new_player
            .try_seek(clamped)
            .map_err(|e| format!("No se pudo adelantar/retroceder en este archivo: {e}"))?;
        if was_paused {
            new_player.pause();
        } else {
            new_player.play();
        }
        self.player = Some(new_player);
        Ok(())
    }

    pub fn set_volume(&mut self, value: f32) {
        self.volume = value.clamp(0.0, 1.0);
        if self.volume > 0.0 && self.muted {
            self.muted = false;
        }
        self.apply_volume();
    }

    pub fn toggle_mute(&mut self) {
        self.muted = !self.muted;
        self.apply_volume();
    }

    fn apply_volume(&self) {
        if let Some(player) = &self.player {
            player.set_volume(self.effective_volume());
        }
    }

    pub fn volume(&self) -> f32 {
        self.volume
    }

    pub fn is_muted(&self) -> bool {
        self.muted
    }

    pub fn effective_volume(&self) -> f32 {
        if self.muted { 0.0 } else { self.volume }
    }

    pub fn is_playing(&self) -> bool {
        self.is_loaded
            && self
                .player
                .as_ref()
                .is_some_and(|p| !p.is_paused() && !p.empty())
    }

    pub fn position(&self) -> Duration {
        self.player
            .as_ref()
            .map(Player::get_pos)
            .unwrap_or(Duration::ZERO)
    }

    pub fn duration(&self) -> Duration {
        self.duration
    }

    pub fn current_path(&self) -> Option<&Path> {
        self.current_path.as_deref()
    }

    /// Devuelve `true` cuando había una canción cargada y terminó de reproducirse.
    pub fn has_finished_track(&self) -> bool {
        self.is_loaded && self.player.as_ref().is_some_and(Player::empty)
    }
}

/// Abre un archivo de audio configurando `byte_len`, `seekable(true)` y pista de extensión
/// para que Symphonia pueda adelantar y retroceder en cualquier posición.
pub(crate) fn open_decoder(path: &Path, coarse_seek: bool) -> Result<Decoder<BufReader<File>>, String> {
    let file =
        File::open(path).map_err(|e| format!("No se pudo abrir '{}': {e}", path.display()))?;
    let byte_len = file.metadata().map(|m| m.len()).ok();
    let reader = BufReader::new(file);

    let mut builder = Decoder::builder()
        .with_data(reader)
        .with_seekable(true)
        .with_gapless(true)
        .with_coarse_seek(coarse_seek);

    if let Some(len) = byte_len {
        builder = builder.with_byte_len(len);
    }
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        builder = builder.with_hint(&ext.to_ascii_lowercase());
    }

    builder
        .build()
        .map_err(|e| format!("Formato no soportado o archivo dañado: {e}"))
}
