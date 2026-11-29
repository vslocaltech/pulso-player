use crate::models::AppConfig;
use directories::ProjectDirs;
use std::fs;
use std::path::PathBuf;

/// Obtiene la ruta del archivo de configuración JSON del reproductor.
pub fn config_file_path() -> PathBuf {
    if let Some(proj_dirs) = ProjectDirs::from("com", "reproductor", "Reproductor") {
        let dir = proj_dirs.config_dir();
        let _ = fs::create_dir_all(dir);
        dir.join("config.json")
    } else {
        PathBuf::from("reproductor_config.json")
    }
}

/// Carga la configuración guardada o devuelve los valores por defecto.
pub fn load_config() -> AppConfig {
    let path = config_file_path();
    let Ok(raw) = fs::read_to_string(&path) else {
        return AppConfig::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

/// Guarda la configuración actual en disco de forma atómica (archivo temporal + rename)
/// para evitar corrupción si el equipo se apaga durante la escritura.
pub fn save_config(config: &AppConfig) -> Result<(), String> {
    let path = config_file_path();
    save_config_to(&path, config)
}

fn save_config_to(path: &std::path::Path, config: &AppConfig) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|e| format!("No se pudo crear el directorio de configuración: {e}"))?;
    }
    let json = serde_json::to_string_pretty(config)
        .map_err(|e| format!("Error al serializar configuración: {e}"))?;

    let tmp_path = path.with_extension("json.tmp");
    fs::write(&tmp_path, json).map_err(|e| format!("Error al guardar configuración: {e}"))?;

    // En Windows `fs::rename` falla si el destino existe en algunos casos; hacemos fallback limpio.
    if fs::rename(&tmp_path, path).is_err() {
        let _ = fs::remove_file(path);
        fs::rename(&tmp_path, path)
            .map_err(|e| format!("Error al reemplazar archivo de configuración: {e}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Playlist, RepeatMode};

    #[test]
    fn atomic_save_and_reload_roundtrip() {
        let path = std::env::temp_dir().join("pulso_test_config_roundtrip.json");
        let _ = fs::remove_file(&path);

        let mut cfg = AppConfig {
            music_folders: vec![PathBuf::from(r"C:\Music")],
            playlists: vec![Playlist::new("Favoritas")],
            volume: 0.65,
            shuffle: true,
            repeat_mode: RepeatMode::All,
        };
        cfg.playlists[0].tracks.push(PathBuf::from(r"C:\Music\a.mp3"));

        save_config_to(&path, &cfg).unwrap();
        let raw = fs::read_to_string(&path).unwrap();
        let loaded: AppConfig = serde_json::from_str(&raw).unwrap();
        let _ = fs::remove_file(&path);

        assert_eq!(loaded.music_folders, cfg.music_folders);
        assert_eq!(loaded.playlists, cfg.playlists);
        assert_eq!(loaded.repeat_mode, RepeatMode::All);
        assert!(loaded.shuffle);
    }
}
