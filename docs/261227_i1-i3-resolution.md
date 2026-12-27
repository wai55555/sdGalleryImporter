# 改修事項 I-1〜I-3 決着記録

- 日付: 2026-12-27
- 対象リポジトリ: sdGalleryImporter
- 前提: フロントエンド側の改修事項メモ I-1〜I-3 はすべて決着済み。確認記録の PR は作成しない。

## I-1: `placements.origin_seed` 列の実装

- `placements.origin_seed` 列を実装し、**PR #7 が収束・merge 済み**（main `77d4859`、`cargo test` 82 passed）。
- 取り込み時に、segment 先頭ページの画像メタデータ seed を**生の値のまま** `placements.origin_seed` へ書き込む。
  - 取得元は形式ごとの既存の抽出経路に合わせる（NovelAI の `Comment` の `seed`、A1111 の `Seed`、SwarmUI / InvokeAI の `seed`、ComfyUI の sampler seed）。
  - 取得できないページ・形式では NULL とし、取り込みは止めない。
- 既存 DB に対しては、起動時の既存の冪等なスキーマ用意（1トランザクション）で `ALTER TABLE placements ADD COLUMN origin_seed BLOB` が実行され、既存データを壊さずに列が追加される。
- seed は segment の同一性判定（pos＋negative の完全一致）には使わない。

## I-2: 正規化しない方針

- importer 側では `origin_seed` の値を**正規化・変換しない**（決着済み）。
  - 整数は整数、文字列は文字列、`-1` などの番兵値もそのまま格納する。
  - SQLite 側で型変換されないよう、列は BLOB アフィニティ（`origin_seed BLOB`）とする。
- 値の解釈・正規化はフロント側の責務とし、importer はメタデータの生の値を渡す。

## I-3: 元画像への経路（`segment_id` から先頭ページ画像へ）

- 現行スキーマで要件を満たしており、**コード変更なし**。
- `placements.segment_id` から `segments` を経由し、`pages` のうち同じ `segment_id` を持つ行の `seq` 最小のものを先頭ページとして、`galleries.root_path` ＋ `pages.file_name` で画像ファイルへ SQL のみで一意にたどれる。

```sql
SELECT g.root_path || '\' || p.file_name AS image_path
FROM placements pl
JOIN segments s ON s.id = pl.segment_id
JOIN pages p ON p.id = (
    SELECT p2.id FROM pages p2
    WHERE p2.segment_id = s.id
    ORDER BY p2.seq ASC, p2.id ASC
    LIMIT 1
)
JOIN galleries g ON g.id = s.gallery_id
WHERE pl.id = ?;
```

- `pages.seq` はリーフ内の自然順で 0 始まりの連番として importer が書き込み、segment 内で一意。`ORDER BY seq ASC, id ASC LIMIT 1` で決定的に先頭ページを選べる。
- 実サンプルを取り込んで確認済み:
  - placement 154 件すべてが上記 SQL で 1 行に結合でき、画像ファイルが実在した（欠落 0）。
  - `placements.segment_id IS NULL` は 0 件、segment 内の `seq` 重複は 0 件、ページを持たない segment は 0 件。

## 参考: `origin_seed` 再取り込みの実地確認

- 実サンプルの NovelAI CG 集 80 枚（コピー）をテスト用 DB へ取り込み、生成出力フォルダ相当（画像と `story.db` のコピー）を再取り込みして確認した。
- 再取り込み前後で **154 placement の `origin_seed` が元メタデータの seed と全件一致**し、型はすべて integer の生の値だった（不一致 0 件、再取り込み前後の一覧も一致）。
- 確認は読み取りとテスト用 DB への取り込みのみで行い、実 DB への取り込みは行っていない。

## 参照

- 仕様書: [`docs/261127_plan-sd-gallery-importer.md`](261127_plan-sd-gallery-importer.md)（§4.1, §4.3, §4.5, §6.6, §9.2）
- 抽出の共通ライブラリ移行: [`docs/phase2-migration.md`](phase2-migration.md)
