//! Progress of the install or uninstall job, shared between the worker
//! thread and the window.

use std::sync::{Arc, Mutex};

use rust_glass::context::Waker;

#[derive(Debug, Clone, Default)]
pub struct Status {
    /// 0 to 1.
    pub fraction: f32,
    pub text: String,
    /// Set once the job ended.
    pub done: Option<Result<(), String>>,
}

#[derive(Clone)]
pub struct Reporter {
    shared: Arc<Mutex<Status>>,
    waker: Option<Waker>,
}

impl Reporter {
    pub fn new(waker: Option<Waker>) -> Reporter {
        Reporter { shared: Arc::default(), waker }
    }

    /// For runs without a window: status lines only go to the log.
    pub fn silent() -> Reporter {
        Reporter::new(None)
    }

    fn update(&self, f: impl FnOnce(&mut Status)) {
        if let Ok(mut s) = self.shared.lock() {
            f(&mut s);
        }
        if let Some(w) = &self.waker {
            w.wake();
        }
    }

    pub fn step(&self, fraction: f32, text: &str) {
        let mut changed = false;
        self.update(|s| {
            changed = s.text != text;
            s.fraction = fraction.clamp(0.0, 1.0);
            s.text = text.to_string();
        });
        if changed {
            crate::log::info(text);
        }
    }

    /// Fraction only, for frequent updates while copying.
    pub fn fraction(&self, fraction: f32) {
        self.update(|s| s.fraction = fraction.clamp(0.0, 1.0));
    }

    pub fn finish(&self, result: Result<(), String>) {
        match &result {
            Ok(()) => crate::log::info("done"),
            Err(e) => crate::log::info(&format!("failed: {e}")),
        }
        self.update(|s| {
            if result.is_ok() {
                s.fraction = 1.0;
            }
            s.done = Some(result);
        });
    }

    pub fn snapshot(&self) -> Status {
        self.shared.lock().map(|s| s.clone()).unwrap_or_default()
    }

    /// Runs `job` on a worker thread and records its result.
    pub fn spawn(&self, job: impl FnOnce(&Reporter) -> Result<(), String> + Send + 'static) {
        let rep = self.clone();
        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job(&rep)))
                .unwrap_or_else(|_| Err("Unerwarteter Fehler.".into()));
            rep.finish(result);
        });
    }
}
