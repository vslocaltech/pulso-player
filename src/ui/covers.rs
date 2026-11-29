use crate::library;
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};

/// Cargador y caché asíncrono de carátulas en segundo plano.
/// Evita cualquier congelamiento de la UI al mostrar portadas en filas, cuadrículas y collages.
pub struct CoverManager {
    textures: HashMap<PathBuf, Option<TextureHandle>>,
    insertion_order: VecDeque<PathBuf>,
    in_flight: HashSet<PathBuf>,
    req_tx: Sender<PathBuf>,
    res_rx: Receiver<(PathBuf, Option<ColorImage>)>,
    max_entries: usize,
}

impl CoverManager {
    pub fn new(ctx: egui::Context) -> Self {
        let (req_tx, req_rx) = mpsc::channel::<PathBuf>();
        let (res_tx, res_rx) = mpsc::channel::<(PathBuf, Option<ColorImage>)>();

        std::thread::spawn(move || {
            while let Ok(path) = req_rx.recv() {
                let img = library::load_cover_image(&path, 220);
                if res_tx.send((path, img)).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });

        Self {
            textures: HashMap::new(),
            insertion_order: VecDeque::new(),
            in_flight: HashSet::new(),
            req_tx,
            res_rx,
            max_entries: 256,
        }
    }

    /// Incorpora a GPU todas las carátulas ya decodificadas por el hilo secundario.
    pub fn poll(&mut self, ctx: &egui::Context) {
        // Limitamos a 12 subidas de textura por frame para mantener 60+ FPS constantes.
        for _ in 0..12 {
            let Ok((path, maybe_img)) = self.res_rx.try_recv() else {
                break;
            };
            self.in_flight.remove(&path);

            let tex = maybe_img.map(|img| {
                ctx.load_texture(
                    format!("cover_{}", path.display()),
                    img,
                    TextureOptions::LINEAR,
                )
            });

            if !self.textures.contains_key(&path) {
                while self.insertion_order.len() >= self.max_entries {
                    if let Some(oldest) = self.insertion_order.pop_front() {
                        self.textures.remove(&oldest);
                    }
                }
                self.insertion_order.push_back(path.clone());
            }
            self.textures.insert(path, tex);
        }
    }

    /// Devuelve la textura si ya está en caché, o solicita su decodificación en segundo plano sin bloquear.
    pub fn get_or_request(&mut self, path: &Path) -> Option<TextureHandle> {
        if let Some(cached) = self.textures.get(path) {
            return cached.clone();
        }
        if !self.in_flight.contains(path) {
            let owned = path.to_path_buf();
            self.in_flight.insert(owned.clone());
            let _ = self.req_tx.send(owned);
        }
        None
    }

    /// Devuelve la textura si ya está cargada (sin disparar nuevas cargas).
    pub fn get_cached(&self, path: &Path) -> Option<&TextureHandle> {
        self.textures.get(path).and_then(Option::as_ref)
    }

    /// Indica si todavía hay portadas pendientes de decodificarse.
    pub fn has_pending(&self) -> bool {
        !self.in_flight.is_empty()
    }
}
