# SettingPanel_Su

AviUtl2（AviUtl ExEdit2）のオブジェクト設定画面を模して、対象オブジェクトの基本設定（入力・出力）およびフィルタ効果の設定項目・現在フレームの動的値を描画するスクリプト＆プラグインです。

汎用プラグイン兼スクリプトモジュール（`SettingPanel_Su.aux2`）と、別レイヤー参照用カスタムオブジェクト（`.obj2`）・自身参照用アニメーション効果（`.anm2`）の 2 種類のスクリプトで構成されています。

<img src="https://raw.githubusercontent.com/Suzukeh/SettingPanel_Su/refs/heads/main/docs/framebuffer.png" width="720" alt="フレームバッファ [基本出力] の描画例">

> 掲載画像はすべて AviUtl ExEdit2（v2.1.24）実機での描画出力です。

## AI利用について

本ソフトウェアの一部または全部はAIによって作成されています。問題や改善については私の責任感に従い誠実な対応をするつもりですが、私の能力を超えて対応不能なケースが生じうることをご理解ください。

## できること

- **2 形式のスクリプトを同梱**
  - `SettingPanelObj_Su.obj2` — 上・下・指定レイヤーのオブジェクトの設定パネルをカスタムオブジェクトとして配置
  - `SettingPanel_Su.anm2` — 対象オブジェクト自身の**適用位置より上の項目のみ**（基本設定＋自身より上のフィルタ）を「パネルのみ / 元画像に重ねる / 元画像の右 / 元画像の下」で描画（自身と自身より下のフィルタは一覧に出さず、`obj.draw()` を直接フレームバッファへ呼ばないため後続エフェクトに対応）
- **AviUtl2 のオブジェクト設定 UI を Direct2D / DirectWrite で高精細描画**
  - 入力＋出力の統合ヘッダー（例: `フレームバッファ [基本出力]`）と右側アイコン（オブジェクト本体はリンクを含む 5 個、フィルタはリンクなしの 4 個）
  - グループ見出し（`v 描画` 等）とセパレーター
  - トラックバー（二重縦線 `||`、つまみバー、移動モード強調、全キーフレームの最大小数桁数復元、テーマ連動の左右 `< >` 三角、`図形 / ライン幅` の `0..4000` を含むレンジ辞書・スクリプト解析）
  - ドロップダウン、チェックボックス、色項目（ラベル＋RGB 3 円アイコン・小文字 HEX・スポイト・カラーチップ・枠なし RGB 数値の 5 要素。狭い幅でも自動調整）、複数行上詰めテキスト／ファイル表示
- **時間制御・中間点対応＆表示方式切替** — 既定の `AviUtl2準拠` では時間制御トラックバーの時計アイコン・現在区間の始点/終点分割バー・両側 `< >` 矢印を再現し、中間点のあるオブジェクトでは再生フレームが属する区間の始点/終点へ自動切替（中間点無視 `twopoint` にも対応）します。`トラック表示` を `現在値` に切り替えると単一バーで補間値を表示できます
- **3 種類のテーマ** — `標準`（既定）/ `AviUtl2連動`（`TitleHeader` / `SettingItemHeight` を含む `style.conf` 追従）/ `カスタム`（明暗に応じた自動コントラスト調整）＋ 背景不透明度（ヘッダー二重合成なし）・最大高さ・スクロール Y・パネル番号／名前フィルタ
- **他スクリプト向け Lua モジュール API** — 同一 DLL から `SettingPanel_Su` モジュールを公開し、エフェクト名一覧や構造化 JSON を取得可能

<p>
  <img src="https://raw.githubusercontent.com/Suzukeh/SettingPanel_Su/refs/heads/main/docs/animation_midpoint.png" width="430" alt="時間制御・中間点区間切替とフィルタ・無効項目表示">
  <img src="https://raw.githubusercontent.com/Suzukeh/SettingPanel_Su/refs/heads/main/docs/anm2_above_only.png" width="430" alt="SettingPanel_Su.anm2 の適用位置より上のみ表示">
</p>

<img src="https://raw.githubusercontent.com/Suzukeh/SettingPanel_Su/refs/heads/main/docs/semitransparent.png" width="560" alt="背景不透明度 60% の半透明オーバーレイ例">

## 動作環境

- AviUtl2（AviUtl ExEdit2）2.1.x（Windows 10 / 11 64bit、v2.1.24 で実機検証済み）
- 追加のランタイムや外部ツールは不要

## インストール

1. [Releases](https://github.com/Suzukeh/SettingPanel_Su/releases) から `SettingPanel_Su-v*.zip` をダウンロードして展開します。
2. 以下の構成で AviUtl2 の `data` フォルダへ配置します。

```text
data/
  Plugin/
    SettingPanel_Su/
      SettingPanel_Su.aux2
  Script/
    Suzuke/
      SettingPanelObj_Su.obj2
      SettingPanel_Su.anm2
```

3. AviUtl2 を起動し直すと、カスタムオブジェクトの **情報** ラベル配下（`SettingPanelObj_Su`）およびフィルタ効果の **アニメーション効果** ラベル配下（`SettingPanel_Su`）に追加されます。初回起動時に「スクリプト・プラグインの追加」ダイアログが表示された場合は、内容を確認して **信頼して使用する** を選んでください。

> **注意**: 手動配置（`data/Script/Suzuke/`）と AviUtl2 カタログ導入（`data/Script/SettingPanel_Su/`）を混在させると同名スクリプトが重複し、起動時エラー（`Duplicate effects with the same key exist.`）の原因になります。どちらか一方のみ配置してください。

## パラメータ概要

### 共通（表示絞り込み・レイアウト・外観）

| グループ | 項目 | 内容 |
|---|---|---|
| 表示絞り込み | パネル番号 | `0`（全て）または 1 始まりの特定カードのみ表示 |
| 表示絞り込み | 名前フィルタ | カンマ区切りで部分一致するカードのみ表示 |
| 表示絞り込み | 基本設定を表示 / 基本設定を統合表示 | 入力・出力項目の表示有無、および 1 枚のヘッダーへの統合切替 |
| 表示絞り込み | 無効項目を表示 | 無効化中のエフェクトをグレーアウト表示するかどうか |
| 表示絞り込み | ヘッダーアイコン表示 | ヘッダー右端のアイコン（オブジェクト本体 5 個 / フィルタ 4 個）の表示有無 |
| レイアウト・外観 | パネル幅 / UI倍率 | 論理幅（220〜1600）と描画倍率（0.5〜4.0） |
| レイアウト・外観 | 最大高さ / スクロールY | パネル縦方向クリッピングとスクロール位置 |
| レイアウト・外観 | 背景不透明度 / テーマ | 0〜100%、`標準`（既定）/ `AviUtl2連動` / `カスタム` |
| レイアウト・外観 | トラック表示 | `AviUtl2準拠`（既定: 時間制御時計アイコン＋現在区間の始点/終点分割バー）/ `現在値`（単一バーで補間値を表示） |
| カスタム配色 | ヘッダー背景色 / パネル背景色 / 枠線色 / 文字色 / アクセント色 | テーマが `カスタム` のとき適用 |

### 個別項目

- **`SettingPanelObj_Su.obj2`**: `対象指定`（上のレイヤー / 下のレイヤー / レイヤー番号指定）、`対象レイヤー`、`相対レイヤー数`
- **`SettingPanel_Su.anm2`**: `表示方法`（パネルのみ / 元画像に重ねる / 元画像の右 / 元画像の下）、`Xオフセット` / `Yオフセット`、`動画出力時は非表示`（常に適用位置より上の項目のみを表示）

## 他スクリプトからのモジュール利用

`SettingPanel_Su.aux2` が読み込まれていれば、Lua スクリプトから `obj.module("SettingPanel_Su")` でデータ取得関数を呼び出せます。

```lua
local mod = obj.module("SettingPanel_Su")
local scene_frame = obj.frame_s + obj.frame

-- 全エフェクト名（入力・フィルタ・出力）を配列で取得
local names = mod.get_effect_names(obj.layer, scene_frame, obj.frame_s, obj.id)

-- 構造化データ（カード・UI種別・現在値・フラグ等）を JSON 文字列で取得
-- 第 5 引数に effect_id を渡すと、その位置より上の項目のみ返します（0 で全件）
local json = mod.inspect_json(obj.layer, scene_frame, obj.frame_s, obj.id, obj.effect_id, {
    show_io = true,
    merge_io = true,
    show_disabled = true,
})
```

公開関数一覧:

- `render_panel(layer, scene_frame, frame_s, obj_id, stop_at_effect_id, opts)` → `width, height, token`
- `blit_panel(token, dst_ptr, width, height)` → `bool`
- `discard_panel(token)` → `bool`（`blit_panel` を呼ばずに破棄する場合の解放用）
- `get_effect_names(layer, scene_frame, frame_s, obj_id)` → `string[]`
- `inspect_json(layer, scene_frame, frame_s, obj_id, stop_at_effect_id, opts)` → `string`

## ソースからのビルド

Rust（`x86_64-pc-windows-msvc`）が必要です。

```powershell
cd plugin-src
cargo test
cargo build --release --target x86_64-pc-windows-msvc
```

生成された `target/release/setting_panel_su.dll` を `data/Plugin/SettingPanel_Su/SettingPanel_Su.aux2` にリネームして配置します。

配布用 zip を作成する場合:

```powershell
python build_release.py --version v0.1.0 --dll path\to\setting_panel_su.dll
```

（`--dll` を省略した場合は `CARGO_TARGET_DIR` または `plugin-src/target/release/setting_panel_su.dll` を自動検索します。）

## 既知の制約

- AviUtl2 SDK からトラックバーの最小値・最大値（min/max）を直接取得できないため、スクリプトヘッダ解析（`--track@` / `--trackN:`）＋標準エフェクト辞書＋未知項目の値に応じた自動推定でつまみ位置を決定しています。未知の `.auf2` フィルタ等では実際のつまみ位置とズレる場合があります。
- グループ制御やフィルタオブジェクト経由でかけられたエフェクトは別オブジェクト扱いのため、単一オブジェクトのカードには含まれません。
- `SettingPanel_Su.anm2` は、適用先オブジェクトの入力サイズが 0（例: 図形の `サイズ = 0` や空テキスト）または `拡大率 = 0` のとき、AviUtl2 本体の仕様によりアニメーション効果自体が実行スキップされるため非表示になります。サイズ 0 / 拡大率 0 になるオブジェクトを表示し続けたい場合は、別レイヤーへ `SettingPanelObj_Su.obj2` を配置して参照してください。
- 入れ子シーン参照時のオブジェクト ID 照合および動画出力（エンコード）中の動作は、AviUtl2-MCP がシーン追加・動画書き出しに非対応のため未検証です（手動確認対象）。
- `SettingPanel_Su.anm2` で `表示方法 = 元画像に重ねる / 元画像の右 / 元画像の下` を選んだ際、合成用 `tempbuffer` 寸法は `max(4096, 元画像サイズ)` に制限されます。
- スクリプトを修正・追加してトラックバー定義が変わった場合は、AviUtl2 の「キャッシュを破棄」を実行すると再スキャンされます。

## ライセンス

MIT License（[LICENSE](https://github.com/Suzukeh/SettingPanel_Su/blob/main/LICENSE)）
