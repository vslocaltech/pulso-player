use crate::models::RepeatMode;
use rand::seq::SliceRandom;
use std::path::PathBuf;

/// Administra la cola de reproducción activa, orden aleatorio (shuffle) y repetición.
#[derive(Debug, Default)]
pub struct PlaybackQueue {
    /// Lista original de rutas en la cola.
    items: Vec<PathBuf>,
    /// Índices dentro de `items` en el orden en el que se reproducirán.
    play_order: Vec<usize>,
    /// Posición actual dentro de `play_order`.
    cursor: Option<usize>,
    shuffle: bool,
    repeat_mode: RepeatMode,
}

impl PlaybackQueue {
    pub fn new(shuffle: bool, repeat_mode: RepeatMode) -> Self {
        Self {
            items: Vec::new(),
            play_order: Vec::new(),
            cursor: None,
            shuffle,
            repeat_mode,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn shuffle_enabled(&self) -> bool {
        self.shuffle
    }

    pub fn repeat_mode(&self) -> RepeatMode {
        self.repeat_mode
    }

    /// Reemplaza la cola con una lista de canciones y posiciona el cursor en `start_index`.
    pub fn set_from_list(&mut self, tracks: Vec<PathBuf>, start_index: usize) -> Option<PathBuf> {
        self.items = tracks;
        if self.items.is_empty() {
            self.play_order.clear();
            self.cursor = None;
            return None;
        }

        let safe_start = start_index.min(self.items.len() - 1);
        self.rebuild_order(Some(safe_start));
        self.current().cloned()
    }

    /// Reemplaza la cola en modo aleatorio real (sin fijar la primera canción).
    pub fn set_from_list_shuffled(&mut self, tracks: Vec<PathBuf>) -> Option<PathBuf> {
        self.items = tracks;
        self.shuffle = true;
        if self.items.is_empty() {
            self.play_order.clear();
            self.cursor = None;
            return None;
        }

        self.rebuild_order(None);
        self.current().cloned()
    }

    /// Agrega una canción al final de la cola actual.
    pub fn push_back(&mut self, path: PathBuf) {
        let new_idx = self.items.len();
        self.items.push(path);
        self.play_order.push(new_idx);
        if self.cursor.is_none() {
            self.cursor = Some(0);
        }
    }

    /// Inserta una canción inmediatamente después de la que está sonando ahora.
    pub fn play_next(&mut self, path: PathBuf) {
        let new_idx = self.items.len();
        self.items.push(path);
        match self.cursor {
            Some(pos) => {
                let insert_at = (pos + 1).min(self.play_order.len());
                self.play_order.insert(insert_at, new_idx);
            }
            None => {
                self.play_order.push(new_idx);
                self.cursor = Some(0);
            }
        }
    }

    /// Salta a una posición concreta del orden visible de la cola.
    pub fn jump_to_order_pos(&mut self, order_pos: usize) -> Option<PathBuf> {
        if order_pos < self.play_order.len() {
            self.cursor = Some(order_pos);
            self.current().cloned()
        } else {
            None
        }
    }

    /// Elimina un elemento según su posición en el orden de reproducción.
    /// Devuelve `true` si se eliminó la canción que estaba sonando.
    pub fn remove_at_order_pos(&mut self, order_pos: usize) -> bool {
        if order_pos >= self.play_order.len() {
            return false;
        }
        let item_idx = self.play_order.remove(order_pos);
        self.items.remove(item_idx);

        // Ajusta los índices restantes mayores al eliminado.
        for idx in &mut self.play_order {
            if *idx > item_idx {
                *idx -= 1;
            }
        }

        let removed_current = self.cursor == Some(order_pos);
        if self.play_order.is_empty() {
            self.cursor = None;
        } else if let Some(cur) = self.cursor {
            if order_pos < cur {
                self.cursor = Some(cur - 1);
            } else if removed_current {
                self.cursor = Some(order_pos.min(self.play_order.len() - 1));
            }
        }
        removed_current
    }

    /// Reordena un elemento dentro de la cola visible.
    pub fn move_item(&mut self, from: usize, to: usize) {
        if from >= self.play_order.len() || to >= self.play_order.len() || from == to {
            return;
        }
        let elem = self.play_order.remove(from);
        self.play_order.insert(to, elem);

        if let Some(cur) = self.cursor {
            self.cursor = Some(if cur == from {
                to
            } else if from < cur && cur <= to {
                cur - 1
            } else if to <= cur && cur < from {
                cur + 1
            } else {
                cur
            });
        }
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.play_order.clear();
        self.cursor = None;
    }

    pub fn current(&self) -> Option<&PathBuf> {
        let order_pos = self.cursor?;
        let item_idx = *self.play_order.get(order_pos)?;
        self.items.get(item_idx)
    }

    /// Avanza a la siguiente canción.
    /// Si `auto_advance` es `true` (terminó la canción sola), respeta `RepeatMode::One`.
    pub fn next(&mut self, auto_advance: bool) -> Option<PathBuf> {
        if self.play_order.is_empty() {
            return None;
        }

        if auto_advance && self.repeat_mode == RepeatMode::One {
            return self.current().cloned();
        }

        let next_pos = match self.cursor {
            Some(pos) if pos + 1 < self.play_order.len() => Some(pos + 1),
            Some(_) if self.repeat_mode == RepeatMode::All => Some(0),
            None => Some(0),
            _ => None,
        };

        if let Some(pos) = next_pos {
            self.cursor = Some(pos);
            self.current().cloned()
        } else {
            None
        }
    }

    /// Retrocede a la canción anterior en la cola.
    pub fn previous(&mut self) -> Option<PathBuf> {
        if self.play_order.is_empty() {
            return None;
        }

        let prev_pos = match self.cursor {
            Some(pos) if pos > 0 => Some(pos - 1),
            Some(_) if self.repeat_mode == RepeatMode::All => Some(self.play_order.len() - 1),
            Some(0) => Some(0),
            None => Some(0),
            _ => None,
        };

        if let Some(pos) = prev_pos {
            self.cursor = Some(pos);
            self.current().cloned()
        } else {
            None
        }
    }

    /// Activa o desactiva el modo aleatorio manteniendo la canción actual sonando.
    pub fn toggle_shuffle(&mut self) -> bool {
        self.shuffle = !self.shuffle;
        let current_item_idx = self
            .cursor
            .and_then(|pos| self.play_order.get(pos).copied());
        self.rebuild_order(current_item_idx);
        self.shuffle
    }

    pub fn cycle_repeat(&mut self) -> RepeatMode {
        self.repeat_mode = self.repeat_mode.next();
        self.repeat_mode
    }

    /// Devuelve los elementos de la cola en su orden de reproducción actual:
    /// `(posicion_en_cola, ruta, es_actual)`.
    pub fn ordered_entries(&self) -> Vec<(usize, &PathBuf, bool)> {
        self.play_order
            .iter()
            .enumerate()
            .filter_map(|(order_pos, &item_idx)| {
                let path = self.items.get(item_idx)?;
                Some((order_pos, path, self.cursor == Some(order_pos)))
            })
            .collect()
    }

    fn rebuild_order(&mut self, pinned_item_idx: Option<usize>) {
        if self.items.is_empty() {
            self.play_order.clear();
            self.cursor = None;
            return;
        }

        if self.shuffle {
            let mut rest: Vec<usize> = (0..self.items.len())
                .filter(|&i| Some(i) != pinned_item_idx)
                .collect();
            let mut rng = rand::rng();
            rest.shuffle(&mut rng);

            self.play_order.clear();
            if let Some(pinned) = pinned_item_idx {
                self.play_order.push(pinned);
                self.play_order.extend(rest);
                self.cursor = Some(0);
            } else {
                self.play_order = rest;
                self.cursor = Some(0);
            }
        } else {
            self.play_order = (0..self.items.len()).collect();
            self.cursor = pinned_item_idx.or(Some(0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_tracks(n: usize) -> Vec<PathBuf> {
        (0..n).map(|i| PathBuf::from(format!("track_{i}.mp3"))).collect()
    }

    #[test]
    fn sequential_next_and_repeat_modes() {
        let mut q = PlaybackQueue::new(false, RepeatMode::Off);
        assert_eq!(q.set_from_list(sample_tracks(2), 0), Some(PathBuf::from("track_0.mp3")));
        assert_eq!(q.next(true), Some(PathBuf::from("track_1.mp3")));
        assert_eq!(q.next(true), None);

        q.cycle_repeat(); // RepeatMode::All
        assert_eq!(q.next(true), Some(PathBuf::from("track_0.mp3")));

        q.cycle_repeat(); // RepeatMode::One
        assert_eq!(q.next(true), Some(PathBuf::from("track_0.mp3")));
        assert_eq!(q.next(false), Some(PathBuf::from("track_1.mp3")));
    }

    #[test]
    fn play_next_inserts_after_current() {
        let mut q = PlaybackQueue::new(false, RepeatMode::Off);
        q.set_from_list(sample_tracks(3), 0);
        q.play_next(PathBuf::from("urgent.mp3"));

        assert_eq!(q.next(false), Some(PathBuf::from("urgent.mp3")));
        assert_eq!(q.next(false), Some(PathBuf::from("track_1.mp3")));
    }

    #[test]
    fn shuffle_keeps_current_track_pinned() {
        let mut q = PlaybackQueue::new(false, RepeatMode::Off);
        q.set_from_list(sample_tracks(10), 4);
        assert_eq!(q.current(), Some(&PathBuf::from("track_4.mp3")));

        q.toggle_shuffle();
        assert_eq!(q.current(), Some(&PathBuf::from("track_4.mp3")));
        assert_eq!(q.len(), 10);
    }

    #[test]
    fn set_from_list_shuffled_enables_shuffle_and_keeps_all_items() {
        let mut q = PlaybackQueue::new(false, RepeatMode::Off);
        let first = q.set_from_list_shuffled(sample_tracks(8));
        assert!(first.is_some());
        assert!(q.shuffle_enabled());
        assert_eq!(q.len(), 8);
    }
}
