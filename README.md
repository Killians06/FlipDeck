<div align="center">

<img src="app-icon/icon.png" width="96" alt="">

# FlipDeck

**Ton Logitech Flight Instrument Panel devient un Stream Deck.**

Six touches programmables par page, deux molettes, le volume de chacun sur Discord,
les infos de ton PC en direct, et autant de FIP que tu veux.

[![Dernière version](https://img.shields.io/github/v/release/Killians06/FlipDeck?label=version&color=7c5cff)](https://github.com/Killians06/FlipDeck/releases/latest)
[![CI](https://github.com/Killians06/FlipDeck/actions/workflows/ci.yml/badge.svg)](https://github.com/Killians06/FlipDeck/actions/workflows/ci.yml)
![Windows 10/11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4)
![Rust + Tauri 2](https://img.shields.io/badge/Rust-Tauri%202-dea584)

[**Télécharger FlipDeck**](https://github.com/Killians06/FlipDeck/releases/latest)

<img src="docs/screenshots/editeur.png" alt="L'éditeur de FlipDeck : l'aperçu du FIP au centre, les réglages du bouton à droite">

</div>

## Sur l'écran du FIP

<img src="docs/screenshots/ecrans-fip.png" alt="Quatre pages affichées sur le FIP : Médias, Discord, Système et Dev">

Chaque ligne de l'écran correspond à un bouton S1 à S6. Les LED des boutons s'allument quand ils ont une fonction, et la bande de droite rappelle le nom de la page et ta position.

## Fonctionnalités

- **Éditeur visuel** : l'aperçu au centre est l'écran exact que le FIP va afficher, rendu par le même moteur. Tout s'enregistre automatiquement.
- **8 types d'action** : raccourci clavier (enregistré en appuyant sur les touches), média, lancer un programme ou un dossier, ouvrir un lien, taper un texte, changer de page, macro (suite d'actions), commande Discord.
- **Plusieurs FIP** : chacun a ses pages, reconnu par son numéro de série quel que soit le port USB. Un bouton peut changer la page d'un autre FIP.
- **Infos système** : CPU, RAM, GPU, VRAM, réseau, disque et heure, avec la courbe de la dernière minute.
- **Page Discord** : les personnes de ton salon vocal, qui parle, et le volume de chacun réglable à la molette.
- **Flèches PAGE** : elles font défiler tes pages, sans jamais repasser par les écrans Saitek.
- **Discret** : FlipDeck vit dans la zone de notification, démarre avec Windows si tu veux, et se met à jour tout seul.

## Aperçu

### Des raccourcis en un geste

<img src="docs/screenshots/raccourci.png" alt="Enregistrement d'un raccourci clavier : Win + Shift + S">

Clique sur la zone pointillée puis appuie sur la combinaison : elle est enregistrée telle quelle. Les modificateurs (Ctrl, Shift, Alt, Win) s'activent aussi d'un clic, et les touches spéciales (F13 à F24, pavé numérique…) se saisissent à la main.

### Plusieurs FIP, et des boutons qui pilotent les autres

<img src="docs/screenshots/multi-fip.png" alt="Deux FIP dans la barre latérale, et une action Page qui vise le FIP « Cockpit »">

Branche un deuxième FIP : il reçoit ses propres pages. Dans ⚙, tu le renommes, tu choisis quel FIP physique il représente, et **Identifier** affiche son nom en grand sur le bon écran. Une action **Page** peut viser ce FIP, un autre, ou tous à la fois.

### Les infos de ton PC

<img src="docs/screenshots/systeme.png" alt="Page Système : CPU, RAM, GPU, VRAM, réseau et heure">

Ajoute une **Page système** depuis le **+** des pages, ou transforme n'importe quelle ligne en info système. La jauge passe à l'orange au-delà de 75 % et au rouge au-delà de 90 %. GPU et VRAM viennent des compteurs de Windows, comme dans le Gestionnaire des tâches : NVIDIA, AMD et Intel sont pris en charge sans rien installer.

### Discord

<img src="docs/screenshots/discord.png" alt="Onglet Discord : les membres du salon vocal et leur volume">

Sur une page Discord du FIP, la molette gauche choisit une personne et la molette droite règle son volume (de 0 à 200 %). L'anneau vert montre qui parle, la pastille rouge qui a coupé son micro. Le même salon se pilote aussi depuis l'onglet Discord de l'appli.

### Réglages et mises à jour

<img src="docs/screenshots/reglages.png" alt="Réglages : couleur d'accent, flèches PAGE, démarrage avec Windows et mises à jour">

Les mises à jour sont publiées ici, sur GitHub, et signées. FlipDeck peut les installer tout seul, te prévenir, ou ne rien faire.

## Installation

1. Télécharge **`FlipDeck_x.y.z_x64-setup.exe`** depuis la [dernière release](https://github.com/Killians06/FlipDeck/releases/latest) et lance-le.
2. Si le **driver Logitech du Flight Instrument Panel** n'est pas installé, l'installeur propose de le télécharger chez Logitech et l'installe pour toi.
3. Branche ton ou tes FIP : FlipDeck les détecte à chaud.

FlipDeck s'installe pour ton compte Windows, sans droits administrateur. Seul le driver Logitech les demande.

Fermer la fenêtre ne quitte pas FlipDeck, pour que le FIP continue de fonctionner : il reste dans la zone de notification. Pour l'arrêter, fais un clic droit sur son icône puis **Quitter**.

## Utilisation

| Où | Quoi |
|---|---|
| Barre latérale, **FIP** | Choisir le FIP à configurer. ⚙ pour le renommer, l'associer ou l'identifier. |
| Barre latérale, **Pages** | Ajouter (boutons, Discord, système), réordonner par glisser-déposer. |
| Aperçu | Cliquer sur S1 à S6 ou sur une ligne de l'écran pour la configurer. La molette gauche de l'aperçu feuillette les pages. |
| Inspecteur, à droite | Libellé, couleur, icône, action. **Tester l'action** l'exécute tout de suite. |
| **Afficher sur le FIP** | Bascule le vrai FIP sur la page en cours d'édition. |

### Molettes

Sur une page de boutons, la molette gauche change de page et la molette droite règle le volume de Windows. Les deux se reconfigurent dans **Réglages**, pour chaque FIP. Sur une page Discord, elles choisissent une personne et règlent son volume.

### Configuration

Tout est rangé dans `%APPDATA%\fr.killians.flipdeck\` :

- `config.json` : la configuration. Elle reste lisible et modifiable à la main, et FlipDeck la recharge dès qu'elle change.
- `icons\` : les icônes importées.
- `discord_token.json` : l'accès à Discord. Supprime-le pour le révoquer.
- `flipdeck.log` : le journal, aussi visible dans l'onglet **Journal**.

**Réglages → Importer** reprend aussi la configuration de l'ancien FipDeck (C#), icônes comprises.

### Mettre en place la page Discord

1. Crée une application sur le [portail développeur Discord](https://discord.com/developers/applications) et copie son **Application ID**.
2. Dans l'onglet **OAuth2** : **Reset Secret**, puis ajoute `http://localhost` dans **Redirects**.
3. Colle l'ID et le secret dans l'onglet **Discord** de FlipDeck, puis clique sur **Autoriser** dans la fenêtre que Discord affiche.

Il faut le client Discord pour PC (pas la version navigateur). Le secret et le jeton restent sur ton PC.

## Développement

**Prérequis** : Windows 10/11, le driver Logitech FIP, [Rust](https://rustup.rs) (toolchain MSVC), [Node.js](https://nodejs.org) 20+ et les [prérequis Tauri](https://v2.tauri.app/start/prerequisites/).

```powershell
npm install
npm run tauri dev      # lance l'appli en mode développement
npm run debug          # idem, avec les masques bruts des boutons dans le journal
npm run tauri build    # construit l'installeur dans src-tauri\target\release\bundle\nsis\
```

### Publier une version

```powershell
npm run release -- 0.3.0
```

Cette commande met la version dans `package.json`, `tauri.conf.json` et `Cargo.toml`, crée un commit avec les modifications en cours, pose le tag `v0.3.0` puis pousse le tout. GitHub Actions (`release.yml`) construit alors l'installeur, le signe et publie la release, avec le `latest.json` qui sert aux mises à jour automatiques. Le workflow `ci.yml` vérifie la compilation et les tests à chaque push.

La signature des mises à jour utilise deux secrets du dépôt, `TAURI_SIGNING_PRIVATE_KEY` et `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. La clé privée ne doit jamais être publiée : elle est dans `.signing\`, que git ignore.

### Architecture

```
src-tauri/src/
  lib.rs           Application Tauri : commandes, zone de notification, association FIP ↔ deck
  engine.rs        Thread moteur : état de chaque FIP, boutons, molettes, pages, actions
  directoutput.rs  Chargement dynamique de DirectOutput.dll (driver Logitech), callbacks
  render.rs        Dessin de l'écran 320×240 (tiny-skia + police Inter)
  metrics.rs       Mesures système (sysinfo, compteurs de performance Windows)
  discord.rs       Client RPC Discord (pipe nommé, OAuth2, salon vocal)
  input.rs         Touches, texte Unicode et lancement de programmes
  config.rs        Modèle de configuration et migration de l'ancien format
src/               Interface Svelte 5 + Tailwind 4
src-tauri/windows/hooks.nsh   Vérification du driver Logitech par l'installeur
```

<details>
<summary>Détails techniques du FIP</summary>

- L'écran fait 320×240 en BGR 24 bits, lignes de bas en haut.
- Masques des boutons : S1 à S6 = `0x20` à `0x400` ; molette droite `0x2` / `0x4` ; molette gauche `0x8` / `0x10`.
- `DirectOutput_AddPage` prend 3 paramètres (`hDevice, dwPage, dwFlags`), comme dans l'exemple officiel du SDK, et non 4 comme l'indique son en-tête.
- Les flèches PAGE sont gérées par le driver, qui ne les signale pas aux applis. FlipDeck enregistre donc un anneau de pages qui gardent chacune leur image, pour que la page affichée par une flèche soit toujours une page FlipDeck.
- Le driver n'accepte une image que sur la page affichée (`E_PAGENOTACTIVE`).

</details>

## Crédits

Construit avec [Tauri](https://tauri.app), [Svelte](https://svelte.dev), [Tailwind CSS](https://tailwindcss.com), [tiny-skia](https://github.com/linebender/tiny-skia), [sysinfo](https://github.com/GuillaumeGomez/sysinfo) et la police [Inter](https://rsms.me/inter/) (licence SIL OFL), icônes [Lucide](https://lucide.dev).

FlipDeck n'est ni affilié à Logitech ni approuvé par Logitech. « Flight Instrument Panel » et « Saitek » sont des marques de Logitech.
