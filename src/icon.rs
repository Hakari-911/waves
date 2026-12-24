/// Logo de Waves : un carré noir arrondi et deux vagues blanches. Mesures en fraction de la taille.
/// Sert au fichier .exe, à la fenêtre et à l'intérieur de l'app.
const LOGO_ROUND: f32 = 0.24;
const WAVE_HALF: f32 = 0.31;
const WAVE_THICK: f32 = 0.075;

/// Point de la vague `i` (0 en haut, 1 en bas) pour `u` allant de 0 à 1, depuis le centre du logo.
/// D'après le croquis de l'utilisateur : une bosse, puis un creux, et la vague du bas un peu plus à droite.
fn wave_point(i: usize, u: f32) -> (f32, f32) {
    let side = i as f32 - 0.5;
    ((u * 2.0 - 1.0) * WAVE_HALF + side * 0.05, side * 0.3 - (u * std::f32::consts::TAU).sin() * 0.105)
}

fn icon_rgba(n: usize) -> Vec<u8> {
    // Les vagues sont des courbes : on mesure la distance au tracé, point par point.
    let line: Vec<(f32, f32)> = (0..2).flat_map(|i| (0..=64).map(move |k| wave_point(i, k as f32 / 64.0))).collect();
    let inner = 0.49 - LOGO_ROUND;
    let mut rgba = Vec::with_capacity(n * n * 4);
    for y in 0..n {
        for x in 0..n {
            let (u, v) = ((x as f32 + 0.5) / n as f32 - 0.5, (y as f32 + 0.5) / n as f32 - 0.5);
            let q = (u.abs() - inner).max(0.0).hypot((v.abs() - inner).max(0.0));
            let shape = ((LOGO_ROUND - q) * n as f32 + 0.5).clamp(0.0, 1.0);
            let d = line.iter().map(|p| (u - p.0).hypot(v - p.1)).fold(f32::MAX, f32::min);
            let white = ((WAVE_THICK / 2.0 - d) * n as f32 + 0.5).clamp(0.0, 1.0);
            let c = (white * 255.0) as u8;
            rgba.extend([c, c, c, (shape * 255.0) as u8]);
        }
    }
    rgba
}
