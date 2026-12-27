# AviUtl2 カタログ登録用メモ

登録先は [AviUtl2 カタログ](https://github.com/Neosku/aviutl2-catalog-data) です。
ID は **`Suzuke.SettingPanel_Su`** です。登録はカタログ本体アプリ（v0.3.3）の **パッケージ登録** 画面から手動で行います。

## ファイルの使い分け

| ファイル | 形 | 用途 |
|---|---|---|
| `Suzuke.SettingPanel_Su.gui-import.json` | **配列** `[ { ... } ]` | 登録画面の **JSON入力** へ貼り付ける（主経路） |
| `Suzuke.SettingPanel_Su.json` | **単一オブジェクト** `{ ... }` | 内容確認・正本参照用（そのままでは GUI に貼れない） |

`gui-import.json` には `installer.source` に `"direct": null` を含めています。
カタログアプリ v0.3.3 の取り込み時に `github` 指定が落ちるのを防ぐための必須指定です。

## 同梱画像（`catalog/images/`）

- サムネイル: `Suzuke.SettingPanel_Su_thumbnail.png`（`206 x 206`）
- 説明画像 1: `Suzuke.SettingPanel_Su_preview.png`（`1280 x 720`）
- 説明画像 2: `Suzuke.SettingPanel_Su_features.png`（`1280 x 720`）

いずれも最新版 AviUtl ExEdit2（v2.1.24）実機の 1:1 等倍描画出力から作成しています。

## 登録手順（GUI）

1. AviUtl2 カタログアプリを開き、サイドバーの **パッケージ登録** を選ぶ
2. **JSON入力** を開き、`catalog/Suzuke.SettingPanel_Su.gui-import.json` の中身を貼り付ける
3. 取り込まれた ID（`Suzuke.SettingPanel_Su`）・各項目を確認する
4. `catalog/images/` のサムネイル 1 点と説明画像 2 点をアップロードする
5. **テスト** を実行し、`SettingPanel_Su-v0.1.0.zip` の取得・配置手順・ハッシュが通ることを確認する
6. 問題なければユーザー操作で送信する

## 検証スクリプト

配布 ZIP とカタログ JSON・画像・`XXH3_128` ハッシュの整合性は次で確認できます。

```powershell
python catalog/verify_catalog.py
```

## 補足

- パッケージ種別は、ユーザー操作の中心が `.obj2` / `.anm2` のため `スクリプト` にしています（`SettingPanel_Su.aux2` を同時配置）。
- `description` は GitHub の README を raw URL で参照しています。
- リリース zip のファイル名は `^SettingPanel_Su-v.*\.zip$` に一致させてください。
