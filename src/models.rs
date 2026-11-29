use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Representa una canción escaneada en la biblioteca local.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub path: PathBuf,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub track_number: Option<u32>,
    pub duration_secs: f64,
    pub format: String,
}

impl Track {
    /// Verifica si el track coincide con una búsqueda (título, artista o álbum).
    pub fn matches_query(&self, query_lower: &str) -> bool {
        if query_lower.is_empty() {
            return true;
        }
        self.title.to_lowercase().contains(query_lower)
            || self.artist.to_lowercase().contains(query_lower)
            || self.album.to_lowercase().contains(query_lower)
    }
}

/// Playlist personalizada guardada por el usuario.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Playlist {
    pub name: String,
    pub tracks: Vec<PathBuf>,
}

impl Playlist {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            tracks: Vec::new(),
        }
    }
}

/// Modo de repetición de la cola de reproducción.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

impl RepeatMode {
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Sin repetir",
            Self::All => "Repetir todo",
            Self::One => "Repetir una",
        }
    }
}

/// Estilo de visualización de la biblioteca y playlists.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum LibraryViewMode {
    /// Lista moderna estilo Spotify / YT Music (con carátula por fila y columnas configurables).
    #[default]
    List,
    /// Lista compacta de alta densidad (sin carátula).
    Compact,
    /// Cuadrícula de tarjetas con carátula grande.
    Grid,
}

impl LibraryViewMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::List => "Lista",
            Self::Compact => "Compacta",
            Self::Grid => "Cuadrícula",
        }
    }
}

/// Criterio de ordenamiento para biblioteca y playlists.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum TrackSortBy {
    /// En playlists mantiene el orden manual (habilita arrastrar y soltar); en biblioteca ordena por artista.
    #[default]
    Manual,
    Title,
    Artist,
    Album,
    Duration,
}

impl TrackSortBy {
    pub fn label(self, is_playlist: bool) -> &'static str {
        match self {
            Self::Manual => {
                if is_playlist {
                    "Personalizado (arrastrar)"
                } else {
                    "Por defecto"
                }
            }
            Self::Title => "Título",
            Self::Artist => "Artista",
            Self::Album => "Álbum",
            Self::Duration => "Duración",
        }
    }
}

/// Preferencias visuales de la biblioteca/playlists (persistidas en `config.json`).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct LibraryViewSettings {
    #[serde(default)]
    pub mode: LibraryViewMode,
    #[serde(default = "default_true")]
    pub show_covers: bool,
    #[serde(default = "default_true")]
    pub show_album: bool,
    #[serde(default)]
    pub show_format: bool,
    #[serde(default = "default_true")]
    pub show_duration: bool,
    #[serde(default)]
    pub sort_by: TrackSortBy,
    #[serde(default)]
    pub sort_descending: bool,
}

fn default_true() -> bool {
    true
}

impl Default for LibraryViewSettings {
    fn default() -> Self {
        Self {
            mode: LibraryViewMode::List,
            show_covers: true,
            show_album: true,
            show_format: false,
            show_duration: true,
            sort_by: TrackSortBy::Manual,
            sort_descending: false,
        }
    }
}

/// Configuración persistente de la aplicación (guardada en JSON).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AppConfig {
    pub music_folders: Vec<PathBuf>,
    pub playlists: Vec<Playlist>,
    pub volume: f32,
    pub shuffle: bool,
    pub repeat_mode: RepeatMode,
    #[serde(default = "default_theme_id")]
    pub theme_id: String,
    #[serde(default)]
    pub view_settings: LibraryViewSettings,
}

fn default_theme_id() -> String {
    "esmeralda".to_string()
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            music_folders: Vec::new(),
            playlists: Vec::new(),
            volume: 0.8,
            shuffle: false,
            repeat_mode: RepeatMode::Off,
            theme_id: default_theme_id(),
            view_settings: LibraryViewSettings::default(),
        }
    }
}

/// Formatea segundos en formato `MM:SS` o `H:MM:SS`.
pub fn format_duration(secs: f64) -> String {
    let total = secs.max(0.0).round() as u64;
    let hours = total / 3600;
    let minutes = (total % 3600) / 60;
    let seconds = total % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_duration_handles_minutes_and_hours() {
        assert_eq!(format_duration(0.0), "00:00");
        assert_eq!(format_duration(65.0), "01:05");
        assert_eq!(format_duration(3661.0), "1:01:01");
    }
}
