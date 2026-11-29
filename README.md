# Pulso — Reproductor de Música Local en Rust

Reproductor de escritorio nativo para Windows escrito **100% en Rust** (sin HTML, sin JS, sin Electron), acompañado de su propio **Setup Wizard** nativo en Rust.

## Descarga rápida (Windows)

Descargá **`Pulso-Setup.exe`** desde la sección [Releases](https://github.com/vslocaltech/pulso-player/releases/latest) y ejecutalo:
- Instala Pulso sin requerir permisos de administrador (`%LOCALAPPDATA%\Programs\Pulso`).
- Crea accesos directos opcionales en Escritorio y Menú Inicio.
- Se registra en *Aplicaciones instaladas* de Windows con desinstalador gráfico integrado.

## Características

- **Motor de audio en Rust puro (`rodio` + `symphonia`):** reproduce `MP3`, `FLAC`, `WAV`, `OGG`, `M4A`/`AAC`, con adelanto/retroceso preciso y respaldo `coarse_seek`.
- **Biblioteca local (`walkdir` + `lofty`):**
  - Agregá una o varias carpetas de música y reescaneá en segundo plano sin congelar la interfaz.
  - Extrae título, artista, álbum, duración, formato y carátulas (embebidas o `cover.jpg`/`folder.jpg` de la carpeta) con carga asíncrona en caché.
  - **Vistas personalizables:** modos *Lista* (con carátulas y overlay Play), *Compacta* y *Cuadrícula*, ordenamiento flexible, opciones de columnas y buscador instantáneo.
  - Soporte para arrastrar y soltar carpetas, archivos de audio o temas `.json`.
- **Playlists personalizadas y cola de reproducción:** crear/borrar playlists (con mosaico automático 2×2 de carátulas), agregar sin duplicados, reproducir a continuación, **reordenamiento por Drag & Drop** (`⋮⋮`) además de `↑`/`↓`, `Shuffle` real y repetición (`Sin repetir` / `Repetir todo` / `Repetir una`). Guardado atómico en JSON.
- **Temas personalizables:** 7 temas integrados verificados con contraste WCAG (incluyendo *AMOLED Puro* y *Claro Minimal*), creador visual simple de 2 colores con vista previa en vivo, modo avanzado con medidor de contraste y auto-corrección, e importación/exportación en `.json`.
- **Integración nativa con Windows (SMTC):** teclas multimedia globales del teclado (`Play/Pausa`, `Anterior`, `Siguiente`, `Detener`) y overlay nativo superior izquierdo con metadatos y carátula, incluso con la ventana minimizada.

## Compilar desde código fuente

Requisitos: Rust (`cargo`).

```powershell
# Ejecutar en modo desarrollo
cargo run

# Compilar ejecutable optimizado (sin consola en Windows)
cargo build --release

# Compilar Pulso.exe + generar Pulso-Setup.exe en un solo paso
.\scripts\build-setup.ps1
```

## Atajos de teclado

- `Espacio`: Reproducir / Pausar
- `Ctrl + →`: Siguiente canción
- `Ctrl + ←`: Canción anterior (o reinicia si pasaron más de 3s)
- `Ctrl + ↑` / `Ctrl + ↓`: Subir / bajar volumen
- `M`: Silenciar / reactivar sonido
- Teclas multimedia del teclado: funcionan globalmente incluso en segundo plano

## Estructura del proyecto

- `src/main.rs`: punto de entrada y ventana nativa (`eframe`).
- `src/audio.rs`: motor de audio sobre `rodio` / `symphonia`.
- `src/library.rs`: escáner recursivo de carpetas, metadatos (`lofty`) y carátulas (`image`).
- `src/media_controls.rs`: integración Windows SMTC (`souvlaki`).
- `src/queue.rs`: cola de reproducción, shuffle y modos de repetición.
- `src/storage.rs`: persistencia atómica en JSON.
- `src/ui/`: interfaz nativa en `egui` (`theme`, `appearance`, `covers`, `icons`, `sidebar`, `track_list`, `queue_view`, `player_bar`).
- `installer/`: Setup Wizard y desinstalador gráfico nativo en Rust.
- `scripts/build-setup.ps1`: script de compilación y empaquetado de `Pulso-Setup.exe`.

## Roadmap

### Lanzado
- [x] **v0.1.0 — Base de escritorio:** motor de audio local en Rust (`MP3`/`FLAC`/`WAV`/`OGG`/`M4A`), biblioteca recursiva con carátulas, playlists, cola de reproducción, Windows SMTC e instalador nativo (`Pulso-Setup.exe`).
- [x] **v0.2.0 — Personalización y UX:** sistema de temas (7 presets WCAG, creador simple/avanzado e importar/exportar `.json`), vistas *Lista* / *Compacta* / *Cuadrícula*, collage 2×2 en playlists y reordenamiento con Drag & Drop.

### Port a Android (Próximo hito)
- [ ] **Núcleo compartido `pulso-core` en Rust:** biblioteca, lectura de tags (`lofty`), playlists, cola y temas `.json` compilados para Android (incluyendo 32-bit `armeabi-v7a` y 64-bit `arm64-v8a`).
- [ ] **App nativa ultraliviana (Kotlin + XML Views / `RecyclerView`):** compatible desde **Android 6.0 (`minSdk = 23`)** y diseñada para consumir pocos recursos incluso en dispositivos con ~1.4 GB de RAM (sin WebView ni sobrecarga pesada).
- [ ] **Reproducción en segundo plano:** `ForegroundService`, controles en notificación / pantalla de bloqueo (`MediaSession`) y decodificación eficiente por hardware.

### Próximas mejoras para PC
- [ ] Acento dinámico automático según la carátula de la canción en reproducción.
- [ ] Renombrar playlists y editar portada personalizada de playlist.
- [ ] Visualizador de espectro en tiempo real (FFT) opcional en la barra inferior.
- [ ] Ecualizador de bandas y letras sincronizadas (`.lrc`).
