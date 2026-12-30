# sdGalleryImporter

AI 生成画像のメタデータを読み取り、画像ごとの txt サイドカーと共有 SQLite
（ギャラリー・ページ・セグメント・行・下書きストーリー・配置）に取り込む
Windows 向けの単体 exe です。

- 画像ファイルの移動・コピー・改変は行いません。
- 書き込みは txt サイドカー、SQLite、実行ログのみです。
- メタデータ抽出は [fast_meta](https://github.com/wai55555/checkImageMetadata) v2.1.0 を
  ライブラリとしてプロセス内で呼び出します（画像ごとの子プロセス起動は行いません）。

## 使い方

exe にフォルダをドラッグ＆ドロップするか、CLI でフォルダを渡します。

```powershell
# 複数フォルダを一括処理（txt サイドカーとログを出力）
.\sdGalleryImporter.exe "C:\Images\gallery-a" "C:\Images\gallery-b"

# サブフォルダも常に処理する
.\sdGalleryImporter.exe --recursive "C:\Images"

# 書き込み内容の予測だけをログに出す
.\sdGalleryImporter.exe --dry-run "C:\Images\gallery-a"

# 自ツール製 txt のみ上書きする
.\sdGalleryImporter.exe --overwrite "C:\Images\gallery-a"

# DB パスの上書き
.\sdGalleryImporter.exe --db "C:\data\story.db" "C:\Images\gallery-a"

# バージョン
.\sdGalleryImporter.exe --version
```

### オプション

| オプション | 説明 |
|---|---|
| `--db <path>` | 取り込み先 SQLite のパス。相対パスは exe のフォルダ基準 |
| `--overwrite` | 自ツール製と判定された txt サイドカーのみ上書きする |
| `--recursive` | 直下に画像があるフォルダも、そのサブフォルダを再帰処理する |
| `--dry-run` | txt と DB への書き込みを行わず、結果の予測をログに出す |
| `--version` | バージョンを表示して終了する |

### 設定ファイル

exe と同じフォルダの `sdGalleryImporter.toml` で DB パスを指定できます。

```toml
db_path = "data\\story.db"
```

- 設定ファイルの相対パスは exe のフォルダ基準で解決します。
- 設定ファイルが無い、または `db_path` が無い場合は、exe と同じフォルダの
  `story.db` を使います。
- 設定ファイルが TOML として不正、または `db_path` が文字列でない場合は、
  既定へフォールバックせず異常終了します。

### ログ

実行ごとに exe と同じフォルダへ `import_YYYYMMDD_HHMMSS.log`
（`--dry-run` 時は `import_dryrun_YYYYMMDD_HHMMSS.log`）を作成します。
同名ファイルがある場合は `_2`, `_3` … を付けます。exe のフォルダに作成できない
場合はカレントディレクトリへ作成します。

## 取り込みの概要

- 引数のフォルダは順に処理します。1 フォルダの失敗で他のフォルダは止まりません。
- 直下に画像（`.png` / `.jpg` / `.jpeg` / `.webp`、大小文字無視）があるフォルダは
  リーフギャラリー、無いフォルダはコンテナギャラリーとしてサブフォルダを再帰処理
  します。画像もサブフォルダも無いフォルダはスキップします。
- ページ順はファイル名の自然順です（数字は ASCII の 0-9 のみを数値チャンクとして比較）。
- txt サイドカーは画像ごとに `<stem>.txt` として出力します。内容は fast_meta CLI の
  出力と同一です。
  - 既存 txt の本文（見出し行を除く）が今回の出力と一致する場合は自ツール製とみなし、
    既定ではスキップします（`--overwrite` で上書き）。
  - 一致しない場合は他者のファイルとみなし、`<stem>_metadata.txt` へ退避します。
    退避先にも他者のファイルがある場合は書き込まず警告を残します。
- 同じ pos＋negative が連続する区間をセグメント（run）としてまとめ、1 セグメント =
  1 配置として下書きストーリーを生成します。配置の `repeat` には連続枚数を設定し、
  `origin_seed` には先頭ページの元 seed を生の値のまま保存します（取得できない場合は NULL）。
- 取り込み済みのリーフギャラリーは再実行時に DB 書き込みのみをスキップし、
  txt の処理は通常どおり行います。既存の `root_path` は大小文字の違いを吸収して
  照合します。

## 対応メタデータ

| 生成元 | 読み取り元 |
|---|---|
| NovelAI | PNG テキストチャンク（`Description` / `Comment`）、JPEG COM の NovelAI 設定 JSON |
| A1111 / Forge | PNG `parameters`、末尾付加データ、JPEG COM、EXIF UserComment、EXIF ImageDescription |
| ComfyUI | `prompt`（API 形式 JSON）、`workflow`（UI 形式 JSON）、EXIF UserComment の JSON |
| SwarmUI | `parameters` / EXIF UserComment / EXIF Model 内の `sui_image_params` |
| InvokeAI | `invokeai_metadata`（JSON） |

画像の実寸は PNG の IHDR、JPEG の SOF、WebP の VP8/VP8L/VP8X から取得します。
対応外の形式やメタデータが読めない画像は、未抽出またはエラーとして記録し、
取り込み全体は止めません。

## SQLite スキーマ（概要）

- `lines`: 行マスタ（`prompt`, `negative`, `width`, `height`, `prompt_hash`, `origin` など）
- `stories`: ストーリー（`title`, 品質／画風／キャラの各プロンプト, `status`, `origin_gallery_id`）
- `placements`: 配置（`story_id`, `line_id`, `ord`, `repeat`, `segment_id`, `origin_seed`）
- `galleries`: ギャラリー（`parent_id`, `root_path`, `name`, `story_id`, `import_run_id`, `imported_at`）
- `pages`: ページ（`gallery_id`, `file_name`, `seq`, `width`, `height`, `source`, `prompt_hash`, `segment_id`, `txt_status`）
- `segments`: セグメント（`gallery_id`, `seq`, `run_length`, `line_id`, `prompt_full`, `negative_full`, `width`, `height`）
- `import_runs`: 実行記録（`started_at`, `finished_at`, `log_path`, 集計値）

行の照合キー `prompt_hash` は `SHA-256(prompt || "\x00" || negative)` の UTF-8・
小文字 16 進です。既存 DB を開いた場合、スキーマの追加と `prompt_hash` の
バックフィルは起動時に冪等に行われます。

## ビルドとテスト

ビルド前に、隣接ディレクトリへ `sdPromptExtractLibrary` を配置する必要があります。
本リポジトリは `prompt_extract` **0.2.2** を `../sdPromptExtractLibrary/rust` の
path 依存で参照しており、`Cargo.lock` も 0.2.2 を固定しています。0.2.2 を含む
リビジョン（`7abd17c`）をチェックアウトして配置してください。

```powershell
# sdGalleryImporter と同じ親ディレクトリへ配置する
git clone https://github.com/wai55555/sdPromptExtractLibrary.git ..\sdPromptExtractLibrary
git -C ..\sdPromptExtractLibrary checkout 7abd17c

cargo build --release --locked
cargo test --locked
```

生成物: `target\release\sdGalleryImporter.exe`

### 依存関係について

- fast_meta v2.1.0 は Cargo の git tag 依存で固定しています。
- prompt_extract 0.2.2 は `../sdPromptExtractLibrary/rust` の path 依存で固定しています。
  上記のとおり、隣接配置と対応リビジョンのチェックアウトが必要です。
- fast_meta の既定 feature `zlib-ng` は CMake を要求するため、本リポジトリでは
  `default-features = false, features = ["portable-zlib"]` を使用しています。
  展開結果は同一で、txt の出力バイト列にも影響しません。
- SQLite は `rusqlite` の `bundled` を使用しています。

## 開発用ツール

```powershell
# テスト用フィクスチャを実ファイルとして書き出す
cargo run --example write_fixtures -- target\fixtures

# ギャラリーのページ順・セグメント構成を確認する
cargo run --release --example survey_gallery -- "C:\Images\gallery"

# 処理速度を計測する
cargo run --release --example bench_extract -- "C:\Images\gallery"
```
