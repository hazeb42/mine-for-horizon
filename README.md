# Mine for Horizon

[Version française](README.fr.md)

## What the mod does

A mod for [Horizon](https://playhorizon.dev), Minecraft 26.3 rewritten in Rust. Hold a key to see the outline of the
blocks that will break, pick a shape with the mouse wheel, then mine one block to break the others.

| Shape | Blocks selected, starting from the targeted one |
|---|---|
| Free | connected blocks of the same kind, diagonals included (the stone and deepslate versions of an ore count as the same kind) |
| Tunnel 1×2 | a tunnel two blocks high, going into the targeted face (two blocks long in the direction you face when digging up or down) |
| Tunnel 3×3 | a 3×3 tunnel, going into the targeted face |
| Square 3×3 | a single 3×3 layer |
| Stairs up | steps three blocks high, rising in the direction you face |
| Stairs down | steps three blocks high, going down in the direction you face |

- A block is only selected if your held item can harvest it (in creative mode, no tool is needed). Air, fluids,
  unbreakable blocks and blocks with a block entity, such as chests, are left alone. If the targeted block cannot be
  selected, mining is normal.
- The text under the crosshair gives the shape and the number of blocks. The shape stays selected until you close the
  game.
- The text is in English and French, following the game's language; other languages show English.

**Install:** put `mine_for_horizon.hmod` in the `horizon-mods/` folder of your instance (or drop it on the launcher
window), then turn the mod on in Options > Mods. It must be on the server and on the player's side: on a server without
it, you can still connect and the mod does nothing.
Tested with Horizon `nightly-2026-11-22-f1bb66f`.

## Controls

| Action | Effect |
|---|---|
| Hold **`** (the key above Tab; **²** on AZERTY) | Show the preview; blocks mined meanwhile take the others with them |
| Scroll while holding the key | Change shape |

The key can be changed in Options > Controls, under "Mine for Horizon".

## Configuration

`config/mine_for_horizon.json`, in the game folder (on a server, the server's file decides). It is created on first use
and read again when you press the key, without restarting.

| Key | Default | Values |
|---|---|---|
| `max_blocks` | 64 | 1 to 1024, targeted block included |
| `max_depth` | 32 | 1 to 128, length of tunnels and stairs |
| `fatigue_per_block` | 0.1 | 0 to 40, exhaustion for each extra block |
| `protect_tool` | true | stop breaking extra blocks before your tool breaks |
| `gather_drops` | true | drops and XP appear at the targeted block |

A missing key takes its default and an unknown key is ignored. An invalid value disables the mod: a chat message says
why when you press the key, and mining goes back to normal.

## Features

- six shapes picked with the mouse wheel, touchpads included;
- an outline of the selected blocks, and the shape and block count under the crosshair;
- tool protection, extra exhaustion and gathered drops, each set in a JSON file read again without restarting;
- configuration errors explained in the chat, in the player's language;
- English and French;
- a single WebAssembly `.hmod`, using only Horizon's public API.

## What's new compared to the original

Mine for Horizon was written from scratch for Horizon.

- **Works alongside [Wands for Horizon](https://github.com/hazeb42/wands-for-horizon):** the two share a default key.
  With one of its wands in your main hand, Mine for Horizon stays out of the way: no text, no outline, no extra block,
  and the mouse wheel is left to the wand.

## Known limitations

- **The preview can show more blocks than will break:** it ignores tool protection, and it does not know the world
  border. The server decides.
- **Correct tool:** Horizon's mod API does not say whether a block needs the right tool. The mod treats blocks in the
  `minecraft:mineable/pickaxe` tag as needing it, and checks the held item's tool rules. This matches almost all vanilla
  blocks, not necessarily all of them.
- **Other vein mining mods** that act without the key (such as Veinminer) should be turned off.
- **Diagnostic messages** only appear in a native build. The distributed `.hmod` is WebAssembly and prints none.
- **Worlds that used an earlier build of this mod under the id `ultimine`** show "missing mods" when you open them. The
  old configuration file (`config/ultimine.json`) is not carried over: copy your values into
  `config/mine_for_horizon.json`.

## Verify your download

Releases are signed with [minisign](https://jedisct1.github.io/minisign/). With the `.hmod` and its `.minisig` file in the same folder:

```
minisign -Vm mine_for_horizon.hmod -P RWTudkCfz2gZmKGAbpXjbpYoVR/kjOHX8iWDoIXD+nQJVbgt1+VYhQl/
```

## Build and test

You need:

- Rust 1.99.1 with the `rust-src` component (used by the WebAssembly build);
- Python 3.11 or later;
- `cargo-horizon-mod`, Horizon's mod tool, in your `PATH` (or its path in `CARGO_HORIZON_MOD`). Install it by following
  [Horizon's official modding guide](https://playhorizon.dev/docs/make-a-mod).

**The Horizon SDK:** the mod is built against Horizon SDK revision
`f00125f61f794aaa3d4e950d301f353b35b6ee3d` (19 November 2026), named in `[native]` of `mod/horizon-mod.toml`.
`cargo-horizon-mod` fetches it into a `.horizon/` folder the first time it runs, here inside the scripts' working folders
`target/check/` and `target/hmod/`. If the download fails and you already have a copy of that SDK's `.horizon/` folder,
copy it into both of those folders.

- `tools/check.sh` checks that the mod compiles for the host and for WebAssembly, without running it.
- `tools/hmod.sh` builds `dist/mine_for_horizon.hmod`.
- `cargo test --manifest-path tests/engine/Cargo.toml` runs the engine tests, without the game.

**In-game tests** (Linux). They need the nightly `nightly-2026-11-22-f1bb66f` installed by the Horizon launcher, and
the `horizon-graphics.txt` file the game keeps in `~/.local/share/horizon/`. The scripts run a copy of that version
(about 1 GB) in the folder named by `E2E_HOME`, with a hidden window; your game data is only read.

```
export E2E_HOME="$PWD/target/e2e"
mkdir -p "$E2E_HOME"
tools/test_instance.sh build
tools/test_instance.sh play
python3 tools/e2e.py            # or: python3 tools/e2e.py <scenario names>
tools/test_instance.sh stop
```

- Preview scenarios write screenshots to `$E2E_HOME/shots/`, to be checked by eye.
- If you reuse a test folder whose world was made with other mods or older mod ids, the game stops on "missing mods":
  delete `$E2E_HOME/saves/arene`.

The code lives in `mod/src/`: `engine.rs` (shapes, configuration and messages, independent of the game), `view.rs` (the
blocks as the engine sees them), `server.rs` (extra blocks and drops), `client.rs` (key, wheel, text and outline),
`net.rs` (messages) and `lib.rs` (hooks). Code comments are in French.

## Credits and licence

Inspired by FTB Ultimine by FTB. No code or image from it is used.

Released under the [MIT licence](LICENSE).
