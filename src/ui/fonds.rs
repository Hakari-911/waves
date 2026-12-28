//! Fonds animés à choisir avec n'importe quel thème : deux libres, trois donnés par les niveaux, six par
//! les prestiges, et celui que l'utilisateur compose. Même principe que `decor` : tout vient de l'heure.
use super::decor::{Scene, beam, dice, hue, pass, rgb, smooth};
use super::*;
use eframe::egui::{Mesh, Pos2, Shape};
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};

/// Remplit sous une ligne, jusqu'en bas.
fn under(s: &Scene, line: &[Pos2], top: Color32, low: Color32) {
    let mut m = Mesh::default();
    for p in line {
        m.colored_vertex(*p, top);
        m.colored_vertex(pos2(p.x, s.r.bottom()), low);
    }
    for k in 0..(line.len() as u32 - 1) * 2 {
        m.add_triangle(k, k + 1, k + 2);
    }
    s.p.add(m);
}
fn across(s: &Scene, n: usize, y: impl Fn(f32) -> f32) -> Vec<Pos2> {
    (0..=n).map(|k| k as f32 / n as f32).map(|x| s.at(x, y(x))).collect()
}

/// Libre : de longues vagues aux couleurs du thème, dont la crête attrape la lumière.
pub fn swell(s: &Scene) {
    s.sky(&[(0.0, s.base), (1.0, mix(s.base, s.tones[0], 0.18))]);
    for i in 0..6 {
        let f = i as f32;
        let (y, amp, len, v) = (0.30 + 0.125 * f, 0.040 + 0.008 * f, 5.2 - 0.45 * f, 0.20 + 0.06 * f);
        let lift = |x: f32| { let a = x * len + f * 2.3 + s.t * v * if i % 2 == 0 { 1.0 } else { -1.0 }; a.sin() + 0.35 * (a * 1.9 + s.t * 0.23).sin() };
        let l = across(s, if s.small { 40 } else { 110 }, |x| y + amp * lift(x));
        let c = mix(s.tones[i % 3], s.base, 0.42);
        under(s, &l, c.gamma_multiply(0.34), c.gamma_multiply(0.06));
        for w in l.windows(2) {
            let x = (w[0].x - s.r.left()) / s.r.width();
            let shine = smooth((-lift(x) - 0.35) * 1.4).max(s.near(w[0], 170.0));
            s.p.line_segment([w[0], w[1]], Stroke::new((1.0 + 1.6 * shine) * s.u.max(0.7), mix(s.tones[i % 3], Color32::WHITE, 0.35 * shine).gamma_multiply(0.28 + 0.6 * shine)));
        }
    }
}
/// Libre : des lumières floues, comme une ville la nuit sans ses lunettes.
pub fn glow(s: &Scene) {
    s.sky(&[(0.0, mix(s.base, Color32::BLACK, 0.25)), (1.0, mix(s.base, s.tones[1], 0.16))]);
    for i in 0..s.many(46).max(14) {
        let depth = dice(i * 3 + 1);
        let r = (14.0 + 74.0 * depth * depth) * s.u.max(0.35);
        let x = (dice(i * 5) + s.t * 0.006 * (depth - 0.4) + 0.02 * (s.t * 0.13 + i as f32).sin()).rem_euclid(1.1) - 0.05;
        let y = dice(i * 7 + 2) + 0.03 * (s.t * (0.09 + 0.1 * dice(i)) + i as f32 * 2.0).cos();
        let c = s.at(x, y);
        let a = (0.22 + 0.26 * dice(i * 11)) * (0.55 + 0.45 * (s.t * (0.3 + 0.5 * dice(i * 13)) + i as f32).sin()) * (1.0 + 1.4 * s.near(c, 160.0));
        let tint = mix(s.tones[(i % 4) as usize], Color32::WHITE, 0.15);
        s.p.circle(c, r, beam(tint, a * 0.55), Stroke::new((r * 0.035).max(1.0), beam(tint, a)));
    }
}

/// Niveau 5 : une clairière la nuit. Les lucioles s'allument, s'éteignent, et viennent vers la souris.
pub fn fireflies(s: &Scene) {
    s.sky(&[(0.0, rgb(0x071017)), (0.55, rgb(0x0d2326)), (1.0, rgb(0x08130f))]);
    let moon = s.at(0.78, 0.20);
    s.glow(moon, 210.0 * s.u, beam(rgb(0xbfe6d8), 0.16));
    s.p.circle_filled(moon, 27.0 * s.u, rgb(0xd9efe2).gamma_multiply(if s.bare { 0.4 } else { 0.85 }));
    if !s.bare {
        s.p.circle_filled(moon + vec2(-9.0, -5.0) * s.u, 5.0 * s.u, rgb(0xbdd8ca));
        s.p.circle_filled(moon + vec2(7.0, 8.0) * s.u, 7.5 * s.u, rgb(0xc4ddd0));
        // Trois rangées de troncs, de plus en plus proches et sombres, avec de la brume entre elles.
        for (j, (n, w, c)) in [(26u32, 0.006, 0x12302f), (15, 0.012, 0x0b201f), (8, 0.024, 0x050f0e)].into_iter().enumerate() {
            let c = rgb(c);
            for i in 0..n {
                let id = i * 17 + j as u32 * 401;
                let x = (i as f32 + 0.15 + 0.7 * dice(id)) / n as f32;
                let (w, lean) = (w * (0.7 + 0.6 * dice(id + 1)), (dice(id + 2) - 0.5) * 0.05);
                s.p.add(Shape::convex_polygon(vec![s.at(x - w * 0.35 + lean, -0.02), s.at(x + w * 0.35 + lean, -0.02), s.at(x + w, 1.02), s.at(x - w, 1.02)], c, Stroke::NONE));
                for b in 0..4 {
                    let y = 0.08 + 0.13 * b as f32 + 0.05 * dice(id + b * 7);
                    let side = if dice(id + b * 3 + 9) > 0.5 { 1.0 } else { -1.0 };
                    let from = s.at(x + lean * (1.0 - y), y);
                    let long = s.r.width() * w * (5.0 + 5.0 * dice(id + b));
                    s.p.line_segment([from, from + vec2(side * long, -long * 0.45)], Stroke::new((w * s.r.width() * 0.35).max(1.0), c));
                }
            }
            let fog = 0.62 + 0.10 * j as f32;
            let l = across(s, 30, |x| fog + 0.02 * (x * 7.0 + s.t * 0.10 + j as f32 * 2.0).sin());
            under(s, &l, rgb(0x2a5a52).gamma_multiply(0.0), rgb(0x1d4a42).gamma_multiply(0.30));
        }
        let grass = across(s, 260, |x| 0.955 - 0.03 * dice((x * 260.0) as u32 + 77) + 0.006 * (s.t * 0.8 + x * 30.0).sin());
        under(s, &grass, rgb(0x040b0a), rgb(0x020605));
    }
    for i in 0..s.many(64).max(14) {
        let f = i as f32;
        let q = |a: f32, b: f32| (s.t * a + f * b).sin();
        let mut c = s.at(dice(i * 3) + 0.05 * q(0.21, 1.7) + 0.02 * q(0.53, 0.9), 0.38 + 0.58 * dice(i * 5 + 2) + 0.05 * q(0.17, 2.3) + 0.015 * q(0.71, 1.1));
        // Celles qui sont près de la souris s'en approchent encore.
        if let Some(m) = s.mouse {
            c = c.lerp(m, 0.55 * s.near(c, 260.0));
        }
        let on = smooth(((s.t * (0.10 + 0.08 * dice(i * 7)) + dice(i * 9)).fract() * TAU).sin() * 1.6);
        if on > 0.02 {
            s.glow(c, 24.0 * s.u.max(0.4), beam(rgb(0xd8ff7a), 0.42 * on));
            s.p.circle_filled(c, 1.9 * s.u.max(0.6), rgb(0xf6ffc9).gamma_multiply(on));
        }
    }
}
/// Une grue en papier plié, qui bat des ailes. `flap` : -1 à 1.
fn crane(s: &Scene, c: Pos2, z: f32, dir: f32, flap: f32, tint: Color32, a: f32) {
    let at = |x: f32, y: f32| c + vec2(x * dir, y) * z;
    let shade = |k: f32| mix(tint, rgb(0x2a2f55), k).gamma_multiply(a);
    let tip = -0.75 * flap;
    let poly = |v: Vec<Pos2>, k: f32| {
        // Plis tracés un par un : un contour fermé ferait des épines aux pointes les plus fines.
        for i in 0..v.len() {
            s.p.line_segment([v[i], v[(i + 1) % v.len()]], Stroke::new(0.9, shade((k - 0.25).max(0.0))));
        }
        // Des triangles nus : l'adoucissement d'un polygone allonge aussi les pointes fines.
        let mut m = Mesh::default();
        v.iter().for_each(|p| m.colored_vertex(*p, shade(k)));
        (1..v.len() as u32 - 1).for_each(|i| m.add_triangle(0, i, i + 1));
        s.p.add(m);
    };
    // L'aile du fond, la queue, le corps, le cou et le bec, puis l'aile de devant.
    poly(vec![at(0.12, 0.0), at(-0.42, 0.02), at(-0.10, tip * 0.92 - 0.08)], 0.55);
    poly(vec![at(-0.30, 0.06), at(-0.02, 0.10), at(-1.05, -0.34)], 0.30);
    poly(vec![at(-0.42, 0.02), at(0.0, 0.30), at(0.36, 0.0), at(-0.02, -0.06)], 0.18);
    poly(vec![at(0.12, 0.12), at(0.32, -0.02), at(0.92, -0.42)], 0.08);
    poly(vec![at(0.92, -0.42), at(0.82, -0.34), at(1.12, -0.26)], 0.40);
    poly(vec![at(0.22, 0.02), at(-0.36, 0.04), at(0.02, tip)], 0.0);
}
/// Niveau 15 : un vol de grues en papier au-dessus des nuages, au crépuscule.
pub fn cranes(s: &Scene) {
    s.sky(&[(0.0, rgb(0x1b1f4a)), (0.45, rgb(0x4a3a72)), (0.75, rgb(0x8a5478)), (1.0, rgb(0x5c3c66))]);
    let sun = s.at(0.30, 0.70);
    s.glow(sun, 360.0 * s.u, beam(rgb(0xffb08a), 0.34));
    s.p.circle_filled(sun, 46.0 * s.u, beam(rgb(0xffd9b0), 0.42));
    let bank = |y: f32, v: f32, seed: f32, c: Color32, a: f32| {
        let l = across(s, if s.small { 50 } else { 130 }, |x| {
            // Des bosses rondes, comme des nuages : la valeur absolue d'un sinus.
            let w = x * 5.0 + s.t * v + seed;
            y - 0.045 * (w * 1.3).sin().abs() - 0.030 * (w * 2.9 + 1.0).sin().abs() - 0.014 * (w * 6.1).sin().abs()
        });
        under(s, &l, c.gamma_multiply(a), mix(c, rgb(0x2a1f4a), 0.6).gamma_multiply(a));
    };
    bank(0.76, 0.020, 0.0, rgb(0x9a6a92), 0.55);
    let mut birds: Vec<(f32, u32)> = (0..s.many(26).max(8)).map(|i| (0.25 + 0.75 * dice(i * 3 + 4), i)).collect();
    birds.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (z, i) in birds {
        let speed = 0.016 + 0.026 * z;
        let x = (dice(i * 5) + s.t * speed).rem_euclid(1.3) - 0.15;
        let y = 0.10 + 0.55 * dice(i * 7 + 1) + 0.025 * (s.t * 0.6 * z + i as f32).sin();
        let beat = s.t * (2.2 + 1.8 * (1.0 - z)) + i as f32 * 1.7;
        // Quelques battements, puis elle plane.
        let flap = if (s.t * 0.17 + dice(i * 11)).fract() < 0.6 { beat.sin() } else { 0.45 + 0.08 * beat.sin() };
        let c = s.at(x, y);
        let away = s.mouse.map_or(Vec2::ZERO, |m| (c - m).normalized() * 40.0 * s.near(c, 150.0) * s.u);
        let tint = [rgb(0xfff4ea), rgb(0xffc9b8), rgb(0xc9d4ff), rgb(0xffe3a6)][(i % 4) as usize];
        crane(s, c + away - vec2(0.0, 5.0 * flap * s.u), 66.0 * z * s.u, 1.0, flap, tint, (0.35 + 0.55 * z) * if s.small { 1.0 } else { 0.85 });
    }
    bank(0.90, 0.034, 3.0, rgb(0xb0789a), 0.75);
}
/// Niveau 30 : un ciel d'étoiles que la souris relie en constellations.
pub fn stars(s: &Scene) {
    s.sky(&[(0.0, rgb(0x060a1a)), (0.6, rgb(0x0c1330)), (1.0, rgb(0x141038))]);
    for (x, y, r, c, a) in [(0.25, 0.35, 0.45, 0x3a4cc0, 0.13), (0.75, 0.6, 0.5, 0x7a3aa8, 0.12)] {
        s.glow(s.at(x + 0.02 * (s.t * 0.05).sin(), y), s.r.width() * r, beam(rgb(c), a));
    }
    for i in 0..s.many(150) {
        let a = 0.25 + 0.5 * (s.t * (0.5 + dice(i)) + i as f32).sin().abs();
        s.p.circle_filled(s.at(dice(i * 3 + 500), dice(i * 7 + 900)), 0.8 * s.u.max(0.7), rgb(0xcfdcff).gamma_multiply(a));
    }
    let n = s.many(84).max(22);
    let pts: Vec<(Pos2, f32)> = (0..n)
        .map(|i| {
            let f = i as f32;
            let c = s.at((dice(i * 3 + 7) + 0.030 * (s.t * 0.06 + f).sin() + s.t * 0.0015).rem_euclid(1.0), dice(i * 5 + 3) + 0.030 * (s.t * 0.05 + f * 1.7).cos());
            (c, dice(i * 11))
        })
        .collect();
    let far = 118.0 * s.u.max(0.35) * if s.small { 1.4 } else { 1.0 };
    for (i, (a, _)) in pts.iter().enumerate() {
        for (b, _) in &pts[i + 1..] {
            let d = a.distance(*b);
            let k = smooth(1.0 - d / far) * 0.45 + smooth(1.0 - d / (far * 1.6)) * 0.9 * s.near(a.lerp(*b, 0.5), 200.0);
            if k > 0.02 {
                s.p.line_segment([*a, *b], Stroke::new(1.1 * s.u.max(0.7), beam(rgb(0x9db8ff), k)));
            }
        }
    }
    for (c, z) in pts {
        let near = s.near(c, 200.0);
        s.glow(c, (7.0 + 9.0 * z + 10.0 * near) * s.u.max(0.45), beam(rgb(0x9fc0ff), 0.35 + 0.4 * near));
        s.p.circle_filled(c, (1.2 + 1.5 * z * z + near) * s.u.max(0.6), rgb(0xf4f8ff));
    }
}

/// Prestige 1 : un soleil rayé, des crêtes en fil de fer, et une route qui file vers l'horizon.
pub fn retro(s: &Scene) {
    let line = 0.60;
    s.sky(&[(0.0, rgb(0x0d0626)), (0.35, rgb(0x2a0c4e)), (line, rgb(0x7a1c6a)), (line + 0.001, rgb(0x10041f)), (1.0, rgb(0x1c0633))]);
    for i in 0..s.many(110) {
        let a = 0.3 + 0.7 * (s.t * (0.6 + dice(i)) + i as f32).sin().abs();
        s.p.circle_filled(s.at(dice(i * 3 + 1), 0.45 * dice(i * 7 + 2)), (0.6 + 0.7 * dice(i)) * s.u.max(0.7), rgb(0xffd9ff).gamma_multiply(a * 0.7));
    }
    let r = s.r.height() * 0.235;
    let c = s.at(0.5, line - 0.115);
    s.glow(c, r * 2.5, beam(rgb(0xff3f8e), 0.30));
    // Le soleil : des bandes de plus en plus écartées vers le bas, qui descendent sans fin.
    let rows = if s.small { 60 } else { 130 };
    let mut m = Mesh::default();
    for k in 0..rows {
        let (a, b) = (k as f32 / rows as f32, (k + 1) as f32 / rows as f32);
        let mid = (a + b) / 2.0;
        if mid > 0.46 {
            let w = (mid - 0.46) / 0.54;
            if ((mid * 9.0 - s.t * 0.16).rem_euclid(1.0)) < 0.14 + 0.42 * w {
                continue;
            }
        }
        let (ya, yb) = (c.y - r + a * 2.0 * r, c.y - r + b * 2.0 * r);
        if ya > s.at(0.0, line).y {
            break;
        }
        let half = |y: f32| (r * r - (y - c.y).powi(2)).max(0.0).sqrt();
        let t = |q: f32| mix(rgb(0xffe07a), rgb(0xff2f8f), q * 1.1);
        let n = m.vertices.len() as u32;
        for (y, q) in [(ya, a), (yb, b)] {
            m.colored_vertex(pos2(c.x - half(y), y), t(q));
            m.colored_vertex(pos2(c.x + half(y), y), t(q));
        }
        m.add_triangle(n, n + 1, n + 2);
        m.add_triangle(n + 1, n + 3, n + 2);
    }
    s.p.add(m);
    // Les crêtes laissent le milieu libre, pour le soleil.
    let ridge = |x: f32| { let d = (x - 0.5).abs(); line - smooth((d - 0.16) * 3.2) * (0.05 + 0.16 * dice((x * 34.0).round() as u32 + 9)) };
    let l = across(s, 34, ridge);
    under(s, &l, rgb(0x2a0a4a), rgb(0x10041f));
    for (k, w) in l.windows(2).enumerate() {
        let g = Stroke::new(1.1 * s.u.max(0.6), rgb(0xff5fd0).gamma_multiply(0.75));
        s.p.line_segment([w[0], w[1]], g);
        if k % 2 == 0 {
            s.p.line_segment([w[1], pos2(w[0].x, s.at(0.0, line).y)], Stroke::new(0.8, rgb(0xff5fd0).gamma_multiply(0.35)));
        }
    }
    let (hor, bot) = (s.at(0.0, line).y, s.r.bottom());
    s.p.rect_filled(Rect::from_min_max(pos2(s.r.left(), hor), s.r.max), 0, rgb(0x12051f).gamma_multiply(if s.bare { 0.3 } else { 1.0 }));
    let neon = rgb(0x4fe3ff);
    for k in 0..26 {
        // Chaque ligne avance vers nous : lentement au loin, vite en bas.
        let z = ((k as f32 + (s.t * 0.9).fract()) / 26.0).powi(3);
        let y = hor + (bot - hor) * z;
        s.p.hline(s.r.x_range(), y, Stroke::new((0.6 + 1.6 * z) * s.u.max(0.6), beam(neon, 0.15 + 0.6 * z.sqrt())));
    }
    for k in -22..=22 {
        let x = s.r.center().x + k as f32 * s.r.width() * 0.018;
        let far = s.r.center().x + k as f32 * s.r.width() * 0.16;
        s.p.line_segment([pos2(x, hor), pos2(far, bot)], Stroke::new(1.1 * s.u.max(0.6), beam(neon, 0.42)));
    }
    s.p.hline(s.r.x_range(), hor, Stroke::new(2.0 * s.u.max(0.6), rgb(0xffb8f0)));
}
/// Prestige 2 : une branche de cerisier devant la lune. Le vent passe, et les pétales s'envolent.
pub fn blossom(s: &Scene) {
    s.sky(&[(0.0, rgb(0x161334)), (0.6, rgb(0x3a2450)), (1.0, rgb(0x6a3a5e))]);
    let moon = s.at(0.66, 0.36);
    let r = s.r.height() * 0.21;
    s.glow(moon, r * 2.6, beam(rgb(0xffe3ee), 0.20));
    s.p.circle_filled(moon, r, rgb(0xfbe9ee).gamma_multiply(if s.bare { 0.25 } else if s.small { 0.95 } else { 0.62 }));
    for (d, k) in [(vec2(-0.35, -0.2), 0.20), (vec2(0.3, 0.25), 0.26), (vec2(0.1, -0.45), 0.13)] {
        s.p.circle_filled(moon + d * r, k * r, rgb(0xe6c6d6).gamma_multiply(if s.bare { 0.1 } else { 0.35 }));
    }
    let gust = |y: f32| 1.0 + 1.4 * smooth((s.t * 0.21 + y * 0.8).sin() * 1.5 - 0.4);
    let sway = 0.006 * (s.t * 0.7).sin() * gust(0.0);
    // La branche : un tracé qui s'affine, et des rameaux.
    let path = |q: f32| vec2(1.04 - 0.72 * q, 0.10 + 0.22 * q + 0.05 * (q * 5.0).sin() + sway * q * 3.0);
    let bark = rgb(0x1a0f1e);
    let limb = |from: Vec2, to: Vec2, w: f32| { s.p.line_segment([s.at(from.x, from.y), s.at(to.x, to.y)], Stroke::new(w * s.u.max(0.35), bark)); s.p.circle_filled(s.at(to.x, to.y), w * 0.48 * s.u.max(0.35), bark); };
    let mut tips: Vec<(Vec2, u32)> = vec![];
    for k in 0..26u32 {
        let q = k as f32 / 26.0;
        limb(path(q), path(q + 1.0 / 26.0), 19.0 * (1.0 - q).powf(0.8) + 2.0);
        if k % 3 == 1 {
            let up = if k % 2 == 0 { 1.0 } else { -1.0 };
            let end = path(q) + vec2(-0.05 - 0.05 * dice(k), up * (0.06 + 0.07 * dice(k * 3)) + sway * 2.0);
            limb(path(q), end, 5.0);
            for j in 0..4 {
                tips.push((path(q) + (end - path(q)) * (0.45 + 0.18 * j as f32), k * 41 + j));
            }
        }
        tips.push((path(q), k * 17 + 900));
    }
    let petal = |c: Pos2, z: f32, a: f32, flat: f32, color: Color32| {
        let (u, v) = (Vec2::angled(a) * z, Vec2::angled(a + PI / 2.0) * z * flat);
        s.p.add(Shape::convex_polygon(vec![c - u, c - u * 0.3 + v * 0.62, c + u * 0.62 + v * 0.5, c + u * 0.80, c + u * 0.62 - v * 0.5, c - u * 0.3 - v * 0.62], color, Stroke::NONE));
    };
    for (t, n) in &tips {
        for f in 0..if s.small { 2 } else { 4 } {
            let id = n * 7 + f;
            let c = s.at(t.x, t.y) + vec2(dice(id) - 0.5, dice(id + 1) - 0.5) * 46.0 * s.u.max(0.35);
            let z = (6.5 + 4.5 * dice(id + 2)) * s.u.max(0.35);
            let tint = mix(rgb(0xffc4dc), rgb(0xffeef5), dice(id + 3)).gamma_multiply(if s.small { 1.0 } else { 0.88 });
            for k in 0..5 {
                let a = k as f32 * TAU / 5.0 + dice(id + 4) * 6.0;
                petal(c + Vec2::angled(a) * z * 0.62, z * 0.62, a, 0.9, tint);
            }
            s.p.circle_filled(c, z * 0.24, rgb(0xff7fae));
        }
    }
    for i in 0..s.many(90).max(20) {
        let fall = 0.030 + 0.035 * dice(i * 3);
        let y = (dice(i * 5) + s.t * fall).rem_euclid(1.15) - 0.08;
        let x = (dice(i * 7 + 1) - s.t * 0.022 * gust(y) + 0.03 * (s.t * 0.9 + i as f32).sin()).rem_euclid(1.12) - 0.06;
        let c = s.at(x, y);
        let blow = s.mouse.map_or(Vec2::ZERO, |m| (c - m).normalized() * 70.0 * s.near(c, 150.0) * s.u);
        // Il tournoie : vu de profil, il devient très fin.
        let flat = (s.t * (1.2 + dice(i * 9)) + i as f32).sin().abs().max(0.15);
        petal(c + blow, (4.0 + 5.0 * dice(i * 11)) * s.u.max(0.4), s.t * (0.5 + dice(i)) + i as f32, flat, mix(rgb(0xffb7d3), rgb(0xffe9f2), dice(i * 13)).gamma_multiply(0.85));
    }
}
/// Prestige 3 : un orage en mer. L'éclair se ramifie, et tout le ciel s'éclaire avec lui.
pub fn storm(s: &Scene) {
    let sea = 0.80;
    // Deux éclairs indépendants ; chacun frappe, tremble, puis s'éteint.
    let strike = |every: f32, shift: f32| pass(s.t, every, 0.85, shift).map(|(k, n)| (if k < 0.12 { 1.0 } else if k < 0.2 { 0.25 } else if k < 0.32 { 0.9 } else { (1.0 - k) * 0.7 }, n));
    let bolts = [(strike(5.3, 1.4), 0.30), (strike(7.9, 4.0), 0.72)];
    let flash = bolts.iter().filter_map(|b| b.0).map(|b| b.0).fold(0.0, f32::max);
    let lit = |c: u32, k: f32| mix(rgb(c), rgb(0x9fb4ff), flash * k);
    s.sky(&[(0.0, lit(0x070a16, 0.16)), (0.5, lit(0x101a30, 0.30)), (sea, lit(0x24344e, 0.34)), (sea + 0.001, lit(0x060d18, 0.12)), (1.0, lit(0x03070e, 0.05))]);
    for (b, x) in bolts {
        let Some((a, n)) = b else { continue };
        let top = s.at(x + 0.22 * (dice(n * 3) - 0.5), 0.10);
        let end = s.at(x + 0.34 * (dice(n * 5 + 1) - 0.5), sea);
        let draw = |from: Pos2, to: Pos2, seed: u32, w: f32, a: f32| -> Vec<Pos2> {
            let mut l = vec![from, to];
            for round in 0..6u32 {
                let mut next = vec![l[0]];
                for (k, p) in l.windows(2).enumerate() {
                    let d = p[1] - p[0];
                    next.push(p[0] + d * 0.5 + d.rot90() * (dice(seed * 97 + round * 31 + k as u32) - 0.5) * 0.44);
                    next.push(p[1]);
                }
                l = next;
            }
            for (wide, c, k) in [(w * 9.0, rgb(0x6f8cff), 0.10), (w * 3.4, rgb(0xa9bcff), 0.28), (w, rgb(0xffffff), 0.95)] {
                s.p.add(Shape::line(l.clone(), Stroke::new(wide * s.u.max(0.35), beam(c, k * a))));
            }
            l
        };
        let main = draw(top, end, n + 1, 2.6, a);
        for j in 0..5u32 {
            let at = main[6 + (dice(n * 13 + j) * 46.0) as usize];
            let to = at + vec2((dice(n * 17 + j) - 0.5) * 0.34 * s.r.width(), (0.10 + 0.16 * dice(n * 19 + j)) * s.r.height());
            draw(at, to, n * 7 + j, 1.1, a * 0.6);
        }
        s.glow(top, s.r.width() * 0.42, beam(rgb(0x8fa6ff), 0.42 * a));
        s.glow(end, s.r.width() * 0.16, beam(rgb(0xcfdaff), 0.50 * a));
        // Son reflet tremble sur l'eau.
        for k in 0..9 {
            let y = sea + 0.012 + 0.020 * k as f32;
            let w = (0.010 + 0.006 * dice(n + k * 3)) * (1.0 + 0.25 * k as f32);
            let c = (end.x - s.r.left()) / s.r.width() + 0.010 * (k as f32 * 2.1 + s.t * 5.0).sin();
            s.p.line_segment([s.at(c - w, y), s.at(c + w, y)], Stroke::new(1.6 * s.u.max(0.5), beam(rgb(0xc9d6ff), a * (0.7 - 0.07 * k as f32))));
        }
    }
    // Les nuages : des boules sombres qui roulent, éclairées du dedans.
    for j in 0..3u32 {
        for i in 0..s.many(22).max(9) {
            let id = i * 13 + j * 331;
            let v = 0.004 + 0.004 * j as f32;
            let x = (dice(id) + s.t * v).rem_euclid(1.3) - 0.15;
            let c = s.at(x, 0.02 + 0.075 * j as f32 + 0.05 * dice(id + 1));
            let r = (90.0 + 95.0 * dice(id + 2)) * s.u;
            let base = if s.bare { Color32::from_black_alpha(18) } else { lit([0x0a0e1a, 0x10162a, 0x182036][2 - j as usize], 0.30 + 0.10 * j as f32) };
            s.glow(c, r * 1.5, base.gamma_multiply(0.92));
        }
    }
    for (j, (y, c)) in [(sea, 0x14263c), (0.86, 0x0b1828), (0.93, 0x050c16)].into_iter().enumerate() {
        let f = j as f32;
        let l = across(s, if s.small { 40 } else { 100 }, |x| y + (0.008 + 0.006 * f) * ((x * (16.0 - 3.0 * f) + s.t * (0.9 + 0.3 * f)).sin() + 0.5 * (x * 31.0 - s.t * 1.3).sin()));
        under(s, &l, lit(c, 0.35).gamma_multiply(if s.bare { 0.3 } else { 0.95 }), lit(0x03070e, 0.05).gamma_multiply(if s.bare { 0.3 } else { 1.0 }));
        s.p.add(Shape::line(l, Stroke::new(1.2 * s.u.max(0.6), beam(rgb(0x9db4e6), 0.16 + 0.4 * flash))));
    }
}
/// Prestige 4 : une galaxie qui tourne sur elle-même, vue de trois quarts.
pub fn galaxy(s: &Scene) {
    s.sky(&[(0.0, rgb(0x04050f)), (1.0, rgb(0x0b0718))]);
    for i in 0..s.many(210) {
        let a = 0.25 + 0.6 * (s.t * (0.4 + dice(i)) + i as f32).sin().abs();
        s.p.circle_filled(s.at(dice(i * 3 + 70), dice(i * 7 + 20)), (0.4 + 0.9 * dice(i * 5).powi(3)) * s.u.max(0.7), rgb(0xdfe6ff).gamma_multiply(a));
    }
    let look = s.mouse.map_or(Vec2::ZERO, |m| (m - s.r.center()) / s.r.size());
    let c = s.at(0.5, 0.5) - look * 26.0 * s.u;
    let (big, flat, tilt) = (s.r.height() * 0.62, 0.44 + 0.06 * look.y, -0.36 + 0.08 * look.x);
    let place = |r: f32, a: f32, h: f32| { let p = vec2(a.cos() * r, a.sin() * r * flat - h); c + vec2(p.x * tilt.cos() - p.y * tilt.sin(), p.x * tilt.sin() + p.y * tilt.cos()) };
    // La poussière des bras, large et douce, puis les étoiles, fines et vives.
    let arm = |i: u32, spread: f32| {
        let q = dice(i * 3 + 1).powf(0.62);
        let r = big * (0.06 + 0.94 * q);
        let turn = (r / big + 0.05).ln() * 2.6 + (i % 3) as f32 * TAU / 3.0;
        let off = (dice(i * 5) + dice(i * 7) - 1.0) * spread;
        // Le centre tourne plus vite que le bord.
        (r, q, turn + off + s.t * 0.055 * (1.35 - 0.7 * q))
    };
    for i in 0..s.many(130).max(40) {
        let (r, q, a) = arm(i + 5000, 0.7);
        let tint = mix(mix(rgb(0xffc48a), rgb(0xb06bff), q * 1.6), rgb(0x3f7dff), (q - 0.5) * 1.8);
        s.glow(place(r, a, 0.0), (30.0 + 56.0 * dice(i * 9)) * s.u, beam(tint, 0.095));
    }
    s.glow(c, big * 0.42, beam(rgb(0xffb878), 0.34));
    s.glow(c, big * 0.17, beam(rgb(0xfff0d8), 0.85));
    for i in 0..if s.small { 420 } else { 1500 } {
        let (r, q, a) = arm(i, 0.95);
        let h = (dice(i * 11) - 0.5) * 34.0 * s.u * (1.0 - q);
        let blink = 0.65 + 0.35 * (s.t * (0.8 + dice(i * 2)) + i as f32).sin();
        let tint = mix(mix(rgb(0xffe2b8), rgb(0xe2b8ff), q * 1.4), rgb(0xa8ccff), (q - 0.45) * 1.8);
        s.p.circle_filled(place(r, a, h), (0.75 + 1.5 * dice(i * 13).powi(4)) * s.u.max(0.55), tint.gamma_multiply(blink * (1.0 - 0.25 * q)));
    }
}
/// Prestige 5 : un trou noir. La lumière du disque passe derrière lui et ressort par-dessus.
pub fn hole(s: &Scene) {
    s.sky(&[(0.0, rgb(0x030308)), (1.0, rgb(0x080512))]);
    let look = s.mouse.map_or(Vec2::ZERO, |m| (m - s.r.center()) / s.r.size());
    let c = s.at(0.5, 0.50) - look * 18.0 * s.u;
    let r = s.r.height() * 0.135;
    // Les étoiles du fond sont repoussées en cercle autour de lui.
    for i in 0..s.many(300) {
        let p = s.at((dice(i * 3 + 41) + s.t * 0.0016).rem_euclid(1.0), dice(i * 7 + 17));
        let d = p - c;
        let l = d.length().max(1.0);
        let bent = l + (r * 1.75).powi(2) / l;
        let at = c + d / l * bent;
        let near = (1.0 - (bent - r * 2.4) / (r * 2.0)).clamp(0.0, 1.0);
        let along = d.rot90() / l * (1.0 + 9.0 * near) * s.u;
        s.p.line_segment([at - along, at + along], Stroke::new((0.7 + 0.6 * dice(i * 5)) * s.u.max(0.7), rgb(0xd6e0ff).gamma_multiply(0.35 + 0.45 * dice(i * 11))));
    }
    s.glow(c, r * 6.5, beam(rgb(0xff8a3a), 0.17));
    let tilt = -0.20 + 0.05 * look.x;
    let heat = |q: f32, side: f32| {
        // Le côté qui vient vers nous est plus vif.
        let hot = mix(mix(rgb(0xfff3dc), rgb(0xffb04a), q * 1.8), rgb(0xc0391a), (q - 0.45) * 1.7);
        (hot, (1.0 - q).powf(0.8) * (0.62 + 0.55 * side))
    };
    let place = |p: Vec2| c + vec2(p.x * tilt.cos() - p.y * tilt.sin(), p.x * tilt.sin() + p.y * tilt.cos());
    let n = if s.small { 60 } else { 170 };
    let rings = if s.small { 9 } else { 22 };
    let grain = |k: usize, j: usize| 0.60 + 0.40 * ((k as f32 / n as f32 * TAU * (3.0 + (j % 4) as f32) - s.t * (2.1 - 0.05 * j as f32) + j as f32 * 1.9).sin());
    // `half` : 1 pour la moitié arrière, vue par-dessus et courbée ; 0 pour l'avant, qui passe devant.
    let disc = |front: bool| {
        for j in 0..rings {
            let q = j as f32 / rings as f32;
            let rad = r * (1.42 + 2.75 * q);
            let w = r * 2.75 / rings as f32 * 1.25;
            let mut m = Mesh::default();
            for k in 0..=n {
                let a = PI * k as f32 / n as f32;
                let (cos, sin) = (a.cos(), a.sin());
                let point = |x: f32| {
                    if front {
                        vec2(cos * x, sin * x * 0.17)
                    } else {
                        // Pliée par la gravité, l'image de l'arrière monte autour de l'ombre.
                        let up = r * (1.16 + 0.62 * (x / r - 1.42) / 2.75);
                        let flat = vec2(cos * x, -sin * x * 0.17);
                        let arch = vec2(cos, -sin) * up;
                        let k = smooth(sin * 1.7) * smooth(1.55 - (x / r - 1.42) * 0.42);
                        flat + (arch - flat) * k
                    }
                };
                let (tint, power) = heat(q, -cos * 0.5 + 0.5);
                let light = beam(tint, (power * grain(k, j) * 0.72).min(1.0));
                m.colored_vertex(place(point(rad)), light);
                m.colored_vertex(place(point(rad + w)), beam(tint, power * 0.10));
            }
            for k in 0..n as u32 * 2 {
                m.add_triangle(k, k + 1, k + 2);
            }
            s.p.add(m);
        }
    };
    disc(false);
    // Un second reflet, mince, sous l'ombre.
    s.p.add(Shape::line((0..=60).map(|k| { let a = PI * k as f32 / 60.0; place(vec2(a.cos(), a.sin()) * r * 1.13) }).collect(), Stroke::new(3.2 * s.u.max(0.4), beam(rgb(0xffb866), 0.55))));
    s.p.circle_filled(c, r, if s.bare { Color32::from_black_alpha(230) } else { Color32::BLACK });
    s.p.circle_stroke(c, r * 1.045, Stroke::new(2.0 * s.u.max(0.4), rgb(0xffe8c4).gamma_multiply(0.9)));
    s.glow(place(vec2(-r * 1.1, 0.0)), r * 1.1, beam(rgb(0xffd9a0), 0.30));
    disc(true);
    for i in 0..s.many(60) {
        // De la matière tombe en spirale.
        let k = (s.t * 0.07 * (0.6 + dice(i)) + dice(i * 3)).fract();
        let rad = r * (5.4 - 3.9 * k);
        let a = dice(i * 5) * TAU + 9.0 * k * k + s.t * 0.05;
        let p = vec2(a.cos() * rad, a.sin() * rad * 0.17);
        if p.y > 0.0 || p.x.abs() > r * 1.3 {
            s.p.circle_filled(place(p), 1.2 * s.u.max(0.6), beam(rgb(0xffd6a0), smooth(k * 5.0) * (1.0 - k)));
        }
    }
}
/// Prestige 6 : un dragon de lumière ondule entre les nuages, parmi des lanternes.
pub fn dragon(s: &Scene) {
    s.sky(&[(0.0, rgb(0x0a0a1f)), (0.55, rgb(0x1b1233)), (1.0, rgb(0x3a1a30))]);
    for i in 0..s.many(120) {
        s.p.circle_filled(s.at(dice(i * 3 + 8), 0.7 * dice(i * 7 + 5)), 0.8 * s.u.max(0.7), rgb(0xffeed6).gamma_multiply(0.2 + 0.5 * (s.t * (0.5 + dice(i)) + i as f32).sin().abs()));
    }
    let lantern = |i: u32, near: bool| {
        let z = if near { 1.0 } else { 0.55 };
        let y = 1.12 - (dice(i * 3 + 1) + s.t * (0.010 + 0.007 * dice(i))).rem_euclid(1.3);
        let c = s.at(dice(i * 5 + 2) + 0.012 * (s.t * 0.4 + i as f32).sin(), y);
        let (w, h) = (13.0 * z * s.u.max(0.4), 17.0 * z * s.u.max(0.4));
        let a = (0.75 + 0.25 * (s.t * 3.1 + i as f32 * 2.0).sin()) * if near { 0.95 } else { 0.6 };
        s.glow(c, h * 4.2, beam(rgb(0xff8a3a), 0.26 * a));
        s.p.add(Shape::convex_polygon(vec![c + vec2(-w * 0.62, -h), c + vec2(w * 0.62, -h), c + vec2(w, -h * 0.2), c + vec2(w * 0.72, h), c + vec2(-w * 0.72, h), c + vec2(-w, -h * 0.2)], mix(rgb(0xe8541e), rgb(0xffc06a), 0.35 + 0.35 * a).gamma_multiply(a), Stroke::NONE));
        s.p.circle_filled(c + vec2(0.0, h * 0.45), w * 0.42, beam(rgb(0xfff0b8), a));
    };
    (0..s.many(20).max(6)).for_each(|i| lantern(i + 100, false));
    let cloud = |y: f32, v: f32, seed: f32, c: Color32, a: f32| {
        let l = across(s, if s.small { 50 } else { 120 }, |x| { let w = x * 4.4 + s.t * v + seed; y - 0.050 * (w * 1.2).sin().abs() - 0.028 * (w * 3.1 + 0.7).sin().abs() });
        under(s, &l, c.gamma_multiply(a), mix(c, rgb(0x120a20), 0.6).gamma_multiply(a));
    };
    cloud(0.80, 0.016, 0.0, rgb(0x4a2c52), 0.55);
    // Le corps suit la trace de la tête : chaque anneau y passe un peu après.
    let trace = |t: f32| s.at(0.5 + 0.40 * (t * 0.21).sin() + 0.09 * (t * 0.47 + 1.0).sin(), 0.44 + 0.23 * (t * 0.29 + 0.6).cos() + 0.07 * (t * 0.83).sin());
    let rings = if s.small { 70 } else { 150 };
    let back = 9.5;
    let at = |k: f32| trace(s.t - back * k);
    let girth = |k: f32| s.u * 19.0 * (0.55 + 0.45 * smooth(k * 9.0)) * (1.0 - k).powf(0.65) + 1.0 * s.u;
    let gold = |k: f32| mix(rgb(0xffd66a), rgb(0xff5a3c), k * 1.2);
    for k in (0..rings).rev() {
        let q = k as f32 / rings as f32;
        let (c, n) = (at(q), at(q + 0.6 / rings as f32));
        let d = (c - n).normalized();
        let g = girth(q);
        let pulse = 0.72 + 0.28 * (q * 26.0 - s.t * 3.4).sin();
        if k % 3 == 0 {
            s.glow(c, g * 3.0, beam(gold(q), 0.09 * pulse));
        }
        // Une crête sur le dos, des écailles sur le flanc.
        let side = d.rot90();
        if k % 2 == 0 && q > 0.03 && q < 0.93 {
            s.p.add(Shape::convex_polygon(vec![c + side * g * 0.7 + d * g * 0.5, c + side * g * 2.0 - d * g * 0.9, c + side * g * 0.7 - d * g * 0.6], beam(rgb(0x5ff2e0), 0.55 * pulse), Stroke::NONE));
        }
        s.p.circle_filled(c, g, mix(gold(q), rgb(0x7a1c2a), 0.35).gamma_multiply(if s.bare { 0.45 } else { 0.9 }));
        s.p.circle_filled(c - side * g * 0.25, g * 0.55, beam(mix(gold(q), rgb(0xfff2c0), 0.55), 0.62 * pulse));
    }
    // Quatre pattes, une queue en flamme.
    for (k, up) in [(0.20f32, 1.0f32), (0.22, -1.0), (0.55, 1.0), (0.57, -1.0)] {
        let (c, d) = (at(k), (at(k) - at(k + 0.02)).normalized());
        let g = girth(k);
        let knee = c - d.rot90() * g * (1.5 + 0.35 * up) - d * g * (0.5 + 0.9 * (s.t * 1.6 + k * 20.0).sin() * up);
        let foot = knee + d * g * 1.3 - d.rot90() * g * 0.6;
        for w in [[c, knee], [knee, foot]] {
            s.p.line_segment(w, Stroke::new(g * 0.42, gold(k)));
        }
        for j in -1..=1 {
            s.p.line_segment([foot, foot + (d + d.rot90() * 0.6 * j as f32) * g * 0.62], Stroke::new(g * 0.14, rgb(0xfff0c8)));
        }
    }
    let (tail, td) = (at(0.99), (at(0.96) - at(1.0)).normalized());
    for j in -2..=2 {
        let dir = -td + td.rot90() * (0.34 * j as f32 + 0.16 * (s.t * 4.0 + j as f32).sin());
        s.p.line_segment([tail, tail + dir * 40.0 * s.u.max(0.35)], Stroke::new(3.4 * s.u.max(0.35), beam(rgb(0x5ff2e0), 0.6)));
    }
    // La tête : museau, mâchoire, cornes, crinière, moustaches et un œil.
    let (h, d) = (at(0.0), (at(0.0) - at(0.012)).normalized());
    let flip = if d.x >= 0.0 { 1.0 } else { -1.0 };
    let g = 25.0 * s.u;
    let q = |x: f32, y: f32| h + (d * x - d.rot90() * y * -flip) * g;
    s.glow(h, g * 5.0, beam(rgb(0xffc45a), 0.34));
    for j in 0..7 {
        let a = j as f32 / 6.0;
        let wave = 0.22 * (s.t * 3.0 + j as f32 * 0.9).sin();
        s.p.add(Shape::line(vec![q(-0.2, -0.75 + 1.3 * a), q(-1.2, -1.05 + 1.7 * a + wave), q(-2.0, -0.9 + 1.5 * a - wave)], Stroke::new(4.2 * s.u.max(0.35), beam(rgb(0x5ff2e0), 0.62))));
    }
    for (x, y) in [(-1.5, -1.75), (-1.0, -1.95)] {
        s.p.add(Shape::line(vec![q(0.0, -0.6), q(-0.55, -1.15), q(x, y)], Stroke::new(3.6 * s.u.max(0.35), rgb(0xfff0c8))));
    }
    s.p.add(Shape::convex_polygon(vec![q(-0.7, -0.75), q(0.35, -0.85), q(1.55, -0.42), q(1.75, -0.05), q(1.3, 0.12), q(-0.6, 0.45)], mix(rgb(0xffd66a), rgb(0xb8331e), 0.25), Stroke::new(1.2, rgb(0xfff0b0))));
    let bite = 0.22 + 0.14 * (s.t * 0.9).sin();
    s.p.add(Shape::convex_polygon(vec![q(-0.4, 0.40), q(1.15, 0.22 + bite), q(1.3, 0.40 + bite), q(0.1, 0.78)], rgb(0xc8481f), Stroke::NONE));
    s.p.circle_filled(q(0.42, -0.42), g * 0.17, rgb(0x10201f));
    s.p.circle_filled(q(0.46, -0.44), g * 0.10, rgb(0x9dfff0));
    for up in [-1.0f32, 1.0] {
        s.p.add(Shape::line((0..=12).map(|k| { let v = k as f32 / 12.0; q(1.4 - 2.9 * v, 0.05 + up * (0.35 + 1.1 * v) + 0.28 * (v * 6.0 - s.t * 3.2 + up).sin() * v) }).collect(), Stroke::new(2.0 * s.u.max(0.4), beam(rgb(0xfff0c8), 0.8))));
    }
    cloud(0.93, 0.030, 2.4, rgb(0x5c3350), 0.80);
    (0..s.many(9).max(3)).for_each(|i| lantern(i, true));
}

/// Forme semée par un fond composé soi-même.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum Motif {
    Bubbles,
    Stars,
    Ribbons,
    Hearts,
    Squares,
    Notes,
}
/// Le fond que l'utilisateur compose.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Mix {
    pub motif: Motif,
    pub count: u16,
    pub size: f32,
    /// Vers où tout va, en degrés : 0 à droite, 90 en haut.
    pub angle: f32,
    pub turn: bool,
    pub glow: f32,
    pub top: crate::theme::Hex,
    pub low: crate::theme::Hex,
    pub one: crate::theme::Hex,
    pub two: crate::theme::Hex,
}
impl Default for Mix {
    fn default() -> Self {
        let h = |n| crate::theme::Hex(rgb(n));
        Self { motif: Motif::Bubbles, count: 60, size: 26.0, angle: 90.0, turn: true, glow: 0.6, top: h(0x141233), low: h(0x3a1d5c), one: h(0x7cc4ff), two: h(0xff8fd0) }
    }
}
pub fn composed(s: &Scene, x: &Mix) {
    s.sky(&[(0.0, x.top.0), (1.0, x.low.0)]);
    let a = x.angle.to_radians();
    let dir = vec2(a.cos(), -a.sin());
    let n = (u32::from(x.count.min(400)) / if s.small { 3 } else { 1 }).max(3);
    let size = x.size.clamp(4.0, 120.0) * s.u.max(0.3);
    if x.motif == Motif::Ribbons {
        for i in 0..(n / 8).clamp(2, 40) {
            let f = i as f32;
            let (y, tint) = (dice(i * 3), mix(x.one.0, x.two.0, dice(i * 5)));
            let l = across(s, if s.small { 40 } else { 90 }, |q| y + 0.10 * (q * (3.0 + 3.0 * dice(i)) + s.t * (0.25 + 0.35 * dice(i * 7)) * if dir.x < 0.0 { 1.0 } else { -1.0 } + f).sin() + 0.04 * (q * 9.0 + s.t * 0.3 + f).sin());
            for (w, k) in [(size * 0.9, 0.05 + 0.10 * x.glow), (size * 0.28, 0.30), (1.4, 0.8)] {
                s.p.add(Shape::line(l.clone(), Stroke::new(w, beam(tint, k * (0.6 + 0.4 * (s.t * 0.7 + f).sin())))));
            }
        }
        return;
    }
    for i in 0..n {
        let depth = 0.35 + 0.65 * dice(i * 3 + 1);
        let v = s.t * 0.035 * depth;
        let wrap = |v: f32| v.rem_euclid(1.2) - 0.1;
        let c = s.at(wrap(dice(i * 5 + 2) + dir.x * v + 0.012 * (s.t * 0.7 + i as f32).sin()), wrap(dice(i * 7 + 3) + dir.y * v + 0.012 * (s.t * 0.6 + i as f32 * 1.3).cos()));
        let z = size * depth * (0.7 + 0.6 * dice(i * 9)) * (1.0 + 0.35 * s.near(c, 140.0));
        let tint = mix(x.one.0, x.two.0, dice(i * 11));
        let turn = if x.turn { s.t * (dice(i * 13) - 0.5) * 1.4 + i as f32 } else { 0.0 };
        if x.glow > 0.02 {
            s.glow(c, z * 1.9, beam(tint, 0.26 * x.glow));
        }
        let ink = tint.gamma_multiply(0.35 + 0.45 * depth);
        let round = |pts: &[(f32, f32)]| -> Vec<Pos2> { let (sin, cos) = turn.sin_cos(); pts.iter().map(|(x, y)| c + vec2(x * cos - y * sin, x * sin + y * cos) * z * 0.5).collect() };
        match x.motif {
            Motif::Bubbles => {
                s.p.circle(c, z * 0.5, ink.gamma_multiply(0.30), Stroke::new((z * 0.05).max(1.0), ink));
                s.p.circle_filled(c + vec2(-0.17, -0.19) * z, z * 0.07, Color32::WHITE.gamma_multiply(0.6));
            }
            Motif::Squares => { s.p.add(Shape::convex_polygon(round(&[(-0.7, -0.7), (0.7, -0.7), (0.7, 0.7), (-0.7, 0.7)]), ink.gamma_multiply(0.35), Stroke::new((z * 0.06).max(1.0), ink))); }
            Motif::Stars => {
                // Cinq branches : cinq triangles et un cœur, car une étoile n'est pas convexe.
                let p = round(&(0..10).map(|k| { let a = k as f32 * PI / 5.0 - PI / 2.0; let r = if k % 2 == 0 { 1.0 } else { 0.42 }; (a.cos() * r, a.sin() * r) }).collect::<Vec<_>>());
                for k in 0..5 {
                    s.p.add(Shape::convex_polygon(vec![p[k * 2], p[(k * 2 + 1) % 10], p[(k * 2 + 9) % 10]], ink, Stroke::NONE));
                }
                s.p.add(Shape::convex_polygon((0..5).map(|k| p[k * 2 + 1]).collect(), ink, Stroke::NONE));
            }
            Motif::Hearts => {
                let curve = |side: f32| round(&(0..=14).map(|k| { let t = PI * k as f32 / 14.0; (side * t.sin().powi(3), -(0.81 * t.cos() - 0.31 * (2.0 * t).cos() - 0.125 * (3.0 * t).cos() - 0.06 * (4.0 * t).cos())) }).collect::<Vec<_>>());
                for side in [-1.0, 1.0] {
                    s.p.add(Shape::convex_polygon(curve(side), ink, Stroke::NONE));
                }
            }
            Motif::Notes => {
                s.p.text(c, Align2::CENTER_CENTER, if i % 2 == 0 { icon::MUSIC_NOTE } else { icon::MUSIC_NOTES }, FontId::new((z * 0.9).round().max(6.0), fill()), ink);
            }
            Motif::Ribbons => {}
        }
    }
    let _ = hue;
}
