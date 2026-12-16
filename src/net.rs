use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eframe::egui;

pub type GameListResult = Result<Vec<(u32, String)>, String>;

pub const GAME_LIST_URL: &str = "https://gib.me/sam/games.xml";
const MAX_DOWNLOAD: u64 = 16 * 1024 * 1024;

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(30))
        .user_agent(concat!("fumefeat/", env!("CARGO_PKG_VERSION")))
        .build()
}

pub fn download(url: &str) -> Result<Vec<u8>, String> {
    let resp = agent().get(url).call().map_err(|e| e.to_string())?;
    let mut buf = Vec::new();
    resp.into_reader().take(MAX_DOWNLOAD).read_to_end(&mut buf).map_err(|e| e.to_string())?;
    Ok(buf)
}

pub fn parse_game_list(xml: &str) -> Result<Vec<(u32, String)>, String> {
    let doc = roxmltree::Document::parse(xml).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for node in doc.root_element().children().filter(|n| n.has_tag_name("game")) {
        let Some(id) = node.text().and_then(|t| t.trim().parse::<u32>().ok()) else { continue };
        let ty = node.attribute("type").filter(|t| !t.is_empty()).unwrap_or("normal");
        out.push((id, ty.to_string()));
    }
    Ok(out)
}

pub fn spawn_game_list_download(ctx: egui::Context) -> Receiver<GameListResult> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let result = download(GAME_LIST_URL)
            .and_then(|b| String::from_utf8(b).map_err(|e| e.to_string()))
            .and_then(|s| parse_game_list(&s));
        let _ = tx.send(result);
        ctx.request_repaint();
    });
    rx
}

pub const SMOOTH: egui::TextureOptions = egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR };

enum ImageState {
    Pending,
    Ready(egui::TextureHandle),
    Failed,
}

pub struct ImageCache {
    jobs: Sender<String>,
    results: Receiver<(String, Option<egui::ColorImage>)>,
    images: HashMap<String, ImageState>,
    queued_order: Vec<String>,
    in_flight: HashSet<String>,
}

impl ImageCache {
    pub fn new(ctx: &egui::Context, workers: usize, max_side: u32) -> Self {
        let (job_tx, job_rx) = channel::<String>();
        let (res_tx, res_rx) = channel();
        let job_rx = Arc::new(Mutex::new(job_rx));
        for _ in 0..workers {
            let job_rx = job_rx.clone();
            let res_tx = res_tx.clone();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                loop {
                    let url = match job_rx.lock().unwrap().recv() {
                        Ok(u) => u,
                        Err(_) => return,
                    };
                    let bytes = if url.starts_with("http") { download(&url).ok() } else { std::fs::read(&url).ok() };
                    let img = bytes.and_then(|b| decode(&b, max_side));
                    if res_tx.send((url, img)).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
            });
        }
        Self {
            jobs: job_tx,
            results: res_rx,
            images: HashMap::new(),
            queued_order: Vec::new(),
            in_flight: HashSet::new(),
        }
    }

    pub fn get(&mut self, url: &str) -> Option<egui::TextureHandle> {
        match self.images.get(url) {
            Some(ImageState::Ready(t)) => Some(t.clone()),
            Some(_) => None,
            None => {
                self.images.insert(url.to_string(), ImageState::Pending);
                self.queued_order.push(url.to_string());
                None
            }
        }
    }

    pub fn update(&mut self, ctx: &egui::Context) -> usize {
        while self.in_flight.len() < 8 {
            let Some(url) = self.queued_order.pop() else { break };
            if self.jobs.send(url.clone()).is_ok() {
                self.in_flight.insert(url);
            }
        }
        while let Ok((url, img)) = self.results.try_recv() {
            self.in_flight.remove(&url);
            let state = match img {
                Some(img) => ImageState::Ready(ctx.load_texture(&url, img, SMOOTH)),
                None => ImageState::Failed,
            };
            self.images.insert(url, state);
        }
        self.queued_order.len() + self.in_flight.len()
    }

    pub fn trim(&mut self, limit: usize, shown: &HashSet<String>) {
        if self.images.len() > limit {
            self.images.retain(|url, state| shown.contains(url) || matches!(state, ImageState::Pending));
        }
    }

    pub fn drop_queued(&mut self) {
        for url in self.queued_order.drain(..) {
            self.images.remove(&url);
        }
    }
}

fn trim_transparent(img: image::DynamicImage) -> image::DynamicImage {
    if !img.color().has_alpha() {
        return img;
    }
    let rgba = img.to_rgba8();
    let (mut left, mut top, mut right, mut bottom) = (u32::MAX, u32::MAX, 0, 0);
    for (x, y, _) in rgba.enumerate_pixels().filter(|(_, _, p)| p.0[3] > 16) {
        (left, top, right, bottom) = (left.min(x), top.min(y), right.max(x), bottom.max(y));
    }
    if left > right { img } else { img.crop_imm(left, top, right - left + 1, bottom - top + 1) }
}

pub fn decode(bytes: &[u8], max_side: u32) -> Option<egui::ColorImage> {
    let img = trim_transparent(image::load_from_memory(bytes).ok()?);
    let img = if img.width() > max_side || img.height() > max_side {
        img.thumbnail(max_side, max_side)
    } else {
        img
    };
    let rgba = img.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Some(egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn trims_transparent_border() {
        let mut img = image::RgbaImage::new(10, 8);
        assert_eq!(super::trim_transparent(img.clone().into()).width(), 10);
        img.put_pixel(3, 2, image::Rgba([255; 4]));
        img.put_pixel(6, 4, image::Rgba([255; 4]));
        let out = super::trim_transparent(img.into());
        assert_eq!((out.width(), out.height()), (4, 3));
    }

    #[test]
    fn game_list() {
        let xml = r#"<?xml version="1.0"?><games><game>480</game><game type="demo">10</game><game type="">7</game><game>x</game></games>"#;
        let l = super::parse_game_list(xml).unwrap();
        assert_eq!(l, vec![(480, "normal".into()), (10, "demo".into()), (7, "normal".into())]);
    }
}
