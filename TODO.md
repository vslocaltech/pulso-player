# To-Do & Roadmap — Pulso

## Port para Android (Dispositivo objetivo detectado por ADB)
- **Dispositivo objetivo:** Samsung `grandpplte` / `grandpplteub` (Galaxy Grand Prime+ / J2 Prime, prop `SM_G950F`)
  - **Android:** `6.0.1` (`minSdk = 23`)
  - **Arquitectura CPU:** `armeabi-v7a` (**solo 32 bits** — usar `armv7-linux-androideabi`)
  - **RAM total:** `~1.37 GB` (`1,440,820 kB`)
- **Arquitectura elegida para máxima fluidez en 1.4 GB RAM:**
  - `pulso-core` en Rust compilado a `armv7-linux-androideabi` (biblioteca, tags `lofty`, playlists, cola, temas `.json` + WCAG).
  - UI Android ultraliviana en **Kotlin + XML Views (`RecyclerView`)** (mitad de RAM que Compose y cero WebView; `egui/wgpu` descartado porque API 23 no tiene Vulkan).
  - Reproducción con pantalla apagada mediante `ForegroundService` + `MediaSession` + `Media3 / ExoPlayer` (o `MediaPlayer` con hardware decode).
- [x] Instalar entorno de compilación en PC (JDK de Android Studio, Android Command-Line Tools + NDK 27.3 LTS + API 35, `rustup target add armv7-linux-androideabi`, `cargo-ndk`).
- [ ] Extraer `pulso-core` en Rust y compilar `.so` para `armeabi-v7a`.
- [ ] Crear proyecto Android (`android/`) con `minSdk = 23`, `READ_EXTERNAL_STORAGE` + `READ_MEDIA_AUDIO`, `RecyclerView` y servicio de audio en segundo plano.
- [ ] Compilar `.apk` e instalar directo por `adb install` en el dispositivo conectado.

## Próximas mejoras para PC
- [x] Publicar release `v0.2.0` en GitHub con temas, vista personalizable y reordenamiento drag & drop.
- [ ] Acento dinámico automático según la carátula de la canción en reproducción.
- [ ] Visualizador de espectro en tiempo real (FFT) opcional en la barra inferior.
- [ ] Ecualizador de bandas y letras sincronizadas (`.lrc`).
- [ ] Renombrar playlists y editar portada personalizada de playlist.
