//! Icône près de l'horloge : garde Waves à portée de main quand la fenêtre est fermée.
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Click {
    Open,
    Mini,
    Toggle,
    Next,
    Previous,
    Quit,
}
const ITEMS: [(&str, Click); 6] = [("lecture", Click::Toggle), ("suivant", Click::Next), ("precedent", Click::Previous), ("mini", Click::Mini), ("ouvrir", Click::Open), ("quitter", Click::Quit)];

pub struct Tray {
    icon: TrayIcon,
    title: MenuItem,
    toggle: MenuItem,
    shown: (String, bool),
    mini: MenuItem,
}
fn which(id: &MenuId) -> Option<Click> {
    ITEMS.iter().find(|(k, _)| *id == *k).map(|x| x.1)
}

impl Tray {
    /// `None` si Windows refuse l'icône : fermer la fenêtre quittera alors l'app, pour ne jamais la rendre introuvable.
    pub fn new(send: impl Fn(Click) + Send + Sync + Clone + 'static) -> Option<Self> {
        let item = |id: &str, text: &str| MenuItem::with_id(id, text, true, None);
        let title = MenuItem::new("Rien en lecture", false, None);
        let toggle = item("lecture", "Lecture");
        let mini = item("mini", "Mini-lecteur");
        let menu = Menu::new();
        menu.append_items(&[
            &title,
            &PredefinedMenuItem::separator(),
            &toggle,
            &item("suivant", "Titre suivant"),
            &item("precedent", "Titre précédent"),
            &PredefinedMenuItem::separator(),
            &mini,
            &item("ouvrir", "Ouvrir Waves"),
            &PredefinedMenuItem::separator(),
            &item("quitter", "Quitter"),
        ])
        .ok()?;
        let icon = Icon::from_rgba(crate::icon_rgba(32), 32, 32).ok()?;
        let icon = TrayIconBuilder::new().with_menu(Box::new(menu)).with_menu_on_left_click(false).with_tooltip("Waves").with_icon(icon).build().ok()?;
        let on_menu = send.clone();
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
            if let Some(c) = which(&e.id) {
                on_menu(c);
            }
        })));
        TrayIconEvent::set_event_handler(Some(move |e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                send(Click::Open);
            }
        }));
        Some(Self { icon, title, toggle, shown: Default::default(), mini })
    }
    /// Grise « Mini-lecteur » quand la capsule est éteinte.
    pub fn allow_mini(&self, on: bool) {
        if self.mini.is_enabled() != on {
            self.mini.set_enabled(on);
        }
    }
    pub fn update(&mut self, song: &str, playing: bool) {
        if self.shown.0 == song && self.shown.1 == playing {
            return;
        }
        self.shown = (song.into(), playing);
        let tip = if song.is_empty() { "Waves".to_owned() } else { format!("Waves\n{}", short(song, 110)) };
        let _ = self.icon.set_tooltip(Some(tip));
        self.title.set_text(if song.is_empty() { "Rien en lecture".to_owned() } else { short(song, 60).replace('&', "&&") });
        self.toggle.set_text(if playing { "Pause" } else { "Lecture" });
    }
}
/// Windows coupe les bulles à 127 caractères.
fn short(t: &str, max: usize) -> String {
    if t.chars().count() <= max { t.into() } else { t.chars().take(max - 1).chain(['…']).collect() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chaque_entree_a_son_action() {
        for (id, c) in ITEMS {
            assert_eq!(which(&MenuId::new(id)), Some(c));
        }
        assert_eq!(which(&MenuId::new("autre")), None);
        assert_eq!(short("été", 3), "été");
        assert_eq!(short("étés", 3), "ét…");
    }
}
