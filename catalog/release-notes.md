## SettingPanel_Su v0.1.0

AviUtl2（AviUtl ExEdit2）のオブジェクト設定画面を模して、対象オブジェクトの基本設定（入力・出力）およびフィルタ効果の設定項目・現在フレームの動的値を描画するスクリプト＆プラグインです。

### 収録

- `Plugin/SettingPanel_Su/SettingPanel_Su.aux2`（汎用プラグイン兼 Lua スクリプトモジュール）
- `Script/Suzuke/SettingPanelObj_Su.obj2`（別レイヤー参照用カスタムオブジェクト）
- `Script/Suzuke/SettingPanel_Su.anm2`（自身参照用アニメーション効果・適用位置より上のみ表示）

### 主な機能

- **AviUtl2 オブジェクト設定 UI の高精細描画** — Direct2D / DirectWrite により、統合ヘッダー（例: `フレームバッファ [基本出力]`）、右側アイコン（オブジェクト本体 5 個 / フィルタ 4 個）、グループ見出し、トラックバー、ドロップダウン、チェックボックス、実機準拠 5 要素の色項目（ラベル＋RGB アイコン・小文字 HEX・スポイト・カラーチップ・RGB 数値）、複数行上詰めテキストを描画
- **時間制御・中間点対応＆表示方式切替** — 既定の `AviUtl2準拠` では時間制御の時計アイコンと現在区間の始点/終点分割バーを再現し、中間点ごとに区間が切り替わります（中間点無視 `twopoint` や全キーフレームの最大小数桁数にも対応）。`トラック表示 = 現在値` で補間値の単一バー表示にも切替可能
- **`.anm2` 適用位置より上のみ表示** — 自身および後続フィルタを一覧に出さず、`obj.draw()` を直接フレームバッファへ呼ばないため後続エフェクトに対応（`パネルのみ` 時はオフセット項目を非表示・絞り込み 0 件時は元画像を残さず非表示）
- **3 種類のテーマ＆レイアウト調整** — `標準`（既定）/ `AviUtl2連動`（`TitleHeader` / `SettingItemHeight` を含む `style.conf` 追従）/ `カスタム`（明暗自動コントラスト調整）、半透明時の二重合成解消、スクロール Y・4096px 上限クランプ、狭いパネル幅の自動レイアウト調整
- **Lua モジュール API** — 他スクリプトから `obj.module("SettingPanel_Su")` でエフェクト名一覧や構造化 JSON を取得可能（`discard_panel(token)` 追加・`pcall` 保護済み）

### v0.1.0 監査・修正反映（2026-12-28）

- 新規起動時（`on_project_load` 未発火経路）でも `style.conf` 連動とスクリプト範囲解析が動くよう `register()` で初期化フラグを設定
- 中間点無視（`twopoint`）時の終点誤取得、先頭整数・終点小数の桁数丸め、同名フィルタ重複時のエイリアス照合、統合カードの有効/ロック反映、`図形 / ライン幅` 上限（`0..4000`）を修正
- `SettingPanelObj_Su.obj2` で Layer 1 時の自己参照を防止、`tempbuffer` サイズ上限・`PANEL_STORE` TTL 自動掃除を追加
- フィルタカードのリンクアイコン非表示（4 アイコン化）、`TitleHeader` / `SettingItemHeight` 反映、半透明ヘッダー二重合成解消、複数行テキスト上詰め、4096px クランプ時の右端余白解消、狭い幅での色行調整を実施

### インストール

1. 下の `SettingPanel_Su-v0.1.0.zip` をダウンロードして展開
2. `Plugin/SettingPanel_Su/` を `data/Plugin/` へ、`Script/Suzuke/` を `data/Script/` へ配置
3. AviUtl2 を起動し直すと、カスタムオブジェクトの「情報」ラベル配下（`SettingPanelObj_Su`）およびフィルタ効果の「アニメーション効果」ラベル配下（`SettingPanel_Su`）に追加されます（初回起動時に「スクリプト・プラグインの追加」が出た場合は内容を確認して信頼してください）

※ 手動配置（`Script/Suzuke/`）と AviUtl2 カタログ導入（`Script/SettingPanel_Su/`）を混在させると同名スクリプトが重複して起動エラーになるため、どちらか一方のみ配置してください。

### 動作環境

- AviUtl2（AviUtl ExEdit2）2.1.x（Windows 10 / 11 64bit、v2.1.24 で実機検証済み）
- 追加のランタイム不要

詳しくは [README](https://github.com/Suzukeh/SettingPanel_Su#readme) を参照してください。
