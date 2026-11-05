# Ultimine pour Horizon

Mod natif en Rust qui reproduit le minage d'Ultimine dans Horizon : maintenir une touche, voir les blocs concernés,
changer de forme à la molette, puis miner un bloc pour casser les autres. Réécrit à partir du comportement, sans code de
l'original.

## En jeu

- **Touche :** `²` sur AZERTY (`key.keyboard.grave.accent`), modifiable dans Options > Mods.
- **Molette, touche maintenue :** Libre, Tunnel 1×2, Tunnel 3×3, Carré 3×3, Escalier montant, Escalier descendant.

## Configuration

`config/ultimine.json`, dans le dossier du jeu. Il est créé au premier usage et relu sans redémarrer, à chaque appui sur la touche.

| Clé | Défaut | Valeurs |
|---|---|---|
| `max_blocks` | 64 | 1 à 1024, bloc visé compris |
| `max_depth` | 32 | 1 à 128 |
| `fatigue_per_block` | 0.1 | 0 à 40 |
| `protect_tool` | true | Les blocs supplémentaires s'arrêtent avant de casser l'outil |
| `gather_drops` | true | Le butin et l'XP apparaissent au bloc visé |

Une valeur invalide désactive le mod, avec la raison dans `logs/latest.log`. Le minage redevient normal.

## Installation

Le mod est lié à Horizon `f319701`. Le jeu doit être fermé, car il réécrit `horizon-mods.txt`.

1. Copier `dist/ultimine.hnmod` (`python3 tools/pack.py`) dans `horizon-native-mods/`.
2. Ajouter `mod.ultimine:true` à `horizon-mods.txt`.
3. `horizon-launcher native-build --instance horizon --allow-version-mismatch --trust-native-code`

Retour en arrière : `horizon-launcher instance version horizon <version précédente>`.

Veinminer doit rester désactivé : il casse les filons même sans la touche.

## Tests

- Moteur : `cargo test --manifest-path tests/engine/Cargo.toml`, avec le Rust du launcher.
- En jeu : `tools/test_instance.sh setup|build|play|stop`, puis `python3 tools/e2e.py`, avec `E2E_HOME` sur un dossier temporaire.
  La fenêtre reste cachée et aucune donnée du joueur n'est touchée.
