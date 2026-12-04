# FlipDeck

Un mini Stream Deck sur **Logitech Flight Instrument Panel**, réécrit en **Rust (Tauri 2)** avec une interface **Svelte 5 + Tailwind 4**.

Les 6 boutons S1 à S6 deviennent des touches programmables, les deux molettes servent à naviguer et régler le volume, et une page Discord pilote le volume de chaque personne de ton salon vocal. L'interface affiche en direct l'écran exact que le FIP va afficher.

## Ce qui change par rapport à FipDeck (C#)

| | FipDeck (C#) | FlipDeck (Rust) |
|---|---|---|
| Configuration | `config.json` édité à la main | Éditeur visuel, enregistrement automatique (le JSON reste éditable à la main) |
| Aperçu | Aucun | Aperçu en direct de l'écran du FIP, rendu par le même moteur que le vrai |
| Raccourcis | Tapés en texte | Enregistrés au clavier (ou saisis à la main) |
| Icônes | PNG copiés à la main dans `icons/` | Import depuis l'interface (PNG, JPG, ICO, WebP), redimensionnées automatiquement |
| Discord | Page sur le FIP | Page sur le FIP + panneau de contrôle dans l'appli (volumes, micro, sourdine) |
| Démarrage avec Windows | Raccourci à placer dans `shell:startup` | Interrupteur dans les Réglages |
| Rendu | GDI+ | tiny-skia + police Inter intégrée |

Tout le reste est repris à l'identique : types d'action, masques des boutons, LED, branchement à chaud de plusieurs FIP, protocole RPC Discord et jeton OAuth2.

### Flèches PAGE du FIP

Par défaut, les flèches PAGE (entre les deux molettes) font défiler les pages de FlipDeck et n'affichent plus les écrans Saitek. Pour y arriver, FlipDeck enregistre trois pages DirectOutput : la sienne au centre, entre deux pages « sentinelles » qui affichent déjà la page précédente et la suivante. Quand une flèche active une sentinelle, FlipDeck change de page puis se recentre. Si une autre page prend quand même la main, FlipDeck la reprend après un quart de seconde.

Dans **Réglages → Flèches PAGE du FIP** :
- **FlipDeck** : comportement par défaut.
- **Inversées** : si haut et bas sont inversés sur ton FIP.
- **Driver** : l'ancien comportement, où les flèches restent libres pour les autres applis (simulateur, écrans Saitek).

## Prérequis

1. **Driver Logitech FIP x64 8.0.134.0** : https://support.logi.com/hc/en-us/articles/360024848713
2. **Rust** (stable, toolchain MSVC) : https://rustup.rs
3. **Node.js 20+** : `winget install OpenJS.NodeJS.LTS`
4. **Outils de build Visual Studio** (C++) et **WebView2** (déjà présent sur Windows 10/11). Voir https://v2.tauri.app/start/prerequisites/

## Lancer en développement

```powershell
cd FLIPDECK
npm install
npm run tauri dev
```

Pour voir les masques bruts des boutons dans le journal :

```powershell
npm run debug
```

## Construire l'exécutable et l'installeur

```powershell
npm run tauri build
```

- Exécutable : `src-tauri\target\release\flipdeck.exe`
- Installeur : `src-tauri\target\release\bundle\nsis\FlipDeck_0.1.0_x64-setup.exe`

L'installeur ne demande pas les droits administrateur pour FlipDeck lui-même : l'appli s'installe dans `%LOCALAPPDATA%\FlipDeck`. À la fin, il vérifie que le driver Logitech du FIP est présent (registre `HKLM\SOFTWARE\Logitech\DirectOutput`, puis `C:\Program Files\Logitech\DirectOutput\DirectOutput.dll`). S'il manque :

1. il propose de télécharger le driver 8.0.134.0 directement chez Logitech (3 Mo) ;
2. il lance l'installeur Logitech, qui demande l'autorisation administrateur, et attend qu'il se termine ;
3. il vérifie que le driver est bien là et prévient s'il faut rebrancher le FIP.

Si le téléchargement échoue, il propose d'ouvrir la page Logitech. En installation silencieuse (`/S`), aucune question n'est posée. Le script est dans `src-tauri\windows\hooks.nsh`.

## Publier une version

Les releases sont construites par GitHub Actions (`.github/workflows/release.yml`) quand on pousse un tag `vX.Y.Z` :

```powershell
npm run set-version -- 0.2.0     # met la version dans package.json, tauri.conf.json et Cargo.toml
git commit -am "FlipDeck 0.2.0"
git tag v0.2.0
git push
git push origin v0.2.0
```

Le workflow vérifie que le tag correspond à la version, compile sous Windows et publie la release. On y trouve l'installeur `FlipDeck_0.2.0_x64-setup.exe`, sa signature, et le fichier `latest.json` que FlipDeck consulte pour se mettre à jour. Le workflow `ci.yml` vérifie aussi la compilation et les tests à chaque push sur `main`.

### Mise à jour automatique

Dans **Réglages → Mises à jour**, trois modes :

- **Automatiques** : FlipDeck installe la nouvelle version et redémarre tout seul.
- **Me demander** (par défaut) : un bouton apparaît dans la barre du haut et dans les Réglages.
- **Désactivées** : aucune vérification.

La vérification a lieu au démarrage puis toutes les 6 heures, car FlipDeck reste ouvert dans la zone de notification.

Les mises à jour sont signées. La clé publique est dans `tauri.conf.json` (`plugins.updater.pubkey`). La clé privée reste sur ton PC dans `.signing\` (ignoré par git) et dans les secrets GitHub du dépôt :

- `TAURI_SIGNING_PRIVATE_KEY` : le contenu du fichier `.signing\flipdeck.key`
- `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` : son mot de passe

Si tu perds la clé privée, les versions déjà installées ne pourront plus se mettre à jour automatiquement : il faudra réinstaller à la main.

## Utilisation

- **Deck** : choisis une page à gauche, clique sur une touche S1 à S6 (ou directement sur l'écran), puis règle le libellé, la couleur, l'icône et l'action à droite. **Tester l'action** l'exécute tout de suite. **Afficher sur le FIP** bascule le vrai FIP sur cette page.
- La molette gauche de l'aperçu sert à feuilleter les pages : clic pour avancer, clic droit pour reculer, ou molette de la souris.
- Les pages se réordonnent par glisser-déposer.
- Fermer la fenêtre ne quitte pas l'appli : FlipDeck reste dans la zone de notification. Pour quitter, passe par le menu de l'icône.

### Types d'action

`keys` (raccourci), `media`, `run` (programme, fichier, dossier, avec les variables `%ENV%`), `url`, `text`, `page`, `multi` (macro avec une pause entre les étapes), `discord` (`mute`, `deaf`, `muteuser`).

### Reprendre la configuration de l'ancien FipDeck

Dans **Réglages → Importer**, choisis l'ancien `config.json`. Les commentaires sont acceptés, et les icônes du dossier `icons/` voisin sont copiées automatiquement.

## Fichiers

Tout est rangé dans `%APPDATA%\fr.killians.flipdeck\` :

- `config.json` : la configuration, rechargée automatiquement si tu la modifies à la main
- `icons\` : les icônes importées
- `discord_token.json` : le jeton Discord. Supprime-le, ou clique sur **Réinitialiser l'autorisation**, pour révoquer l'accès.
- `flipdeck.log` : le journal, aussi visible dans l'onglet **Journal**

## Page Discord

La mise en place est la même qu'avant, mais elle se fait maintenant dans l'onglet **Discord** :

1. Crée une application sur https://discord.com/developers/applications.
2. Copie l'**Application ID**.
3. Dans l'onglet **OAuth2**, clique sur **Reset Secret**, puis ajoute `http://localhost` dans **Redirects**.
4. Colle l'ID et le secret dans FlipDeck, puis clique sur **Autoriser** dans la fenêtre que Discord affiche.

Il faut le client Discord pour PC (pas la version navigateur). Une seule appli à la fois peut piloter la voix.

## Architecture

```
src-tauri/src/
  lib.rs           Application Tauri : commandes, zone de notification, surveillance de config.json
  engine.rs        Thread moteur : état de chaque FIP, boutons, molettes, pages, actions
  directoutput.rs  Chargement dynamique de DirectOutput.dll, callbacks du driver
  render.rs        Dessin de l'écran 320×240 (tiny-skia + ab_glyph), conversion en BGR inversé
  discord.rs       Client RPC Discord (pipe nommé, OAuth2, salon vocal)
  voice.rs         État vocal publié et répartition des membres à l'écran
  input.rs         SendInput (touches, texte Unicode) et ShellExecute
  config.rs        Modèle de configuration, lecture JSON tolérante
src/
  App.svelte, lib/  Interface : Deck, Discord, Réglages, Journal
```

Masques des boutons (`engine.rs`) :

| Contrôle | Masque |
|---|---|
| S1 … S6 | `0x20` … `0x400` |
| Molette droite (horaire / anti-horaire) | `0x2` / `0x4` |
| Molette gauche (horaire / anti-horaire) | `0x8` / `0x10` |

Si une molette tourne dans le mauvais sens, lance l'appli avec `--debug`, regarde les masques dans le journal, puis ajuste les constantes en haut de `engine.rs`.
