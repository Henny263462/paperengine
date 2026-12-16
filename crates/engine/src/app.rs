//! winit event-loop integration.

use std::time::{Duration, Instant};

use paperengine_core::status::EngineStatus;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::window::WindowId;

use crate::{Content, Engine, desktop, tray};

impl ApplicationHandler for Engine {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.started {
            return;
        }
        self.started = true;
        match tray::Tray::new(self.config.paused) {
            Ok(t) => self.tray = Some(t),
            Err(e) => log::error!("tray: {e}"),
        }
        self.reconcile(el);
        self.apply_policy();
    }

    fn window_event(&mut self, _el: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(idx) = self.slots.iter().position(|s| s.window.id() == id) else { return };
        match event {
            WindowEvent::Resized(size) => {
                let gpu = self.gpu.as_ref();
                let slot = &mut self.slots[idx];
                match &mut slot.content {
                    Content::Native(v) => {
                        if let Some(g) = gpu {
                            v.resize(g, size.width, size.height);
                            if !v.animated {
                                v.render(g, None);
                            }
                        }
                    }
                    Content::Web(w) => w.resize(size.width, size.height),
                    Content::Empty => {}
                }
            }
            WindowEvent::RedrawRequested => {
                let gpu = self.gpu.as_ref();
                if let (Content::Native(v), Some(g)) = (&mut self.slots[idx].content, gpu) {
                    if !v.animated {
                        v.render(g, None);
                    }
                }
            }
            WindowEvent::CloseRequested => {}
            _ => {}
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        while let Ok(job) = self.jobs_rx.try_recv() {
            self.apply_job(job);
        }
        self.handle_tray(el);
        let now = Instant::now();
        if now >= self.next_poll {
            self.next_poll = now + Duration::from_millis(500);
            self.poll_files(el);
        }
        if now >= self.next_audio_probe {
            self.next_audio_probe = now + Duration::from_secs(2);
            for s in &mut self.slots {
                if let Content::Web(w) = &mut s.content {
                    w.poll_wants_audio(s.web_audio.clone());
                }
            }
        }
        if now >= self.next_audio {
            self.next_audio = now + Duration::from_millis(33);
            self.audio_tick();
        }
        if now >= self.next_status {
            self.next_status = now + Duration::from_secs(1);
            self.write_status();
        }
        let mut wake = self.next_poll.min(self.next_status).min(self.next_audio_probe);
        if self.audio.is_some() {
            wake = wake.min(self.next_audio);
        }
        if let Some(f) = self.render_due() {
            wake = wake.min(f);
        }
        el.set_control_flow(ControlFlow::WaitUntil(wake));
    }

    fn exiting(&mut self, _el: &ActiveEventLoop) {
        self.slots.clear();
        self.audio = None;
        let st = EngineStatus { pid: std::process::id(), heartbeat: 0, ..Default::default() };
        let _ = st.write();
        desktop::refresh_wallpaper();
        log::info!("engine stopped");
    }
}
