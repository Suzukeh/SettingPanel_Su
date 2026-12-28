## SettingPanel_Su v0.1.1

AviUtl2（AviUtl ExEdit2）のオブジェクト設定画面を模して、対象オブジェクトの基本設定（入力・出力）およびフィルタ効果の設定項目・現在フレームの動的値を描画するスクリプト＆プラグインです。

本バージョンは `v0.1.0` の監査で見つかった不具合・UI 再現精度・安全性の改善一式をまとめたパッチリリースです。

### 収録

- `Plugin/SettingPanel_Su/SettingPanel_Su.aux2`（汎用プラグイン兼 Lua スクリプトモジュール）
- `Script/Suzuke/SettingPanelObj_Su.obj2`（別レイヤー参照用カスタムオブジェクト）
- `Script/Suzuke/SettingPanel_Su.anm2`（自身参照用アニメーション効果・適用位置より上のみ表示）

### v0.1.0 からの変更点

- **初期化・データ取得修正**:
  - 新規起動時（`on_project_load` 未発火経路）でも `style.conf` 連動とスクリプト範囲スキャンが効くよう `register()` で初期化フラグを設定
  - 中間点無視（`twopoint`）時の終点誤取得、先頭整数・終点小数の桁数丸め、同名フィルタ重複時のエイリアス照合、統合カードの有効/ロック反映、`図形 / ライン幅` 上限（`0..4000`）を修正
- **スクリプト安全性・挙動改善**:
  - `SettingPanelObj_Su.obj2` で Layer 1 時の自己参照を防止（`対象レイヤーが存在しません` 表示）
  - `SettingPanel_Su.anm2` で `パネルのみ` 時はオフセット項目を非表示、絞り込み 0 件時は元画像を残さず非表示、`tempbuffer` サイズ上限（`max(4096, ow, oh)`）を設定
  - `PANEL_STORE` 上限を 64・TTL 30 秒の自動掃除へ変更し、`discard_panel(token)` と Lua 側 `pcall` 保護を追加
- **UI 再現精度・描画改善**:
  - フィルタカードのリンクアイコンを非表示（オブジェクト本体 5 アイコン / フィルタ 4 アイコン）
  - `AviUtl2連動` で `TitleHeader` と `SettingItemHeight` を反映、`カスタム` の明暗コントラスト自動調整
  - 半透明ヘッダー二重合成解消、複数行テキスト上詰め、4096px 上限クランプ時の右端透過フリンジ解消、`scroll_y` クランプ、狭い幅での色行レイアウト調整

### インストール

1. 下の `SettingPanel_Su-v0.1.1.zip` をダウンロードして展開
2. `Plugin/SettingPanel_Su/` を `data/Plugin/` へ、`Script/Suzuke/` を `data/Script/` へ配置
3. AviUtl2 を起動し直すと、カスタムオブジェクトの「情報」ラベル配下（`SettingPanelObj_Su`）およびフィルタ効果の「アニメーション効果」ラベル配下（`SettingPanel_Su`）に追加されます（初回起動時に「スクリプト・プラグインの追加」が出た場合は内容を確認して信頼してください）

※ 手動配置（`Script/Suzuke/`）と AviUtl2 カタログ導入（`Script/SettingPanel_Su/`）を混在させると同名スクリプトが重複して起動エラーになるため、どちらか一方のみ配置してください。

### 動作環境

- AviUtl2（AviUtl ExEdit2）2.1.x（Windows 10 / 11 64bit、v2.1.24 で実機検証済み）
- 追加のランタイム不要

詳しくは [README](https://github.com/Suzukeh/SettingPanel_Su#readme) を参照してください。
