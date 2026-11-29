use crate::models::Track;
use eframe::egui;
use lofty::prelude::*;
use std::collections::HashSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

/// Extensiones de audio soportadas por nuestro motor (rodio + symphonia).
pub const SUPPORTED_EXTENSIONS: &[&str] = &["mp3", "flac", "wav", "ogg", "m4a", "mp4", "aac"];

/// Determina si una ruta corresponde a un archivo de audio soportado.
pub fn is_audio_file(path: &Path) -> bool {
    path.is_file()
        && path
            .extension()
            .and_then(|e| e.to_str())
            .map(|ext| SUPPORTED_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()))
            .unwrap_or(false)
}

/// Escanea una lista de carpetas recursivamente y extrae metadatos con `lofty`.
pub fn scan_folders(folders: &[PathBuf]) -> Vec<Track> {
    let mut seen = HashSet::new();
    let mut tracks = Vec::new();

    for folder in folders {
        if !folder.exists() {
            continue;
        }
        for entry in WalkDir::new(folder)
            .follow_links(true)
            .into_iter()
            .filter_map(Result::ok)
        {
            let path = entry.into_path();
            if !is_audio_file(&path) {
                continue;
            }
            let dedup_key = path.canonicalize().unwrap_or_else(|_| path.clone());
            if !seen.insert(dedup_key) {
                continue;
            }
            tracks.push(read_track_metadata(&path));
        }
    }

    sort_tracks(&mut tracks);
    tracks
}

/// Ordena los tracks por artista, álbum, número de pista y título.
pub fn sort_tracks(tracks: &mut [Track]) {
    tracks.sort_by(|a, b| {
        a.artist
            .to_lowercase()
            .cmp(&b.artist.to_lowercase())
            .then_with(|| a.album.to_lowercase().cmp(&b.album.to_lowercase()))
            .then_with(|| {
                a.track_number
                    .unwrap_or(u32::MAX)
                    .cmp(&b.track_number.unwrap_or(u32::MAX))
            })
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });
}

/// Lee los metadatos de un archivo de audio (protegido contra tags corruptos).
pub fn read_track_metadata(path: &Path) -> Track {
    let fallback_title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Sin título")
        .to_string();

    let format = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_uppercase())
        .unwrap_or_else(|| "AUDIO".to_string());

    let mut title = fallback_title;
    let mut artist = "Artista desconocido".to_string();
    let mut album = "Álbum desconocido".to_string();
    let mut track_number = None;
    let mut duration_secs = 0.0;

    // `catch_unwind` garantiza que un archivo con tags malformados nunca mate el escaneo.
    let parsed = catch_unwind(AssertUnwindSafe(|| lofty::read_from_path(path)))
        .ok()
        .and_then(Result::ok);

    if let Some(tagged_file) = parsed {
        duration_secs = tagged_file.properties().duration().as_secs_f64();

        if let Some(tag) = tagged_file
            .primary_tag()
            .or_else(|| tagged_file.first_tag())
        {
            if let Some(t) = tag.title() {
                let s = t.trim();
                if !s.is_empty() {
                    title = s.to_string();
                }
            }
            if let Some(a) = tag.artist() {
                let s = a.trim();
                if !s.is_empty() {
                    artist = s.to_string();
                }
            }
            if let Some(al) = tag.album() {
                let s = al.trim();
                if !s.is_empty() {
                    album = s.to_string();
                }
            }
            track_number = tag.track();
        }
    }

    Track {
        path: path.to_path_buf(),
        title,
        artist,
        album,
        track_number,
        duration_secs,
        format,
    }
}

/// Busca una imagen de portada común en la misma carpeta que la canción.
fn find_folder_cover(track_path: &Path) -> Option<PathBuf> {
    let parent = track_path.parent()?;
    const CANDIDATES: &[&str] = &[
        "cover.jpg",
        "cover.jpeg",
        "cover.png",
        "folder.jpg",
        "folder.png",
        "album.jpg",
        "front.jpg",
    ];
    for name in CANDIDATES {
        let candidate = parent.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Carga y redimensiona la carátula de una canción (embebida o de carpeta) para `egui`.
pub fn load_cover_image(path: &Path, max_dim: u32) -> Option<egui::ColorImage> {
    let bytes = extract_cover_bytes(path)?;
    let dyn_img = image::load_from_memory(&bytes).ok()?;
    let thumb = dyn_img.thumbnail(max_dim, max_dim).to_rgba8();
    let size = [thumb.width() as usize, thumb.height() as usize];
    Some(egui::ColorImage::from_rgba_unmultiplied(
        size,
        thumb.as_raw(),
    ))
}

/// Guarda la carátula de la canción como PNG en `dest` (para mostrarla en el overlay de Windows).
/// Devuelve `true` si la canción tenía portada real, o `false` si no tenía.
pub fn save_cover_png(track_path: &Path, dest: &Path, max_dim: u32) -> bool {
    let Some(bytes) = extract_cover_bytes(track_path) else {
        return false;
    };
    let Ok(dyn_img) = image::load_from_memory(&bytes) else {
        return false;
    };
    let thumb = dyn_img.thumbnail(max_dim, max_dim);
    thumb.save_with_format(dest, image::ImageFormat::Png).is_ok()
}

/// Genera un ícono minimalista de disco en PNG cuando una canción no trae carátula,
/// para que el overlay de Windows nunca muestre la portada de la canción anterior.
pub fn save_placeholder_cover_png(dest: &Path) -> bool {
    let size = 128_u32;
    let center = (size as f32) * 0.5;
    let mut img = image::RgbaImage::new(size, size);

    for (x, y, pixel) in img.enumerate_pixels_mut() {
        let dx = x as f32 - center;
        let dy = y as f32 - center;
        let dist = (dx * dx + dy * dy).sqrt();

        *pixel = if dist < 12.0 {
            image::Rgba([32, 212, 142, 255]) // Centro verde esmeralda
        } else if (36.0..=41.0).contains(&dist) {
            image::Rgba([98, 108, 126, 255]) // Aro del vinilo
        } else {
            image::Rgba([24, 28, 37, 255]) // Fondo oscuro de Pulso
        };
    }

    img.save_with_format(dest, image::ImageFormat::Png).is_ok()
}

fn extract_cover_bytes(path: &Path) -> Option<Vec<u8>> {
    let parsed = catch_unwind(AssertUnwindSafe(|| lofty::read_from_path(path)))
        .ok()
        .and_then(Result::ok);

    if let Some(tagged_file) = parsed
        && let Some(tag) = tagged_file
            .primary_tag()
            .or_else(|| tagged_file.first_tag())
        && let Some(pic) = tag.pictures().first()
    {
        return Some(pic.data().to_vec());
    }

    let folder_cover = find_folder_cover(path)?;
    std::fs::read(folder_cover).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn scan_folders_discovers_audio_and_ignores_non_audio() {
        let dir = std::env::temp_dir().join("pulso_test_scan_folders");
        let _ = fs::remove_dir_all(&dir);
        let sub = dir.join("album");
        fs::create_dir_all(&sub).unwrap();

        fs::write(sub.join("song_a.mp3"), b"not-a-valid-mp3").unwrap();
        fs::write(sub.join("song_b.FLAC"), b"not-a-valid-flac").unwrap();
        fs::write(sub.join("cover.jpg"), b"jpg").unwrap();
        fs::write(sub.join("notes.txt"), b"txt").unwrap();

        let tracks = scan_folders(std::slice::from_ref(&dir));
        let _ = fs::remove_dir_all(&dir);

        assert_eq!(tracks.len(), 2);
        let titles: Vec<&str> = tracks.iter().map(|t| t.title.as_str()).collect();
        assert!(titles.contains(&"song_a"));
        assert!(titles.contains(&"song_b"));
    }

    #[test]
    #[ignore = "Manual diagnostic against local music folder"]
    fn debug_scan_user_music_folder() {
        let folder = PathBuf::from(r"C:\Users\Valen\Music\Musica");
        if !folder.exists() {
            return;
        }
        let tracks = scan_folders(&[folder]);
        println!("Scanned tracks count: {}", tracks.len());
        for t in tracks.iter().take(5) {
            println!(
                "  - {} | {} | {} | {:.1}s | {}",
                t.title, t.artist, t.album, t.duration_secs, t.format
            );
        }
        assert!(!tracks.is_empty());

        // Verifica que todos los archivos reales abren y soportan adelantar + retroceder (seek)
        use rodio::Source;
        let mut seek_failures = Vec::new();
        for t in &tracks {
            match crate::audio::open_decoder(&t.path, false) {
                Ok(mut dec) => {
                    let fwd = dec.try_seek(std::time::Duration::from_secs(30));
                    let bwd = dec.try_seek(std::time::Duration::from_secs(5));
                    if fwd.is_err() || bwd.is_err() {
                        // Prueba el respaldo coarse_seek
                        let fallback = crate::audio::open_decoder(&t.path, true)
                            .and_then(|mut d| d.try_seek(std::time::Duration::from_secs(30)).map_err(|e| e.to_string()));
                        if let Err(e) = fallback {
                            seek_failures.push(format!("{}: {e}", t.title));
                        }
                    }
                }
                Err(e) => seek_failures.push(format!("open {}: {e}", t.title)),
            }
        }
        println!("Seek tested on {} files, failures: {}", tracks.len(), seek_failures.len());
        for f in &seek_failures {
            println!("  FAIL: {f}");
        }
        assert!(seek_failures.is_empty(), "Falló el seek en algunos archivos: {seek_failures:?}");
    }
}
