//! Pochettes : chargées en arrière-plan, gardées en mémoire seulement (règle de Spotify sur le cache).
use eframe::egui::{self, Color32, ColorImage, TextureHandle, TextureOptions};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::time::{Duration, Instant};

type Queue = Arc<(Mutex<VecDeque<String>>, Condvar)>;
enum Slot {
    Loading,
    /// Texture, dernière image où elle a servi, couleurs principales.
    Ready(TextureHandle, u64, [Color32; 3]),
    /// Nouvel essai après un moment : une coupure ne doit pas laisser un trou définitif.
    Failed(Instant),
}
pub struct Images {
    map: HashMap<String, Slot>,
    queue: Queue,
    rx: mpsc::Receiver<(String, Option<([Color32; 3], ColorImage)>)>,
    frame: u64,
}
const MAX: usize = 500;
/// Pochettes nettes du plein écran : lourdes, on ne garde que celles qui entourent le titre en cours.
const FULL: &str = "grand:";
const MAX_FULL: usize = 24;

impl Images {
    pub fn new(ctx: &egui::Context) -> Self {
        let queue: Queue = Default::default();
        let (tx, rx) = mpsc::channel();
        let http = reqwest::blocking::Client::builder().timeout(std::time::Duration::from_secs(15)).build().expect("client HTTP");
        for _ in 0..6 {
            let (q, tx, http, ctx) = (queue.clone(), tx.clone(), http.clone(), ctx.clone());
            std::thread::spawn(move || {
                loop {
                    let url = {
                        let mut g = q.0.lock().unwrap();
                        while g.is_empty() {
                            g = q.1.wait(g).unwrap();
                        }
                        // La dernière demande d'abord : c'est ce qui est à l'écran.
                        g.pop_back().unwrap()
                    };
                    #[cfg(feature = "capture")]
                    if std::env::var_os("WAVES_LENT").is_some() {
                        // Essais : le temps d'un vrai téléchargement.
                        std::thread::sleep(std::time::Duration::from_millis(400));
                    }
                    let (plain, size) = url.strip_prefix(FULL).map_or((url.as_str(), 360), |u| (u, 1000));
                    let img = if let Some(seed) = plain.strip_prefix("demo:") { Some(crate::demo::cover(seed, if size > 360 { 640 } else { 160 })) } else { fetch(&http, plain, size) };
                    let img = img.map(|i| (crate::theme::palette(&i), i));
                    if tx.send((url, img)).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
            });
        }
        Self { map: HashMap::new(), queue, rx, frame: 0 }
    }
    pub fn update(&mut self, ctx: &egui::Context) {
        self.frame += 1;
        while let Ok((url, img)) = self.rx.try_recv() {
            let slot = match img {
                Some((c, i)) => {
                    // Une pochette affichée plus petite que son image resterait crénelée.
                    let o = TextureOptions { mipmap_mode: url.starts_with(FULL).then_some(egui::TextureFilter::Linear), ..TextureOptions::LINEAR };
                    Slot::Ready(ctx.load_texture(&url, i, o), self.frame, c)
                },
                None => Slot::Failed(Instant::now()),
            };
            self.map.insert(url, slot);
        }
        if self.map.len() > MAX {
            self.forget(MAX / 4, |_| true);
        }
        let full = self.map.keys().filter(|k| k.starts_with(FULL)).count();
        if full > MAX_FULL {
            self.forget(full - MAX_FULL, |k| k.starts_with(FULL));
        }
    }
    /// Oublie les `n` pochettes les plus anciennes parmi celles choisies.
    fn forget(&mut self, n: usize, which: impl Fn(&str) -> bool) {
        let mut ages: Vec<_> = self.map.iter().filter_map(|(k, s)| if let Slot::Ready(_, f, _) = s { Some((*f, k.clone())) } else { None }).filter(|(_, k)| which(k)).collect();
        ages.sort();
        for (_, k) in ages.into_iter().take(n) {
            self.map.remove(&k);
        }
    }
    /// Version nette, demandée seulement par le plein écran.
    pub fn full(&mut self, url: &str) -> Option<egui::TextureId> {
        self.get(&format!("{FULL}{url}"))
    }
    /// Couleurs principales d'une pochette déjà chargée, la dominante d'abord.
    pub fn tints(&self, url: &str) -> Option<[Color32; 3]> {
        if let Some(Slot::Ready(_, _, c)) = self.map.get(url) { Some(*c) } else { None }
    }
    /// La dominante seule.
    pub fn tint(&self, url: &str) -> Option<Color32> {
        self.tints(url).map(|t| t[0])
    }
    pub fn get(&mut self, url: &str) -> Option<egui::TextureId> {
        match self.map.get_mut(url) {
            Some(Slot::Ready(t, used, _)) => {
                *used = self.frame;
                return Some(t.id());
            }
            Some(Slot::Failed(at)) if at.elapsed() < Duration::from_secs(5) => {}
            Some(Slot::Loading) => {}
            _ => {
                self.map.insert(url.into(), Slot::Loading);
                self.queue.0.lock().unwrap().push_back(url.into());
                self.queue.1.notify_one();
            }
        }
        None
    }
}

fn fetch(http: &reqwest::blocking::Client, url: &str, max: u32) -> Option<ColorImage> {
    if !url.starts_with("https://") {
        return None;
    }
    let r = http.get(url).send().ok()?.error_for_status().ok()?;
    if r.content_length().is_some_and(|n| n > 12_000_000) {
        return None;
    }
    decode(&r.bytes().ok()?, max)
}
pub fn decode(bytes: &[u8], max: u32) -> Option<ColorImage> {
    let mut img = image::load_from_memory(bytes).ok()?;
    if img.width().max(img.height()) > max {
        img = img.resize(max, max, image::imageops::FilterType::Triangle);
    }
    let rgba = img.to_rgba8();
    Some(ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], &rgba))
}
