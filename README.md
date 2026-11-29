# Ultimine pour Horizon

Mod natif en Rust qui reproduit le minage d'Ultimine dans Horizon : maintenir une touche, voir les blocs concernés,
changer de forme à la molette, puis miner un bloc pour casser les autres. Réécrit à partir du comportement, sans code de
l'original.

## En jeu

- **Touche :** `²` sur AZERTY (`key.keyboard.grave.accent`), modifiable dans Options > Commandes, rubrique Ultimine.
- **Molette, touche maintenue :** Libre, Tunnel 1×2, Tunnel 3×3, Carré 3×3, Escalier montant, Escalier descendant.
- **Avec une baguette de Builder's Wand en main principale** (objet `wands_for_horizon:…`), Ultimine ne fait rien : la touche
  `²` est celle de la baguette (sa molette change son mode). Ni texte, ni contours, ni bloc de plus cassé.

## Configuration

`config/mine_for_horizon.json`, dans le dossier du jeu. Il est créé au premier usage et relu sans redémarrer, à chaque appui sur la touche.

| Clé | Défaut | Valeurs |
|---|---|---|
| `max_blocks` | 64 | 1 à 1024, bloc visé compris |
| `max_depth` | 32 | 1 à 128 |
| `fatigue_per_block` | 0.1 | 0 à 40 |
| `protect_tool` | true | Les blocs supplémentaires s'arrêtent avant de casser l'outil |
| `gather_drops` | true | Le butin et l'XP apparaissent au bloc visé |

Une valeur invalide désactive le mod : le serveur l'écrit dans le chat à l'appui sur la touche, et le minage redevient
normal.

## Fonctionnement

Depuis la version 0.2.0, le mod est au format du launcher 0.2.71 (`mod/` : `horizon-mod.toml` avec `[native]`,
`Cargo.toml`, `src/`, `assets/`). Il n'utilise que l'API publique d'Horizon, sans mixin :

| Fichier | Rôle | Points d'accroche |
|---|---|---|
| `engine.rs` | Formes, configuration, messages, règle du bon outil. Rien du jeu. | |
| `view.rs` | Les blocs tels que le moteur les voit, côté client et serveur. | |
| `net.rs` | `mine_for_horizon:state` (client → serveur) et `mine_for_horizon:ready` (serveur → client), optionnels. | `register` |
| `server.rs` | Casse les blocs supplémentaires avec `PlayerRef::destroy_block`, regroupe leur butin. Un état de touche sans nouvelles depuis 40 ticks du serveur (2 s) ne compte plus. | `break_block`, `block_drops`, `server_tick` |
| `client.rs` | Touche, molette, texte sous le viseur, contours. | `client_tick_post`, `mouse_scrolling`, `render_gui_post`, `render_level_stage` |

Deux écarts avec la version 0.1 :

- L'API ne dit pas si un bloc demande le bon outil. Le mod le déduit : un bloc du tag `minecraft:mineable/pickaxe`
  demande le bon outil, d'après les règles du composant `minecraft:tool` de l'objet tenu. C'est vrai pour presque tous
  les blocs de vanilla.
- Le SDK ne passe pas de journal aux mods : les diagnostics vont sur la sortie d'erreur du jeu.

Le même code se construit en mod natif ou en WebAssembly. Pour le wasm, il n'utilise pas `std::time` (l'horloge
n'existe pas dans un mod wasm et `Instant::now()` l'arrête) : le délai du serveur se compte en ticks.

## Construire

Le mod vise la nightly du 19 novembre 2026 (`f00125f`) et son horizon-mixins (`e59da90`). Les deux scripts
demandent `cargo-horizon-mod`, l'outil des mods `.hmod` d'Horizon (dans `~/.local/bin`, compilé depuis la source de
cette nightly : il n'a pas encore de binaire publié).

- **En `.hmod` (le plus simple) :** `tools/hmod.sh` écrit `dist/mine_for_horizon.hmod`, un mod WebAssembly. On le glisse sur
  la fenêtre du launcher, ou on le copie dans `horizon-mods/` de l'instance. Pas de build natif, pas d'autorisation
  de code natif : le code tourne dans le bac à sable du jeu.
- Vérifier qu'il compile, sans rien exécuter : `tools/check.sh` (pour l'hôte et pour wasm32).
- En mod natif, pour une instance (le jeu doit être fermé) :
  `horizon-launcher native-build <dossier du dépôt>/mod --instance <instance> --trust-native-code`.

Les deux formes portent le même id : n'en activer qu'une.

Pour une autre version : `cargo-horizon-mod update --horizon <commit>` dans une copie de `mod/` dit ce qui change dans
l'API que le mod utilise, puis on reporte `horizon` (et `mixins`, le `REV` de
`crates/horizon-mod-package/src/mixins_tool.rs` d'Horizon) dans `[native]` de `mod/horizon-mod.toml`. `tools/hmod.sh`
reprend ce commit pour le `.hmod`. Un `.hmod` ne charge que dans une version d'Horizon dont l'API lui convient
(`cargo-horizon-mod fits dist/mine_for_horizon.hmod`).

Veinminer doit rester désactivé : il casse les filons même sans la touche.

## Tests

- Moteur : `cargo test --manifest-path tests/engine/Cargo.toml`, avec le Rust du launcher.
- En jeu : `tools/test_instance.sh build|play|stop`, puis `python3 tools/e2e.py`, avec `E2E_HOME` sur un dossier
  temporaire. Le jeu de test est une copie de la version dans `E2E_HOME`, avec `dist/mine_for_horizon.hmod` : la fenêtre reste
  cachée, et ni le launcher ni les données du joueur ne sont touchés. Les 25 scénarios passent sur `f00125f`.
