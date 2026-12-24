//! Journal des versions. `CHANGELOG.md` sert à la fois à GitHub et à la page « Update log ».

const TEXT: &str = include_str!("../CHANGELOG.md");

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Added,
    Changed,
    Fixed,
    Removed,
}
impl Kind {
    pub const ALL: [(Kind, &str); 4] = [(Kind::Added, "Ajouté"), (Kind::Changed, "Modifié"), (Kind::Fixed, "Corrigé"), (Kind::Removed, "Retiré")];
    pub fn name(self) -> &'static str {
        Self::ALL.iter().find(|k| k.0 == self).map_or("", |k| k.1)
    }
}
#[derive(Debug, PartialEq)]
pub struct Entry {
    pub version: &'static str,
    pub date: &'static str,
    pub title: &'static str,
    pub parts: Vec<(Kind, Vec<&'static str>)>,
}
/// De la plus récente à la plus ancienne. Lu une seule fois.
pub fn entries() -> &'static [Entry] {
    static ALL: std::sync::OnceLock<Vec<Entry>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| parse(TEXT))
}
fn parse(text: &'static str) -> Vec<Entry> {
    let mut out: Vec<Entry> = vec![];
    for l in text.lines().map(str::trim) {
        if let Some(s) = l.strip_prefix("<summary><b>").and_then(|s| s.strip_suffix("</summary>")) {
            let (version, rest) = s.split_once("</b>").unwrap_or((s, ""));
            let mut p = rest.split('·').map(str::trim).skip(1);
            out.push(Entry { version, date: p.next().unwrap_or(""), title: p.next().unwrap_or(""), parts: vec![] });
        } else if let (Some(name), Some(e)) = (l.strip_prefix("### "), out.last_mut()) {
            if let Some((k, _)) = Kind::ALL.iter().find(|k| k.1 == name) {
                e.parts.push((*k, vec![]));
            }
        } else if let (Some(item), Some(p)) = (l.strip_prefix("- "), out.last_mut().and_then(|e| e.parts.last_mut())) {
            p.1.push(item);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::install::{VERSION, number};
    #[test]
    fn chaque_version_a_son_journal() {
        let all = entries();
        assert_eq!(all[0].version, VERSION, "écris le journal de la version avant de la publier");
        for e in all {
            assert!(number(e.version).is_some() && !e.date.is_empty() && !e.title.is_empty(), "{}", e.version);
            assert!(!e.parts.is_empty() && e.parts.iter().all(|p| !p.1.is_empty()), "{} : une partie est vide", e.version);
        }
        assert!(all.windows(2).all(|w| number(w[0].version) > number(w[1].version)), "de la plus récente à la plus ancienne");
        // Rien n'est perdu : autant de lignes et de titres que dans le fichier.
        let count = |p: &str| TEXT.lines().filter(|l| l.starts_with(p)).count();
        assert_eq!(all.iter().flat_map(|e| &e.parts).map(|p| p.1.len()).sum::<usize>(), count("- "));
        assert_eq!(all.iter().map(|e| e.parts.len()).sum::<usize>(), count("### "));
        assert_eq!((all.len(), count("</details>")), (count("<details"), all.len()));
    }
}
