<div align="center">

# Waves

**Un lecteur de bureau pour Spotify, rapide et à ton goût, écrit en Rust pour Windows.**

App indépendante, ni créée ni approuvée par Spotify. Usage personnel, compte Premium obligatoire.

![L'accueil de Waves](docs/accueil.jpg)

</div>

## En bref

| | |
|---|---|
| 🎵 **Écouter** | Playlists, recherche, paroles, égaliseur, plein écran avec vinyle |
| 🎨 **Personnaliser** | Thèmes, 17 fonds animés, 8 vinyles, 6 barres d'avancement, disposition libre |
| 🏆 **Progresser** | Niveaux, prestiges, flamme, rangs et 25 succès |
| 📊 **Se souvenir** | Bilan par semaine, mois et année, podiums, titres oubliés |
| 🎮 **Jouer** | Manette, capsule discrète, une playlist par jeu, Discord |

## Écouter

- **Tout ton Spotify** : playlists, titres likés, albums, artistes, recherche, file d'attente, et une liste « Pour toi » refaite toutes les heures.
- **Le lecteur au choix** : Spotify Soloist, très léger, ou l'app Spotify. La musique peut aussi sortir d'un autre appareil.
- **Changement de titre immédiat** : les titres suivants et leurs pochettes sont prêts à l'avance.
- **Égaliseur** à dix bandes, avec dix sons tout prêts. Il ne règle que ta musique, pas tes jeux.
- **Paroles** en plein écran : la ligne chantée s'allume, un clic y va, et chaque ligne peut être traduite en six langues.
- **Reprise** : Waves retrouve le dernier titre là où il s'était arrêté.
- **Glisser-déposer** : un titre vers une playlist, le cœur ou le bouton +. L'ordre des titres et des playlists se change à la souris.
- **Vidéos** : un lien ou un fichier, et Waves retrouve ses musiques pour en faire une playlist.
- **Liens Spotify** collés dans la recherche, et les raccourcis clavier de Spotify.

## Plein écran

![Le plein écran, avec le vinyle et les paroles](docs/plein-ecran.jpg)

- La pochette, un **vinyle** qui tourne et que tu peux attraper, les paroles et trois vagues aux couleurs de l'album.
- Les vagues peuvent bouger **au rythme de la musique**.
- **Écran de veille** : cette vue s'ouvre seule quand tu ne touches plus au PC.
- F11 pour l'ouvrir, Échap pour sortir.

## Personnaliser

![Les fonds animés](docs/fonds.jpg)

- **Thèmes** : une galerie, l'effet « Verre liquide », et un éditeur pour créer le tien. Import d'un `color.ini` de Spicetify ou des couleurs d'une image.
- **17 fonds animés** qui réagissent souvent à la souris, ou les tiens : vidéo, GIF, image, ou fond composé.
- **8 vinyles** : noir, transparent, marbré, éclaboussures, deux couleurs, néon, galaxie et doré.
- **6 barres d'avancement** : vague, sillon, néon, barres de son, perles et bobines.
- **Disposition** : chaque bloc se déplace, et six dispositions sont toutes prêtes.
- **Paramètres** : une image de Waves où tu cliques sur ce que tu veux changer, et une recherche.

![Les Paramètres, avec l'image à cliquer](docs/parametres.jpg)

## Progresser

![Le niveau, la flamme et les rangs](docs/niveaux.jpg)

- **Niveaux** : l'écoute donne des points. Au niveau 50, tu passes **prestige**, six fois au maximum, puis les niveaux n'ont plus de limite.
- **Flamme** : cinq minutes par jour la gardent allumée, et elle multiplie tes points.

| Jours d'affilée | 1 | 3 | 7 | 14 | 30 | 50 |
|---|---|---|---|---|---|---|
| **Flamme** | jaune | orange | rouge | rose | bleue | violette |
| **Points** | ×1 | ×1,1 | ×1,25 | ×1,5 | ×1,75 | ×2 |

- **Rangs** de Bronze à Légende, et **25 succès**, dont cinq secrets.
- **Récompenses** : des thèmes, des fonds et des vinyles à débloquer.

## Bilan

![La page des artistes et son podium](docs/bilan.jpg)

- Ton temps, tes titres et tes artistes par semaine, mois, année ou depuis toujours.
- Un **podium** or, argent et bronze, et des flèches qui montrent qui monte et qui descend.
- **Les oubliés** : les titres que tu aimais et que tu ne lances plus, à garder en playlist.
- Tout reste sur ton PC, et s'efface quand tu veux.

## Avec tes jeux et ton PC

- **Capsule** : réduit, Waves devient une petite capsule au bord de l'écran. Elle annonce les titres et s'ouvre sous la souris. Pendant un jeu, elle se glisse dans le bord.
- **Manette** Xbox ou PlayStation : tes boutons pour la musique, sans quitter le jeu.
- **Une playlist par jeu**, lancée à son ouverture.
- **Discord** : ton statut dit « Écoute Waves », avec ton niveau si tu veux, et la musique baisse quand quelqu'un parle.
- Démarrage avec Windows, touches multimédia, icône près de l'horloge.

## Installer

Au premier lancement, `WavesMusic.exe` se copie dans `%LOCALAPPDATA%\Programs\Waves` et crée ses raccourcis. Il se suffit à lui-même. Un assistant guide ensuite la connexion à Spotify et le choix du lecteur.

Les mises à jour s'annoncent dans l'app, et un clic les installe. Elles viennent de ce dépôt public, lu avec Git : Git doit être installé, mais aucun compte GitHub n'est nécessaire.

## Vie privée et règles de Spotify

- La connexion se fait dans le navigateur (OAuth, PKCE), avec ton propre Client ID. Waves ne voit jamais ton mot de passe.
- Le bilan, les niveaux et les réglages restent sur ton PC. Si tu allumes le statut Discord, tes amis y voient le titre en cours, et ton niveau si tu le laisses.
- Les paroles viennent de LRCLIB, qui reçoit le titre, l'artiste, l'album et la durée. La traduction passe par Google Traduction, et la reconnaissance des vidéos par Shazam, qui reçoit une empreinte sonore.
- **Spotify interdit aux apps** d'ajouter les paroles d'un autre service, d'analyser sa musique et de mesurer l'écoute. Les paroles et les vagues en rythme sont coupées au départ ; le bilan et le comptage de l'écoute sont allumés et peuvent être coupés. Usage personnel seulement.

## Pour le code

```powershell
cargo run --release              # lancer
cargo run --release -- --demo    # essayer sans compte
cargo test                       # essais ; ajouter « -- --ignored » pour ceux qui utilisent Internet
```

- `--no-default-features` retire les paroles.
- `.\publier.ps1 2.0.0` compile et publie une version, après avoir écrit son journal en tête de `CHANGELOG.md`.
- `WAVES_DEPOT` change le dépôt des mises à jour.
- Si Windows signale `LNK1104`, choisis un dossier de sortie au chemin court avec `CARGO_TARGET_DIR`.
- Licence : GPL-3.0-or-later, imposée par `songrec-lib`, qui calcule l'empreinte sonore.

Les images de cette page viennent du mode démo : titres, artistes et chiffres y sont inventés.

## Update log

<!-- journal -->

<details open>
<summary><b>2.0.0</b> · 28 décembre 2026 · Niveaux, vinyles, manette et nouveaux Paramètres</summary>

### Ajouté
- Des niveaux : chaque minute et chaque titre donnent des points. Au niveau 50, passe prestige, six fois au maximum, puis tes niveaux n'ont plus de limite
- Une flamme qui grandit quand tu écoutes chaque jour, cinq minutes suffisent. Elle change de couleur et multiplie tes points, jusqu'à ×2 à 50 jours
- 17 fonds animés pour n'importe quel thème, dans Thèmes, Fonds : deux sont libres, les autres se gagnent
- Tes propres fonds : une vidéo, un GIF, une image, ou un fond composé par toi
- Six thèmes à débloquer, un par rang : Forge, Mercure, Kintsugi, Aurore polaire, Prisme et Grand fond
- Huit vinyles pour le plein écran, du noir au doré, à débloquer avec tes niveaux et tes prestiges
- Le vinyle s'attrape à la souris et se fait tourner, sans toucher à la musique
- Six barres d'avancement au choix : vague, sillon, néon, barres de son, perles et bobines
- La manette, Xbox ou PlayStation, même pendant un jeu : dix actions, avec les boutons que tu choisis
- Bilan : les pages « Tes titres » et « Tes artistes », avec un podium et des flèches qui comparent à la période d'avant
- Bilan : « Les oubliés », les titres que tu écoutais souvent et que tu ne lances plus, à garder en playlist
- Ton niveau à côté de l'artiste sur Discord, à couper dans Paramètres, Statut Discord
- Le logo se dessine quand Waves s'ouvre, à couper dans Paramètres, Ouvrir et fermer

### Modifié
- Paramètres : clique sur une image de Waves pour ouvrir le bon réglage, ou cherche-le par son nom
- Bilan : le haut de la page est en mosaïque, et le titre préféré se lance d'un clic
- Bilan : les artistes sont classés par temps d'écoute, et un mois se lit par semaine
- Le succès « Curieux » demande d'ouvrir tous les réglages. Si tu l'as déjà, tu le gardes

### Retiré
- Les paroles de l'original sur les remix, slowed, reverb et sped up, et le chrono qui servait à les caler

</details>
<details>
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
