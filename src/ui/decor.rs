//! Décors vivants des thèmes à débloquer. Chacun est dessiné par Waves, sans image : tout se calcule
//! d'après l'heure, donc rien n'est à retenir d'une image à l'autre, sauf la souris.
use super::*;
use crate::theme::Decor;
use eframe::egui::{Mesh, Painter, Pos2, Shape};
use std::f32::consts::{PI, TAU};

/// Un nombre de 0 à 1, toujours le même pour la même graine.
pub fn dice(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995;
    x = (x ^ (x >> 15)).wrapping_mul(0x85eb_ca6b);
    x = (x ^ (x >> 13)).wrapping_mul(0xc2b2_ae35);
    ((x ^ (x >> 16)) & 0xff_ffff) as f32 / 16_777_216.0
}
/// Une lumière : elle s'ajoute à ce qu'il y a dessous au lieu de le couvrir.
pub fn beam(c: Color32, k: f32) -> Color32 {
    let v = |x: u8| (f32::from(x) * k.clamp(0.0, 1.0)) as u8;
    Color32::from_rgba_premultiplied(v(c.r()), v(c.g()), v(c.b()), 0)
}
pub const fn rgb(n: u32) -> Color32 {
    Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
}
pub fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
/// Une saison de durée `every`, dont le milieu brille : 0, puis 1, puis 0.
pub fn pass(t: f32, every: f32, long: f32, shift: f32) -> Option<(f32, u32)> {
    let s = t + shift;
    let k = s.rem_euclid(every);
    (k < long).then(|| (k / long, (s / every) as u32))
}

pub struct Scene<'a> {
    pub p: &'a Painter,
    pub r: Rect,
    /// 1 pour une fenêtre de 800 points de haut.
    pub u: f32,
    pub t: f32,
    pub mouse: Option<Pos2>,
    /// Vignette : moins de détails.
    pub small: bool,
    /// Sans son fond, par-dessus autre chose.
    pub bare: bool,
    /// Couleurs du thème, pour les fonds qui s'y accordent.
    pub tones: [Color32; 4],
    pub base: Color32,
}
impl Scene<'_> {
    pub fn at(&self, x: f32, y: f32) -> Pos2 {
        self.r.min + self.r.size() * vec2(x, y)
    }
    pub fn many(&self, n: u32) -> u32 {
        if self.small { n / 4 } else { n }
    }
    pub fn glow(&self, c: Pos2, r: f32, color: Color32) {
        let mut m = Mesh::default();
        let n = if r < 9.0 { 8 } else { 22 };
        m.colored_vertex(c, color);
        for ring in [(0.4, 0.42), (1.0, 0.0)] {
            for k in 0..n {
                m.colored_vertex(c + Vec2::angled(k as f32 / n as f32 * TAU) * r * ring.0, color.gamma_multiply(ring.1));
            }
        }
        for k in 0..n {
            let j = (k + 1) % n;
            m.add_triangle(0, 1 + k, 1 + j);
            m.add_triangle(1 + k, 1 + j, 1 + n + k);
            m.add_triangle(1 + j, 1 + n + j, 1 + n + k);
        }
        self.p.add(m);
    }
    /// Dégradé de haut en bas.
    pub fn sky(&self, stops: &[(f32, Color32)]) {
        if self.bare {
            return;
        }
        let mut m = Mesh::default();
        for (y, c) in stops {
            m.colored_vertex(self.at(0.0, *y), *c);
            m.colored_vertex(self.at(1.0, *y), *c);
        }
        for k in 0..stops.len() as u32 - 1 {
            m.add_triangle(k * 2, k * 2 + 1, k * 2 + 2);
            m.add_triangle(k * 2 + 1, k * 2 + 3, k * 2 + 2);
        }
        self.p.add(m);
    }
    /// Force de la souris en ce point : 1 dessous, 0 plus loin que `far`.
    pub fn near(&self, c: Pos2, far: f32) -> f32 {
        self.mouse.map_or(0.0, |m| smooth(1.0 - m.distance(c) / (far * self.u)))
    }
}

/// Bronze : une forge. Des braises montent, et de temps en temps le marteau frappe.
fn forge(s: &Scene) {
    s.sky(&[(0.0, rgb(0x0f0908)), (0.55, rgb(0x1c0f0a)), (1.0, rgb(0x3a1a0c))]);
    let breath = 0.75 + 0.25 * (s.t * 0.9).sin() * (s.t * 0.37).cos();
    for (x, w, c) in [(0.18, 0.55, 0xff5a1e), (0.55, 0.75, 0xff7a24), (0.88, 0.5, 0xe8431a)] {
        s.glow(s.at(x, 1.12), s.r.width() * w * 0.62, beam(rgb(c), 0.30 * breath));
    }
    // Un coup de marteau : un éclair, puis une gerbe qui retombe.
    if let Some((k, n)) = pass(s.t, 6.5, 1.5, 4.0) {
        let from = s.at(0.2 + 0.6 * dice(n * 7 + 1), 0.97);
        s.glow(from, 330.0 * s.u, beam(rgb(0xffb050), 0.55 * (1.0 - k).powi(4)));
        for i in 0..s.many(54) {
            let (a, v) = (-PI / 2.0 + (dice(n * 91 + i) - 0.5) * 2.5, (260.0 + 620.0 * dice(n * 17 + i * 3)) * s.u);
            let q = k * 1.5 * (0.6 + 0.5 * dice(i));
            let at = |q: f32| from + vec2(a.cos() * v * q, a.sin() * v * q + 640.0 * s.u * q * q);
            let fade = (1.0 - k).powi(2);
            s.p.line_segment([at((q - 0.035).max(0.0)), at(q)], Stroke::new(1.8 * s.u.max(0.7), beam(rgb(0xffc873), fade)));
        }
    }
    for i in 0..s.many(110) {
        let (life, born) = (5.0 + 7.0 * dice(i * 3), dice(i * 5 + 1) * 12.0);
        let k = ((s.t + born) / life).fract();
        let turn = ((s.t + born) / life) as u32;
        let x = dice(i * 11 + turn * 131);
        let sway = (s.t * (0.7 + dice(i)) + i as f32).sin() * 0.018 * (0.3 + k);
        let c = s.at(x + sway + 0.04 * k * (dice(i * 23) - 0.5), 1.04 - 1.0 * k * (0.55 + 0.5 * dice(i * 7)));
        let a = (k * 9.0).min(1.0) * (1.0 - k).powf(1.3) * (0.65 + 0.35 * (s.t * 9.0 + i as f32 * 2.0).sin());
        // Blanche en naissant, puis jaune, orange, et rouge avant de s'éteindre.
        let heat = mix(mix(rgb(0xffe9b0), rgb(0xff9a3c), k * 2.4), rgb(0xd0341a), (k - 0.4) * 1.8);
        let size = (1.1 + 2.0 * dice(i * 13).powi(3)) * s.u.max(0.6) * (1.0 + 0.8 * s.near(c, 130.0));
        s.glow(c, size * 5.5, beam(heat, 0.42 * a));
        s.p.circle_filled(c, size, heat.gamma_multiply(a));
    }
}

/// Argent : du métal liquide. Les gouttes se cherchent, se mêlent et se séparent ; l'une suit la souris.
fn mercury(s: &Scene) {
    s.sky(&[(0.0, rgb(0x10141b)), (0.6, rgb(0x171c26)), (1.0, rgb(0x0b0e14))]);
    let side = s.r.height().min(s.r.width() * 0.62);
    let mut blobs: Vec<(Pos2, f32)> = (0..9u32)
        .map(|i| {
            let f = i as f32;
            let (a, b) = (0.055 + 0.05 * dice(i * 3), 0.05 + 0.06 * dice(i * 5 + 2));
            let c = vec2(0.5 + 0.46 * (s.t * a + f * 2.4).sin(), 0.52 + 0.43 * (s.t * b + f * 1.7).cos());
            (s.at(c.x, c.y), side * (0.055 + 0.075 * dice(i * 9 + 4)))
        })
        .collect();
    if let Some(m) = s.mouse {
        blobs.push((m, side * 0.075));
    }
    let (nx, ny) = if s.small { (96, 36) } else { (150, 92) };
    let cell = vec2(s.r.width() / nx as f32, s.r.height() / ny as f32);
    // La force du champ et sa pente, en chaque nœud de la grille.
    let field: Vec<(f32, Vec2)> = (0..=ny)
        .flat_map(|y| (0..=nx).map(move |x| (x, y)))
        .map(|(x, y)| {
            let p = s.r.min + vec2(x as f32, y as f32) * cell;
            blobs.iter().fold((0.0, Vec2::ZERO), |(f, g), (c, r)| {
                let d = p - *c;
                // Adouci au centre : sans cela, la lumière y ferait une étoile.
                let far = d.length_sq() + r * r * 0.25;
                let q = r * r / far;
                (f + q, g - d * (2.0 * q / far))
            })
        })
        .collect();
    // Un métal poli ne montre que ce qui l'entoure : un ciel clair, un horizon sombre, un sol gris.
    let chrome = |f: f32, g: Vec2| {
        // Le champ dit à quelle distance du cœur on est : la pente est alors celle d'une boule parfaite.
        let lean = ((1.0 / f - 0.25) / 0.75).clamp(0.0, 1.0).sqrt();
        let n = -g / (g.length() + 0.15 / side) * lean;
        let up = -n.y * 0.9 - n.x * 0.35;
        let sky = mix(rgb(0x76859c), rgb(0xf6faff), smooth(up * 1.25));
        let ground = mix(rgb(0x76859c), rgb(0x18202e), smooth(-up * 1.5));
        let c = if up > 0.0 { sky } else { ground };
        // Un reflet renvoyé par le sol souligne le bas, comme sur une vraie goutte.
        let c = mix(c, rgb(0xa9bddb), smooth((-up - 0.62) * 3.2) * 0.75);
        mix(c, rgb(0xc3cfe2), smooth((f - 2.2) / 5.0) * 0.35)
    };
    let mut m = Mesh::default();
    let mut rim = vec![];
    let id = |x: usize, y: usize| y * (nx + 1) + x;
    for y in 0..ny {
        for x in 0..nx {
            let q = [(x, y), (x + 1, y), (x + 1, y + 1), (x, y + 1)];
            let v = q.map(|(a, b)| field[id(a, b)]);
            if v.iter().all(|v| v.0 < 1.0) {
                continue;
            }
            // Le bord coupe la case : son tracé exact, sans marches d'escalier.
            let pos = q.map(|(a, b)| s.r.min + vec2(a as f32, b as f32) * cell);
            let (mut poly, mut cut): (Vec<(Pos2, f32, Vec2)>, Vec<Pos2>) = (vec![], vec![]);
            for k in 0..4 {
                let (a, b) = (k, (k + 1) % 4);
                if v[a].0 >= 1.0 {
                    poly.push((pos[a], v[a].0, v[a].1));
                }
                if (v[a].0 >= 1.0) != (v[b].0 >= 1.0) {
                    let t = (1.0 - v[a].0) / (v[b].0 - v[a].0);
                    let c = pos[a].lerp(pos[b], t);
                    poly.push((c, 1.0, v[a].1 + (v[b].1 - v[a].1) * t));
                    cut.push(c);
                }
            }
            let base = m.vertices.len() as u32;
            for (p, f, g) in &poly {
                // Derrière des textes, le métal reste dans la pénombre.
                let c = chrome(*f, *g);
                m.colored_vertex(*p, if s.small { c } else if s.bare { c.gamma_multiply(0.5) } else { mix(rgb(0x11151c), c, 0.56) });
            }
            for k in 1..poly.len().saturating_sub(1) as u32 {
                m.add_triangle(base, base + k, base + k + 1);
            }
            for c in cut.chunks_exact(2) {
                rim.push([c[0], c[1]]);
            }
        }
    }
    s.p.add(m);
    // L'éclat d'une lampe, en haut à gauche de chaque goutte.
    for (c, r) in &blobs {
        let at = *c - vec2(0.34, 0.42) * *r;
        s.glow(at, r * 0.42, beam(Color32::WHITE, if s.small { 0.75 } else { 0.22 }));
    }
    s.p.extend(rim.into_iter().map(|e| Shape::line_segment(e, Stroke::new(1.2, rgb(0xdfe8f7).gamma_multiply(0.65)))));
}

/// Fêlures d'un bol cassé puis réparé : les frontières entre des éclats, une fois pour toutes.
struct Cracks {
    /// Contour de chaque éclat.
    shards: Vec<Vec<Vec2>>,
    /// Tracé irrégulier, épaisseur.
    veins: Vec<(Vec<Vec2>, f32)>,
}
fn cracks() -> &'static Cracks {
    static ONCE: std::sync::OnceLock<Cracks> = std::sync::OnceLock::new();
    ONCE.get_or_init(|| {
        const W: f32 = 1.6;
        let seeds: Vec<Vec2> = (0..19u32).map(|i| vec2(((i % 5) as f32 + 0.1 + 0.8 * dice(i * 3 + 40)) / 5.0 * W, ((i / 5) as f32 + 0.1 + 0.8 * dice(i * 7 + 90)) / 4.0)).collect();
        let mut shards = vec![];
        let mut edges: Vec<(Vec2, Vec2, u32)> = vec![];
        for (i, a) in seeds.iter().enumerate() {
            // L'éclat est tout ce qui est plus proche de sa graine que des autres : on rogne un rectangle.
            let mut poly = vec![(vec2(-0.05, -0.05), 999), (vec2(W + 0.05, -0.05), 999), (vec2(W + 0.05, 1.05), 999), (vec2(-0.05, 1.05), 999)];
            for (j, b) in seeds.iter().enumerate().filter(|(j, _)| *j != i) {
                let (mid, n) = ((*a + *b) * 0.5, *b - *a);
                let side = |p: Vec2| (p - mid).dot(n);
                let mut out = vec![];
                for k in 0..poly.len() {
                    let ((p, e), (q, _)) = (poly[k], poly[(k + 1) % poly.len()]);
                    let (sp, sq) = (side(p), side(q));
                    if sp <= 0.0 {
                        out.push((p, e));
                    }
                    if (sp <= 0.0) != (sq <= 0.0) {
                        let c = p + (q - p) * (sp / (sp - sq));
                        out.push((c, if sp <= 0.0 { j } else { e }));
                    }
                }
                poly = out;
            }
            for k in 0..poly.len() {
                let ((p, e), (q, _)) = (poly[k], poly[(k + 1) % poly.len()]);
                if e != 999 && e > i {
                    edges.push((p, q, (i * 31 + e) as u32));
                }
            }
            shards.push(poly.into_iter().map(|p| p.0).collect());
        }
        let veins = edges
            .into_iter()
            .filter(|(p, q, n)| (*q - *p).length() > 0.01 && dice(*n) > 0.12)
            .map(|(p, q, n)| {
                // Une fêlure n'est jamais droite : on plie chaque moitié, encore et encore.
                let mut l = vec![p, q];
                for round in 0..5u32 {
                    let mut next = vec![l[0]];
                    for (k, w) in l.windows(2).enumerate() {
                        let d = w[1] - w[0];
                        next.push((w[0] + w[1]) * 0.5 + d.rot90() * (dice(n * 101 + round * 37 + k as u32) - 0.5) * 0.34);
                        next.push(w[1]);
                    }
                    l = next;
                }
                (l, 0.7 + 1.5 * dice(n * 5 + 3))
            })
            .collect();
        Cracks { shards, veins }
    })
}
/// Or : une céramique noire, brisée puis recollée à l'or. La lumière court dans les fêlures.
fn kintsugi(s: &Scene, open: f32) {
    let c = cracks();
    let place = |v: Vec2| s.r.min + vec2(v.x / 1.6, v.y) * s.r.size();
    if !s.bare {
        s.p.rect_filled(s.r, 0, rgb(0x0b0a0c));
        for (i, l) in c.shards.iter().enumerate() {
            // Chaque éclat a son émail, plus clair d'un côté.
            let tone = mix(rgb(0x0d0c10), rgb(0x1e1b22), dice(i as u32 * 3 + 7));
            let light = Vec2::angled(-2.2 + 0.7 * dice(i as u32 + 60));
            let (mid, mut m) = (l.iter().fold(Vec2::ZERO, |a, b| a + *b) / l.len() as f32, Mesh::default());
            let shade = |v: Vec2| mix(tone, rgb(0x35303a), ((v - mid).dot(light) * 1.6).clamp(0.0, 0.55));
            m.colored_vertex(place(mid), shade(mid));
            for v in l {
                m.colored_vertex(place(*v), shade(*v));
            }
            let n = l.len() as u32;
            for k in 0..n {
                m.add_triangle(0, 1 + k, 1 + (k + 1) % n);
            }
            s.p.add(m);
        }
    }
    // Une vague de lumière traverse le bol en biais.
    let sweep = (s.t * 0.13).fract() * 3.6 - 0.8;
    for (i, (l, w)) in c.veins.iter().enumerate() {
        // Au premier regard, l'or coule dans les fêlures l'une après l'autre.
        let k = ((open * 0.9 - i as f32 * 0.028) / 0.9).clamp(0.0, 1.0);
        let n = (l.len() as f32 * smooth(k)) as usize;
        let l = &l[..n.max(1)];
        let w = w * s.u.max(0.45);
        for q in l.windows(2) {
            let (a, b) = (place(q[0]), place(q[1]));
            let mid = (q[0] + q[1]) * 0.5;
            let band = (1.0 - (mid.x * 0.8 + mid.y * 0.6 - sweep).abs() / 0.24).max(0.0);
            let lit = smooth(band).max(0.9 * s.near(a.lerp(b, 0.5), 210.0));
            if lit > 0.02 {
                s.p.line_segment([a, b], Stroke::new(w * 7.0, beam(rgb(0xffb52e), 0.13 * lit)));
            }
            s.p.line_segment([a, b], Stroke::new(w * 1.9, mix(rgb(0x7a5312), rgb(0xe0a63a), 0.35 + 0.65 * lit)));
            s.p.line_segment([a - vec2(0.3, 0.4) * w, b - vec2(0.3, 0.4) * w], Stroke::new(w * 0.7, mix(rgb(0xc99236), rgb(0xfff1c4), lit)));
        }
    }
    // De la poussière d'or, qui n'apparaît qu'en tournant vers la lumière.
    for i in 0..s.many(70) {
        let c = s.at((dice(i * 3 + 5) + s.t * 0.004 * (0.4 + dice(i))).fract(), (dice(i * 5 + 9) + s.t * 0.007 * (0.3 + dice(i * 2))).fract());
        let a = (s.t * (0.5 + dice(i * 7)) + i as f32 * 1.9).sin().max(0.0).powi(6);
        if a > 0.02 {
            s.glow(c, 5.0 * s.u.max(0.6), beam(rgb(0xffd98a), 0.5 * a));
            s.p.circle_filled(c, 1.0 * s.u.max(0.7), rgb(0xfff3d0).gamma_multiply(a));
        }
    }
}

/// Platine : une aurore au-dessus des montagnes, et son reflet dans un lac.
fn aurora(s: &Scene) {
    let shore = 0.80;
    s.sky(&[(0.0, rgb(0x050914)), (0.5, rgb(0x0a1426)), (shore, rgb(0x12283c)), (shore + 0.001, rgb(0x0a1826)), (1.0, rgb(0x050c16))]);
    for i in 0..s.many(170) {
        let c = s.at(dice(i * 3 + 11), dice(i * 7 + 3).powf(1.3) * shore * 0.92);
        let a = 0.25 + 0.75 * (s.t * (0.6 + 1.6 * dice(i)) + i as f32).sin().abs();
        s.p.circle_filled(c, (0.5 + 1.0 * dice(i * 13).powi(4)) * s.u.max(0.7), rgb(0xdfeaff).gamma_multiply(a * (0.35 + 0.5 * dice(i * 5))));
    }
    if let Some((k, n)) = pass(s.t, 11.0, 0.9, 3.0) {
        let from = vec2(0.1 + 0.6 * dice(n * 3 + 2), 0.05 + 0.2 * dice(n * 5 + 1));
        let at = |q: f32| s.at(from.x + 0.30 * q, from.y + 0.16 * q);
        for j in 0..10 {
            let (a, b) = (k - j as f32 * 0.022, k - (j + 1) as f32 * 0.022);
            if b > 0.0 {
                s.p.line_segment([at(a), at(b)], Stroke::new(1.8 * s.u.max(0.7), beam(rgb(0xeaf6ff), (1.0 - k) * (1.0 - j as f32 / 10.0))));
            }
        }
    }
    // Trois rideaux. Chaque colonne a son éclat : ce sont leurs plis qui avancent.
    let cols = if s.small { 60 } else { 150 };
    for (j, (y, tall, low, high, force)) in [(0.50, 0.42, 0x2bf5a0, 0x5a5cff, 0.50), (0.58, 0.34, 0x36e0d0, 0xb14dff, 0.44), (0.42, 0.30, 0x7dff8a, 0xff5fa8, 0.28)].into_iter().enumerate() {
        let f = j as f32;
        let mut m = Mesh::default();
        let mut mirror = Mesh::default();
        for k in 0..=cols {
            let x = k as f32 / cols as f32;
            let w = x * 6.0 + f * 2.1;
            let base = y + 0.075 * (w * 0.8 + s.t * 0.11).sin() + 0.035 * (w * 2.3 - s.t * 0.17 + f).sin();
            let fold = 0.5 + 0.5 * (w * 7.0 + 2.6 * (w * 1.3 + s.t * 0.23).sin() + s.t * 0.45).sin();
            let slow = 0.35 + 0.65 * (0.5 + 0.5 * (w * 0.9 - s.t * 0.19 + f * 1.7).sin());
            let a = force * slow * (0.30 + 0.70 * fold * fold) * (1.0 + 0.8 * s.near(s.at(x, base - 0.1), 260.0));
            let up = tall * (0.65 + 0.35 * fold);
            for (d, c, q) in [(0.02, low, 0.0), (0.0, low, 1.0), (-0.30, low, 0.55), (-0.65, high, 0.30), (-1.0, high, 0.0)] {
                m.colored_vertex(s.at(x, base + d * if d > 0.0 { 1.0 } else { up }), beam(rgb(c), a * q));
            }
            // Dans l'eau, l'image est renversée, aplatie et ridée.
            let ripple = 0.006 * (x * 90.0 + s.t * 1.8).sin();
            let under = shore + (shore - base).max(0.0) * 0.42;
            for (d, q) in [(-0.05, 0.0), (0.0, 0.42), (0.13, 0.0)] {
                mirror.colored_vertex(s.at(x + ripple, (under + d).max(shore)), beam(rgb(low), a * q));
            }
        }
        for (mesh, n) in [(&mut m, 5u32), (&mut mirror, 3)] {
            for k in 0..cols as u32 {
                for v in 0..n - 1 {
                    let q = k * n + v;
                    mesh.add_triangle(q, q + 1, q + n);
                    mesh.add_triangle(q + 1, q + n + 1, q + n);
                }
            }
        }
        s.p.add(m);
        if !s.bare {
            s.p.add(mirror);
        }
    }
    if s.bare {
        return;
    }
    // Deux rangées de montagnes, la plus proche plus sombre, avec un liseré de neige.
    for (j, (high, color, snow)) in [(0.20, 0x142a3e, 0.30), (0.12, 0x081522, 0.14)].into_iter().enumerate() {
        let n = 72;
        let ridge: Vec<_> = (0..=n)
            .map(|k| {
                let x = k as f32 / n as f32;
                let w = x * 9.0 + j as f32 * 5.3;
                let h = 0.45 + 0.30 * (w * 0.9).sin() + 0.18 * (w * 2.1 + 1.0).sin() + 0.16 * (dice(k as u32 + 300 * j as u32) - 0.5);
                s.at(x, shore - high * h.max(0.08))
            })
            .collect();
        let mut m = Mesh::default();
        for p in &ridge {
            m.colored_vertex(*p, rgb(color));
            m.colored_vertex(pos2(p.x, s.at(0.0, shore).y), rgb(color));
        }
        for k in 0..n as u32 * 2 {
            m.add_triangle(k, k + 1, k + 2);
        }
        s.p.add(m);
        s.p.line(ridge, Stroke::new(1.2, rgb(0xcfe6ff).gamma_multiply(snow)));
    }
}

/// Une couleur de l'arc-en-ciel, adoucie.
pub fn hue(h: f32, s: f32, v: f32) -> Color32 {
    egui::ecolor::Hsva::new(h.rem_euclid(1.0), s, v, 1.0).into()
}
/// Diamant : des facettes qui tournent lentement, et un rai de lumière que la pierre sépare en couleurs.
fn prism(s: &Scene) {
    s.sky(&[(0.0, rgb(0x0a0d1f)), (1.0, rgb(0x120c24))]);
    let (nx, ny) = if s.small { (7, 5) } else { (13, 8) };
    let node = |x: i32, y: i32| {
        let n = (x + 40) as u32 * 71 + (y + 40) as u32 * 977;
        let edge = x <= 0 || y <= 0 || x >= nx || y >= ny;
        let free = if edge { 0.0 } else { 1.0 };
        let (a, b) = (dice(n) * TAU, dice(n + 5) * TAU);
        let v = vec2((x as f32 + free * (0.34 * (dice(n + 9) - 0.5) * 2.0 + 0.12 * (s.t * 0.21 + a).sin())) / nx as f32, (y as f32 + free * (0.34 * (dice(n + 13) - 0.5) * 2.0 + 0.12 * (s.t * 0.17 + b).cos())) / ny as f32);
        (s.at(v.x, v.y), (s.t * 0.33 + a).sin())
    };
    let sun = s.mouse.unwrap_or_else(|| s.at(0.5 + 0.42 * (s.t * 0.13).sin(), 0.45 + 0.38 * (s.t * 0.19).cos()));
    let reach = s.r.width().max(s.r.height()) * 0.62;
    for y in 0..ny {
        for x in 0..nx {
            let [a, b, c, d] = [(x, y), (x + 1, y), (x + 1, y + 1), (x, y + 1)].map(|(x, y)| node(x, y));
            let flip = dice((x * 37 + y * 101) as u32) > 0.5;
            for (k, t) in (if flip { [[a, b, c], [a, c, d]] } else { [[a, b, d], [b, c, d]] }).into_iter().enumerate() {
                let mid = ((t[0].0.to_vec2() + t[1].0.to_vec2() + t[2].0.to_vec2()) / 3.0).to_pos2();
                // L'inclinaison de la facette décide de ce qu'elle renvoie.
                let tilt = vec2(t[1].1 - t[0].1, t[2].1 - t[0].1);
                let to = (sun - mid) / reach;
                let spark = (tilt.normalized().dot(to.normalized()) * 0.5 + 0.5).powi(5) * (1.0 - to.length()).max(0.0);
                let tint = hue(0.55 + 0.30 * tilt.x * 0.5 + 0.12 * (mid.x / s.r.width()) + 0.03 * k as f32, 0.55, 0.5);
                let body = mix(rgb(0x0d1024), tint, 0.10 + 0.16 * (tilt.y * 0.5 + 0.5));
                let color = mix(body, rgb(0xe6f0ff), 0.34 * spark);
                if s.bare {
                    s.p.add(Shape::convex_polygon(t.map(|v| v.0).to_vec(), beam(color, 0.45 * spark + 0.06), Stroke::NONE));
                } else {
                    s.p.add(Shape::convex_polygon(t.map(|v| v.0).to_vec(), color, Stroke::new(0.8, mix(color, rgb(0xcfe0ff), 0.12 + 0.35 * spark))));
                }
            }
        }
    }
    // Le rai blanc entre par la gauche et ressort en éventail.
    let (heart, turn) = (s.at(0.50, 0.50), 0.16 * (s.t * 0.11).sin());
    let enter = s.at(-0.05, 0.30 + 0.12 * (s.t * 0.09).cos());
    for (w, a) in [(12.0, 0.14), (3.4, 0.45)] {
        s.p.line_segment([enter, heart], Stroke::new(w * s.u.max(0.5), beam(rgb(0xf2f7ff), a)));
    }
    let long = s.r.width() * 0.75;
    let mut fan = Mesh::default();
    const N: u32 = 28;
    for k in 0..=N {
        let q = k as f32 / N as f32;
        let dir = Vec2::angled(turn + (q - 0.5) * 0.42 + 0.10);
        let c = hue(0.98 - q * 0.80, 0.80, 0.9);
        let a = 0.58 * (q * PI).sin().max(0.12);
        fan.colored_vertex(heart, beam(c, a));
        fan.colored_vertex(heart + dir * long, beam(c, 0.0));
    }
    for k in 0..N {
        fan.add_triangle(k * 2, k * 2 + 1, k * 2 + 3);
    }
    s.p.add(fan);
    // Des éclats en croix, là où une arête accroche la lumière.
    for i in 0..s.many(26) {
        let a = (s.t * (0.35 + 0.4 * dice(i * 3)) + i as f32 * 2.3).sin().max(0.0).powi(18);
        if a > 0.02 {
            let c = node(1 + (dice(i * 5 + 1) * (nx - 1) as f32) as i32, 1 + (dice(i * 7 + 2) * (ny - 1) as f32) as i32).0;
            let l = (9.0 + 15.0 * dice(i)) * s.u.max(0.5) * a;
            s.glow(c, l * 1.1, beam(rgb(0xcfe2ff), 0.55 * a));
            for d in [vec2(l, 0.0), vec2(0.0, l * 1.4)] {
                s.p.line_segment([c - d, c + d], Stroke::new(1.1, beam(Color32::WHITE, a)));
            }
        }
    }
}

/// Une méduse : une cloche qui se contracte, un liseré lumineux, des bras et des filaments qui traînent.
fn jelly(s: &Scene, i: u32) {
    let deep = 0.45 + 0.55 * dice(i * 7 + 1);
    let size = (34.0 + 44.0 * deep) * s.u;
    // Elle monte par à-coups : chaque contraction la pousse.
    let beat = s.t * (0.75 - 0.25 * deep) + dice(i) * 9.0;
    let squeeze = (beat * TAU * 0.5).sin().max(0.0).powi(2);
    let rise = (beat - (beat * TAU).sin() / TAU * 0.6) * 0.035 * (1.3 - 0.5 * deep) + dice(i * 3) * 1.5;
    let y = 1.25 - rise.rem_euclid(1.5);
    let turn = (rise / 1.5) as u32;
    let x = (0.08 + 0.84 * dice(i * 11 + turn * 53)) + 0.045 * (s.t * 0.21 + i as f32).sin();
    let lean = 0.22 * (s.t * 0.21 + i as f32).cos();
    let c = s.at(x, y);
    if y < -0.22 || y > 1.22 {
        return;
    }
    let near = s.near(c, 220.0);
    let tint = [rgb(0x57d8ff), rgb(0xb58cff), rgb(0xff8fc8), rgb(0x6fffd2)][(i % 4) as usize];
    let a = (0.48 + 0.62 * deep) * (1.0 + 0.4 * near) * if s.bare { 0.7 } else { 1.0 };
    let (w, h) = (size * (1.0 - 0.20 * squeeze), size * (0.86 + 0.22 * squeeze));
    let (sin, cos) = lean.sin_cos();
    let at = |x: f32, y: f32| c + vec2(x * cos - y * sin, x * sin + y * cos);
    s.glow(at(0.0, -h * 0.35), size * 2.6, beam(tint, 0.16 * a));
    // Les filaments d'abord : ils passent derrière la cloche.
    for k in 0..if s.small { 5 } else { 11 } {
        let q = k as f32 / if s.small { 4.0 } else { 10.0 } * 2.0 - 1.0;
        let long = size * (1.9 + 1.5 * dice(i * 31 + k)) * (1.0 - 0.12 * squeeze);
        let pts: Vec<Pos2> = (0..=14)
            .map(|v| {
                let v = v as f32 / 14.0;
                at(q * w * 0.86 * (1.0 - 0.35 * v) + (v * 5.0 - s.t * 1.7 + k as f32 * 0.8 + i as f32).sin() * size * 0.15 * v, v * long)
            })
            .collect();
        for (v, e) in pts.windows(2).enumerate() {
            s.p.line_segment([e[0], e[1]], Stroke::new((1.5 - v as f32 * 0.07) * s.u.max(0.6), beam(tint, a * 0.55 * (1.0 - v as f32 / 14.0))));
        }
    }
    for k in 0..4u32 {
        let q = k as f32 / 3.0 * 2.0 - 1.0;
        let pts: Vec<Pos2> = (0..=10).map(|v| { let v = v as f32 / 10.0; at(q * w * 0.28 + (v * 7.0 - s.t * 2.1 + k as f32 * 1.6).sin() * size * 0.13 * (0.3 + v), v * size * 1.25) }).collect();
        for (v, e) in pts.windows(2).enumerate() {
            s.p.line_segment([e[0], e[1]], Stroke::new((6.0 - v as f32 * 0.5) * s.u.max(0.5), beam(mix(tint, Color32::WHITE, 0.3), a * 0.20 * (1.0 - v as f32 / 11.0))));
        }
    }
    // La cloche : presque transparente au milieu, plus vive vers le bord.
    let n = 26u32;
    let edge = |k: u32| { let q = k as f32 / n as f32 * PI; (at(-q.cos() * w, -q.sin() * h), q) };
    let mut m = Mesh::default();
    m.colored_vertex(at(0.0, -h * 0.22), beam(tint, a * 0.10));
    for k in 0..=n {
        let (p, q) = edge(k);
        m.colored_vertex(at(0.0, -h * 0.22).lerp(p, 0.70), beam(tint, a * 0.22));
        m.colored_vertex(p, beam(mix(tint, Color32::WHITE, 0.35), a * (0.42 + 0.25 * q.sin())));
    }
    for k in 0..n {
        let b = 1 + k * 2;
        m.add_triangle(0, b, b + 2);
        m.add_triangle(b, b + 1, b + 2);
        m.add_triangle(b + 1, b + 3, b + 2);
    }
    // Le bas ondule comme une jupe.
    let hem: Vec<Pos2> = (0..=n).map(|k| { let q = k as f32 / n as f32 * 2.0 - 1.0; at(q * w, (q * PI * 3.5 + s.t * 2.0).sin() * size * 0.05 + size * 0.05 * (1.0 - q * q)) }).collect();
    s.p.add(m);
    s.p.add(Shape::line(hem, Stroke::new(1.8 * s.u.max(0.6), beam(mix(tint, Color32::WHITE, 0.5), a * 0.9))));
    s.p.add(Shape::line((0..=n).map(|k| edge(k).0).collect(), Stroke::new(1.3 * s.u.max(0.6), beam(mix(tint, Color32::WHITE, 0.4), a * 0.7))));
}
/// Légende : le grand fond. Des méduses, du plancton que la souris éveille, et parfois une baleine, au loin.
fn deep(s: &Scene) {
    s.sky(&[(0.0, rgb(0x0b3a58)), (0.22, rgb(0x07263f)), (0.6, rgb(0x041326)), (1.0, rgb(0x02060f))]);
    // La lumière de la surface descend en rayons qui se balancent.
    for i in 0..7u32 {
        let (x, w) = (0.04 + 0.15 * i as f32 + 0.05 * (s.t * 0.09 + i as f32 * 1.7).sin(), 0.02 + 0.045 * dice(i * 3 + 1));
        let a = 0.10 * (0.45 + 0.55 * (s.t * (0.16 + 0.1 * dice(i)) + i as f32 * 2.0).sin().abs());
        let slant = 0.16 + 0.04 * (s.t * 0.07 + i as f32).sin();
        let mut m = Mesh::default();
        for (d, y, q) in [(-w, -0.02, 0.0), (0.0, -0.02, 1.0), (w, -0.02, 0.0), (-w * 2.6 + slant, 0.8, 0.0), (slant, 0.8, 0.0), (w * 2.6 + slant, 0.8, 0.0)] {
            m.colored_vertex(s.at(x + d, y), beam(rgb(0x9fe6ff), a * q));
        }
        for t in [[0, 1, 3], [1, 4, 3], [1, 2, 4], [2, 5, 4]] {
            m.add_triangle(t[0], t[1], t[2]);
        }
        s.p.add(m);
    }
    // Une baleine traverse le fond, une fois par minute environ. Dans la vignette, jamais.
    if let Some((k, n)) = pass(s.t, 58.0, 26.0, 40.0).filter(|_| !s.small) {
        let left = n % 2 == 0;
        let dir = if left { 1.0 } else { -1.0 };
        let long = 330.0 * s.u;
        let x = if left { -0.35 + 1.7 * k } else { 1.35 - 1.7 * k };
        let c = s.at(x, 0.42 + 0.16 * dice(n * 3) + 0.03 * (s.t * 0.3).sin());
        let a = smooth(k * 6.0) * smooth((1.0 - k) * 6.0) * 0.55;
        // Le corps ondule de la tête vers la queue.
        let spine = |q: f32| c + vec2(dir * long * (0.5 - q), (q * 3.0 - s.t * 1.1).sin() * long * 0.055 * q * q * 1.8);
        let girth = |q: f32| long * 0.115 * ((q * 1.02).min(1.0).powf(0.42) * (1.0 - q).powf(0.85) * 1.75 + 0.012);
        let body = mix(rgb(0x04182c), rgb(0x1d5f85), 0.42).gamma_multiply(a);
        let mut m = Mesh::default();
        for v in 0..=40 {
            let q = v as f32 / 40.0;
            m.colored_vertex(spine(q) - vec2(0.0, girth(q)), mix(body, rgb(0x3f93b8).gamma_multiply(a), 0.35));
            m.colored_vertex(spine(q) + vec2(0.0, girth(q) * 0.9), body);
        }
        for v in 0..80 {
            m.add_triangle(v, v + 1, v + 2);
        }
        s.p.add(m);
        let (tail, lift) = (spine(1.0), (3.4 - s.t * 1.1).cos() * 0.5);
        for up in [-1.0, 1.0] {
            s.p.add(Shape::convex_polygon(vec![tail + vec2(dir * long * 0.03, 0.0), tail + vec2(-dir * long * 0.10, long * (0.050 * up + 0.05 * lift)), tail + vec2(-dir * long * 0.045, long * 0.012 * up)], body, Stroke::NONE));
        }
        let fin = spine(0.33) + vec2(0.0, long * 0.07);
        s.p.add(Shape::convex_polygon(vec![fin, fin + vec2(-dir * long * 0.13, long * (0.10 + 0.03 * lift)), fin + vec2(-dir * long * 0.07, 0.0)], body, Stroke::NONE));
    }
    // Le plancton luit à peine ; près de la souris, il s'allume.
    for i in 0..s.many(190) {
        let x = (dice(i * 3 + 2) + s.t * 0.0035 * (dice(i) - 0.3) + 0.01 * (s.t * 0.3 + i as f32).sin()).rem_euclid(1.0);
        let y = (dice(i * 5 + 7) - s.t * 0.004 * (0.3 + dice(i * 2))).rem_euclid(1.0);
        let c = s.at(x, y);
        let near = s.near(c, 170.0);
        let a = 0.10 + 0.35 * (s.t * (0.4 + dice(i * 7)) + i as f32).sin().max(0.0).powi(4) + 0.85 * near;
        let tint = if i % 5 == 0 { rgb(0xa6ffe6) } else { rgb(0x6fd4ff) };
        if a > 0.3 {
            s.glow(c, (5.0 + 9.0 * near) * s.u.max(0.6), beam(tint, 0.30 * a));
        }
        s.p.circle_filled(c, (0.7 + 0.9 * dice(i * 9)) * s.u.max(0.7), beam(tint, a));
    }
    for i in 0..if s.small { 3 } else { 7 } {
        jelly(s, i);
    }
}

/// Dessine le décor dans ce rectangle. `open` : secondes depuis qu'il est à l'écran.
#[allow(clippy::too_many_arguments)]
fn paint(p: &Painter, th: &Theme, d: Decor, r: Rect, t: f32, open: f32, mouse: Option<Pos2>, small: bool, bare: bool, x: &fonds::Mix) {
    if d == Decor::None || !r.is_positive() {
        return;
    }
    let p = p.with_clip_rect(r.intersect(p.clip_rect()));
    let s = Scene { p: &p, r, u: (r.height() / 800.0).clamp(0.12, 1.9), t, mouse: mouse.filter(|m| r.contains(*m)), small, bare, tones: [th.primary.0, th.secondary.0, th.tertiary.0, th.alternate.0], base: th.bg.0 };
    match d {
        Decor::Forge => forge(&s),
        Decor::Mercury => mercury(&s),
        Decor::Kintsugi => kintsugi(&s, open),
        Decor::Aurora => aurora(&s),
        Decor::Prism => prism(&s),
        Decor::Deep => deep(&s),
        Decor::Swell => fonds::swell(&s),
        Decor::Glow => fonds::glow(&s),
        Decor::Fireflies => fonds::fireflies(&s),
        Decor::Cranes => fonds::cranes(&s),
        Decor::Stars => fonds::stars(&s),
        Decor::Retro => fonds::retro(&s),
        Decor::Blossom => fonds::blossom(&s),
        Decor::Storm => fonds::storm(&s),
        Decor::Galaxy => fonds::galaxy(&s),
        Decor::Hole => fonds::hole(&s),
        Decor::Dragon => fonds::dragon(&s),
        Decor::Mixed => fonds::composed(&s, x),
        Decor::None | Decor::File => {}
    }
}
/// Réglages du fond, posés à chaque image par l'app pour tout ce qui le dessine.
#[derive(Clone, Default)]
pub struct Look {
    pub veil: f32,
    pub speed: f32,
    pub full: bool,
    pub mix: fonds::Mix,
    /// Image du moment d'un fond à soi, sa taille, et si elle est fixe.
    pub image: Option<(egui::TextureId, Vec2, bool)>,
}
impl Look {
    fn id() -> egui::Id {
        egui::Id::unique("fond-choisi")
    }
    pub fn put(self, ctx: &egui::Context) {
        ctx.data_mut(|d| d.insert_temp(Self::id(), self));
    }
    fn get(ctx: &egui::Context) -> Self {
        ctx.data(|d| d.get_temp(Self::id())).unwrap_or_else(|| Self { speed: 1.0, full: true, ..Default::default() })
    }
}
/// Le temps du décor, arrêté si les animations sont coupées, et depuis quand il est à l'écran.
fn clock(ui: &Ui, th: &Theme, key: egui::Id, speed: f32) -> (f32, f32) {
    let (now, pass) = (ui.input(|i| i.time), ui.ctx().cumulative_pass_nr());
    if th.animation <= 0.0 {
        return (40.0, 99.0);
    }
    // Chaque fond a son propre temps : changer la vitesse ne le fait pas sauter ailleurs.
    let (t, from) = ui.data_mut(|d| {
        let e = d.get_temp_mut_or(key, (now, pass, now % 5000.0, now));
        if pass.saturating_sub(e.1) > 3 {
            e.0 = now;
        }
        e.2 += (now - e.3).clamp(0.0, 0.25) * f64::from(speed);
        (e.1, e.3) = (pass, now);
        (e.2, e.0)
    });
    // Décalé : la première image a déjà des braises, des étoiles et des méduses partout.
    ((t % 86_400.0) as f32 + 40.0, (now - from) as f32)
}
/// Une image qui remplit le cadre. Fixe, elle avance et recule très lentement.
fn picture(ui: &Ui, (id, size, still): (egui::TextureId, Vec2, bool), r: Rect, t: f32, light: u8) {
    let mut uv = crate::live::cover_uv(size, r.size());
    if still {
        let k = 0.93 + 0.055 * (t * 0.07).sin();
        let free = (Vec2::splat(1.0) - uv.size() * k) * 0.5;
        uv = Rect::from_center_size(pos2(0.5, 0.5) + vec2((t * 0.05).cos() * free.x, (t * 0.037).sin() * free.y) * 0.9, uv.size() * k);
    }
    ui.painter().image(id, r, uv, Color32::from_gray(light));
}
/// Voile minimal des fonds qui ont de grandes parties claires, pour que les listes restent lisibles.
fn tame(d: Decor) -> f32 {
    match d {
        Decor::Retro => 0.42,
        Decor::Blossom => 0.38,
        Decor::Cranes => 0.36,
        Decor::Swell | Decor::Dragon => 0.12,
        _ => 0.0,
    }
}
/// Fond de la fenêtre, ou du plein écran (`bare`).
pub fn behind(ui: &Ui, th: &Theme, r: Rect, bare: bool) {
    if th.decor == Decor::None {
        return;
    }
    let look = Look::get(ui.ctx());
    if bare && !look.full {
        return;
    }
    let (t, open) = clock(ui, th, egui::Id::unique(("decor", th.decor, bare)), look.speed);
    if th.decor == Decor::File {
        if let Some(i) = look.image {
            // En plein écran, les textes sont posés droit dessus : l'image reste dans la pénombre.
            picture(ui, i, r, t, if bare && th.dark { 95 } else { 255 });
        }
    } else {
        paint(ui.painter(), th, th.decor, r, t, open, ui.ctx().pointer_latest_pos().filter(|_| !bare), false, bare, &look.mix);
    }
    // Un thème clair a des textes sombres : son fond pâlit assez pour qu'ils se lisent.
    let veil = if bare { 0.0 } else if th.dark { look.veil.max(tame(th.decor)) } else { look.veil.max(0.72) };
    if veil > 0.0 {
        ui.painter().rect_filled(r, 0, th.bg.0.gamma_multiply(veil));
    }
    // Il vit tant qu'on le regarde ; derrière une autre fenêtre, il n'avance plus que par à-coups.
    if th.animation > 0.0 && ui.input(|i| i.focused) {
        ui.ctx().request_repaint_after_secs(1.0 / 40.0);
    }
}
/// Le décor seul, en grand, pour le découvrir.
pub fn plain(ui: &Ui, th: &Theme, d: Decor, r: Rect, x: &fonds::Mix) {
    let (t, open) = clock(ui, th, egui::Id::unique(("decouverte", d)), 1.0);
    paint(ui.painter(), th, d, r, t, open, ui.ctx().pointer_latest_pos(), false, false, x);
}
/// Vignette vivante, aux coins arrondis. `around` : la couleur de la page.
pub fn sample(ui: &Ui, th: &Theme, d: Decor, r: Rect, rad: f32, around: Color32, x: &fonds::Mix) {
    let (t, open) = clock(ui, th, egui::Id::unique(("vignette", d)), 1.0);
    paint(ui.painter(), th, d, r, t, open, ui.ctx().pointer_latest_pos(), true, false, x);
    // Un cadre de la couleur de la page cache les coins carrés.
    ui.painter().rect_stroke(r, CornerRadius::same(rad as u8), Stroke::new(rad * 0.45, around), StrokeKind::Outside);
    if th.animation > 0.0 {
        ui.ctx().request_repaint_after_secs(1.0 / 30.0);
    }
}
pub fn card(ui: &Ui, th: &Theme, r: Rect, rad: f32, around: Color32) {
    sample(ui, th, th.decor, r, rad, around, &fonds::Mix::default());
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn les_felures_recouvrent_tout_le_bol() {
        let c = cracks();
        let area = |l: &[Vec2]| (0..l.len()).map(|i| { let (a, b) = (l[i], l[(i + 1) % l.len()]); a.x * b.y - b.x * a.y }).sum::<f32>().abs() / 2.0;
        let all: f32 = c.shards.iter().map(|l| area(l)).sum();
        assert!((all - 1.7 * 1.1).abs() < 0.01, "les éclats remplissent tout, sans se chevaucher : {all}");
        assert!(c.veins.len() > 25 && c.veins.iter().all(|(l, _)| l.len() == 33 && l.iter().all(|p| p.x.is_finite() && p.y.is_finite())));
    }
    #[test]
    fn hasard_toujours_pareil() {
        assert_eq!(dice(12), dice(12));
        let v: Vec<f32> = (0..2000).map(dice).collect();
        assert!(v.iter().all(|x| (0.0..1.0).contains(x)) && (v.iter().sum::<f32>() / 2000.0 - 0.5).abs() < 0.03);
        assert_eq!((pass(2.0, 10.0, 4.0, 0.0), pass(5.0, 10.0, 4.0, 0.0), pass(21.0, 10.0, 4.0, 0.0)), (Some((0.5, 0)), None, Some((0.25, 2))));
    }
}
