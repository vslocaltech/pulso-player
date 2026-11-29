use crate::models::AppConfig;
use crate::ui::theme::{ThemeJson, ThemePalette};
use directories::ProjectDirs;
use std::fs;
use std::path::{Path, PathBuf};

/// Obtiene la carpeta raíz de configuración del usuario (`%APPDATA%\reproductor\Reproductor\config`).
pub fn config_dir() -> PathBuf {
    if let Some(proj_dirs) = ProjectDirs::from("com", "reproductor", "Reproductor") {
        let dir = proj_dirs.config_dir().to_path_buf();
        let _ = fs::create_dir_all(&dir);
        dir
    } else {
        PathBuf::from(".")
    }
}

/// Obtiene la ruta del archivo de configuración JSON del reproductor.
pub fn config_file_path() -> PathBuf {
    config_dir().join("config.json")
}

/// Carpeta donde se guardan los temas personalizados (`themes/*.json`).
pub fn themes_dir() -> PathBuf {
    let dir = config_dir().join("themes");
    let _ = fs::create_dir_all(&dir);
    dir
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
    save_json_atomic(&path, config)
}

/// Carga todos los temas personalizados válidos desde `themes/*.json`.
pub fn load_custom_themes() -> Vec<ThemePalette> {
    let dir = themes_dir();
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };

    let mut themes = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path
            .extension()
            .and_then(|e| e.to_str())
            .is_none_or(|ext| !ext.eq_ignore_ascii_case("json"))
        {
            continue;
        }
        if let Ok(pal) = read_theme_file(&path) {
            themes.push(pal);
        }
    }

    themes.sort_by_key(|a| a.name.to_lowercase());
    themes
}

/// Lee y valida un archivo de tema `.json`.
pub fn read_theme_file(path: &Path) -> Result<ThemePalette, String> {
    let raw = fs::read_to_string(path)
        .map_err(|e| format!("No se pudo leer '{}': {e}", path.display()))?;
    let json: ThemeJson = serde_json::from_str(&raw)
        .map_err(|e| format!("Formato JSON inválido en el tema: {e}"))?;
    let slug = path
        .file_stem()
        .and_then(|s| s.to_str())
        .map(slugify)
        .unwrap_or_else(|| slugify(&json.name));
    ThemePalette::from_json(format!("custom:{slug}"), &json)
}

/// Guarda un tema personalizado en `themes/<slug>.json` y devuelve la paleta con su ID definitivo.
pub fn save_custom_theme(palette: &ThemePalette) -> Result<ThemePalette, String> {
    let slug = slugify(&palette.name);
    if slug.is_empty() {
        return Err("Ingresá un nombre válido para el tema.".to_string());
    }
    let path = themes_dir().join(format!("{slug}.json"));
    let json = palette.to_json();
    save_json_atomic(&path, &json)?;

    let mut saved = palette.clone();
    saved.id = format!("custom:{slug}");
    saved.is_builtin = false;
    Ok(saved)
}

/// Exporta cualquier tema a una ruta `.json` elegida por el usuario.
pub fn export_theme_to_path(palette: &ThemePalette, dest: &Path) -> Result<(), String> {
    let json = palette.to_json();
    save_json_atomic(dest, &json)
}

/// Elimina un tema personalizado de `themes/` según su ID (`custom:<slug>`).
pub fn delete_custom_theme(theme_id: &str) -> Result<(), String> {
    let Some(slug) = theme_id.strip_prefix("custom:") else {
        return Err("No se pueden eliminar los temas integrados.".to_string());
    };
    let path = themes_dir().join(format!("{slug}.json"));
    if path.exists() {
        fs::remove_file(&path)
            .map_err(|e| format!("No se pudo eliminar el tema '{}': {e}", path.display()))?;
    }
    Ok(())
}

/// Convierte un nombre libre en un nombre de archivo seguro (`Mi Tema!` -> `mi_tema`).
pub fn slugify(name: &str) -> String {
    let mut out = String::new();
    let mut prev_underscore = false;
    for ch in name.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_underscore = false;
        } else if !prev_underscore && !out.is_empty() {
            out.push('_');
            prev_underscore = true;
        }
    }
    out.trim_matches('_').to_string()
}

fn save_json_atomic<T: serde::Serialize>(path: &Path, value: &T) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|e| format!("No se pudo crear el directorio: {e}"))?;
    }
    let json = serde_json::to_string_pretty(value)
        .map_err(|e| format!("Error al serializar JSON: {e}"))?;

    let tmp_path = path.with_extension("json.tmp");
    fs::write(&tmp_path, json).map_err(|e| format!("Error al guardar archivo: {e}"))?;

    if fs::rename(&tmp_path, path).is_err() {
        let _ = fs::remove_file(path);
        fs::rename(&tmp_path, path)
            .map_err(|e| format!("Error al reemplazar archivo: {e}"))?;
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
            theme_id: "nord".to_string(),
            ..AppConfig::default()
        };
        cfg.playlists[0].tracks.push(PathBuf::from(r"C:\Music\a.mp3"));

        save_json_atomic(&path, &cfg).unwrap();
        let raw = fs::read_to_string(&path).unwrap();
        let loaded: AppConfig = serde_json::from_str(&raw).unwrap();
        let _ = fs::remove_file(&path);

        assert_eq!(loaded.music_folders, cfg.music_folders);
        assert_eq!(loaded.playlists, cfg.playlists);
        assert_eq!(loaded.repeat_mode, RepeatMode::All);
        assert_eq!(loaded.theme_id, "nord");
        assert!(loaded.shuffle);
    }

    #[test]
    fn slugify_sanitizes_theme_names() {
        assert_eq!(slugify("Mi Tema Cyberpunk!"), "mi_tema_cyberpunk");
        assert_eq!(slugify("  Nord  2026  "), "nord_2026");
    }
}
