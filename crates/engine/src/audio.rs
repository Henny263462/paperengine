//! System audio capture (WASAPI loopback via cpal) and spectrum analysis for
//! audio-reactive wallpapers.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

const FFT_SIZE: usize = 1024;
pub const BANDS: usize = 64;

pub struct AudioCapture {
    _stream: cpal::Stream,
    buffer: Arc<Mutex<(VecDeque<f32>, VecDeque<f32>)>>,
    sample_rate: f32,
    smooth_l: [f32; BANDS],
    smooth_r: [f32; BANDS],
    peak: f32,
}

impl AudioCapture {
    /// Start loopback capture of the default output device.
    pub fn start() -> anyhow::Result<AudioCapture> {
        let host = cpal::default_host();
        let device = host.default_output_device().ok_or_else(|| anyhow::anyhow!("kein Ausgabegerät"))?;
        let supported = device.default_output_config()?;
        let channels = supported.channels() as usize;
        let sample_rate = supported.sample_rate() as f32;
        let config: cpal::StreamConfig = supported.config();
        let buffer = Arc::new(Mutex::new((VecDeque::with_capacity(FFT_SIZE * 2), VecDeque::with_capacity(FFT_SIZE * 2))));
        let buf = buffer.clone();
        let push = move |data: &[f32]| {
            if let Ok(mut b) = buf.lock() {
                for frame in data.chunks(channels.max(1)) {
                    let l = frame[0];
                    let r = if channels > 1 { frame[1] } else { l };
                    b.0.push_back(l);
                    b.1.push_back(r);
                }
                while b.0.len() > FFT_SIZE {
                    b.0.pop_front();
                    b.1.pop_front();
                }
            }
        };
        let err = |e| log::warn!("audio stream: {e}");
        let stream = match supported.sample_format() {
            cpal::SampleFormat::F32 => device.build_input_stream(&config, move |d: &[f32], _: &_| push(d), err, None)?,
            cpal::SampleFormat::I16 => {
                let push = push;
                device.build_input_stream(
                    &config,
                    move |d: &[i16], _: &_| {
                        let f: Vec<f32> = d.iter().map(|s| *s as f32 / 32768.0).collect();
                        push(&f)
                    },
                    err,
                    None,
                )?
            }
            other => anyhow::bail!("Audioformat {other:?} nicht unterstützt"),
        };
        stream.play()?;
        log::info!("audio loopback started ({sample_rate} Hz, {channels} ch)");
        Ok(AudioCapture { _stream: stream, buffer, sample_rate, smooth_l: [0.0; BANDS], smooth_r: [0.0; BANDS], peak: 0.05 })
    }

    /// Returns (128 values: 64 left + 64 right, overall level), all 0..1.
    pub fn analyze(&mut self) -> ([f32; BANDS * 2], f32) {
        let (l, r) = {
            let Ok(b) = self.buffer.lock() else { return ([0.0; BANDS * 2], 0.0) };
            (b.0.iter().copied().collect::<Vec<f32>>(), b.1.iter().copied().collect::<Vec<f32>>())
        };
        let bl = bands(&l, self.sample_rate);
        let br = bands(&r, self.sample_rate);
        let frame_peak = bl.iter().chain(br.iter()).fold(0.0f32, |a, b| a.max(*b));
        // Automatic gain: slowly decaying peak.
        self.peak = (self.peak * 0.995).max(frame_peak).max(0.02);
        let mut out = [0.0f32; BANDS * 2];
        let mut level = 0.0;
        for i in 0..BANDS {
            let tl = (bl[i] / self.peak).min(1.0);
            let tr = (br[i] / self.peak).min(1.0);
            // Fast attack, slow release.
            self.smooth_l[i] = if tl > self.smooth_l[i] { tl } else { self.smooth_l[i] * 0.85 + tl * 0.15 };
            self.smooth_r[i] = if tr > self.smooth_r[i] { tr } else { self.smooth_r[i] * 0.85 + tr * 0.15 };
            out[i] = self.smooth_l[i];
            out[BANDS + i] = self.smooth_r[i];
            level += (self.smooth_l[i] + self.smooth_r[i]) * 0.5;
        }
        (out, (level / BANDS as f32 * 1.6).min(1.0))
    }
}

/// Radix-2 FFT magnitudes grouped into 64 log-spaced bands.
fn bands(samples: &[f32], sample_rate: f32) -> [f32; BANDS] {
    let mut re = [0.0f32; FFT_SIZE];
    let mut im = [0.0f32; FFT_SIZE];
    let n = samples.len().min(FFT_SIZE);
    let off = FFT_SIZE - n;
    for i in 0..n {
        let w = 0.5 - 0.5 * (2.0 * std::f32::consts::PI * (off + i) as f32 / (FFT_SIZE - 1) as f32).cos();
        re[off + i] = samples[i] * w;
    }
    fft(&mut re, &mut im);
    let mut out = [0.0f32; BANDS];
    let bin_hz = sample_rate / FFT_SIZE as f32;
    let (f_lo, f_hi) = (30.0f32, 16000.0f32);
    for (b, o) in out.iter_mut().enumerate() {
        let a = f_lo * (f_hi / f_lo).powf(b as f32 / BANDS as f32);
        let z = f_lo * (f_hi / f_lo).powf((b + 1) as f32 / BANDS as f32);
        let i0 = ((a / bin_hz) as usize).clamp(1, FFT_SIZE / 2 - 1);
        let i1 = ((z / bin_hz) as usize).clamp(i0 + 1, FFT_SIZE / 2);
        let mut m = 0.0f32;
        for i in i0..i1 {
            m = m.max((re[i] * re[i] + im[i] * im[i]).sqrt());
        }
        // Tilt so highs are visible.
        *o = m * (1.0 + b as f32 / 16.0) / (FFT_SIZE as f32 / 8.0);
    }
    out
}

fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -2.0 * std::f32::consts::PI / len as f32;
        let (wr, wi) = (ang.cos(), ang.sin());
        for start in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0f32, 0.0f32);
            for k in 0..len / 2 {
                let (a, b) = (start + k, start + k + len / 2);
                let tr = re[b] * cr - im[b] * ci;
                let ti = re[b] * ci + im[b] * cr;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
                let ncr = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = ncr;
            }
        }
        len <<= 1;
    }
}
