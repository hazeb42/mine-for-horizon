# Mine for Horizon

[English version](README.md)

## Ce que fait le mod

Un mod pour [Horizon](https://playhorizon.dev), Minecraft 26.3 réécrit en Rust. Maintenez une touche pour voir le contour
des blocs qui vont casser, choisissez une forme à la molette, puis minez un bloc pour casser les autres.

| Forme | Blocs choisis, à partir du bloc visé |
|---|---|
| Libre | les blocs de même sorte qui se touchent, diagonales comprises (les versions pierre et ardoise des abîmes d'un minerai comptent comme la même sorte) |
| Tunnel 1×2 | un tunnel haut de deux blocs, qui s'enfonce dans la face visée (long de deux blocs dans la direction du regard quand on creuse vers le haut ou le bas) |
| Tunnel 3×3 | un tunnel de 3×3, qui s'enfonce dans la face visée |
| Carré 3×3 | une seule couche de 3×3 |
| Escalier montant | des marches hautes de trois blocs, qui montent dans la direction du regard |
| Escalier descendant | des marches hautes de trois blocs, qui descendent dans la direction du regard |

- Un bloc n'est choisi que si l'objet tenu peut le récolter (en créatif, aucun outil n'est nécessaire). L'air, les
  liquides, les blocs incassables et les blocs avec une entité de bloc, comme les coffres, ne sont pas touchés. Si le
  bloc visé ne peut pas être choisi, le minage est normal.
- Le texte sous le viseur donne la forme et le nombre de blocs. La forme reste choisie jusqu'à la fermeture du jeu.
- Les textes sont en français et en anglais, selon la langue du jeu ; les autres langues affichent l'anglais.

**Installer :** mettez `mine_for_horizon.hmod` dans le dossier `horizon-mods/` de votre instance (ou glissez-le sur la
fenêtre du launcher), puis activez le mod dans Options > Mods. Il le faut sur le serveur et chez le joueur : sur un
serveur sans lui, la connexion marche et le mod ne fait rien.
Testé avec Horizon `nightly-2026-11-22-f1bb66f`.

## Les touches

| Action | Effet |
|---|---|
| Maintenir **²** (la touche au-dessus de Tab ; **`** en QWERTY) | Affiche l'aperçu ; les blocs minés pendant ce temps entraînent les autres |
| Molette, touche maintenue | Change de forme |

La touche se change dans Options > Commandes, catégorie « Mine for Horizon ».

## Configuration

`config/mine_for_horizon.json`, dans le dossier du jeu (sur un serveur, c'est le fichier du serveur qui décide). Il est
créé au premier usage et relu à l'appui sur la touche, sans redémarrer.

| Clé | Défaut | Valeurs |
|---|---|---|
| `max_blocks` | 64 | 1 à 1024, bloc visé compris |
| `max_depth` | 32 | 1 à 128, longueur des tunnels et des escaliers |
| `fatigue_per_block` | 0.1 | 0 à 40, fatigue pour chaque bloc en plus |
| `protect_tool` | true | arrête les blocs en plus avant que l'outil casse |
| `gather_drops` | true | le butin et l'XP apparaissent au bloc visé |

Une clé absente prend sa valeur par défaut, une clé inconnue est ignorée. Une valeur invalide désactive le mod : un
message dans le chat dit pourquoi à l'appui sur la touche, et le minage redevient normal.

## Fonctions

- six formes choisies à la molette, pavé tactile compris ;
- le contour des blocs choisis, et la forme avec le nombre de blocs sous le viseur ;
- la protection de l'outil, la fatigue en plus et le butin regroupé, réglés dans un fichier JSON relu sans redémarrer ;
- les erreurs de configuration expliquées dans le chat, dans la langue du joueur ;
- le français et l'anglais ;
- un seul `.hmod` WebAssembly, qui n'utilise que l'API publique d'Horizon.

## Ce qui change par rapport à l'original

Mine for Horizon a été écrit de zéro pour Horizon.

- **Fonctionne avec [Wands for Horizon](https://github.com/hazeb42/wands-for-horizon) :** les deux ont la même touche par
  défaut. Avec l'une de ses baguettes en main principale, Mine for Horizon s'efface : ni texte, ni contour, ni bloc en
  plus, et la molette est laissée à la baguette.

## Limites connues

- **L'aperçu peut montrer plus de blocs qu'il n'en cassera :** il ignore la protection de l'outil et ne connaît pas la
  bordure du monde. C'est le serveur qui décide.
- **Bon outil :** l'API des mods d'Horizon ne dit pas si un bloc demande le bon outil. Le mod considère que les blocs du
  tag `minecraft:mineable/pickaxe` le demandent, et lit les règles d'outil de l'objet tenu. C'est juste pour presque
  tous les blocs de vanilla, pas forcément tous.
- **Les autres mods de minage de filons** qui agissent sans touche (comme Veinminer) sont à désactiver.
- **Les messages de diagnostic** ne s'affichent que dans un build natif. Le `.hmod` distribué est en WebAssembly et n'en
  affiche aucun.
- **Les mondes qui ont utilisé une version antérieure de ce mod sous l'id `ultimine`** affichent « missing mods » (mods
  manquants) à l'ouverture. L'ancien fichier de configuration (`config/ultimine.json`) n'est pas repris : recopiez vos
  valeurs dans `config/mine_for_horizon.json`.

## Vérifier le fichier téléchargé

Les versions publiées sont signées avec [minisign](https://jedisct1.github.io/minisign/). Avec le `.hmod` et son fichier `.minisig` dans le même dossier :

```
minisign -Vm mine_for_horizon.hmod -P RWTudkCfz2gZmKGAbpXjbpYoVR/kjOHX8iWDoIXD+nQJVbgt1+VYhQl/
```

## Construire et tester

Il faut :

- Rust 1.99.1 avec le composant `rust-src` (utilisé par le build WebAssembly) ;
- Python 3.11 ou plus récent ;
- `cargo-horizon-mod`, l'outil de mods d'Horizon, dans le `PATH` (ou son chemin dans `CARGO_HORIZON_MOD`). Installez-le
  en suivant [le guide officiel d'Horizon pour créer un mod](https://playhorizon.dev/docs/make-a-mod).

**Le SDK Horizon :** le mod est construit avec la révision
`f00125f61f794aaa3d4e950d301f353b35b6ee3d` du SDK Horizon (19 novembre 2026), nommée dans `[native]` de
`mod/horizon-mod.toml`. `cargo-horizon-mod` le télécharge dans un dossier `.horizon/` à sa première exécution, ici dans les dossiers de
travail des scripts, `target/check/` et `target/hmod/`. Si le téléchargement échoue et que vous avez déjà une copie du
dossier `.horizon/` de ce SDK, copiez-la dans ces deux dossiers.

- `tools/check.sh` vérifie que le mod compile pour l'hôte et pour WebAssembly, sans l'exécuter.
- `tools/hmod.sh` construit `dist/mine_for_horizon.hmod`.
- `cargo test --manifest-path tests/engine/Cargo.toml` lance les tests du moteur, sans le jeu.

**Tests en jeu** (Linux). Il faut la nightly `nightly-2026-11-22-f1bb66f` installée par le launcher d'Horizon, et le
fichier `horizon-graphics.txt` que le jeu garde dans `~/.local/share/horizon/`. Les scripts lancent une copie de cette
version (environ 1 Go) dans le dossier désigné par `E2E_HOME`, avec une fenêtre cachée ; les données de votre jeu sont
seulement lues.

```
export E2E_HOME="$PWD/target/e2e"
mkdir -p "$E2E_HOME"
tools/test_instance.sh build
tools/test_instance.sh play
python3 tools/e2e.py            # ou : python3 tools/e2e.py <noms de scénarios>
tools/test_instance.sh stop
```

- Les scénarios d'aperçu écrivent des captures dans `$E2E_HOME/shots/`, à vérifier à l'œil.
- Si vous réutilisez un dossier de test dont le monde a été créé avec d'autres mods ou d'anciens ids, le jeu s'arrête sur
  « missing mods » : supprimez `$E2E_HOME/saves/arene`.

Le code est dans `mod/src/` : `engine.rs` (formes, configuration et messages, sans rien du jeu), `view.rs` (les blocs
tels que le moteur les voit), `server.rs` (blocs en plus et butin), `client.rs` (touche, molette, texte et contour),
`net.rs` (messages) et `lib.rs` (points d'accroche). Les commentaires du code sont en français.

## Crédit et licence

Inspiré de FTB Ultimine par FTB. Ni code ni image n'en sont repris.

Publié sous [licence MIT](LICENSE).
