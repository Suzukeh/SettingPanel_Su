## SettingPanel_Su v0.1.0

AviUtl2（AviUtl ExEdit2）のオブジェクト設定画面を模して、対象オブジェクトの基本設定（入力・出力）およびフィルタ効果の設定項目・現在フレームの動的値を描画するスクリプト＆プラグインです。

### 収録

- `Plugin/SettingPanel_Su/SettingPanel_Su.aux2`（汎用プラグイン兼 Lua スクリプトモジュール）
- `Script/Suzuke/SettingPanelObj_Su.obj2`（別レイヤー参照用カスタムオブジェクト）
- `Script/Suzuke/SettingPanel_Su.anm2`（自身参照用アニメーション効果・適用位置より上のみ表示）

### 主な機能

- **AviUtl2 オブジェクト設定 UI の高精細描画** — Direct2D / DirectWrite により、統合ヘッダー（例: `フレームバッファ [基本出力]`）、右側 5 アイコン、グループ見出し、トラックバー、ドロップダウン、チェックボックス、カラーチップを描画
- **時間制御・中間点対応＆表示方式切替** — 既定の `AviUtl2準拠` では時間制御の時計アイコンと現在区間の始点/終点分割バーを再現し、中間点ごとに区間が切り替わります。`トラック表示 = 現在値` で補間値の単一バー表示にも切替可能
- **`.anm2` 適用位置より上のみ表示** — 自身および後続フィルタを一覧に出さず、`obj.draw()` を直接フレームバッファへ呼ばないため後続エフェクトに対応
- **3 種類のテーマ＆レイアウト調整** — `標準`（既定）/ `AviUtl2連動`（`style.conf` 追従）/ `カスタム`、背景不透明度、最大高さ、スクロール Y、パネル番号／名前フィルタ
- **Lua モジュール API** — 他スクリプトから `obj.module("SettingPanel_Su")` でエフェクト名一覧や構造化 JSON を取得可能

### インストール

1. 下の `SettingPanel_Su-v0.1.0.zip` をダウンロードして展開
2. `Plugin/SettingPanel_Su/` を `data/Plugin/` へ、`Script/Suzuke/` を `data/Script/` へ配置
3. AviUtl2 を起動し直すと、カスタムオブジェクトの「情報」ラベル配下（`SettingPanelObj_Su`）およびフィルタ効果の「アニメーション効果」ラベル配下（`SettingPanel_Su`）に追加されます（初回起動時に「スクリプト・プラグインの追加」が出た場合は内容を確認して信頼してください）

### 動作環境

- AviUtl2（AviUtl ExEdit2）2.1.x（Windows 10 / 11 64bit、v2.1.24 で実機検証済み）
- 追加のランタイム不要

詳しくは [README](https://github.com/Suzukeh/SettingPanel_Su#readme) を参照してください。
