#!/usr/bin/env python3
"""Scénarios en jeu d'Ultimine : python3 tools/e2e.py [noms...]. Le jeu de test doit tourner."""
import json
import os
import pathlib
import subprocess
import sys

HOME = pathlib.Path.home()
ROOT = pathlib.Path(__file__).resolve().parent.parent
E2E_HOME = pathlib.Path(os.environ["E2E_HOME"])
DATA = HOME / ".local/share/horizon-launcher"
INSTANCE = "ultimine-test"
KEY = "key.keyboard.grave.accent"
SCENARIOS = {}


def version_dir() -> pathlib.Path:
    instances = json.loads((DATA / "instances.json").read_text())["instances"]
    return DATA / "versions" / instances[INSTANCE]["version"]


VERSION = version_dir()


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
    ctl("release")
    ctl("key", KEY, "up")
    ctl("command", "gamemode creative")
    ctl("tp", 20.5, 202, 10.5)
    ctl("wait-ready")
    ctl("fill", 0, 200, 0, 40, 232, 40, "air")
    ctl("fill", 0, 200, 0, 40, 200, 40, "stone")
    ctl("command", "kill @e[type=item]")
    ctl("command", "kill @e[type=experience_orb]")
    ctl("tp", 20.5, 201, 10.5)
    ctl("look", 0, 0)
    ctl("command", "effect give @s minecraft:instant_health 1 10")
    ctl("command", f"gamemode {mode}")
    ctl("wait", 2)


def scenario(function):
    SCENARIOS[function.__name__] = function
    return function


@scenario
def arena_and_mod_listed():
    reset_arena()
    check(count(0, 200, 0, 40, 200, 40).get("stone") == 41 * 41, "le sol de l'arène n'est pas complet")
    mods = json.loads((VERSION / "native-mods.json").read_text())["mods"]
    ids = [m["id"] for m in mods]
    check(len(ids) == 8 and "ultimine" in ids and "veinminer" not in ids, f"mods construits : {ids}")
    log = ctl("logs", "--lines", 400)
    check("panic" not in log.lower(), "panic dans le log")


@scenario
def handshake():
    reset_arena()
    config = E2E_HOME / "config" / "ultimine.json"
    ctl("key", KEY, "down")
    ctl("wait", 5)
    ctl("key", KEY, "up")
    log = ctl("logs", "--lines", 400)
    check("ultimine: serveur prêt (max_blocks=64, max_depth=32)" in log, "le serveur n'a pas répondu")
    check(json.loads(config.read_text())["max_blocks"] == 64, "config/ultimine.json absent ou faux")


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
