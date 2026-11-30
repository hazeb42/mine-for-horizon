#!/usr/bin/env python3
"""Scénarios en jeu de Mine for Horizon : python3 tools/e2e.py [noms...]. Le jeu de test doit tourner.

Le jeu de test est en `en_us` (la langue d'un `E2E_HOME` neuf) : les textes que les scénarios lisent sont les anglais.
`hud_text` change la langue du jeu (`options-set lang`) pour ses captures et la remet en `en_us` avant de finir."""
import json
import os
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
E2E_HOME = pathlib.Path(os.environ["E2E_HOME"])
# La copie du jeu que lance tools/test_instance.sh play.
VERSION = E2E_HOME / "horizon"
KEY = "key.keyboard.grave.accent"
SCENARIOS = {}


def ctl(*args) -> str:
    env = dict(os.environ, HORIZON_HOME=str(E2E_HOME))
    command = [str(VERSION / "horizon-ctl"), "--socket", str(E2E_HOME / "c.sock"), *map(str, args)]
    done = subprocess.run(command, env=env, capture_output=True, text=True, timeout=180)
    if done.returncode != 0:
        raise RuntimeError(f"{' '.join(map(str, args))}: {done.stderr.strip() or done.stdout.strip()}")
    return done.stdout


def ctl_json(*args) -> dict:
    return json.loads(ctl(*args))


def check(condition, message) -> None:
    if not condition:
        raise AssertionError(message)


def count(x1, y1, z1, x2, y2, z2) -> dict:
    """Les blocs non-air d'une boîte, par id sans `minecraft:`."""
    reply = ctl_json("blocks", x1, y1, z1, x2, y2, z2)
    counts = reply.get("counts", reply)
    return {name.removeprefix("minecraft:"): n for name, n in counts.items() if isinstance(n, int)}


def reset_arena(mode="survival") -> None:
    """Une arène vide à y = 200, le joueur au-dessus du sol, touche relâchée."""
    if ctl_json("state")["screen"] == "dead":
        ctl("respawn")
        ctl("wait", 5)
    ctl("release")
    ctl("key", KEY, "up")
    ctl("command", "gamerule send_command_feedback false")
    ctl("command", "gamemode creative")
    ctl("command", "difficulty peaceful")  # pas de monstres pendant les scénarios
    ctl("time", 6000)
    ctl("tp", 20.5, 202, 10.5)
    ctl("wait-ready")
    ctl("fill", 0, 200, 0, 40, 232, 40, "air")
    ctl("fill", 0, 200, 0, 40, 200, 40, "stone")
    ctl("command", "kill @e[type=item]")
    ctl("command", "kill @e[type=experience_orb]")
    ctl("tp", 20.5, 201, 10.5)
    ctl("look", 0, 0)
    ctl("command", "clear")
    ctl("command", "effect clear @s")
    ctl("command", "effect give @s minecraft:instant_health 1 10")
    ctl("command", "effect give @s minecraft:saturation 1 20")
    ctl("command", f"gamemode {mode}")
    ctl("wait", 2)


def scenario(function):
    SCENARIOS[function.__name__] = function
    return function


@scenario
def arena_and_mod_listed():
    reset_arena()
    check(count(0, 200, 0, 40, 200, 40).get("stone") == 41 * 41, "le sol de l'arène n'est pas complet")
    log = ctl("logs", "--lines", 400)
    check("wasm mods loaded (1)" in log, "dist/mine_for_horizon.hmod n'est pas chargé")
    check("panic" not in log.lower(), "panic dans le log")


@scenario
def handshake():
    """Le serveur lit sa configuration quand l'état actif d'un joueur lui arrive : le fichier créé
    prouve que le message est passé. Le texte à l'écran, qui attend la réponse, est vu dans hud_text."""
    reset_arena()
    config = E2E_HOME / "config" / "mine_for_horizon.json"
    config.unlink(missing_ok=True)
    ctl("key", KEY, "down")
    ctl("wait", 5)
    ctl("key", KEY, "up")
    check(config.exists(), "config/mine_for_horizon.json absent : le serveur n'a pas reçu l'état")
    check(json.loads(config.read_text())["max_blocks"] == 64, "config/mine_for_horizon.json faux")


# --- Aides pour le minage -------------------------------------------------------------------

PICK = "minecraft:diamond_pickaxe"
SHAPES = ["Free", "Tunnel1x2", "Tunnel3x3", "Square3x3", "StairsUp", "StairsDown"]
SHAPE_FILE = E2E_HOME / ".shape"


def hold(item: str) -> None:
    ctl("select", 1)
    ctl("command", f"item replace entity @s weapon.mainhand with {item}")
    ctl("wait", 2)


def key_down() -> None:
    ctl("key", KEY, "down")
    ctl("wait", 3)


def set_shape(name: str) -> None:
    """Fait tourner la molette jusqu'à `name`, touche maintenue. Le jeu garde la forme choisie."""
    current = int(SHAPE_FILE.read_text()) if SHAPE_FILE.exists() else 0
    steps = (SHAPES.index(name) - current) % len(SHAPES)
    if steps:
        ctl("scroll-at", 320, 180, -steps)
        SHAPE_FILE.write_text(str(SHAPES.index(name)))
    ctl("wait", 3)


def mine(x, y, z, face="north", timeout=40) -> dict:
    ctl("wait", 2)
    ctl("look-at", "block", x, y, z, face)
    ctl("wait", 3)
    reply = ctl_json("break", x, y, z, "--timeout", timeout)
    ctl("wait", 2)
    return reply


def held() -> dict | None:
    return ctl_json("inventory")["held"]


def items(radius=32) -> list[dict]:
    return [e for e in ctl_json("entities", radius)["entities"] if e["kind"] == "item"]


def orbs(radius=32) -> list[dict]:
    return [e for e in ctl_json("entities", radius)["entities"] if e["kind"] == "orb"]


def item_count(name: str) -> int:
    return sum(e["item"]["count"] for e in items() if e["item"]["item"] == name)


def no_panic() -> None:
    log = ctl("logs", "--lines", 3000).lower()
    check("panicked" not in log, "panic dans le log")


def line(block: str, length: int, z=14, y=202, x=20) -> None:
    """Une ligne de blocs vers le fond de l'arène, le bloc visé en tête."""
    ctl("fill", x, y, z, x, y, z + length - 1, block)


# --- Scénarios de la spec §6.2 --------------------------------------------------------------


@scenario
def no_key():
    reset_arena()
    hold(PICK)
    line("minecraft:iron_ore", 15)
    mine(20, 202, 14)
    check(count(20, 202, 14, 20, 202, 28).get("iron_ore") == 14, "sans touche, un seul bloc doit casser")


@scenario
def free_vein():
    reset_arena()
    hold(PICK)
    line("minecraft:iron_ore", 10)
    line("minecraft:deepslate_iron_ore", 5, z=24)
    key_down()
    set_shape("Free")
    mine(20, 202, 14)
    left = count(20, 202, 14, 20, 202, 28)
    check(not left, f"il reste {left}")
    check(held()["damage"] == 15, f"usure {held()['damage']}, attendu 15")
    check(item_count("minecraft:raw_iron") == 15, f"{item_count('minecraft:raw_iron')} fer brut, attendu 15")
    for item in items():
        distance = abs(item["pos"][2] - 14.5)
        check(distance < 2.5, f"butin à {distance:.1f} blocs du bloc visé")


@scenario
def xp_gathered():
    reset_arena()
    hold(PICK)
    # Plus loin que l'attraction des orbes (8 blocs) : sans regroupement, certaines y resteraient.
    line("minecraft:diamond_ore", 12)
    key_down()
    set_shape("Free")
    before = ctl_json("state")["player"]["xp"]["total"]
    mine(20, 202, 14)
    check(not count(20, 202, 14, 20, 202, 25), "le filon doit casser en entier")
    found = orbs()
    far = [o for o in found if o["pos"][2] > 17]
    check(not far, f"{len(far)} orbes loin du bloc visé")
    after = ctl_json("state")["player"]["xp"]["total"]
    check(found or after > before, "aucune XP")


@scenario
def fatigue():
    # Le client ne reçoit que la faim, pas la saturation, et la fatigue plafonne à 40 d'un coup. On
    # force donc 3 fois le plafond : 20 de saturation, puis la faim. Sans le mod, ces 192 blocs
    # n'ajouteraient que 1 de fatigue. La valeur par défaut est couverte par les tests du moteur.
    config = E2E_HOME / "config" / "mine_for_horizon.json"
    good = config.read_text()
    try:
        reset_arena()
        hold(PICK)
        ctl("command", "difficulty normal")  # en paisible, la faim ne baisse jamais
        config.write_text('{"fatigue_per_block":2}')
        key_down()
        set_shape("Free")
        for _ in range(3):
            ctl("fill", 20, 202, 14, 35, 205, 17, "minecraft:stone")
            mine(20, 202, 14)
            ctl("wait", 12)
        food = ctl_json("state")["player"]["food"]
        check(food <= 16, f"faim à {food}, attendu 16 ou moins")
    finally:
        config.write_text(good)
        ctl("key", KEY, "up")
        ctl("wait", 3)


@scenario
def limit():
    reset_arena()
    hold(PICK)
    ctl("fill", 20, 202, 14, 29, 206, 15, "minecraft:stone")
    key_down()
    set_shape("Free")
    mine(20, 202, 14)
    left = count(20, 202, 14, 29, 206, 15).get("stone")
    check(left == 36, f"il reste {left} blocs, attendu 36")


@scenario
def wrong_tool():
    reset_arena()
    hold("minecraft:stone_pickaxe")
    line("minecraft:diamond_ore", 8)
    key_down()
    set_shape("Free")
    mine(20, 202, 14)
    left = count(20, 202, 14, 20, 202, 21).get("diamond_ore")
    check(left == 7, f"il reste {left} blocs, attendu 7")
    check(not items(), "un mauvais outil ne doit rien faire tomber")


@scenario
def tool_protection():
    reset_arena()
    hold("minecraft:iron_pickaxe[damage=245]")
    line("minecraft:iron_ore", 10)
    key_down()
    set_shape("Free")
    mine(20, 202, 14)
    left = count(20, 202, 14, 20, 202, 23).get("iron_ore")
    check(left == 6, f"il reste {left} blocs, attendu 6")
    tool = held()
    check(tool and tool["damage"] == 249, f"outil : {tool}, attendu usure 249")


@scenario
def last_durability():
    reset_arena()
    hold("minecraft:iron_pickaxe[damage=249]")
    line("minecraft:iron_ore", 10)
    key_down()
    set_shape("Free")
    mine(20, 202, 14)
    left = count(20, 202, 14, 20, 202, 23).get("iron_ore")
    check(left == 9, f"il reste {left} blocs, attendu 9")
    check(held() is None, f"outil : {held()}, attendu cassé")


@scenario
def tunnel_with_chest():
    reset_arena()
    hold(PICK)
    ctl("fill", 18, 201, 14, 22, 205, 22, "minecraft:stone")
    ctl("setblock", 20, 203, 15, "minecraft:dirt")
    ctl("setblock", 20, 202, 16, "minecraft:chest")
    key_down()
    set_shape("Tunnel3x3")
    mine(20, 203, 14)
    left = count(18, 201, 14, 22, 205, 22)
    check(left.get("chest") == 1, f"coffre : {left.get('chest')}")
    check("dirt" not in left, "la terre sur le trajet doit casser")
    check(left.get("stone") == 160, f"{left.get('stone')} pierres, attendu 160")
    check(not count(19, 202, 14, 21, 204, 15), "les 2 premières couches doivent être vides")
    check(count(18, 203, 14, 18, 203, 14).get("stone") == 1, "le bord du tunnel doit rester")
    check(count(20, 203, 22, 20, 203, 22).get("stone") == 1, "le fond doit rester")


@scenario
def all_shapes_wheel():
    reset_arena()
    hold(PICK)
    slot = ctl_json("state")["selected"]
    broken = {}
    box = (10, 201, 14, 30, 215, 40)
    for name in SHAPES:
        ctl("fill", *box, "minecraft:stone")
        key_down()
        set_shape(name)
        before = {tuple(b[:3]) for b in ctl_json("blocks", *box)["blocks"]}
        mine(20, 202, 14)
        after = {tuple(b[:3]) for b in ctl_json("blocks", *box)["blocks"]}
        broken[name] = frozenset(before - after)
        ctl("key", KEY, "up")
        check(ctl_json("state")["selected"] == slot, f"{name} : l'emplacement sélectionné a bougé")
    check(len(set(broken.values())) == len(SHAPES), "deux formes ont cassé les mêmes blocs")
    check(len(broken["Square3x3"]) == 9, f"Carré 3×3 : {len(broken['Square3x3'])} blocs")
    check(len(broken["Tunnel3x3"]) == 64, f"Tunnel 3×3 : {len(broken['Tunnel3x3'])} blocs")
    set_shape_free_with_key()


def set_shape_free_with_key() -> None:
    key_down()
    set_shape("Free")
    ctl("key", KEY, "up")


@scenario
def creative():
    reset_arena("creative")
    line("minecraft:stone", 15)
    key_down()
    set_shape("Free")
    mine(20, 202, 14)
    left = count(20, 202, 14, 20, 202, 28)
    check(not left, f"il reste {left}")
    check(not items(), "le créatif ne doit rien faire tomber")


@scenario
def bad_config():
    config = E2E_HOME / "config" / "mine_for_horizon.json"
    good = config.read_text()
    try:
        reset_arena()
        hold(PICK)
        line("minecraft:stone", 15)
        config.write_text('{"max_blocks":0}')
        key_down()
        set_shape("Free")
        mine(20, 202, 14)
        left = count(20, 202, 14, 20, 202, 28).get("stone")
        check(left == 14, f"config invalide : il reste {left} blocs, attendu 14")
        chat = ctl("chat-log", 20)
        expected = (
            "Mine for Horizon disabled: max_blocks must be an integer from 1 to 1024 (config/mine_for_horizon.json)"
        )
        check(expected in chat, f"pas le message attendu dans le chat : {chat}")
    finally:
        config.write_text(good)
        ctl("key", KEY, "up")
        ctl("wait", 3)
    key_down()
    ctl("tp", 20.5, 201, 11.5)
    mine(20, 202, 15)
    left = count(20, 202, 14, 20, 202, 28)
    check(not left, f"config corrigée : il reste {left}")


# --- Review Focus du plan -------------------------------------------------------------------


@scenario
def sand_column():
    reset_arena()
    hold("minecraft:diamond_shovel")
    ctl("fill", 20, 201, 14, 20, 212, 14, "minecraft:sand")
    key_down()
    set_shape("Free")
    mine(20, 202, 14)
    ctl("wait", 20)
    left = count(20, 201, 14, 20, 214, 14)
    check("sand" not in left, f"il reste {left}")
    check(item_count("minecraft:sand") == 12, f"{item_count('minecraft:sand')} sables, attendu 12")
    no_panic()


@scenario
def door_in_tunnel():
    reset_arena()
    hold(PICK)
    ctl("fill", 19, 201, 14, 21, 203, 14, "minecraft:stone")
    ctl("setblock", 20, 201, 15, "minecraft:oak_door[half=lower]")
    ctl("setblock", 20, 202, 15, "minecraft:oak_door[half=upper]")
    key_down()
    set_shape("Tunnel1x2")
    mine(20, 202, 14)
    ctl("wait", 5)
    check("oak_door" not in count(20, 201, 15, 20, 202, 15), "la porte doit être retirée")
    check(item_count("minecraft:oak_door") == 1, f"{item_count('minecraft:oak_door')} portes, attendu 1")
    no_panic()


@scenario
def key_released_in_screen():
    reset_arena()
    hold(PICK)
    line("minecraft:stone", 15)
    key_down()
    set_shape("Free")
    ctl("key", "e", "tap")
    ctl("wait", 3)
    ctl("key", KEY, "up")
    ctl("wait", 3)
    ctl("key", "esc", "tap")
    ctl("wait", 3)
    mine(20, 202, 14)
    left = count(20, 202, 14, 20, 202, 28).get("stone")
    check(left == 14, f"il reste {left} blocs, attendu 14 : le mod est resté actif")
    no_panic()


@scenario
def empty_hand_logs():
    reset_arena()
    line("minecraft:oak_log", 6)
    key_down()
    set_shape("Free")
    mine(20, 202, 14)
    left = count(20, 202, 14, 20, 202, 19)
    check(not left, f"il reste {left}")
    check(item_count("minecraft:oak_log") == 6, f"{item_count('minecraft:oak_log')} bûches, attendu 6")
    no_panic()


@scenario
def tunnel_into_lava():
    reset_arena()
    hold(PICK)
    ctl("fill", 18, 201, 14, 22, 205, 22, "minecraft:stone")
    ctl("setblock", 20, 203, 16, "minecraft:lava")
    key_down()
    set_shape("Tunnel3x3")
    mine(20, 203, 14)
    state = ctl_json("block", 20, 203, 16)
    opened = count(19, 202, 15, 21, 204, 15)
    check(not {k: v for k, v in opened.items() if "lava" not in k}, f"tunnel non creusé : {opened}")
    ctl("fill", 18, 201, 14, 22, 205, 26, "minecraft:air")
    check("lava" in json.dumps(state), f"la lave a été sélectionnée : {state}")
    no_panic()
    key_up_shape_free()


def key_up_shape_free() -> None:
    set_shape("Free")
    ctl("key", KEY, "up")


# --- Relecture finale -----------------------------------------------------------------------


@scenario
def key_lost_without_release():
    """La fenêtre perd la touche sans le dire aux mods : chat, alt-tab, autres écrans."""
    reset_arena()
    hold(PICK)
    line("minecraft:stone", 15)
    key_down()
    set_shape("Free")
    ctl("release")  # vide les touches physiques sans passer par native_key, comme une perte de focus
    ctl("wait", 3)
    mine(20, 202, 14)
    left = count(20, 202, 14, 20, 202, 28).get("stone")
    check(left == 14, f"il reste {left} blocs, attendu 14 : le mod est resté actif")


@scenario
def border_stops_extras():
    reset_arena()
    hold(PICK)
    line("minecraft:stone", 15)
    ctl("command", "worldborder center 20 14")
    ctl("command", "worldborder set 10")
    try:
        key_down()
        set_shape("Free")
        mine(20, 202, 14)
        left = count(20, 202, 14, 20, 202, 28).get("stone")
    finally:
        ctl("command", "worldborder set 59999968")
    # Le centre tombe au milieu du bloc : la bordure va de z = 9,5 à 19,5, donc z = 20 à 28 restent.
    check(left == 9, f"il reste {left} blocs, attendu 9 : le mod a cassé hors de la bordure")


@scenario
def door_as_target():
    reset_arena()
    hold(PICK)
    ctl("setblock", 20, 201, 14, "minecraft:oak_door[half=lower]")
    ctl("setblock", 20, 202, 14, "minecraft:oak_door[half=upper]")
    key_down()
    set_shape("Tunnel1x2")
    mine(20, 202, 14)
    ctl("wait", 5)
    check("oak_door" not in count(20, 201, 14, 20, 202, 14), "la porte doit être retirée")
    check(item_count("minecraft:oak_door") == 1, f"{item_count('minecraft:oak_door')} portes, attendu 1")
    no_panic()


@scenario
def tall_plant_in_tunnel():
    reset_arena()
    hold(PICK)
    ctl("fill", 19, 201, 14, 21, 203, 14, "minecraft:stone")
    ctl("setblock", 20, 200, 15, "minecraft:grass_block")
    ctl("setblock", 20, 201, 15, "minecraft:sunflower[half=lower]")
    ctl("setblock", 20, 202, 15, "minecraft:sunflower[half=upper]")
    key_down()
    set_shape("Tunnel1x2")
    mine(20, 202, 14)
    ctl("wait", 5)
    check("sunflower" not in count(20, 201, 15, 20, 202, 15), "la plante doit être retirée")
    found = item_count("minecraft:sunflower")
    check(found <= 1, f"{found} tournesols, attendu 1 au plus")
    no_panic()


# --- Texte et aperçu : Claude lit les captures écrites dans E2E_HOME/shots ------------------


SHOTS = E2E_HOME / "shots"


def shot(name: str) -> None:
    SHOTS.mkdir(exist_ok=True)
    ctl("screenshot", SHOTS / f"{name}.png")
    ctl("wait", 2)


def set_language(code: str) -> None:
    """Change la langue du jeu comme l'écran Langue : `options-set` l'applique tout de suite et l'écrit dans options.txt."""
    ctl("options-set", "lang", code)
    ctl("wait", 40)  # les ressources se rechargent
    chosen = ctl_json("options-get", "lang")["options"]["lang"]["value"]
    check(chosen == code, f"la langue du jeu est {chosen}, pas {code}")


# Les langues des captures du texte sous le viseur. de_de n'a pas de fichier dans le mod : le joueur doit lire l'anglais.
HUD_LANGUAGES = ("fr_fr", "en_us", "de_de")


def hud_languages() -> None:
    """Le même texte, « Square 3×3 · 9 blocks », dans chaque langue : le jeu change de langue en cours de partie. Claude
    lit les captures hud_<langue> (compte) et hud_<langue>_shape (la forme seule, le ciel visé)."""
    ctl("wait", 220)  # la discussion s'efface (10 s) : elle cacherait le texte sous le viseur
    try:
        for code in HUD_LANGUAGES:
            set_language(code)
            key_down()
            set_shape("Square3x3")
            ctl("look-at", "block", 20, 203, 14, "north")
            ctl("wait", 4)
            shot(f"hud_{code}")
            ctl("look", 180, -60)
            ctl("wait", 4)
            shot(f"hud_{code}_shape")
            ctl("key", KEY, "up")
            ctl("wait", 3)
    finally:
        set_language("en_us")


@scenario
def hud_text():
    reset_arena()
    hold(PICK)
    ctl("fill", 15, 201, 14, 25, 207, 20, "minecraft:stone")
    key_down()
    set_shape("Square3x3")
    ctl("look-at", "block", 20, 203, 14, "north")
    ctl("wait", 4)
    shot("hud_on")
    ctl("key", KEY, "up")
    ctl("wait", 3)
    hud_languages()
    key_down()
    set_shape("Square3x3")
    mine(20, 203, 14)
    left = count(15, 201, 14, 25, 207, 20).get("stone")
    check(left == 11 * 7 * 7 - 9, f"il reste {left} blocs : la capture doit annoncer 9 blocs")
    set_shape("Free")
    ctl("key", KEY, "up")
    ctl("wait", 3)
    ctl("look-at", "block", 22, 203, 14, "north")
    ctl("wait", 3)
    shot("hud_off")


@scenario
def preview_screens():
    """Claude lit les captures : `E2E_SHOT` les préfixe (une série sans pack, une avec Wisdom)."""
    prefix = os.environ.get("E2E_SHOT", "nopack")
    reset_arena()
    hold(PICK)
    # a : un tunnel dans un mur, seule la face avant se voit.
    ctl("fill", 15, 201, 14, 25, 207, 24, "minecraft:stone")
    key_down()
    set_shape("Tunnel3x3")
    ctl("look-at", "block", 20, 203, 14, "north")
    ctl("wait", 4)
    shot(f"{prefix}_a_on")
    ctl("key", KEY, "up")
    ctl("wait", 4)
    shot(f"{prefix}_a_off")
    # b : un filon suspendu, avec un pilier devant une partie des contours.
    ctl("fill", 15, 201, 14, 25, 207, 24, "minecraft:air")
    ctl("fill", 18, 203, 15, 24, 205, 16, "minecraft:iron_ore")
    ctl("fill", 22, 201, 13, 22, 207, 13, "minecraft:stone")
    ctl("tp", 20.5, 201, 11.5)
    key_down()
    set_shape("Free")
    ctl("look-at", "block", 20, 203, 15, "north")
    ctl("wait", 4)
    shot(f"{prefix}_b_on")
    ctl("key", KEY, "up")
    ctl("wait", 3)


def main() -> int:
    names = sys.argv[1:] or list(SCENARIOS)
    failed = 0
    for name in names:
        try:
            SCENARIOS[name]()
            print(f"PASS {name}")
        except Exception as error:  # chaque scénario continue après l'échec d'un autre
            failed += 1
            print(f"FAIL {name}: {error}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
