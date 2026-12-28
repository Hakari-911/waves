//! Thèmes : couleurs, police et formes. Un thème est un simple fichier JSON à partager.
use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Shadow, Stroke};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::path::{Path, PathBuf};

pub const DEFAULT: &str = "Nuit violette";
pub const GLASS: &str = "Verre liquide";

/// Décor vivant derrière les panneaux, propre aux thèmes à débloquer.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Decor {
    #[default]
    None,
    Forge,
    Mercury,
    Kintsugi,
    Aurora,
    Prism,
    Deep,
    Swell,
    Glow,
    Fireflies,
    Cranes,
    Stars,
    Retro,
    Blossom,
    Storm,
    Galaxy,
    Hole,
    Dragon,
    /// Celui que l'utilisateur compose.
    Mixed,
    /// Sa vidéo, son GIF ou son image.
    File,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Hex(pub Color32);
impl Hex {
    pub fn text(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.0.r(), self.0.g(), self.0.b())
    }
    pub fn parse(t: &str) -> Option<Self> {
        let t = t.trim().trim_start_matches('#');
        if let [r, g, b] = t.split(',').map(|p| p.trim().parse::<u8>().ok()).collect::<Vec<_>>()[..] {
            return Some(Self(Color32::from_rgb(r?, g?, b?)));
        }
        if !t.is_ascii() || !matches!(t.len(), 6 | 8) {
            return None;
        }
        let n = u32::from_str_radix(&t[..6], 16).ok()?;
        Some(Self(Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)))
    }
}
impl Serialize for Hex {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.text())
    }
}
impl<'de> Deserialize<'de> for Hex {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let t = String::deserialize(d)?;
        Hex::parse(&t).ok_or_else(|| serde::de::Error::custom(format!("couleur invalide : {t}")))
    }
}

macro_rules! colors {
    ($($field:ident, $group:literal, $label:literal, $hint:literal;)*) => {
        #[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
        #[serde(default)]
        pub struct Theme {
            pub name: String,
            pub dark: bool,
            $(pub $field: Hex,)*
            pub font: String,
            pub radius: f32,
            pub row_height: f32,
            pub gradient: bool,
            pub floating_player: bool,
            /// Effet de verre : 0, des surfaces pleines ; 1, des plaques translucides sur un fond coloré.
            pub glass: f32,
            pub decor: Decor,
            /// 0 coupe les animations, 1 est la vitesse normale.
            pub animation: f32,
        }
        impl Theme {
            pub const SLOTS: &'static [(&'static str, &'static str, &'static str)] = &[$(($group, $label, $hint),)*];
            pub fn slot(&mut self, i: usize) -> &mut Color32 {
                [$(&mut self.$field.0,)*].into_iter().nth(i).expect("indice de couleur")
            }
            pub fn mix(&self, to: &Theme, t: f32) -> Theme {
                let mut o = to.clone();
                $(o.$field = Hex(self.$field.0.lerp_to_gamma(to.$field.0, t));)*
                o.glass = self.glass + (to.glass - self.glass) * t;
                o
            }
        }
    };
}
colors! {
    primary, "Marque", "Principale", "Boutons, lecture, élément actif";
    secondary, "Marque", "Secondaire", "Dégradés et survol des boutons";
    tertiary, "Marque", "Tertiaire", "Petites touches et étiquettes";
    alternate, "Marque", "Alternative", "Cœur des titres likés";
    text, "Texte et fonds", "Texte", "Titres et textes principaux";
    text_dim, "Texte et fonds", "Texte discret", "Artistes, durées, aides";
    bg, "Texte et fonds", "Fond", "Arrière de la fenêtre";
    panel, "Texte et fonds", "Panneaux", "Bibliothèque et contenu";
    card, "Accents", "Cartes", "Pochettes, champs, lecteur";
    hover, "Accents", "Survol", "Ligne sous la souris";
    selected, "Accents", "Sélection", "Page ouverte";
    topbar, "Accents", "Barre du haut", "Début du dégradé";
    success, "États", "Réussite", "Action faite";
    error, "États", "Erreur", "Problème";
    warning, "États", "Attention", "À vérifier";
    info, "États", "Info", "Liens et aides";
    line, "Personnalisé", "Lignes", "Bordures et séparations";
}

const fn h(n: u32) -> Hex {
    Hex(Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8))
}
impl Default for Theme {
    fn default() -> Self {
        // Couleurs relevées sur l'image fournie par l'utilisateur.
        Self {
            name: DEFAULT.into(), dark: true,
            primary: h(0x8074ff), secondary: h(0x615aff), tertiary: h(0xfffdb9), alternate: h(0xffbebc),
            text: h(0xf2f4ff), text_dim: h(0xa0b4ca), bg: h(0x1a212a), panel: h(0x232c36),
            card: h(0x2c3744), hover: h(0x344153), selected: h(0x46526f), topbar: h(0x3b416c),
            success: h(0x01f796), error: h(0xff5877), warning: h(0xffe14d), info: h(0x5b9dff), line: h(0x434b66),
            font: "Segoe UI".into(), radius: 10.0, row_height: 54.0, gradient: true, floating_player: true, glass: 0.0, decor: Decor::None, animation: 1.0,
        }
    }
}

#[rustfmt::skip]
fn preset(name: &str, dark: bool, c: [u32; 17]) -> Theme {
    let mut t = Theme { name: name.into(), dark, ..Default::default() };
    for (i, n) in c.into_iter().enumerate() { *t.slot(i) = h(n).0; }
    t
}
#[rustfmt::skip]
pub fn presets() -> Vec<Theme> {
    vec![
        Theme::default(),
        preset("Aube claire", false, [0x5a4fe0,0x7a6bff,0x8a6d00,0xd6456b, 0x1d2233,0x5b6580,0xe9ebf5,0xf8f9fe, 0xffffff,0xe6e8f6,0xd9dcf5,0xcfd2f7, 0x0a8a57,0xc92a4a,0x9a6700,0x1f62d0,0xcdd2e6]),
        preset("Abysse", true, [0x2fd6c6,0x1f9fd0,0xd8f6a0,0xff9e8a, 0xe8f7fb,0x8fb0bf,0x07151d,0x0d202b, 0x142d3a,0x1a3a4a,0x1f4a5c,0x0f4256, 0x4ade80,0xff6b6b,0xffd166,0x60a5fa,0x23475a]),
        preset("Braise", true, [0xff7a45,0xff4d6d,0xffd9a0,0xffb3a7, 0xfff1ea,0xc7a79b,0x1a1110,0x251917, 0x322220,0x422d29,0x573831,0x5b2a24, 0x7bd88f,0xff5470,0xffcf5c,0x7fb2ff,0x553c36]),
        preset("Sous-bois", true, [0x9bd770,0x5fae6e,0xf4e3a1,0xf2a9a0, 0xf0f5ea,0xa7b79f,0x121812,0x1a231b, 0x243026,0x2f3f32,0x3b5240,0x2b4a35, 0x8ce99a,0xff7b72,0xf2cc60,0x79b8ff,0x3c4d3f]),
        preset("Bonbon", true, [0xff8ad4,0xb98aff,0xaef3ff,0xffc2e2, 0xfff0fa,0xcbaed0,0x1f1526,0x2a1d33, 0x382743,0x473356,0x5b4070,0x5c2f66, 0x7dffb2,0xff6b8b,0xffe07a,0x8ab8ff,0x574166]),
        preset("Encre", true, [0xf5f5f5,0xc9c9c9,0xffe9a8,0xff8fa3, 0xffffff,0x9c9c9c,0x000000,0x0a0a0a, 0x151515,0x202020,0x2c2c2c,0x141414, 0x66e08a,0xff5c5c,0xffd24a,0x6ea8ff,0x2e2e2e]),
        Theme { glass: 1.0, radius: 20.0, row_height: 56.0, ..preset(GLASS, true, [0x8ec5ff,0x8f6bff,0x35d6d0,0xff6fae, 0xffffff,0xc9d2e8,0x0a0f22,0x121829, 0x222a42,0x2f3957,0x3d496e,0x2a4fb8, 0x63e6a0,0xff7088,0xffd75e,0x86b8ff,0x46527a]) },
    ]
}

/// Un thème par rang, du bronze à la légende, avec son décor et ce qu'on en dit.
#[rustfmt::skip]
pub fn rewards() -> [(Theme, &'static str); 6] {
    let t = |name: &str, decor: Decor, glass: f32, radius: f32, c: [u32; 17]| Theme { decor, glass, radius, row_height: 56.0, gradient: false, ..preset(name, true, c) };
    [
        (t("Forge", Decor::Forge, 0.72, 12.0, [0xff8a3d,0xe0552a,0xffd79a,0xff6f61, 0xfff3e8,0xe6cfc0,0x140c09,0x20130e, 0x36231a,0x482f23,0x5a3a29,0x4a2210, 0x8ddc8f,0xff7a70,0xffcf5c,0x8ab6ff,0x5a3b2b]), "Des braises montent, et le marteau frappe"),
        (t("Mercure", Decor::Mercury, 0.64, 22.0, [0xc9d6ea,0x8fa3c0,0x7fe0ff,0xff9db5, 0xffffff,0xc6d0e0,0x11151c,0x1a202a, 0x29313e,0x364050,0x465166,0x2b3442, 0x7fe3b0,0xff8a94,0xffd76a,0x8cbcff,0x465063]), "Du métal liquide qui suit ta souris"),
        (t("Kintsugi", Decor::Kintsugi, 0.68, 8.0, [0xf0bc4e,0xc98a26,0xfff0c2,0xf0796a, 0xfff8e8,0xd6c7ab,0x0c0a0d,0x171419, 0x28232a,0x383138,0x4a403c,0x2c2318, 0x9bdc8a,0xff7c70,0xffd35a,0x9dbbff,0x57492f]), "Une céramique brisée, recollée à l'or"),
        (t("Aurore polaire", Decor::Aurora, 0.72, 18.0, [0x4df0b0,0x4fb6ff,0xb98cff,0xff84c4, 0xf0fbff,0xb4cfdc,0x081220,0x0e1c2c, 0x1b2e42,0x27405a,0x31516d,0x123a4c, 0x5ff0a5,0xff8092,0xffe07a,0x7cbcff,0x31506b]), "Une nuit du nord, et son reflet dans un lac"),
        (t("Prisme", Decor::Prism, 0.66, 4.0, [0xa9c4ff,0xb58cff,0x7df3e1,0xff8ad6, 0xffffff,0xc6cfec,0x0c0e20,0x161930, 0x272c4c,0x363d66,0x454e7e,0x2b2f66, 0x74eab5,0xff8299,0xffdc76,0x8fb8ff,0x4a5488]), "Un diamant dont ta souris est la lumière"),
        (t("Grand fond", Decor::Deep, 0.75, 20.0, [0x4fd8ff,0x3a8dff,0x8dffe0,0xff9ad0, 0xeefcff,0xabcfe0,0x03101e,0x08192b, 0x12304a,0x1c4361,0x265478,0x0a3c5c, 0x6ff0b8,0xff8696,0xffe08a,0x7cc0ff,0x2a567a]), "Des méduses, du plancton, et parfois une baleine"),
    ]
}
/// Le rang qui débloque ce thème, de 0 à 5.
pub fn reward(name: &str) -> Option<usize> {
    rewards().iter().position(|t| t.0.name == name)
}

fn dir() -> PathBuf {
    let d = crate::config::data_dir().join("themes");
    let _ = std::fs::create_dir_all(&d);
    d
}
pub fn folder() -> PathBuf {
    dir()
}
fn file_for(name: &str) -> PathBuf {
    let safe: String = name.chars().map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { '_' }).take(60).collect();
    dir().join(format!("{}.json", safe.trim()))
}
pub fn is_preset(name: &str) -> bool {
    presets().iter().any(|t| t.name == name) || reward(name).is_some()
}
pub fn load_all() -> Vec<Theme> {
    let mut all = presets();
    all.extend(rewards().map(|t| t.0));
    let mut own: Vec<Theme> = std::fs::read_dir(dir()).into_iter().flatten().flatten().filter_map(|e| read(&e.path()).ok()).filter(|t| !is_preset(&t.name)).collect();
    own.sort_by_key(|t| t.name.to_lowercase());
    own.dedup_by(|a, b| a.name == b.name);
    all.extend(own);
    all
}
fn read(p: &Path) -> Result<Theme, String> {
    let mut t: Theme = serde_json::from_str(&std::fs::read_to_string(p).map_err(|e| e.to_string())?).map_err(|e| format!("Thème illisible : {e}"))?;
    t.sanitize();
    Ok(t)
}
pub fn save(t: &Theme) -> Result<(), String> {
    crate::config::write_atomic(&file_for(&t.name), &serde_json::to_string_pretty(t).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}
pub fn delete(name: &str) {
    let _ = std::fs::remove_file(file_for(name));
}

/// Un fichier JSON de Waves, ou un `color.ini` de Spicetify (un thème par palette).
pub fn import(p: &Path) -> Result<Vec<Theme>, String> {
    if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("ini")) {
        let folder = p.parent().and_then(|d| d.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let list = from_spicetify(&std::fs::read_to_string(p).map_err(|e| e.to_string())?, &folder);
        return if list.is_empty() { Err("Aucune palette lisible dans ce color.ini.".into()) } else { Ok(list) };
    }
    read(p).map(|t| vec![t])
}

pub fn from_spicetify(text: &str, folder: &str) -> Vec<Theme> {
    let mut out: Vec<(String, std::collections::HashMap<String, Color32>)> = vec![];
    for line in text.trim_start_matches('\u{feff}').lines() {
        let line = line.split(';').next().unwrap_or("").trim();
        if let Some(n) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            out.push((n.trim().into(), Default::default()));
        } else if let (Some((k, v)), Some(cur)) = (line.split_once('='), out.last_mut()) {
            if let Some(c) = Hex::parse(v) {
                cur.1.insert(k.trim().to_lowercase(), c.0);
            }
        }
    }
    out.into_iter()
        .filter_map(|(scheme, m)| {
            let get = |keys: &[&str]| keys.iter().find_map(|k| m.get(*k)).copied();
            let (main, text) = (get(&["main"])?, get(&["text"])?);
            let dark = main.intensity() < 0.5;
            let base = if dark { Theme::default() } else { presets().swap_remove(1) };
            let accent = get(&["button", "button-active", "tab-active"]).unwrap_or(base.primary.0);
            let toward = |t: f32| Hex(main.lerp_to_gamma(text, t));
            let mut t = Theme {
                name: if folder.is_empty() { scheme } else { format!("{folder} - {scheme}") },
                dark,
                primary: Hex(accent),
                secondary: Hex(get(&["button-active"]).unwrap_or(accent)),
                text: Hex(text),
                text_dim: Hex(get(&["subtext"]).unwrap_or(main.lerp_to_gamma(text, 0.65))),
                bg: Hex(get(&["sidebar"]).unwrap_or(main)),
                panel: Hex(main),
                card: get(&["card", "main-elevated", "player"]).map_or(toward(0.06), Hex),
                hover: get(&["highlight", "highlight-elevated"]).map_or(toward(0.12), Hex),
                selected: toward(0.2),
                topbar: get(&["player", "main-elevated"]).map_or(toward(0.08), Hex),
                error: get(&["notification-error"]).map_or(base.error, Hex),
                info: get(&["notification"]).map_or(base.info, Hex),
                line: toward(0.18),
                ..base
            };
            t.sanitize();
            Some(t)
        })
        .collect()
}

/// Éclat perçu, de 0 à 1.
pub fn light(c: Color32) -> f32 {
    let [r, g, b, _] = c.to_srgba_unmultiplied();
    let r = egui::Rgba::from(Color32::from_rgb(r, g, b));
    0.2126 * r.r() + 0.7152 * r.g() + 0.0722 * r.b()
}
/// Contraste entre deux couleurs : 4,5 suffit pour lire un petit texte.
pub fn ratio(a: Color32, b: Color32) -> f32 {
    let (x, y) = (light(a), light(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}
/// La couleur de cette teinte qui a exactement cet éclat ; elle pâlit s'il est trop fort pour elle.
fn shade(h: f32, s: f32, y: f32) -> Color32 {
    let at = |s: f32, v: f32| { let c = egui::Rgba::from(egui::ecolor::Hsva::new(h.rem_euclid(1.0), s, v, 1.0)); 0.2126 * c.r() + 0.7152 * c.g() + 0.0722 * c.b() };
    let (mut lo, mut hi) = (0.0, s);
    if at(s, 1.0) < y {
        for _ in 0..16 {
            let m = (lo + hi) / 2.0;
            if at(m, 1.0) < y { hi = m } else { lo = m }
        }
        return egui::ecolor::Hsva::new(h.rem_euclid(1.0), lo, 1.0, 1.0).into();
    }
    egui::ecolor::Hsva::new(h.rem_euclid(1.0), s, y / at(s, 1.0), 1.0).into()
}
impl Theme {
    /// Le même thème dans une autre teinte. Chaque couleur garde son éclat, donc les textes restent aussi lisibles.
    pub fn recolor(&self, c: Color32) -> Theme {
        let to = egui::ecolor::Hsva::from(c);
        let (mut t, grey) = (self.clone(), to.s < 0.08);
        let sat = |lo: f32, hi: f32, old: Hex| if grey { 0.0 } else { egui::ecolor::Hsva::from(old.0).s.clamp(lo, hi) };
        let (lo, hi) = if self.dark { (0.45, 0.72) } else { (0.06, 0.24) };
        for x in [&mut t.bg, &mut t.panel, &mut t.card, &mut t.hover, &mut t.selected, &mut t.line, &mut t.topbar] {
            *x = Hex(shade(to.h, sat(lo, hi, *x), light(x.0)));
        }
        t.text = Hex(shade(to.h, sat(0.02, 0.10, t.text), light(t.text.0)));
        t.text_dim = Hex(shade(to.h, sat(0.10, 0.35, t.text_dim), light(t.text_dim.0)));
        let y = if self.dark { light(c).clamp(0.24, 0.62) } else { light(c).clamp(0.07, 0.15) };
        let s = if grey { 0.0 } else { to.s.max(0.55) };
        t.primary = Hex(shade(to.h, s, if grey && self.dark { 0.85 } else { y }));
        t.secondary = Hex(shade(to.h + 0.05, s, if self.dark { y * 0.6 } else { y * 1.3 }));
        if !grey {
            t.tertiary = Hex(shade(to.h + 0.42, 0.55, light(self.tertiary.0)));
            t.alternate = Hex(shade(to.h - 0.13, 0.65, light(self.alternate.0)));
        }
        t
    }
}

/// 24 tranches de teinte, pondérées par la saturation : poids, saturation, teinte et éclat cumulés.
fn hues(img: &egui::ColorImage) -> [(f32, f32, f32, f32); 24] {
    let mut bins = [(0f32, 0f32, 0f32, 0f32); 24];
    // Quelques milliers de points suffisent.
    for c in img.pixels().iter().step_by(img.pixels().len() / 6000 + 1) {
        let v = egui::ecolor::Hsva::from(c.to_opaque());
        let w = v.s * v.v.sqrt();
        let b = &mut bins[((v.h * 24.0) as usize).min(23)];
        *b = (b.0 + w, b.1 + v.s * w, b.2 + v.h * w, b.3 + v.v * w);
    }
    bins
}
/// Couleur dominante d'une pochette ; gris si elle est en noir et blanc.
pub fn main_color(img: &egui::ColorImage) -> Color32 {
    let (w, s, h, v) = hues(img).into_iter().max_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or_default();
    let few = (img.pixels().len() / 6000 + 1) as f32 * w / img.pixels().len().max(1) as f32;
    // Presque aucune couleur : la teinte trouvée ne serait que du bruit.
    if few < 0.004 { Color32::from_gray(90) } else { egui::ecolor::Hsva::new(h / w, s / w, v / w, 1.0).into() }
}
/// Trois couleurs d'une pochette, la dominante d'abord. S'il y en a moins, des nuances voisines complètent.
pub fn palette(img: &egui::ColorImage) -> [Color32; 3] {
    let main = main_color(img);
    let first = egui::ecolor::Hsva::from(main);
    let near = |h: f32, v: f32| egui::ecolor::Hsva::new((first.h + h).rem_euclid(1.0), first.s, (first.v * v).min(1.0), 1.0);
    let mut out = [main, near(0.07, 1.25).into(), near(-0.07, 0.8).into()];
    if first.s < 0.02 {
        return out;
    }
    let mut bins = hues(img);
    bins.sort_by(|a, b| b.0.total_cmp(&a.0));
    let (least, mut taken) = (bins[0].0 * 0.06, vec![first.h]);
    for (w, s, h, v) in bins.into_iter().filter(|b| b.0 > 0.0 && b.0 >= least) {
        let hue = h / w;
        // Deux teintes voisines ne feraient qu'une seule couleur à l'écran.
        if taken.len() < 3 && taken.iter().all(|t| { let d = (t - hue).abs(); d.min(1.0 - d) > 0.07 }) {
            out[taken.len()] = egui::ecolor::Hsva::new(hue, s / w, v / w, 1.0).into();
            taken.push(hue);
        }
    }
    out
}
/// Construit un thème sombre à partir des couleurs les plus présentes d'une image.
pub fn from_image(p: &Path) -> Result<Theme, String> {
    let bytes = std::fs::read(p).map_err(|e| e.to_string())?;
    let img = crate::images::decode(&bytes, 96).ok_or("Image illisible.")?;
    let bins = hues(&img);
    let best = |skip: Option<usize>| {
        (0..24).filter(|i| skip.is_none_or(|s| { let d = (*i as usize).abs_diff(s); d.min(24 - d) > 2 })).max_by(|a, b| bins[*a].0.total_cmp(&bins[*b].0)).unwrap_or(0)
    };
    let (a, name) = (best(None), p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or("image".into()));
    let b = best(Some(a));
    let hue = |i: usize| if bins[i].0 > 0.0 { bins[i].2 / bins[i].0 } else { 0.68 };
    let sat = |i: usize| if bins[i].0 > 0.0 { (bins[i].1 / bins[i].0).clamp(0.4, 0.75) } else { 0.1 };
    Ok(from_hues(&format!("D'après {name}"), hue(a), sat(a), hue(b), sat(b)))
}
pub fn random() -> Theme {
    let (a, d): (f32, f32) = (rand::random(), rand::random());
    let mut t = from_hues("Au hasard", a, 0.6, (a + 0.08 + d * 0.3).fract(), 0.55);
    t.name = format!("Au hasard {:03}", (a * 999.0) as u32);
    t
}
fn from_hues(name: &str, h1: f32, s1: f32, h2: f32, s2: f32) -> Theme {
    let c = |h: f32, s: f32, v: f32| Hex(egui::ecolor::Hsva::new(h, s, v, 1.0).into());
    let base = (s1 * 0.55).min(0.38);
    // `Hsva` est en lumière linéaire : 0.01 à 0.1 donne des gris foncés à l'écran.
    Theme {
        name: name.into(),
        primary: c(h1, s1, 0.95), secondary: c(h2, s2, 0.8), tertiary: c(h2, 0.25, 0.95), alternate: c((h1 + 0.5).fract(), 0.4, 0.95),
        text: c(h1, 0.03, 0.94), text_dim: c(h1, 0.15, 0.45),
        bg: c(h1, base, 0.012), panel: c(h1, base, 0.022), card: c(h1, base, 0.036), hover: c(h1, base, 0.055),
        selected: c(h1, base, 0.095), topbar: c(h1, (base + 0.15).min(0.6), 0.09), line: c(h1, base, 0.085),
        ..Default::default()
    }
}

pub const FONTS: &[(&str, &str, &str)] = &[
    ("Segoe UI", "segoeui.ttf", "seguisb.ttf"),
    ("Bahnschrift", "bahnschrift.ttf", "bahnschrift.ttf"),
    ("Calibri", "calibri.ttf", "calibrib.ttf"),
    ("Candara", "Candara.ttf", "Candarab.ttf"),
    ("Corbel", "corbel.ttf", "corbelb.ttf"),
    ("Georgia", "georgia.ttf", "georgiab.ttf"),
    ("Trebuchet MS", "trebuc.ttf", "trebucbd.ttf"),
    ("Verdana", "verdana.ttf", "verdanab.ttf"),
    ("Consolas", "consola.ttf", "consolab.ttf"),
];
pub fn semi() -> FontFamily {
    FontFamily::Name("semi".into())
}
pub fn fill() -> FontFamily {
    FontFamily::Name("fill".into())
}
pub fn fonts(name: &str) -> FontDefinitions {
    let win = PathBuf::from(std::env::var_os("WINDIR").unwrap_or("C:\\Windows".into())).join("Fonts");
    let mut d = FontDefinitions::default();
    let add = |d: &mut FontDefinitions, key: &str, file: &str| match std::fs::read(win.join(file)) {
        Ok(b) => {
            d.font_data.insert(key.into(), std::sync::Arc::new(FontData::from_owned(b)));
            true
        }
        Err(_) => false,
    };
    let f = FONTS.iter().find(|f| f.0 == name).unwrap_or(&FONTS[0]);
    let regular = add(&mut d, "texte", f.1);
    let bold = add(&mut d, "texte-gras", f.2);
    // Titres en japonais, chinois, coréen et symboles.
    let others: Vec<String> = [("cjc", "msyh.ttc"), ("coreen", "malgun.ttf"), ("symboles", "seguisym.ttf")].iter().filter(|(k, f)| add(&mut d, k, f)).map(|(k, _)| k.to_string()).collect();
    d.families.get_mut(&FontFamily::Proportional).unwrap().extend(others);
    if regular {
        d.families.get_mut(&FontFamily::Proportional).unwrap().insert(0, "texte".into());
    }
    egui_phosphor::add_to_fonts(&mut d, egui_phosphor::Variant::Regular);
    let prop = d.families[&FontFamily::Proportional].clone();
    let mut semi_list = prop.clone();
    if bold {
        semi_list.insert(0, "texte-gras".into());
    }
    d.families.insert(semi(), semi_list);
    egui_phosphor::add_font_bytes_as_family(&mut d, "fill", egui_phosphor::Variant::Fill.font_bytes());
    d
}

impl Theme {
    pub fn sanitize(&mut self) {
        let ok = |v: f32, lo: f32, hi: f32, def: f32| if v.is_finite() { v.clamp(lo, hi) } else { def };
        self.radius = ok(self.radius, 0.0, 22.0, 10.0);
        self.row_height = ok(self.row_height, 40.0, 72.0, 54.0);
        self.glass = ok(self.glass, 0.0, 1.0, 0.0);
        self.animation = ok(self.animation, 0.0, 3.0, 1.0);
        self.name = self.name.trim().chars().take(60).collect();
        if self.name.is_empty() {
            self.name = "Sans nom".into();
        }
    }
    pub fn rad(&self) -> CornerRadius {
        CornerRadius::same(self.radius as u8)
    }
    pub fn rad_small(&self) -> CornerRadius {
        CornerRadius::same((self.radius * 0.6) as u8)
    }
    /// Noir ou blanc, selon ce qui se lit le mieux sur `bg`.
    pub fn on(bg: Color32) -> Color32 {
        let l = |c: Color32| {
            // Une couleur de verre compte pour ce qu'elle est, pas pour sa transparence.
            let [r, g, b, _] = c.to_srgba_unmultiplied();
            let r = egui::Rgba::from(Color32::from_rgb(r, g, b));
            0.2126 * r.r() + 0.7152 * r.g() + 0.0722 * r.b()
        };
        let y = l(bg);
        if 1.05 / (y + 0.05) >= (y + 0.05) / 0.05 { Color32::WHITE } else { Color32::from_rgb(16, 18, 28) }
    }
    /// Le même thème, aux surfaces translucides, pour ce qui est posé sur le fond coloré.
    /// Menus et fenêtres de question gardent leurs couleurs pleines : ils passent au-dessus de textes.
    pub fn see_through(&self) -> Theme {
        let (mut t, g) = (self.clone(), self.glass);
        if g <= 0.0 {
            return t;
        }
        // Un décor a déjà ses propres lumières : ses plaques sont moins blanches.
        let pale = if self.decor == Decor::None { 1.0 } else { 0.25 };
        let film = |c: Hex, white: f32, alpha: f32| Hex(c.0.lerp_to_gamma(Color32::WHITE, white * pale * g).gamma_multiply(1.0 + (alpha - 1.0) * g));
        let set = if self.dark { [(0.0, 0.36), (0.8, 0.10), (0.8, 0.17), (0.8, 0.25), (0.9, 0.11)] } else { [(0.4, 0.55), (0.8, 0.55), (0.2, 0.60), (0.0, 0.75), (0.0, 0.80)] };
        for (slot, (white, alpha)) in [&mut t.panel, &mut t.card, &mut t.hover, &mut t.selected, &mut t.line].into_iter().zip(set) {
            *slot = film(*slot, white, alpha);
        }
        t
    }
    pub fn apply(&self, ctx: &egui::Context) {
        let film = self.see_through();
        ctx.set_theme(if self.dark { egui::Theme::Dark } else { egui::Theme::Light });
        ctx.all_styles_mut(|s| {
            let v = &mut s.visuals;
            v.dark_mode = self.dark;
            v.override_text_color = Some(self.text.0);
            v.panel_fill = self.bg.0;
            v.window_fill = self.card.0;
            v.window_stroke = Stroke::new(1.0, self.line.0);
            v.window_corner_radius = self.rad();
            v.menu_corner_radius = self.rad();
            let shadow = Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(if self.dark { 110 } else { 45 }) };
            (v.window_shadow, v.popup_shadow) = (shadow, shadow);
            v.extreme_bg_color = self.bg.0;
            v.text_edit_bg_color = Some(film.card.0);
            v.faint_bg_color = self.card.0;
            v.hyperlink_color = self.info.0;
            v.error_fg_color = self.error.0;
            v.warn_fg_color = self.warning.0;
            v.selection.bg_fill = self.primary.0.gamma_multiply(0.45);
            v.selection.stroke = Stroke::new(1.0, self.text.0);
            v.slider_trailing_fill = true;
            let w = &mut v.widgets;
            for (x, fill, line) in [
                (&mut w.noninteractive, film.card.0, film.line.0),
                (&mut w.inactive, film.card.0, film.line.0),
                (&mut w.hovered, film.hover.0, self.primary.0),
                (&mut w.active, film.selected.0, self.primary.0),
                (&mut w.open, film.hover.0, self.primary.0),
            ] {
                x.bg_fill = fill;
                x.weak_bg_fill = fill;
                x.bg_stroke = Stroke::new(1.0, line);
                x.fg_stroke = Stroke::new(1.0, self.text.0);
                x.corner_radius = self.rad_small();
                x.expansion = 0.0;
            }
            s.animation_time = 0.14 * self.animation;
            s.spacing.item_spacing = egui::vec2(8.0, 8.0);
            s.spacing.button_padding = egui::vec2(12.0, 7.0);
            s.spacing.interact_size.y = 30.0;
            s.spacing.scroll = egui::style::ScrollStyle::floating();
            for (style, size) in [(egui::TextStyle::Body, 14.0), (egui::TextStyle::Button, 14.0), (egui::TextStyle::Small, 12.0)] {
                s.text_styles.insert(style, egui::FontId::proportional(size));
            }
            s.text_styles.insert(egui::TextStyle::Heading, egui::FontId::new(26.0, semi()));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn aller_retour_json() {
        for t in presets() {
            let back: Theme = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
            assert_eq!(t, back);
        }
        let partial: Theme = serde_json::from_str(r##"{"name":"X","primary":"#ff0000"}"##).unwrap();
        assert_eq!((partial.primary.text().as_str(), partial.bg), ("#ff0000", Theme::default().bg));
        assert!(serde_json::from_str::<Theme>(r#"{"primary":"rouge"}"#).is_err());
        assert!(Hex::parse("éééabc").is_none());
    }
    #[test]
    fn palettes_spicetify() {
        let ini = "; note\n[Base]\ntext = FFFFFF\nsubtext=b3b3b3 ; gris\nmain = 101010\nsidebar=000000\nbutton = 30,200,90\n[Clair]\ntext=#111111\nmain=fafafa\n[Vide]\nfoo=bar\n";
        let t = from_spicetify(ini, "MonTheme");
        assert_eq!(t.len(), 2);
        assert_eq!((t[0].name.as_str(), t[0].dark, t[0].primary.text().as_str()), ("MonTheme - Base", true, "#1ec85a"));
        assert!(!t[1].dark);
    }
    /// Les textes doivent rester lisibles sur tous les fonds des thèmes fournis.
    #[test]
    fn couleur_dominante() {
        let img = |f: fn(usize) -> Color32| egui::ColorImage::new([100, 100], (0..10_000).map(f).collect());
        let c = main_color(&img(|i| if i % 4 == 0 { Color32::from_rgb(20, 60, 200) } else { Color32::from_rgb(220, 40, 30) }));
        assert!(c.r() > 150 && c.b() < 90, "le rouge domine : {c:?}");
        let g = main_color(&img(|i| Color32::from_gray((i % 256) as u8)));
        assert_eq!((g.r(), g.g()), (g.b(), g.b()), "une photo en noir et blanc reste grise");
        let two = palette(&img(|i| if i % 4 == 0 { Color32::from_rgb(20, 60, 200) } else { Color32::from_rgb(220, 40, 30) }));
        assert!(two[0].r() > 150 && two[1].b() > 150 && two[1].r() < 90, "le bleu vient ensuite : {two:?}");
        assert!(palette(&img(|_| Color32::from_rgb(200, 40, 40))).iter().all(|c| c.r() > c.b() && c.r() > 60), "une seule couleur : des nuances");
        assert!(palette(&img(|_| Color32::BLACK)).iter().all(|c| c.r() == c.g() && c.g() == c.b()), "noir : rien d'inventé");
    }
    #[test]
    fn un_theme_par_rang() {
        let r = rewards();
        assert_eq!(r.len(), crate::feats::RANKS.len());
        assert!(r.iter().all(|(t, _)| t.decor != Decor::None && t.glass > 0.0 && is_preset(&t.name) && !presets().iter().any(|p| p.name == t.name)));
        assert_eq!((reward("Forge"), reward("Grand fond"), reward(DEFAULT)), (Some(0), Some(5), None));
        // Les textes restent lisibles quand la partie la plus claire du décor passe derrière un panneau.
        let bright = [0x8a4a20, 0x92999f, 0x35303a, 0x2c7a64, 0x46508a, 0x3c86a4];
        let mut least = 99.0f32;
        for ((t, _), b) in r.iter().zip(bright) {
            let s = t.see_through();
            let over = |back: Color32, film: Color32| { let a = 1.0 - f32::from(film.a()) / 255.0; let v = |x: u8, y: u8| (f32::from(x) * a + f32::from(y)).min(255.0) as u8; Color32::from_rgb(v(back.r(), film.r()), v(back.g(), film.g()), v(back.b(), film.b())) };
            let panel = over(h(b).0, s.panel.0);
            let (card, hover) = (over(panel, s.card.0), over(panel, s.hover.0));
            let w = [ratio(t.text.0, card), ratio(t.text_dim.0, panel), ratio(t.text_dim.0, card), ratio(t.text_dim.0, hover)];
            println!("{} : {w:.1?}", t.name);
            least = least.min(w.into_iter().fold(99.0, f32::min));
        }
        assert!(least >= 4.0, "{least:.1}");
    }
    #[test]
    fn contraste_des_themes_fournis() {
        let l = |c: Color32| { let r = egui::Rgba::from(c); 0.2126 * r.r() + 0.7152 * r.g() + 0.0722 * r.b() };
        let ratio = |a: Color32, b: Color32| { let (x, y) = (l(a), l(b)); (x.max(y) + 0.05) / (x.min(y) + 0.05) };
        for t in presets().into_iter().chain(rewards().map(|t| t.0)) {
            for bg in [t.bg, t.panel, t.card, t.hover] {
                assert!(ratio(t.text.0, bg.0) >= 7.0, "{} texte sur {} : {:.1}", t.name, bg.text(), ratio(t.text.0, bg.0));
                assert!(ratio(t.text_dim.0, bg.0) >= 4.5, "{} texte discret sur {} : {:.1}", t.name, bg.text(), ratio(t.text_dim.0, bg.0));
            }
        }
    }
}
