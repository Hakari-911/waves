# Waves

Client de bureau pour Spotify, écrit en Rust. App indépendante, ni créée ni approuvée par Spotify. Usage personnel.

- **Compte** : connexion OAuth (PKCE) dans le navigateur, avec ton propre Client ID.
- **Son** : joué par Spotify Soloist (léger, à installer) ou par l'app Spotify (rien à régler, plus lourde), au choix, ou envoyé vers un autre appareil.
- **Assistant Soloist** : repère le fichier téléchargé, vérifie la signature de Spotify, l'installe ou le met à jour, et compte les 90 jours avant l'expiration.
- **Glisser-déposer** : un titre vers une playlist, le bouton + ou le cœur.
- **Ordre des playlists** : à la souris, gardé sur ce PC (Spotify ne permet pas aux apps de le modifier).
- **Arrière-plan** : réduire la fenêtre la change en capsule, la fermer quitte Waves (un réglage permet de garder la musique, avec une icône près de l'horloge). Mini-lecteur en îlot, aussi avec Ctrl+M : une capsule noire au bord de l'écran, qui annonce chaque nouveau titre et s'ouvre en carte sous la souris. Il se glisse le long du haut ou du bas de l'écran.
- **Plein écran** : F11, le bouton du lecteur ou un clic sur la pochette. Échap pour sortir.
- **Thèmes** : 17 couleurs, police et formes. Importe un `.json` de Waves ou un `color.ini` de Spicetify (pas le CSS).
- **Vidéos** : un lien ou un fichier devient une playlist (yt-dlp pour les liens, empreinte sonore envoyée à Shazam).

```powershell
cargo run --release              # lancer
cargo run --release -- --demo    # essayer sans compte
cargo test                       # essais ; ajouter « -- --ignored » pour ceux qui utilisent Internet
```

Au premier lancement, il se copie dans `%LOCALAPPDATA%\Programs\Waves` et crée ses raccourcis. Ouvrir une version plus récente remplace l'ancienne.

Les mises à jour viennent d'un dépôt Git privé (`WAVES_DEPOT`), lu avec Git et sa connexion déjà gardée par Windows. `.\publier.ps1 1.1.0 "Ce qui change"` compile et publie une version.

Les paroles de LRCLIB sont contraires aux règles de Spotify (Developer Policy, III.5) : usage personnel seulement. `--no-default-features` les retire.

`WavesMusic.exe` se suffit à lui-même : le composant Visual C++ est intégré (`.cargo/config.toml`).

Si Windows signale `LNK1104`, choisis un dossier de sortie au chemin court avec `CARGO_TARGET_DIR`.

Licence : GPL-3.0-or-later (imposée par `songrec-lib`, qui calcule l'empreinte sonore).
