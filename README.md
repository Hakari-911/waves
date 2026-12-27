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

## Update log

<!-- journal -->

<details open>
<summary><b>1.15.0</b> · 27 décembre 2026 · Paroles des versions slowed</summary>

### Ajouté
- Les versions slowed, extra slowed, super slowed, reverb, sped up et nightcore montrent les paroles de l'original, à leur vitesse
- Un chrono en bas du plein écran cale les paroles : clique dessus, puis sur la phrase que tu entends. Waves s'en souvient pour ce titre
- Un remix sans paroles à lui montre celles de l'original, à caler avec le chrono

</details>
<details>
<summary><b>1.14.0</b> · 27 décembre 2026 · Égaliseur</summary>

### Ajouté
- Un égaliseur à dix bandes dans Paramètres, Égaliseur : une courbe dont on tire les points, et dix sons tout prêts (Basses, Voix, Rock, Électro, Rap, Nuit…)
- Il ne règle que la musique de ce PC, avec Soloist comme avec l'app Spotify, et suit la baisse du son pendant les voix Discord
- « À moi » retient ton dernier réglage fait à la main

</details>
<details>
<summary><b>1.13.1</b> · 27 décembre 2026 · La pochette au centre du vinyle</summary>

### Modifié
- Le centre du vinyle porte la pochette, qui tourne avec lui. Son centre est juste sur le bord de l'album, donc on en voit la moitié

</details>
<details>
<summary><b>1.13.0</b> · 27 décembre 2026 · Vinyle, vagues en rythme, bilan et paroles traduites</summary>

### Ajouté
- Un vinyle qui tourne à côté de la pochette, en plein écran, aux couleurs de l'album. Il ralentit en pause
- Les vagues du plein écran peuvent suivre les graves, les voix et les aigus de la musique
- Page « Bilan » : temps d'écoute, titres et artistes préférés par semaine, mois, année ou depuis toujours, et les préférés que Spotify calcule
- Traduction sous chaque ligne de paroles, en six langues
- Un bouton pour chacun en bas du plein écran, et leurs réglages dans Paramètres, Plein écran

### Modifié
- Une nouvelle icône prend sa place habituelle dans une barre déjà rangée, au lieu d'aller tout au bout

</details>
<details>
<summary><b>1.12.0</b> · 27 décembre 2026 · Mises à jour annoncées tout de suite</summary>

### Ajouté
- Un bouton « Mettre à jour » apparaît en haut de toutes les pages dès qu'une version sort, sans relancer Waves

### Modifié
- Waves cherche une nouvelle version toutes les 2 minutes, et quand tu reviens dessus, au lieu de toutes les 6 heures. Il se fait plus discret pendant un jeu

### Corrigé
- Une coupure d'Internet n'efface plus l'annonce d'une version déjà trouvée

</details>
<details>
<summary><b>1.11.0</b> · 27 décembre 2026 · Capsule désactivable</summary>

### Ajouté
- « Utiliser la capsule » dans Paramètres, Capsule. Éteinte, elle ne s'ouvre plus : Waves se réduit normalement dans la barre des tâches, et démarre rangé près de l'horloge avec Windows

</details>
<details>
<summary><b>1.10.0</b> · 27 décembre 2026 · Disposition au choix</summary>

### Ajouté
- Page « Disposition » dans Paramètres : une maquette de Waves dont on attrape les blocs pour les poser ailleurs
- Recherche et lecteur en haut ou en bas, barre d'icônes sur n'importe quel côté, playlists à gauche ou à droite
- Changer l'ordre des icônes, des sections de l'accueil et des boutons du lecteur, ou les cacher
- Six dispositions toutes prêtes : Classique, Miroir, Dock, Tout en haut, Encadré et Épuré

### Modifié
- Avec l'effet de verre, la goutte de la barre d'icônes coule aussi quand la barre est couchée

</details>
<details>
<summary><b>1.9.0</b> · 27 décembre 2026 · Barre du haut au choix</summary>

### Ajouté
- La barre du haut est optionnelle : à part, fondue à côté de la recherche, ou cachée jusqu'à ce que la souris touche le haut de la fenêtre
- Trois styles de boutons : ronds à droite, ronds à gauche, ou symboles de Windows
- La barre peut être noire ou aux couleurs du thème

</details>
<details>
<summary><b>1.8.0</b> · 27 décembre 2026 · Raccourcis, ordre des titres et couleurs</summary>

### Ajouté
- Changer les titres de place dans tes playlists : à la souris, par le menu du titre (monter, descendre, premier, dernier) ou avec Alt + Maj + ↑ ↓
- Les raccourcis clavier de Spotify, et les flèches pour se déplacer dans une liste. Tous sont dans Paramètres, Version et aide
- On peut cacher la colonne des playlists (Alt + Maj + L)
- Couleurs du thème : une maquette de Waves où l'on touche ce qu'on veut changer, avec la palette à côté
- Une seule couleur, au choix ou tirée de la pochette, peut recolorer tout le thème
- Annuler et refaire dans les couleurs (Ctrl + Z, Ctrl + Y), et un avertissement quand les textes se lisent mal
- Réglage pour relancer la musique toute seule à l'ouverture de Waves, coupé au départ
- La fenêtre s'agrandit et reprend sa taille avec une animation

### Modifié
- Ctrl + F filtre la liste ouverte, comme dans Spotify. La recherche reste sur Ctrl + K

### Corrigé
- Après une fermeture, la musique reprend là où elle s'était arrêtée : Waves surveille le départ et corrige s'il repart du début
- À la fermeture, le lecteur est mis en pause avant d'être coupé : Spotify ne croit plus qu'il joue encore

</details>
<details>
<summary><b>1.7.0</b> · 27 décembre 2026 · Barre liquide et vagues d'album</summary>

### Ajouté
- Avec l'effet de verre, la barre d'icônes devient deux plaques de verre. Une goutte coule vers la page choisie : elle s'étire, grossit les icônes en passant, puis se tasse en arrivant
- Une deuxième goutte, plus légère, suit la souris
- Les mêmes gouttes dans la liste des playlists

### Modifié
- En plein écran et en veille, les trois vagues du bas et la barre d'avancement prennent les couleurs de la pochette, comme le fond, et changent en douceur d'un titre à l'autre

</details>
<details>
<summary><b>1.6.0</b> · 27 décembre 2026 · Verre liquide</summary>

### Ajouté
- Thème « Verre liquide » : panneaux, boutons et lecteur translucides, bords qui accrochent la lumière, sur un fond coloré qui bouge lentement
- Réglage « Effet de verre » dans Thèmes, Police et formes, de 0 à 100 % : il marche avec tous les thèmes, clairs ou sombres

</details>
<details>
<summary><b>1.5.1</b> · 26 décembre 2026 · Lecture plus sûre au démarrage</summary>

### Corrigé
- « Spotify ne trouve pas ce contenu » pouvait s'afficher au lancement d'un titre, alors que c'était le lecteur qui n'était pas encore prêt. Waves le réveille et réessaie tout seul
- Après une longue pause, lecture, suivant et précédent relancent la musique au lieu d'afficher une erreur
- Si une playlist refuse de démarrer, ses titres déjà connus sont joués directement
- Si rien ne marche, Waves garde ta place dans le titre : il suffit d'appuyer de nouveau sur lecture

</details>
<details>
<summary><b>1.5.0</b> · 24 décembre 2026 · Succès et rangs</summary>

### Ajouté
- 25 succès à débloquer en utilisant Waves, dont 5 secrets
- Deux rangs qui montent par étapes, de Bronze I à Légende III : temps d'écoute et titres écoutés
- La capsule, ou la grande fenêtre, annonce chaque succès avec sa médaille, jamais pendant un jeu
- Page « Succès » dans Paramètres, avec de quoi couper les annonces, couper le comptage ou tout effacer

</details>
<details>
<summary><b>1.4.1</b> · 24 décembre 2026 · Veille sur tous les écrans</summary>

### Modifié
- L'écran de veille s'ouvre sur tous les écrans à la fois. Paramètres, Plein écran, permet toujours d'en choisir un seul

### Corrigé
- En veille, une souris immobile n'allume plus la ligne de paroles sous elle

</details>

<details>
<summary><b>1.4.0</b> · 24 décembre 2026 · Capsule sur mesure</summary>

### Ajouté
- Page « Capsule » dans Paramètres, avec un aperçu en direct : couleur, opacité, échelle, largeur, et ce qu'elle montre
- La capsule peut prendre la couleur du thème, de la pochette, ou la tienne
- Les titres trop longs défilent dans la capsule
- Un lien Spotify collé dans la recherche, ou avec Ctrl+V n'importe où dans Waves, ouvre le titre, l'album, l'artiste ou la playlist

### Modifié
- On peut empêcher la capsule de s'élargir à chaque nouveau titre

</details>
<details>
<summary><b>1.3.0</b> · 24 décembre 2026 · Update log</summary>

### Ajouté
- Page « Update log » dans Paramètres : une case à ouvrir par version, avec ce qui a été ajouté, modifié, corrigé et retiré
- Le même journal sur la page GitHub de Waves

### Modifié
- Après une mise à jour, Paramètres s'ouvre directement sur l'Update log

### Retiré
- Les « Nouveautés » de la page Version et aide, remplacées par l'Update log

</details>

<details>
<summary><b>1.2.0</b> · 24 décembre 2026 · Jeux et écran de veille</summary>

### Ajouté
- Une playlist par jeu : elle se lance quand tu ouvres le jeu
- Bouton + dans la capsule, pour ranger le titre en cours dans une playlist
- Écran de veille musical, après un moment sans toucher au PC, sur l'écran de ton choix

### Modifié
- Les Paramètres sont rangés en pages

</details>

<details>
<summary><b>1.1.0</b> · 24 décembre 2026 · Discord, reprise et démarrage</summary>

### Ajouté
- La musique baisse quand quelqu'un parle sur Discord
- Waves reprend le dernier titre, là où tu t'étais arrêté
- Démarrage avec Windows, en capsule
- Pendant un jeu en plein écran, la capsule rentre à moitié dans le bord de l'écran

### Modifié
- Sans réseau au démarrage, Waves réessaie tout seul

</details>

<details>
<summary><b>1.0.0</b> · 24 décembre 2026 · Première version installée</summary>

### Ajouté
- Installation au premier lancement, avec les raccourcis
- Mises à jour en un clic
- Mini-lecteur en capsule, qui s'ouvre sous la souris et annonce chaque nouveau titre
- Paroles en plein écran, à allumer dans Paramètres
- Statut « Écoute Waves » sur Discord
- En plein écran, la pochette et le titre glissent du côté où l'on va

### Modifié
- Réduire Waves le change en capsule ; le fermer arrête la musique et le quitte
- Le programme s'appelle WavesMusic.exe

### Corrigé
- L'overlay de NVIDIA ne prend plus Waves pour un jeu

### Retiré
- L'ancienne petite fenêtre du mini-lecteur
- La question « Garder la musique ? » à la fermeture

</details>

<details>
<summary><b>0.9</b> · 23 décembre 2026 · Les débuts</summary>

### Ajouté
- Connexion à Spotify, playlists, titres likés, recherche, file d'attente
- Lecture sur ce PC avec Soloist ou l'app Spotify, au choix, avec un assistant d'installation
- Thèmes modifiables, import depuis Spicetify ou depuis une image
- Onglet Vidéo : retrouve les musiques d'une vidéo et les range dans une playlist
- Liste « Pour toi », refaite toutes les heures
- Glisser un titre dans une playlist, et ranger les playlists à la souris
- Lecture en plein écran, icône près de l'horloge, animations sur les actions

### Modifié
- L'app, d'abord nommée Ondine, devient Waves, avec un nouveau logo
- Barre d'avancement en forme de vague, barre de titre plus sombre avec des ronds de couleur

### Corrigé
- L'éclair blanc entre la grande fenêtre et le mini-lecteur
- Le retard et le mélange des pochettes quand on passe vite d'un titre à l'autre

</details>

<!-- fin -->
