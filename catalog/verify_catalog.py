# -*- coding: utf-8 -*-
"""カタログ JSON（通常版・GUIインポート版）と配布 ZIP・実ファイル・画像の整合性を検証する。"""
from __future__ import annotations

import json
import os
import re
import zipfile
from pathlib import Path

import xxhash
from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
CAT_DIR = ROOT / "catalog"
GUI_JSON = CAT_DIR / "Suzuke.SettingPanel_Su.gui-import.json"
RAW_JSON = CAT_DIR / "Suzuke.SettingPanel_Su.json"
IMG_DIR = CAT_DIR / "images"


def resolve_local_source(zip_member: str) -> Path | None:
    if zip_member.startswith("Script/Suzuke/"):
        return ROOT / "Script" / Path(zip_member).name
    if zip_member == "Plugin/SettingPanel_Su/SettingPanel_Su.aux2":
        candidates: list[Path] = []
        cargo_target = os.environ.get("CARGO_TARGET_DIR")
        if cargo_target:
            ct = Path(cargo_target)
            candidates.append(ct / "x86_64-pc-windows-msvc" / "release" / "setting_panel_su.dll")
            candidates.append(ct / "release" / "setting_panel_su.dll")
        candidates.extend(
            [
                Path(r"D:\cargo-target\setting_panel_Su\x86_64-pc-windows-msvc\release\setting_panel_su.dll"),
                ROOT / "plugin-src" / "target" / "x86_64-pc-windows-msvc" / "release" / "setting_panel_su.dll",
                Path(r"C:\AviUtl2\data\Plugin\SettingPanel_Su\SettingPanel_Su.aux2"),
            ]
        )
        for cand in candidates:
            if cand.is_file():
                return cand
    return None


def main() -> None:
    gui_data = json.loads(GUI_JSON.read_text(encoding="utf-8"))
    assert isinstance(gui_data, list) and len(gui_data) == 1, (
        "gui-import.json must be a 1-element JSON array"
    )
    entry = gui_data[0]

    src = entry["installer"]["source"]
    assert "direct" in src and src["direct"] is None, (
        "gui-import.json must include installer.source.direct = null"
    )
    assert src["github"]["owner"] == "Suzukeh"
    assert src["github"]["repo"] == "SettingPanel_Su"

    raw_entry = json.loads(RAW_JSON.read_text(encoding="utf-8"))
    assert isinstance(raw_entry, dict), "raw catalog json must be an object"
    assert "direct" not in raw_entry["installer"]["source"], (
        "raw catalog json should not contain gui-import direct: null"
    )
    assert raw_entry["id"] == entry["id"]
    assert raw_entry["latest-version"] == entry["latest-version"]
    assert raw_entry["version"] == entry["version"]
    assert raw_entry["installer"]["install"] == entry["installer"]["install"]
    assert raw_entry["installer"]["uninstall"] == entry["installer"]["uninstall"]

    version = entry["latest-version"]
    zip_path = ROOT / "dist" / f"SettingPanel_Su-{version}.zip"
    assert zip_path.is_file(), f"Release zip not found: {zip_path}"
    assert re.match(src["github"]["pattern"], zip_path.name), (
        f"zip name does not match github.pattern: {zip_path.name}"
    )

    # 画像存在＆推奨解像度チェック（サムネイル 206x206、説明画像 1280x720）
    for img_group in entry["images"]:
        thumb_path = IMG_DIR / Path(img_group["thumbnail"]).name
        assert thumb_path.is_file() and thumb_path.stat().st_size > 0, (
            f"Missing thumbnail: {thumb_path}"
        )
        with Image.open(thumb_path) as im:
            assert im.size == (206, 206), f"Thumbnail size must be 206x206, got {im.size}"
        for rel in img_group.get("infoImg", []):
            fpath = IMG_DIR / Path(rel).name
            assert fpath.is_file() and fpath.stat().st_size > 0, f"Missing infoImg: {fpath}"
            with Image.open(fpath) as im:
                assert im.size == (1280, 720), f"infoImg size must be 1280x720, got {im.size}"

    # 全バージョンエントリの重複なし・file パス整合を検証
    seen_versions: set[str] = set()
    install_dsts = {
        f"{step['to'].rstrip('/')}/{Path(step['from'].removeprefix('{tmp}/')).name}"
        for step in entry["installer"]["install"]
        if step["action"] == "copy"
    }
    for vitem in entry["version"]:
        vname = vitem["version"]
        assert vname not in seen_versions, f"Duplicate version entry: {vname}"
        seen_versions.add(vname)
        vpaths = {fitem["path"] for fitem in vitem["file"]}
        assert vpaths == install_dsts, f"file paths mismatch in {vname}: {vpaths} != {install_dsts}"
    print(f"[OK] version entries validated: {[v['version'] for v in entry['version']]}")

    ver_entries = [v for v in entry["version"] if v["version"] == version]
    assert len(ver_entries) == 1

    # install copy 元が ZIP 内に存在するか＆XXH3_128 を照合
    install_copy_map: dict[str, str] = {}
    with zipfile.ZipFile(zip_path) as zf:
        assert zf.testzip() is None, f"Corrupt release zip: {zip_path}"
        names = set(zf.namelist())
        for step in entry["installer"]["install"]:
            if step["action"] == "copy":
                rel_from = step["from"].removeprefix("{tmp}/")
                assert rel_from in names, f"copy source missing in zip: {rel_from}"
                dst_path = f"{step['to'].rstrip('/')}/{Path(rel_from).name}"
                install_copy_map[dst_path] = rel_from

        uninstall_paths = {
            s["path"] for s in entry["installer"]["uninstall"] if s["action"] == "delete"
        }
        assert set(install_copy_map.keys()) == uninstall_paths, (
            f"install/uninstall mismatch: {set(install_copy_map.keys())} != {uninstall_paths}"
        )

        for fitem in ver_entries[0]["file"]:
            dst_path = fitem["path"]
            assert dst_path in install_copy_map, f"version file not installed: {dst_path}"
            zip_member = install_copy_map[dst_path]
            expected = fitem["XXH3_128"]
            actual_zip = xxhash.xxh3_128_hexdigest(zf.read(zip_member))
            assert actual_zip == expected, (
                f"ZIP XXH3_128 mismatch for {zip_member}: {actual_zip} != {expected}"
            )
            local_path = resolve_local_source(zip_member)
            if local_path is not None and local_path.is_file():
                actual_local = xxhash.xxh3_128_hexdigest(local_path.read_bytes())
                assert actual_local == expected, (
                    f"Local XXH3_128 mismatch for {local_path}: {actual_local} != {expected}"
                )
                print(f"[OK] XXH3_128 verified ({zip_member} == {local_path.name}): {expected}")
            else:
                print(f"[OK] XXH3_128 verified ({zip_member}, zip only): {expected}")

        # 本番 AviUtl2 環境がある場合は .aux2 配置とスクリプト重複を厳密に検査
        prod_plugin_root = Path(r"C:\AviUtl2\data\Plugin")
        prod_aux2 = prod_plugin_root / "SettingPanel_Su" / "SettingPanel_Su.aux2"
        if prod_plugin_root.is_dir():
            assert prod_aux2.is_file(), f"Missing prod aux2: {prod_aux2}"
            aux_expected = next(
                f["XXH3_128"]
                for f in ver_entries[0]["file"]
                if f["path"].endswith("SettingPanel_Su.aux2")
            )
            actual_prod = xxhash.xxh3_128_hexdigest(prod_aux2.read_bytes())
            assert actual_prod == aux_expected, (
                f"Prod aux2 XXH3_128 mismatch: {actual_prod} != {aux_expected}"
            )
            print(f"[OK] Prod aux2 XXH3_128 verified: {actual_prod}")

        manual_dir = Path(r"C:\AviUtl2\data\Script\Suzuke")
        catalog_dir = Path(r"C:\AviUtl2\data\Script\SettingPanel_Su")
        if manual_dir.is_dir() and catalog_dir.is_dir():
            manual_scripts = {p.name for p in manual_dir.iterdir() if p.is_file() and "SettingPanel" in p.name}
            catalog_scripts = {p.name for p in catalog_dir.iterdir() if p.is_file()}
            dups = sorted(manual_scripts & catalog_scripts)
            assert not dups, f"Duplicate scripts in Suzuke and SettingPanel_Su: {dups}"
            print("[OK] No duplicate scripts between manual and catalog dirs")

    print("[OK] gui-import.json array format & direct:null verified")
    print("[OK] raw catalog json consistency verified")
    print("[OK] install/uninstall & copy sources verified")
    print("[OK] catalog images verified")
    print("[OK] github.pattern & release zip verified")
    print("ALL CATALOG CHECKS PASSED")


if __name__ == "__main__":
    main()
