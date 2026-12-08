# Phase 2 移行: §6 抽出を共通ライブラリへ

- 日付: 2026-12-08
- 対象: 本リポジトリの §6（生成元ごとの pos/neg 抽出）
- 移行先: `../sdPromptExtractLibrary/rust`（クレート `prompt_extract`、semantics_version **0.2.0**）
- 仕様: `../prompt-extract-library/prompt-extract-library-spec.md` §6・§8・§9（U-L3・U-L10・U-L11）

## 変更内容

1. `Cargo.toml` にパス依存を追加:
   `prompt_extract = { path = "../sdPromptExtractLibrary/rust" }`
2. `src/extract.rs` の `analyze` を、レコードを `prompt_extract::Record` に変換して
   `prompt_extract::extract` を呼ぶだけにした。`fast_meta::Source` はライブラリの
   Source 名（`PngText` / `JpegExif` / `Trailing` など）へ対応づける。
   - 旧実装（NovelAI / A1111 / ComfyUI / SwarmUI / InvokeAI の個別関数とテスト）は削除。
   - 抽出の意味論はライブラリが正本。本リポジトリ側には実装を置かない。
3. **U-L3（workflow 形式のみ画像の DB 側抽出）**は、ライブラリが `workflow` を
   候補に含めることで有効になった。追加のスイッチは持たない。

## 検証（読み取り専用）

```bash
cargo run --example verify_section8 -- /mnt/c/tool/gallery-dl/story.db
```

結果（2026-12-08 実行）:

```json
{"pages":35631,"missing_sidecar":0,"same":33183,"newly_extracted":841,
 "content_changed":0,"lost":0,"both_unextracted":1607,
 "workflow_only":0,"workflow_only_extracted":0}
OK: §8 実測（841/0/0、workflow 形式のみ 0）と一致
```

- DB は `SQLITE_OPEN_READ_ONLY` で開き、mtime は不変（`2026-12-07 14:12:35`）。
- `workflow` 形式のみのページは DB コーパスに 0 件のため、U-L3 の有効化による
  新規抽出は 0 件。参考: `workflow` から抽出した 17 ページは、`prompt` が
  bare `NaN` で読めないページ（いずれも移行前は未抽出）。

## 再取り込みの判断材料（§8 実測より）

| 区分 | ページ数 | 移行後の扱い |
|---|---|---|
| 変わらない | 33,183 | 再取り込み不要（`prompt_hash` 同一） |
| 未抽出→抽出 | 841 | 再取り込みすると `prompt_hash` が付き、照合対象になる |
| `source` ラベルのみ変化（`a1111`→`comfyui`） | 1,237 | 本文は同一。ラベルを更新するなら再取り込み |
| 両端未抽出 | 1,607 | 変化なし |

再取り込みの要否・範囲は本リポジトリ仕様側の判断。本移行では本番 DB に書き込んでいない。

## 所見（未解決）

- 移行前の本リポジトリは InvokeAI 旧 `sd-metadata` と、キーワード
  `sui_image_params` 単体のレコード経路を実装していた。いずれもライブラリの
  対象外（U-L8・§6.1 の表）のため、移行後は抽出されない。
  DB コーパス（35,631 ページ）と E: の層化抽出（13,893 枚）では該当 0 件。
  扱いは仕様判断（importer 仕様側）。
