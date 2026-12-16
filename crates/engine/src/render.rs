//! Audio capture and the native render loop.

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use crate::gpu::Globals;
use crate::{Content, Engine, Slot, audio, policy};

impl Engine {
    pub(crate) fn audio_tick(&mut self) {
        let any_consumer = self.slots.iter().any(|s| {
            s.pause_reason.is_none()
                && match &s.content {
                    Content::Native(v) => v.animated,
                    Content::Web(_) => s.web_audio.load(Ordering::Relaxed),
                    Content::Empty => false,
                }
        });
        let wanted = self.config.performance.audio_reactive && any_consumer;
        if !wanted {
            if self.audio.take().is_some() {
                log::info!("audio capture stopped");
            }
            self.spectrum = [0.0; audio::BANDS * 2];
            self.level = 0.0;
            return;
        }
        if self.audio.is_none() && self.audio_failed_at.is_none_or(|t| t.elapsed() > Duration::from_secs(30)) {
            match audio::AudioCapture::start() {
                Ok(a) => self.audio = Some(a),
                Err(e) => {
                    log::warn!("audio capture unavailable: {e}");
                    self.audio_failed_at = Some(Instant::now());
                }
            }
        }
        if let Some(a) = &mut self.audio {
            let (s, l) = a.analyze();
            self.spectrum = s;
            self.level = l;
        }
        for slot in &self.slots {
            if let Content::Web(w) = &slot.content {
                if slot.pause_reason.is_none() && slot.web_audio.load(Ordering::Relaxed) {
                    w.push_audio(&self.spectrum);
                }
            }
        }
    }

    pub(crate) fn globals_for(&self, slot: &Slot, w: u32, h: u32) -> Globals {
        let mut g = Globals::zeroed_with(w, h);
        g.time = slot.time;
        g.audio_level = self.level;
        g.mouse = policy::cursor_in(slot.rect.0, slot.rect.1, slot.rect.2, slot.rect.3);
        for i in 0..audio::BANDS {
            g.audio[i / 4][i % 4] = (self.spectrum[i] + self.spectrum[audio::BANDS + i]) * 0.5;
        }
        g
    }

    pub(crate) fn render_due(&mut self) -> Option<Instant> {
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_secs_f32().min(0.25);
        self.last_tick = now;
        let frame = Duration::from_secs_f64(1.0 / self.config.performance.fps_limit.clamp(1, 480) as f64);
        let mut next: Option<Instant> = None;
        let Some(gpu) = self.gpu.as_ref() else { return None };
        for i in 0..self.slots.len() {
            let animated = matches!(&self.slots[i].content, Content::Native(v) if v.animated);
            if !animated || self.slots[i].pause_reason.is_some() {
                continue;
            }
            {
                let s = &mut self.slots[i];
                s.time += dt * s.speed;
            }
            if now >= self.slots[i].next_frame {
                let size = self.slots[i].window.inner_size();
                let g = self.globals_for(&self.slots[i], size.width, size.height);
                let s = &mut self.slots[i];
                if let Content::Native(v) = &mut s.content {
                    v.resize(gpu, size.width, size.height);
                    v.render(gpu, Some(&g));
                }
                s.frames += 1;
                s.next_frame += frame;
                if s.next_frame < now {
                    s.next_frame = now + frame;
                }
            }
            let nf = self.slots[i].next_frame;
            next = Some(next.map_or(nf, |n: Instant| n.min(nf)));
        }
        next
    }
}

impl Globals {
    pub(crate) fn zeroed_with(w: u32, h: u32) -> Globals {
        let mut g: Globals = bytemuck::Zeroable::zeroed();
        g.resolution = [w as f32, h as f32];
        g.mouse = [0.5, 0.5];
        g
    }
}
