//! Disposition de la fenêtre : de quel côté va chaque bloc, et l'ordre de ce qu'ils contiennent.
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}
impl Side {
    /// En colonne plutôt qu'en ligne.
    pub fn tall(self) -> bool {
        matches!(self, Side::Left | Side::Right)
    }
}
/// Un bloc de la fenêtre que l'on peut déplacer. La page prend toute la place qui reste.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Block {
    Search,
    Rail,
    Library,
    Player,
    Page,
}
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum Icon {
    Home,
    Search,
    Liked,
    Albums,
    Queue,
    Video,
    Recap,
    /// Ce qui vient après est poussé à l'autre bout de la barre.
    Gap,
    Themes,
    Settings,
}
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum Part {
    Resume,
    Playlists,
    Tracks,
    Artists,
}
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum Tool {
    Queue,
    Devices,
    Mini,
    Volume,
    Full,
}
/// Une liste dont on change l'ordre, et dont on cache des éléments.
pub type Order<T> = Vec<(T, bool)>;

pub const ICONS: [Icon; 10] = [Icon::Home, Icon::Search, Icon::Liked, Icon::Albums, Icon::Queue, Icon::Video, Icon::Recap, Icon::Gap, Icon::Themes, Icon::Settings];
pub const PARTS: [Part; 4] = [Part::Resume, Part::Playlists, Part::Tracks, Part::Artists];
pub const TOOLS: [Tool; 5] = [Tool::Queue, Tool::Devices, Tool::Mini, Tool::Volume, Tool::Full];

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Layout {
    /// En haut ou en bas.
    pub search: Side,
    pub player: Side,
    /// N'importe quel côté.
    pub rail: Side,
    /// À gauche ou à droite.
    pub library: Side,
    /// Du même côté que les playlists, la barre d'icônes est entre elles et la page.
    pub rail_inside: bool,
    /// Titre en cours à droite du lecteur, boutons à gauche.
    pub swapped: bool,
    pub icons: Order<Icon>,
    pub home: Order<Part>,
    pub tools: Order<Tool>,
}
fn all<T: Copy>(l: &[T]) -> Order<T> {
    l.iter().map(|x| (*x, true)).collect()
}
impl Default for Layout {
    fn default() -> Self {
        Self { search: Side::Top, player: Side::Bottom, rail: Side::Left, library: Side::Left, rail_inside: false, swapped: false, icons: all(&ICONS), home: all(&PARTS), tools: all(&TOOLS) }
    }
}
impl Layout {
    /// Répare une disposition venue d'un fichier : rien en double, rien d'oublié, des côtés permis.
    pub fn sanitize(&mut self) {
        fn fix<T: Copy + PartialEq>(l: &mut Order<T>, full: &[T]) {
            let mut seen: Vec<T> = vec![];
            l.retain(|(x, _)| !seen.contains(x) && { seen.push(*x); true });
            // Un nouveau venu se range après celui qui le précède d'habitude, pas tout au bout.
            for (n, x) in full.iter().enumerate().filter(|(_, x)| !seen.contains(x)) {
                let at = full[..n].iter().rev().find_map(|b| l.iter().position(|y| y.0 == *b)).map_or(0, |i| i + 1);
                l.insert(at, (*x, true));
            }
        }
        fix(&mut self.icons, &ICONS);
        fix(&mut self.home, &PARTS);
        fix(&mut self.tools, &TOOLS);
        if self.search.tall() {
            self.search = Side::Top;
        }
        if self.player.tall() {
            self.player = Side::Bottom;
        }
        if !self.library.tall() {
            self.library = Side::Left;
        }
    }
    /// Icônes montrées, avant puis après l'espace. Sans espace, tout est dans le premier groupe.
    pub fn groups(&self) -> (Vec<Icon>, Vec<Icon>) {
        let shown: Vec<Icon> = self.icons.iter().filter(|x| x.1).map(|x| x.0).collect();
        match shown.iter().position(|x| *x == Icon::Gap) {
            Some(n) => (shown[..n].to_vec(), shown[n + 1..].to_vec()),
            None => (shown, vec![]),
        }
    }
    pub fn rail_shown(&self) -> bool {
        self.icons.iter().any(|(x, on)| *on && *x != Icon::Gap)
    }
    /// La même disposition, avec `block` posé là où pointe la souris. `x` et `y` : de 0 à 1 dans la fenêtre.
    pub fn drop(&self, block: Block, x: f32, y: f32) -> Self {
        let mut l = self.clone();
        let row = if y < 0.5 { Side::Top } else { Side::Bottom };
        let (side, deep) = if x < 0.5 { (Side::Left, x) } else { (Side::Right, 1.0 - x) };
        match block {
            Block::Search => l.search = row,
            Block::Player => l.player = row,
            Block::Library => {
                l.library = side;
                if l.rail == side {
                    l.rail_inside = deep < 0.10;
                }
            }
            Block::Rail => {
                // La fenêtre est plus large que haute : à distance égale, le haut et le bas sont plus près.
                l.rail = if deep * 1.5 <= y.min(1.0 - y) { side } else { row };
                l.rail_inside = l.rail == l.library && deep > 0.16;
            }
            Block::Page => {}
        }
        l
    }
    /// Place de chaque bloc dans une fenêtre d'un sur un, pour la maquette. `[gauche, haut, droite, bas]`
    pub fn sketch(&self, library: bool) -> Vec<(Block, [f32; 4])> {
        let (mut free, mut out) = ([0.0, 0.0, 1.0, 1.0f32], vec![]);
        for (b, side) in self.order(library) {
            let size = match (b, side.tall()) { (Block::Library, _) => 0.20, (Block::Rail, true) => 0.06, (Block::Player, _) => 0.14, (Block::Rail, false) => 0.09, _ => 0.09 };
            let mut r = free;
            match side {
                Side::Left => (r[2], free[0]) = (free[0] + size, free[0] + size),
                Side::Right => (r[0], free[2]) = (free[2] - size, free[2] - size),
                Side::Top => (r[3], free[1]) = (free[1] + size, free[1] + size),
                Side::Bottom => (r[1], free[3]) = (free[3] - size, free[3] - size),
            }
            out.push((b, r));
        }
        out.push((Block::Page, free));
        out
    }
    /// Blocs dans l'ordre où on les pose, du bord vers le centre. Les lignes d'abord, puis les colonnes.
    pub fn order(&self, library: bool) -> Vec<(Block, Side)> {
        let mut rows = vec![];
        // La recherche reste tout en haut, là où la barre de la fenêtre peut s'y fondre ; tout en bas, c'est la barre d'icônes.
        for (b, s) in [(Block::Search, self.search), (Block::Player, self.player)] {
            if s == Side::Top { rows.push((b, s)) }
        }
        if self.rail_shown() && !self.rail.tall() {
            rows.push((Block::Rail, self.rail));
        }
        for (b, s) in [(Block::Player, self.player), (Block::Search, self.search)] {
            if s == Side::Bottom { rows.push((b, s)) }
        }
        let rail = (self.rail_shown() && self.rail.tall()).then_some((Block::Rail, self.rail));
        let lib = library.then_some((Block::Library, self.library));
        rows.extend(if self.rail_inside { [lib, rail] } else { [rail, lib] }.into_iter().flatten());
        rows
    }
}

/// Dispositions toutes prêtes. Le booléen : la colonne des playlists est montrée.
pub fn presets() -> Vec<(&'static str, Layout, bool)> {
    let base = Layout::default;
    let mut dock = Layout { rail: Side::Bottom, ..base() };
    dock.icons.iter_mut().for_each(|x| x.1 = x.0 != Icon::Gap);
    let mut bare = Layout { rail: Side::Bottom, ..dock.clone() };
    bare.icons.iter_mut().for_each(|x| x.1 = matches!(x.0, Icon::Home | Icon::Search | Icon::Liked | Icon::Queue | Icon::Settings));
    bare.tools.iter_mut().for_each(|x| x.1 = matches!(x.0, Tool::Volume | Tool::Full));
    bare.home.iter_mut().for_each(|x| x.1 = matches!(x.0, Part::Resume | Part::Playlists));
    vec![
        ("Classique", base(), true),
        ("Miroir", Layout { rail: Side::Right, library: Side::Right, swapped: true, ..base() }, true),
        ("Dock", dock, true),
        ("Tout en haut", Layout { player: Side::Top, ..base() }, true),
        ("Encadré", Layout { library: Side::Right, ..base() }, true),
        ("Épuré", bare, false),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rien_ne_se_chevauche() {
        for rail in [Side::Left, Side::Right, Side::Top, Side::Bottom] {
            for (search, player) in [(Side::Top, Side::Bottom), (Side::Top, Side::Top), (Side::Bottom, Side::Bottom), (Side::Bottom, Side::Top)] {
                for (library, inside, shown) in [(Side::Left, false, true), (Side::Left, true, true), (Side::Right, false, true), (Side::Right, true, false)] {
                    let l = Layout { rail, search, player, library, rail_inside: inside, ..Default::default() };
                    let s = l.sketch(shown);
                    assert_eq!(s.len(), if shown { 5 } else { 4 });
                    let area: f32 = s.iter().map(|(_, r)| (r[2] - r[0]) * (r[3] - r[1])).sum();
                    assert!((area - 1.0).abs() < 1e-4, "toute la fenêtre est remplie, une seule fois : {area}");
                    let page = s.last().unwrap().1;
                    assert!(page[2] - page[0] > 0.6 && page[3] - page[1] > 0.5);
                }
            }
        }
    }
    #[test]
    fn chaque_cote_se_vise() {
        let l = Layout::default();
        assert_eq!([(0.02, 0.5), (0.98, 0.5), (0.5, 0.03), (0.5, 0.97)].map(|(x, y)| l.drop(Block::Rail, x, y).rail), [Side::Left, Side::Right, Side::Top, Side::Bottom]);
        assert!(l.drop(Block::Rail, 0.22, 0.5).rail_inside && !l.drop(Block::Rail, 0.02, 0.5).rail_inside);
        assert_eq!((l.drop(Block::Player, 0.5, 0.1).player, l.drop(Block::Library, 0.9, 0.5).library), (Side::Top, Side::Right));
        // Lâché à sa place, rien ne change.
        for (b, r) in l.sketch(true) {
            assert_eq!(l.drop(b, (r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0), l, "{b:?}");
        }
    }
    #[test]
    fn fichier_abime_repare() {
        let mut l: Layout = serde_json::from_str(r#"{"search":"Left","icons":[["Queue",false],["Queue",true],["Home",true]]}"#).unwrap();
        l.sanitize();
        let at = |i: Icon| l.icons.iter().position(|x| x.0 == i).unwrap();
        assert_eq!((l.search, l.icons.len(), l.icons[0]), (Side::Top, 10, (Icon::Queue, false)));
        assert!(at(Icon::Queue) < at(Icon::Home) && at(Icon::Home) + 1 == at(Icon::Search) && at(Icon::Video) + 1 == at(Icon::Recap) && at(Icon::Themes) + 1 == at(Icon::Settings), "{:?}", l.icons);
        for (_, mut p, _) in presets() {
            let before = p.clone();
            p.sanitize();
            assert_eq!(p, before);
            assert_eq!(serde_json::from_str::<Layout>(&serde_json::to_string(&p).unwrap()).unwrap(), p);
        }
    }
    #[test]
    fn groupes_de_la_barre() {
        let mut l = Layout::default();
        let (a, b) = l.groups();
        assert_eq!((a.len(), b), (7, vec![Icon::Themes, Icon::Settings]));
        l.icons[7].1 = false;
        assert_eq!((l.groups().0.len(), l.groups().1.len()), (9, 0));
        l.icons.iter_mut().for_each(|x| x.1 = x.0 == Icon::Gap);
        assert!(!l.rail_shown() && l.order(true).iter().all(|x| x.0 != Block::Rail));
    }
}
