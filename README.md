# EffectInspector_Su（エフェクト設定表示_Su）

AviUtl2（AviUtl ExEdit2）のオブジェクト設定画面を模して、対象オブジェクトに適用されている全エフェクト・設定項目・現在フレームの動的値を描画するスクリプト＆プラグインです。

汎用プラグイン兼スクリプトモジュール（`effect_inspector_Su.aux2`）と、別レイヤー参照用カスタムオブジェクト（`.obj2`）・自身参照用アニメーション効果（`.anm2`）の 2 種類のスクリプトで構成されています。

<img src="https://raw.githubusercontent.com/Suzukeh/EffectInspector_Su/refs/heads/main/docs/framebuffer_dark.png" width="760" alt="フレームバッファ [基本出力] の描画例">

> 掲載画像はすべて AviUtl ExEdit2（v2.1.24）実機での描画出力です。

## AI利用について

本ソフトウェアの一部または全部はAIによって作成されています。問題や改善については私の責任感に従い誠実な対応をするつもりですが、私の能力を超えて対応不能なケースが生じうることをご理解ください。

## できること

- **2 形式のスクリプトを同梱**
  - `エフェクト設定表示(別レイヤー)_Su.obj2` — 上・下・指定レイヤーのオブジェクトのパネルをカスタムオブジェクトとして配置
  - `エフェクト設定表示_Su.anm2` — 対象オブジェクト自身のパネルを「パネルのみ / 元画像に重ねる / 元画像の右 / 元画像の下」で描画（`obj.draw()` を直接フレームバッファへ呼ばないため、後続エフェクトに対応）
- **AviUtl2 のオブジェクト設定 UI を Direct2D / DirectWrite で高精細描画**
  - 入力＋出力の統合ヘッダー（例: `フレームバッファ [基本出力]`）と右側 5 アイコン（リンク・リスト・リセット・鍵・有効/無効チェック）
  - グループ見出し（`v 描画` 等）とセパレーター
  - トラックバー（二重縦線 `||`、つまみバー、移動モード強調、小数桁数復元、左右 `< >` 三角）
  - ドロップダウン、チェックボックス、カラーチップ（HEX 表記付き）、テキスト／ファイル表示
- **動的アニメーション追従** — シーン絶対フレームを指定して `EDIT_SECTION` から現在値を取得するため、中間点・移動モードの変化がそのまま数値とつまみに反映されます
- **4 種類のテーマ** — `AviUtl2連動`（`style.conf` 追従）/ `ダーク` / `標準` / `カスタム` ＋ 背景不透明度・最大高さ・スクロール Y・エフェクト番号／名前フィルタ
- **他スクリプト向け Lua モジュール API** — 同一 DLL から `effect_inspector_Su` モジュールを公開し、エフェクト名一覧や構造化 JSON を取得可能

<p>
  <img src="https://raw.githubusercontent.com/Suzukeh/EffectInspector_Su/refs/heads/main/docs/animation_f40.png" width="460" alt="アニメーション追従とフィルタ・無効エフェクト表示">
  <img src="https://raw.githubusercontent.com/Suzukeh/EffectInspector_Su/refs/heads/main/docs/semitransparent.png" width="460" alt="半透明表示とカラーチップ">
</p>

## 動作環境

- AviUtl2（AviUtl ExEdit2）2.1.x（Windows 10 / 11 64bit、v2.1.24 で実機検証済み）
- 追加のランタイムや外部ツールは不要

## インストール

1. [Releases](https://github.com/Suzukeh/EffectInspector_Su/releases) から `EffectInspector_Su-v*.zip` をダウンロードして展開します。
2. 以下の構成で AviUtl2 の `data` フォルダへ配置します。

```text
data/
  Plugin/
    EffectInspector_Su/
      effect_inspector_Su.aux2
  Script/
    Suzuke/
      エフェクト設定表示(別レイヤー)_Su.obj2
      エフェクト設定表示_Su.anm2
```

3. AviUtl2 を起動し直すと、カスタムオブジェクト／アニメーション効果の **情報** ラベル配下に追加されます。初回起動時に「スクリプト・プラグインの追加」ダイアログが表示された場合は、内容を確認して **信頼して使用する** を選んでください。

> `.obj2` と `.anm2` のベースファイル名を同じにすると AviUtl2 起動時に重複エラーになるため、カスタムオブジェクト側に `(別レイヤー)` を付けています。

## パラメータ概要

### 共通（表示絞り込み・レイアウト・外観）

| グループ | 項目 | 内容 |
|---|---|---|
| 表示絞り込み | エフェクト番号 | `0`（全て）または 1 始まりの特定カードのみ表示 |
| 表示絞り込み | エフェクト名フィルタ | カンマ区切りで部分一致するカードのみ表示 |
| 表示絞り込み | 入出力を表示 / 入出力を統合表示 | 入力・出力項目の表示有無、および 1 枚のヘッダーへの統合切替 |
| 表示絞り込み | 無効エフェクトを表示 | 無効化中のエフェクトをグレーアウト表示するかどうか |
| 表示絞り込み | ヘッダーアイコン表示 | ヘッダー右端の 5 アイコンの表示有無 |
| レイアウト・外観 | パネル幅 / UI倍率 | 論理幅（220〜1600）と描画倍率（0.5〜4.0） |
| レイアウト・外観 | 最大高さ / スクロールY | パネル縦方向クリッピングとスクロール位置 |
| レイアウト・外観 | 背景不透明度 / テーマ | 0〜100%、`AviUtl2連動` / `ダーク` / `標準` / `カスタム` |
| カスタム配色 | ヘッダー背景色 / パネル背景色 / 枠線色 / 文字色 / アクセント色 | テーマが `カスタム` のとき適用 |

### 個別項目

- **`エフェクト設定表示(別レイヤー)_Su.obj2`**: `対象指定`（上のレイヤー / 下のレイヤー / レイヤー番号指定）、`対象レイヤー`、`相対レイヤー数`
- **`エフェクト設定表示_Su.anm2`**: `表示方法`（パネルのみ / 元画像に重ねる / 元画像の右 / 元画像の下）、`Xオフセット` / `Yオフセット`、`間隔`、`自身を一覧から除外`、`動画出力時は非表示`

## 他スクリプトからのモジュール利用

`effect_inspector_Su.aux2` が読み込まれていれば、Lua スクリプトから `obj.module("effect_inspector_Su")` でデータ取得関数を呼び出せます。

```lua
local mod = obj.module("effect_inspector_Su")
local scene_frame = obj.frame_s + obj.frame

-- 全エフェクト名（入力・フィルタ・出力）を配列で取得
local names = mod.get_effect_names(obj.layer, scene_frame, obj.frame_s, obj.id)

-- 構造化データ（カード・UI種別・現在値・フラグ等）を JSON 文字列で取得
local json = mod.inspect_json(obj.layer, scene_frame, obj.frame_s, obj.id, obj.effect_id, {
    show_io = true,
    merge_io = true,
    show_disabled = true,
})
```

公開関数一覧:

- `render_panel(layer, scene_frame, frame_s, obj_id, self_effect_id, opts)` → `width, height, token`
- `blit_panel(token, dst_ptr, width, height)` → `bool`
- `get_effect_names(layer, scene_frame, frame_s, obj_id)` → `string[]`
- `inspect_json(layer, scene_frame, frame_s, obj_id, self_effect_id, opts)` → `string`

## ソースからのビルド

Rust（`x86_64-pc-windows-msvc`）が必要です。

```powershell
cd plugin-src
cargo test
cargo build --release --target x86_64-pc-windows-msvc
```

生成された `target/release/effect_inspector_su.dll` を `data/Plugin/EffectInspector_Su/effect_inspector_Su.aux2` にリネームして配置します。

配布用 zip を作成する場合:

```powershell
python build_release.py --version v0.1.0 --dll path\to\effect_inspector_su.dll
```

（`--dll` を省略した場合は `CARGO_TARGET_DIR` または `plugin-src/target/release/effect_inspector_su.dll` を自動検索します。）

## 既知の制約

- AviUtl2 SDK からトラックバーの最小値・最大値（min/max）を直接取得できないため、スクリプトヘッダ解析（`--track@` / `--trackN:`）＋標準エフェクト辞書＋未知項目の値に応じた自動推定でつまみ位置を決定しています。未知の `.auf2` フィルタ等では実際のつまみ位置とズレる場合があります。
- グループ制御やフィルタオブジェクト経由でかけられたエフェクトは別オブジェクト扱いのため、単一オブジェクトのカードには含まれません。
- 入れ子シーン参照時のオブジェクト ID 照合および動画出力（エンコード）中の動作は未検証です。
- スクリプトを修正・追加してトラックバー定義が変わった場合は、AviUtl2 の「キャッシュを破棄」を実行すると再スキャンされます。

## ライセンス

MIT License（[LICENSE](https://github.com/Suzukeh/EffectInspector_Su/blob/main/LICENSE)）
