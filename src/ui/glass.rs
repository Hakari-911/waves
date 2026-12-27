//! Effet de verre : un fond coloré qui bouge à peine, des plaques translucides, et la lumière qui accroche leurs bords.
use super::*;
use eframe::egui::{Mesh, Painter, Pos2, Shape};

const BLOBS: usize = 5;
/// Le fond coloré, connu en tout point : c'est ce qui permet au bord d'une plaque de le « plier ».
#[derive(Clone, Copy)]
pub struct Field {
    rect: Rect,
    base: Rgb,
    top: Option<(Rgb, f32)>,
    blobs: [(Vec2, f32, Rgb); BLOBS],
    strength: f32,
}
type Rgb = [f32; 3];
fn rgb(c: Color32) -> Rgb {
    [c.r() as f32, c.g() as f32, c.b() as f32]
}
fn toward(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}
fn color(c: Rgb, alpha: f32) -> Color32 {
    Color32::from_rgb(c[0].round() as u8, c[1].round() as u8, c[2].round() as u8).gamma_multiply(alpha)
}

impl Field {
    /// `phase` fait dériver les taches ; toujours la même valeur, toujours la même image.
    pub fn new(th: &Theme, rect: Rect, phase: f32) -> Self {
        // Assez de couleur pour que le verre en ait à montrer, assez peu pour que les textes restent lisibles.
        let tone = |c: Color32, k: f32| rgb(mix(th.bg.0, c, k));
        let spots = [
            (vec2(0.08, 0.05), 0.46, tone(th.topbar.0, 1.0)),
            (vec2(0.95, 0.10), 0.42, tone(th.secondary.0, 0.60)),
            (vec2(0.60, 0.52), 0.34, tone(th.primary.0, 0.38)),
            (vec2(0.12, 0.92), 0.44, tone(th.tertiary.0, 0.43)),
            (vec2(0.90, 0.95), 0.44, tone(th.alternate.0, 0.52)),
        ];
        let mut i = 0.0;
        let blobs = spots.map(|(at, r, c)| {
            i += 1.0;
            let drift = vec2((phase * (0.7 + 0.13 * i) + i * 2.1).sin(), (phase * (0.9 - 0.09 * i) + i * 1.3).cos());
            (at + drift * 0.07, r, c)
        });
        let top = th.gradient.then(|| (rgb(th.topbar.0), 1.0 - th.glass));
        Self { rect, base: rgb(th.bg.0), top, blobs, strength: th.glass }
    }
    fn at(&self, p: Pos2) -> Rgb {
        let u = (p - self.rect.min) / self.rect.size().max(Vec2::splat(1.0));
        let mut c = self.base;
        if let Some((t, k)) = self.top {
            c = toward(c, t, k * (1.0 - (p.y - self.rect.top()) / 260.0).clamp(0.0, 1.0));
        }
        for (at, r, tint) in self.blobs {
            let d = (u - at).length_sq() / (r * r);
            c = toward(c, tint, (-d * 1.4).exp() * 0.92 * self.strength);
        }
        c
    }
    #[cfg(test)]
    pub fn color(&self, p: Pos2) -> Color32 {
        color(self.at(p), 1.0)
    }
    fn id() -> egui::Id {
        egui::Id::unique("fond-de-verre")
    }
}

/// Fond de la fenêtre. Il n'avance que quand l'app se redessine de toute façon : il ne coûte rien à l'arrêt.
pub fn backdrop(ui: &Ui, th: &Theme, rect: Rect) {
    let id = egui::Id::unique("derive-du-verre");
    let dt = if th.animation > 0.0 { ui.input(|i| i.stable_dt).min(0.05) } else { 0.0 };
    let phase = ui.data_mut(|d| {
        let p = d.get_temp_mut_or(id, 0.0f32);
        *p = (*p + dt * 0.11) % 6283.0;
        *p
    });
    let f = Field::new(th, rect, phase);
    ui.data_mut(|d| d.insert_temp(Field::id(), f));
    const NX: u32 = 40;
    const NY: u32 = 26;
    let mut m = Mesh::default();
    for y in 0..=NY {
        for x in 0..=NX {
            let p = rect.min + rect.size() * vec2(x as f32 / NX as f32, y as f32 / NY as f32);
            m.colored_vertex(p, color(f.at(p), 1.0));
        }
    }
    for y in 0..NY {
        for x in 0..NX {
            let a = y * (NX + 1) + x;
            m.add_triangle(a, a + 1, a + NX + 1);
            m.add_triangle(a + 1, a + NX + 2, a + NX + 1);
        }
    }
    ui.painter().add(m);
}
/// Le même fond en miniature, aux coins arrondis, pour la galerie des thèmes.
pub fn sample(p: &Painter, th: &Theme, rect: Rect, rad: f32) {
    let f = Field::new(th, rect, 0.0);
    let edge = outline(rect, rad, 24.0);
    let steps: Vec<_> = (0..=8).map(|k| k as f32 / 8.0).collect();
    p.add(bands(&edge, &steps, |e, k| {
        let at = e.0.lerp(rect.center(), k);
        (at, color(f.at(at), 1.0))
    }));
}

/// Contour d'un rectangle arrondi : chaque point et la direction vers l'extérieur.
fn outline(rect: Rect, rad: f32, step: f32) -> Vec<(Pos2, Vec2)> {
    let r = rad.min(rect.width() / 2.0).min(rect.height() / 2.0).max(1.0);
    let inner = rect.shrink(r);
    let arc = if r > 14.0 { 12 } else { 7 };
    let mut out: Vec<(Pos2, Vec2)> = vec![];
    for (q, c) in [inner.right_bottom(), inner.left_bottom(), inner.left_top(), inner.right_top()].into_iter().enumerate() {
        for k in 0..=arc {
            let n = Vec2::angled((q as f32 + k as f32 / arc as f32) * std::f32::consts::FRAC_PI_2);
            let p = c + n * r;
            if let (0, Some(&(last, _))) = (k, out.last()) {
                straight(&mut out, last, p, n, step);
            }
            out.push((p, n));
        }
    }
    let ((last, n), first) = (*out.last().unwrap(), out[0].0);
    straight(&mut out, last, first, n, step);
    out
}
/// Points intermédiaires d'un bord droit, pour que la couleur y suive le fond.
fn straight(out: &mut Vec<(Pos2, Vec2)>, a: Pos2, b: Pos2, n: Vec2, step: f32) {
    let cuts = (a.distance(b) / step) as usize;
    out.extend((1..=cuts).map(|i| (a.lerp(b, i as f32 / (cuts + 1) as f32), n)));
}
/// Bandes fermées qui suivent un contour, une par intervalle de `steps`.
fn bands<S: Copy>(edge: &[(Pos2, Vec2)], steps: &[S], point: impl Fn(&(Pos2, Vec2), S) -> (Pos2, Color32)) -> Shape {
    let (mut m, n) = (Mesh::default(), edge.len() as u32);
    for s in steps {
        for e in edge {
            let (p, c) = point(e, *s);
            m.colored_vertex(p, c);
        }
    }
    for k in 0..steps.len() as u32 - 1 {
        for i in 0..n {
            let (a, b) = (k * n + i, k * n + (i + 1) % n);
            m.add_triangle(a, b, a + n);
            m.add_triangle(b, b + n, a + n);
        }
    }
    Shape::mesh(m)
}

/// Éclat du bord : la lumière vient d'en haut à gauche, et ressort plus faible à l'opposé.
fn shine(n: Vec2) -> f32 {
    let f = n.dot(vec2(-0.5, -0.866));
    0.05 + 0.80 * f.max(0.0).powf(2.0) + 0.42 * (-f).max(0.0).powi(2)
}
fn rim_shape(edge: &[(Pos2, Vec2)], px: f32, k: f32) -> Shape {
    // Fondu des deux côtés : le trait reste lisse sans dépendre de la taille de l'écran.
    bands(edge, &[(-0.3 * px, 0.0), (0.5 * px, 1.0), (1.2 * px, 0.8), (2.6 * px, 0.0)], |(p, n), (inset, a)| (*p - *n * inset, Color32::WHITE.gamma_multiply((shine(*n) * a * k).min(1.0))))
}
/// Bord lumineux d'un petit élément. Ne fait rien dans un thème sans verre.
pub fn rim(p: &Painter, th: &Theme, rect: Rect, rad: f32, k: f32) {
    if th.glass > 0.0 && k > 0.0 && p.clip_rect().intersects(rect) {
        p.add(rim_shape(&outline(rect, rad, f32::INFINITY), 1.0 / p.pixels_per_point(), k * th.glass));
    }
}
/// Grande plaque : ombre autour, fond plié près du bord, éclat. Le remplissage est fait par le cadre.
pub fn pane(ui: &Ui, th: &Theme, rect: Rect, rad: f32) -> Shape {
    let (Some(f), true) = (ui.data(|d| d.get_temp::<Field>(Field::id())), th.glass > 0.0) else { return Shape::Noop };
    let (edge, g) = (outline(rect, rad, 36.0), th.glass);
    let dark = if th.dark { 0.30 } else { 0.13 };
    let shadow = bands(&edge, &[(-16.0, 0.0), (-7.0, 0.3), (0.5, 1.0)], |(p, n), (inset, a): (f32, f32)| (*p - *n * inset + vec2(0.0, -inset * 0.25), Color32::BLACK.gamma_multiply(dark * a * g)));
    let deep = rad.clamp(2.0, 16.0);
    let lens = bands(&edge, &[(0.0, 1.0), (0.35, 0.55), (1.0, 0.0)], |(p, n), (k, a): (f32, f32)| {
        // Près du bord, le verre montre une partie du fond bien plus lointaine.
        let seen = toward(f.at(*p - *n * 170.0 * (1.0 - k)), [255.0; 3], if th.dark { 0.16 } else { 0.5 });
        (*p - *n * deep * k, color(seen, 0.6 * a * g))
    });
    Shape::Vec(vec![shadow, lens, rim_shape(&edge, 1.0 / ui.pixels_per_point(), g)])
}

/// Couleur vue à travers `top` posé sur `under`.
#[cfg(test)]
pub fn over(under: Color32, top: Color32) -> Color32 {
    let k = 1.0 - top.a() as f32 / 255.0;
    let c = |a: u8, b: u8| (a as f32 + b as f32 * k).round().min(255.0) as u8;
    Color32::from_rgb(c(top.r(), under.r()), c(top.g(), under.g()), c(top.b(), under.b()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Rgba;
    #[test]
    fn contour_ferme_et_regulier() {
        let r = Rect::from_min_size(pos2(10.0, 20.0), vec2(300.0, 80.0));
        for rad in [0.0, 8.0, 22.0, 400.0] {
            let o = outline(r, rad, 36.0);
            assert!(o.iter().all(|(p, n)| r.expand(0.01).contains(*p) && (n.length() - 1.0).abs() < 1e-3));
            // Aucun trou : deux voisins ne sont jamais plus loin que le pas demandé.
            let far = (0..o.len()).map(|i| o[i].0.distance(o[(i + 1) % o.len()].0)).fold(0.0, f32::max);
            assert!(far <= 36.5, "arrondi {rad} : {far}");
        }
    }
    /// Le verre laisse passer les couleurs : les textes doivent rester lisibles partout, à tout moment.
    #[test]
    fn textes_lisibles_sur_le_verre() {
        let l = |c: Color32| { let r = Rgba::from(c); 0.2126 * r.r() + 0.7152 * r.g() + 0.0722 * r.b() };
        let ratio = |a: Color32, b: Color32| { let (x, y) = (l(a), l(b)); (x.max(y) + 0.05) / (x.min(y) + 0.05) };
        for t in crate::theme::presets().into_iter().filter(|t| t.glass > 0.0) {
            let (s, r) = (t.see_through(), Rect::from_min_size(Pos2::ZERO, vec2(1240.0, 800.0)));
            let mut worst = [f32::INFINITY; 6];
            for phase in (0..60).map(|i| i as f32 * 1.7) {
                let f = Field::new(&t, r, phase);
                for (x, y) in (0..=24).flat_map(|x| (0..=16).map(move |y| (x, y))) {
                    let back = f.color(pos2(x as f32 * 1240.0 / 24.0, y as f32 * 50.0));
                    let panel = over(back, s.panel.0);
                    let (card, hover) = (over(panel, s.card.0), over(panel, s.hover.0));
                    for (w, v) in worst.iter_mut().zip([ratio(t.text.0, back), ratio(t.text_dim.0, back), ratio(t.text.0, card), ratio(t.text_dim.0, panel), ratio(t.text_dim.0, card), ratio(t.text_dim.0, hover)]) {
                        *w = w.min(v);
                    }
                }
            }
            println!("{} : {worst:.1?}", t.name);
            assert!(worst.iter().all(|w| *w >= 4.5), "{} : {worst:.1?}", t.name);
        }
    }
}
