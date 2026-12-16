//! Lets worker threads wake the UI once the window exists.

use std::sync::{Arc, OnceLock};

use rust_glass::Waker;

#[derive(Clone, Default)]
pub struct Wake(Arc<OnceLock<Waker>>);

impl Wake {
    pub fn set(&self, w: Waker) {
        let _ = self.0.set(w);
    }
    pub fn wake(&self) {
        if let Some(w) = self.0.get() {
            w.wake();
        }
    }
}
