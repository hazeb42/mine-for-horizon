#!/usr/bin/env python3
"""Écrit dist/ultimine.hnmod depuis bundle/ : le manifeste et les .rs et .toml du mod."""
import pathlib
import zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
BUNDLE = ROOT / "bundle"
OUT = ROOT / "dist" / "ultimine.hnmod"
DATE = (2026, 1, 1, 0, 0, 0)


def add(archive: zipfile.ZipFile, path: pathlib.Path) -> None:
    info = zipfile.ZipInfo(path.relative_to(BUNDLE).as_posix(), DATE)
    info.compress_type = zipfile.ZIP_DEFLATED
    archive.writestr(info, path.read_bytes())


def main() -> None:
    OUT.parent.mkdir(exist_ok=True)
    sources = sorted(
        p for p in (BUNDLE / "mixins" / "ultimine").rglob("*") if p.suffix in (".rs", ".toml")
    )
    with zipfile.ZipFile(OUT, "w") as archive:
        add(archive, BUNDLE / "horizon-native.json")
        for path in sources:
            add(archive, path)
    print(OUT)


if __name__ == "__main__":
    main()
