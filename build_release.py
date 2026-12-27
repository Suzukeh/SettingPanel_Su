# -*- coding: utf-8 -*-
"""EffectInspector_Su の配布 zip を作成する。

  python build_release.py --version v0.1.0
  python build_release.py --version v0.1.0 --dll D:/cargo-target/effect_inspector_Su/x86_64-pc-windows-msvc/release/effect_inspector_su.dll
"""
from __future__ import annotations

import argparse
import hashlib
import os
import shutil
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent
DIST = ROOT / "dist"


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def resolve_dll(explicit: str | None) -> Path:
    candidates: list[Path] = []
    if explicit:
        candidates.append(Path(explicit))
    cargo_target = os.environ.get("CARGO_TARGET_DIR")
    if cargo_target:
        ct = Path(cargo_target)
        candidates.append(ct / "x86_64-pc-windows-msvc" / "release" / "effect_inspector_su.dll")
        candidates.append(ct / "release" / "effect_inspector_su.dll")
    candidates.append(ROOT / "plugin-src" / "target" / "x86_64-pc-windows-msvc" / "release" / "effect_inspector_su.dll")
    candidates.append(ROOT / "plugin-src" / "target" / "release" / "effect_inspector_su.dll")

    for path in candidates:
        if path.is_file():
            return path
    searched = "\n  ".join(str(p) for p in candidates)
    raise FileNotFoundError(f"ビルド済み effect_inspector_su.dll が見つかりません:\n  {searched}")


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--version", default="v0.1.0")
    parser.add_argument("--dll", default=None)
    args = parser.parse_args()

    dll = resolve_dll(args.dll)
    build = ROOT / "build" / "pkg"
    if build.exists():
        shutil.rmtree(build)

    script_dir = build / "Script" / "Suzuke"
    plugin_dir = build / "Plugin" / "EffectInspector_Su"
    script_dir.mkdir(parents=True)
    plugin_dir.mkdir(parents=True)

    for name in [
        "エフェクト設定表示(別レイヤー)_Su.obj2",
        "エフェクト設定表示_Su.anm2",
    ]:
        shutil.copy2(ROOT / "Script" / name, script_dir / name)

    shutil.copy2(dll, plugin_dir / "effect_inspector_Su.aux2")
    shutil.copy2(ROOT / "LICENSE", build / "LICENSE")

    docs = ROOT / "docs"
    if docs.is_dir():
        for source in docs.rglob("*"):
            if source.is_file() and source.suffix.lower() in {".md", ".png", ".gif"}:
                target = build / "docs" / source.relative_to(docs)
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(source, target)

    readme_text = (ROOT / "README.md").read_text(encoding="utf-8-sig")
    readme_text = readme_text.replace(
        "https://raw.githubusercontent.com/Suzukeh/EffectInspector_Su/refs/heads/main/docs/",
        "docs/",
    )
    readme_text = readme_text.replace(
        "https://github.com/Suzukeh/EffectInspector_Su/blob/main/LICENSE",
        "LICENSE",
    )
    (build / "README.md").write_text(readme_text, encoding="utf-8")

    DIST.mkdir(exist_ok=True)
    zip_path = DIST / f"EffectInspector_Su-{args.version}.zip"
    with zipfile.ZipFile(zip_path, "w", zipfile.ZIP_DEFLATED) as archive:
        for path in sorted(build.rglob("*")):
            if path.is_file():
                archive.write(path, path.relative_to(build).as_posix())

    print(f"{zip_path} ({zip_path.stat().st_size / 1024:.1f} KiB)")
    for path in sorted(build.rglob("*")):
        if path.is_file():
            print(f"  {path.relative_to(build).as_posix()}  {sha256(path)}")


if __name__ == "__main__":
    main()
