use super::*;

#[godot_api(secondary)]
impl PaintDocument {
    pub(crate) fn revision(&self) -> u64 {
        self.state.revision
    }
    #[func]
    pub fn cancel_action(&mut self) {
        if let Some(original) = self.pending.take() {
            self.state = original;
            self.sync_dimensions();
        }
    }

    #[func]
    pub fn begin_action(&mut self) {
        if self.pending.is_none() {
            self.pending = Some(self.state.clone());
        }
    }

    #[func]
    pub fn commit_action(&mut self) {
        if let Some(old) = self.pending.take() {
            self.state.sync_cels();
            self.release_orphan_clips();
            if old != self.state {
                use std::sync::atomic::{AtomicU64, Ordering};
                static NEXT: AtomicU64 = AtomicU64::new(1);
                self.state.revision = NEXT.fetch_add(1, Ordering::Relaxed);
                let resized = old.layers[0].pixels.len() != self.height
                    || old.layers[0].pixels[0].len() != self.width * 4;
                self.record_step(Some(old));
                if resized {
                    self.selection_mask = Arc::default();
                }
            }
        }
    }

    fn record_step(&mut self, state: Option<State>) {
        self.undo.push(HistoryEntry {
            state,
            mask: self.selection_mask.clone(),
        });
        if self.undo.len() > MAX_HISTORY {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub(crate) fn record_selection(&mut self, mask: Arc<Vec<u8>>) {
        if self.selection_mask != mask {
            self.commit_action();
            self.record_step(None);
            self.selection_mask = mask;
        }
    }

    fn swap_step(&mut self, entry: HistoryEntry) -> HistoryEntry {
        let mask = std::mem::replace(&mut self.selection_mask, entry.mask);
        let state = entry.state.map(|state| {
            let previous = std::mem::replace(&mut self.state, state);
            self.sync_dimensions();
            previous
        });
        HistoryEntry { state, mask }
    }

    #[func]
    pub fn undo(&mut self) -> bool {
        self.commit_action();

        if let Some(entry) = self.undo.pop() {
            let inverse = self.swap_step(entry);
            self.redo.push(inverse);

            true
        } else {
            false
        }
    }

    #[func]
    pub fn redo(&mut self) -> bool {
        self.commit_action();

        if let Some(entry) = self.redo.pop() {
            let inverse = self.swap_step(entry);
            self.undo.push(inverse);

            true
        } else {
            false
        }
    }

    pub(crate) fn take_history(&mut self) -> History {
        History {
            checkpoint: self.checkpoint.take(),
            undo: std::mem::take(&mut self.undo),
            redo: std::mem::take(&mut self.redo),
        }
    }

    pub(crate) fn resume_history(&mut self, history: History) {
        self.undo = history.undo;
        self.checkpoint = history.checkpoint;
        self.redo = history.redo;
    }
}
