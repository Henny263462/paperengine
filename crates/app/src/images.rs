//! Thumbnails: preview images decoded on worker threads, shader wallpapers
//! rendered offscreen, then uploaded to rust-glass on the UI thread.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use paperengine_core::{Wallpaper, WallpaperKind};
use rust_glass::{Context, ImageId, Vec2, vec2};

use crate::preview::{self, Code};
use crate::wake::Wake;

const MAX_SIDE: u32 = 1280;

enum Slot {
    Loading,
    Ready(ImageId, Vec2),
    Failed,
}

type Decoded = (String, Option<image::RgbaImage>);

/// Where a thumbnail comes from.
enum Src {
    File(PathBuf),
    /// Downloaded once into the cache.
    Url(String),
}

fn load(src: &Src) -> Option<image::RgbaImage> {
    match src {
        Src::File(p) => decode(p),
        Src::Url(url) => {
            let h = url.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
            let path = paperengine_core::paths::cache_dir().join("store-thumbs").join(format!("{h:016x}.img"));
            if !path.is_file() {
                if let Err(e) = crate::stores::http::get_to_file(url, &path) {
                    log::warn!("Vorschau {url}: {e:#}");
                    return None;
                }
            }
            decode(&path)
        }
    }
}

pub struct Images {
    map: HashMap<String, Slot>,
    /// Small copies of loaded images, blurred on demand for frosted glass.
    small: HashMap<String, image::RgbaImage>,
    blurred: HashMap<String, (ImageId, Vec2)>,
    file_tx: Sender<(String, Src)>,
    shader_tx: Sender<(String, Code)>,
    rx: Receiver<Decoded>,
}

fn decode(path: &PathBuf) -> Option<image::RgbaImage> {
    let img = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?.decode().ok()?;
    let img = if img.width() > MAX_SIDE || img.height() > MAX_SIDE {
        img.resize(MAX_SIDE, MAX_SIDE, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    Some(img.to_rgba8())
}

impl Images {
    pub fn new(wake: Wake) -> Images {
        let (file_tx, file_rx) = channel::<(String, Src)>();
        let (res_tx, rx) = channel::<Decoded>();
        let file_rx = Arc::new(Mutex::new(file_rx));
        for i in 0..4 {
            let (file_rx, res_tx, wake) = (file_rx.clone(), res_tx.clone(), wake.clone());
            let _ = std::thread::Builder::new().name(format!("thumbs-{i}")).spawn(move || {
                loop {
                    let job = { file_rx.lock().unwrap().recv() };
                    let Ok((key, src)) = job else { break };
                    if res_tx.send((key, load(&src))).is_err() {
                        break;
                    }
                    wake.wake();
                }
            });
        }
        let (shader_tx, shader_rx) = channel::<(String, Code)>();
        let _ = std::thread::Builder::new().name("shader-preview".into()).spawn(move || {
            let mut renderer: Option<Result<preview::Renderer, String>> = None;
            while let Ok((key, code)) = shader_rx.recv() {
                let cache = preview::cache_path(&code);
                let mut out = decode(&cache);
                if out.is_none() {
                    let r = renderer.get_or_insert_with(|| preview::Renderer::new().map_err(|e| format!("{e:#}")));
                    match r {
                        Ok(r) => match r.render(&code) {
                            Ok(rgba) => {
                                let img = image::RgbaImage::from_raw(preview::W, preview::H, rgba);
                                if let Some(img) = &img {
                                    let _ = std::fs::create_dir_all(cache.parent().unwrap());
                                    let _ = img.save(&cache);
                                }
                                out = img;
                            }
                            Err(e) => log::warn!("Shader-Vorschau {key}: {e:#}"),
                        },
                        Err(e) => log::warn!("Shader-Vorschau nicht verfügbar: {e}"),
                    }
                }
                if res_tx.send((key, out)).is_err() {
                    break;
                }
                wake.wake();
            }
        });
        Images { map: HashMap::new(), small: HashMap::new(), blurred: HashMap::new(), file_tx, shader_tx, rx }
    }

    /// Uploads finished images. Call once per frame.
    pub fn pump(&mut self, ctx: &mut Context) {
        while let Ok((key, img)) = self.rx.try_recv() {
            let slot = match img {
                Some(img) => {
                    let (w, h) = img.dimensions();
                    let sw = 192u32;
                    let sh = ((h as f32 / w as f32) * sw as f32).round().max(1.0) as u32;
                    self.small.insert(key.clone(), image::imageops::resize(&img, sw, sh, image::imageops::FilterType::Triangle));
                    let id = ctx.add_image(w, h, img.into_raw());
                    Slot::Ready(id, vec2(w as f32, h as f32))
                }
                None => Slot::Failed,
            };
            self.map.insert(key, slot);
        }
    }

    /// Thumbnail of a wallpaper, requested on first use.
    pub fn thumb(&mut self, w: &Wallpaper) -> Option<(ImageId, Vec2)> {
        match self.map.get(&w.id) {
            Some(Slot::Ready(id, size)) => return Some((*id, *size)),
            Some(_) => return None,
            None => {}
        }
        self.map.insert(w.id.clone(), Slot::Loading);
        let file = w
            .preview
            .clone()
            .filter(|p| p.is_file())
            .or_else(|| matches!(w.kind, WallpaperKind::Image | WallpaperKind::Gif).then(|| w.entry_path()));
        if let Some(path) = file {
            let _ = self.file_tx.send((w.id.clone(), Src::File(path)));
        } else if let Some(code) = preview::shader_code(w) {
            let _ = self.shader_tx.send((w.id.clone(), code));
        } else {
            self.map.insert(w.id.clone(), Slot::Failed);
        }
        None
    }

    /// A picture from the web, keyed by `key`, requested on first use.
    pub fn remote(&mut self, key: &str, url: &str) -> Option<(ImageId, Vec2)> {
        match self.map.get(key) {
            Some(Slot::Ready(id, size)) => return Some((*id, *size)),
            Some(_) => return None,
            None => {}
        }
        if url.is_empty() {
            self.map.insert(key.to_string(), Slot::Failed);
        } else {
            self.map.insert(key.to_string(), Slot::Loading);
            let _ = self.file_tx.send((key.to_string(), Src::Url(url.to_string())));
        }
        None
    }

    /// A heavily blurred version of a loaded thumbnail, for frosted surfaces.
    pub fn blurred(&mut self, ctx: &mut Context, key: &str) -> Option<(ImageId, Vec2)> {
        if let Some(b) = self.blurred.get(key) {
            return Some(*b);
        }
        let small = self.small.get(key)?;
        let img = image::imageops::blur(small, 7.0);
        let (w, h) = img.dimensions();
        let id = ctx.add_image(w, h, img.into_raw());
        let out = (id, vec2(w as f32, h as f32));
        self.blurred.insert(key.to_string(), out);
        Some(out)
    }

    /// Drops a thumbnail so it is loaded again next time.
    pub fn forget(&mut self, ctx: &mut Context, key: &str) {
        if let Some(Slot::Ready(id, _)) = self.map.remove(key) {
            ctx.remove_image(id);
        }
        self.small.remove(key);
        if let Some((id, _)) = self.blurred.remove(key) {
            ctx.remove_image(id);
        }
    }

    pub fn loading(&self) -> bool {
        self.map.values().any(|s| matches!(s, Slot::Loading))
    }
}
