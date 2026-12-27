//! Données inventées pour essayer l'app sans compte (`waves --demo`).
use crate::model::*;
use crate::video::{Found, Row, Source};
use eframe::egui::{Color32, ColorImage, ecolor::Hsva};

fn hash(t: &str) -> u64 {
    t.bytes().fold(0xcbf29ce484222325, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}
/// Pochette abstraite : un dégradé et des cercles, propres à chaque nom.
pub fn cover(seed: &str, n: usize) -> ColorImage {
    let soft = n as f32 / 160.0;
    let h = hash(seed);
    let f = |shift: u32| ((h >> shift) & 0xff) as f32 / 255.0;
    let (a, b) = (Hsva::new(f(0), 0.65, 0.5, 1.0), Hsva::new((f(0) + 0.12 + f(8) * 0.3).fract(), 0.7, 0.12, 1.0));
    let (ca, cb): (Color32, Color32) = (a.into(), b.into());
    let light: Color32 = Hsva::new(f(16), 0.3, 0.85, 1.0).into();
    let mut px = Vec::with_capacity(n * n);
    for y in 0..n {
        for x in 0..n {
            let (u, v) = (x as f32 / n as f32, y as f32 / n as f32);
            let mut c = ca.lerp_to_gamma(cb, (u * f(24) + v * (1.0 - f(24) * 0.5)).clamp(0.0, 1.0));
            let d = ((u - 0.2 - f(32) * 0.6).powi(2) + (v - 0.2 - f(40) * 0.6).powi(2)).sqrt();
            let r = 0.16 + f(48) * 0.2;
            c = c.lerp_to_gamma(light, ((r - d) * 90.0 * soft).clamp(0.0, 1.0) * 0.85);
            c = c.lerp_to_gamma(light, (1.0 - (d - r * 1.5).abs() * 110.0 * soft).clamp(0.0, 1.0) * 0.5);
            px.push(c);
        }
    }
    ColorImage::new([n, n], px)
}
fn art(t: &str) -> Cover {
    Cover { small: Some(format!("demo:{t}")), large: Some(format!("demo:{t}")), full: Some(format!("demo:{t}")) }
}

const ARTISTS: [&str; 8] = ["Lune Basse", "Nord Vif", "Les Marées", "Orage Pastel", "Kaito Ruelle", "Velours 88", "Mina Corail", "Station Zéro"];
const TITLES: [&str; 28] = [
    "Marée de minuit", "Aurore lente", "Néons sous la pluie", "Papier de soie", "Dernier tram", "Cap au large", "Poussière d'or", "Le bruit des vagues",
    "Saison bleue", "Satellite", "Rue des Tilleuls", "Contre-jour", "Fréquence 97", "Verre dépoli", "Été immobile", "Encore une heure", "Polaroïd", "Sous les pins",
    "Vertige doux", "Minuit moins le quart", "Horizon plat", "Cassette", "Le long du quai", "Orage pastel", "Transit", "Lumière rase", "Deux cafés", "Retour à la mer",
];
const ALBUMS: [&str; 7] = ["Littoral", "Heure bleue", "Transit", "Verre et sable", "Grand Nord", "Cassettes d'été", "Station Zéro"];

pub fn tracks(seed: usize, n: usize) -> Vec<Track> {
    (0..n)
        .map(|i| {
            let k = i * 5 + seed * 3;
            let (title, artist, album) = (TITLES[k % TITLES.len()], ARTISTS[(k / 3 + seed) % ARTISTS.len()], ALBUMS[(k / 4 + seed) % ALBUMS.len()]);
            let mut artists = vec![Named { name: artist.into(), id: format!("demoartist{}", (k / 3 + seed) % ARTISTS.len()) }];
            if i % 6 == 4 {
                let j = (k + 2) % ARTISTS.len();
                artists.push(Named { name: ARTISTS[j].into(), id: format!("demoartist{j}") });
            }
            Track {
                uri: format!("spotify:track:demo{seed}x{i}"),
                id: format!("demo{seed}x{i}"),
                name: title.into(),
                artists,
                album: Named { name: album.into(), id: format!("demoalbum{}", (k / 4 + seed) % ALBUMS.len()) },
                cover: art(&format!("{album}{artist}")),
                duration_ms: 140_000 + (hash(title) % 160) * 1000,
                explicit: i % 9 == 3,
                playable: i % 17 != 11,
                added_at: format!("2026-{:02}-{:02}", 12 - i % 9, 1 + (k * 7) % 28),
            }
        })
        .collect()
}
pub fn playlists() -> Vec<Playlist> {
    [("Route de nuit", 42), ("Concentration", 118), ("Dimanche matin", 27), ("Sport", 63), ("Découvertes 2026", 204), ("Piano calme", 35), ("Musiques de vidéos", 12), ("Soirée", 88), ("Pluie", 19), ("À trier", 7)]
        .iter()
        .enumerate()
        .map(|(i, (n, total))| Playlist {
            id: format!("demo{i}"),
            uri: format!("spotify:playlist:demo{i}"),
            name: n.to_string(),
            description: if i == 0 { "Pour rouler sans se presser.".into() } else { String::new() },
            owner: Named { name: if i == 4 { "Camille".into() } else { "Toi".into() }, id: if i == 4 { "autre".into() } else { "demo".into() } },
            cover: art(n),
            total: *total,
            collaborative: false,
        })
        .collect()
}
pub fn albums(seed: usize) -> Vec<Album> {
    (0..ALBUMS.len())
        .map(|i| {
            let j = (i + seed) % ALBUMS.len();
            let artist = ARTISTS[(j + seed) % ARTISTS.len()];
            Album { id: format!("demoalbum{j}"), uri: format!("spotify:album:demo{j}"), name: ALBUMS[j].into(), artists: vec![Named { name: artist.into(), id: format!("demoartist{}", (j + seed) % ARTISTS.len()) }], cover: art(&format!("{}{artist}", ALBUMS[j])), year: format!("{}", 2017 + j), kind: "Album".into() }
        })
        .collect()
}
pub fn artists() -> Vec<Artist> {
    ARTISTS.iter().enumerate().map(|(i, n)| Artist { id: format!("demoartist{i}"), uri: format!("spotify:artist:demo{i}"), name: n.to_string(), cover: art(n) }).collect()
}
pub fn rows() -> Vec<Row> {
    let t = tracks(2, 12);
    [(0, Source::Infos, 1, 0.98), (2, Source::Audio, 4, 0.96), (4, Source::Audio, 2, 0.91), (6, Source::Description, 1, 0.83), (8, Source::Audio, 1, 0.52)]
        .into_iter()
        .enumerate()
        .map(|(n, (i, source, hits, score))| Row {
            found: Found { artist: t[i].artists[0].name.clone(), title: t[i].name.clone(), at: Some(n as f64 * 143.0 + 12.0), source, isrc: None },
            hits,
            matches: vec![t[i].clone(), t[i + 1].clone()],
            chosen: 0,
            score,
            keep: score > 0.55,
        })
        .collect()
}
/// Paroles inventées : la plupart des titres en ont, certains sans les moments, d'autres pas du tout.
pub fn lyrics(t: &Track) -> crate::lyrics::Found {
    use crate::lyrics::{Found, parse};
    const LINES: [&str; 14] = [
        "La ville éteint ses dernières fenêtres", "On marche encore le long du quai", "Le vent connaît déjà nos lettres", "Et la mer garde ce qu'on lui tait", "",
        "Reste un peu, la nuit est claire", "Les vagues font le tour de nous", "Reste un peu, rien ne presse la lumière qui se lève doucement derrière les toits", "On n'a jamais compté les jours",
        "", "Un train s'en va sans nous attendre", "Tu ris, le ciel devient plus grand", "Il reste un feu sous toute la cendre", "Et le matin prend tout son temps",
    ];
    std::thread::sleep(std::time::Duration::from_millis(250));
    match hash(&t.name) % 7 {
        0 => Found::Nothing,
        1 => Found::Plain(LINES.iter().cycle().take(40).map(|l| l.to_string()).collect()),
        2 => Found::Instrumental,
        _ => {
            let step = 4600;
            let lrc: String = (0..t.duration_ms / step - 2).map(|i| { let at = 9000 + i * step; format!("[{:02}:{:02}.{:02}]{}\n", at / 60_000, at / 1000 % 60, at % 1000 / 10, LINES[i as usize % LINES.len()]) }).collect();
            // Quelques-uns ont les paroles d'un original plus rapide, d'autres celles d'un remix à caler.
            match hash(&t.name) % 7 {
                3 => Found::Other { lines: parse(&lrc), secs: t.duration_ms as f64 / 1250.0, auto: true },
                4 => Found::Other { lines: parse(&lrc), secs: 200.0, auto: false },
                _ => Found::Synced(parse(&lrc)),
            }
        }
    }
}
/// Traduction inventée des paroles inventées.
pub fn translate(lines: &[String]) -> crate::translate::Told {
    const WORDS: [&str; 6] = ["The town puts out its last windows", "We keep walking along the quay", "The wind already knows our letters", "And the sea keeps what we never say", "Stay a while, the night is clear", "The waves go all the way around us"];
    std::thread::sleep(std::time::Duration::from_millis(400));
    crate::translate::Told::Lines(lines.iter().map(|l| if l.is_empty() { String::new() } else { WORDS[hash(l) as usize % WORDS.len()].into() }).collect())
}
