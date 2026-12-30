//! existing_gallery が root_path の大小文字差を吸収すること。

mod common;

#[path = "common/harness.rs"]
mod harness;

use common::*;
use harness::{path_string, TestEnv};
use rusqlite::{params, Connection};
use sd_gallery_importer::db::Database;
use std::fs;
use std::path::Path;

fn write(dir: &Path, name: &str, bytes: &[u8]) {
    fs::create_dir_all(dir).expect("ディレクトリを作成できる");
    fs::write(dir.join(name), bytes).expect("ファイルを書き込める");
}

fn alternate_case(text: &str) -> String {
    text.chars()
        .enumerate()
        .map(|(index, character)| {
            if index % 2 == 0 {
                character.to_ascii_uppercase()
            } else {
                character
            }
        })
        .collect()
}

fn count(connection: &Connection, table: &str) -> i64 {
    connection
        .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
            row.get(0)
        })
        .unwrap()
}

#[test]
fn existing_gallery_matches_root_path_case_insensitively() {
    let env = TestEnv::new("root-path-case");
    let gallery = env.work("work/g1");
    write(&gallery, "001.png", &novelai_png());
    let gallery_text = path_string(&gallery);

    let first = env.run_strs(&[&gallery_text]);
    assert_eq!(first.code, 0, "{}", first.log);
    let db_path = env.exe_dir.join("story.db");

    let (gallery_id, story_id, stored): (i64, Option<i64>, String) = {
        let connection = Connection::open(&db_path).unwrap();
        connection
            .query_row("SELECT id, story_id, root_path FROM galleries", [], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .unwrap()
    };
    assert_eq!(stored, stored.to_lowercase());

    // 逆方向: 保存が小文字、照合キーが大文字でも一致する（読み取り API で確認）
    {
        let mut database = Database::open_normal(&db_path).unwrap();
        database.prepare_schema().unwrap();
        let found = database
            .existing_gallery(&stored.to_uppercase())
            .unwrap()
            .expect("大小文字違いでも既存ギャラリーを引ける");
        assert_eq!((found.id, found.story_id), (gallery_id, story_id));
    }

    // 既存行を mixed-case に書き換えた状態で、通常の（小文字の）照合キーで再実行する
    let mixed = alternate_case(&stored);
    assert_ne!(mixed, stored);
    assert_eq!(mixed.to_lowercase(), stored);
    {
        let connection = Connection::open(&db_path).unwrap();
        connection
            .execute(
                "UPDATE galleries SET root_path = ?1 WHERE id = ?2",
                params![mixed, gallery_id],
            )
            .unwrap();
    }

    let second = env.run_strs(&[&gallery_text]);
    assert_eq!(second.code, 0, "{}", second.log);
    assert!(
        second
            .log
            .contains("取り込み済みのため DB 書き込みをスキップ"),
        "mixed-case の既存行を照合してスキップする\n{}",
        second.log
    );

    let connection = Connection::open(&db_path).unwrap();
    assert_eq!(count(&connection, "galleries"), 1);
    assert_eq!(count(&connection, "stories"), 1);
    assert_eq!(count(&connection, "pages"), 1);
    assert_eq!(count(&connection, "segments"), 1);
    assert_eq!(count(&connection, "placements"), 1);
    let stored_after: String = connection
        .query_row(
            "SELECT root_path FROM galleries WHERE id = ?1",
            [gallery_id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(stored_after, mixed, "保存済み root_path の値は変更しない");
    let (gallery_count, page_count): (i64, i64) = connection
        .query_row(
            "SELECT gallery_count, page_count FROM import_runs ORDER BY id DESC LIMIT 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!((gallery_count, page_count), (0, 0));
}

#[test]
fn prefers_leaf_over_exact_container_and_skips_unreadable_rows() {
    let env = TestEnv::new("root-path-leaf-over-exact");
    let gallery = env.work("work/g1");
    write(&gallery, "001.png", &novelai_png());
    let gallery_text = path_string(&gallery);
    assert_eq!(env.run_strs(&[&gallery_text]).code, 0);

    let db_path = env.exe_dir.join("story.db");
    let (leaf_id, story_id, stored): (i64, Option<i64>, String) = {
        let connection = Connection::open(&db_path).unwrap();
        connection
            .query_row("SELECT id, story_id, root_path FROM galleries", [], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .unwrap()
    };
    assert!(story_id.is_some());
    let mixed = alternate_case(&stored);

    {
        let connection = Connection::open(&db_path).unwrap();
        // 既存リーフを mixed-case に変更
        connection
            .execute(
                "UPDATE galleries SET root_path = ?1 WHERE id = ?2",
                params![mixed, leaf_id],
            )
            .unwrap();
        // 小文字の完全一致コンテナ行（story_id NULL）
        connection
            .execute(
                "INSERT INTO galleries (parent_id, root_path, name, story_id, import_run_id, imported_at)
                 VALUES (NULL, ?1, 'container', NULL, 1, '2026-12-27T00:00:00+09:00')",
                params![stored],
            )
            .unwrap();
        // root_path が読めない行（非テキスト）を混ぜても走査が止まらないこと
        connection
            .execute(
                "INSERT INTO galleries (parent_id, root_path, name, story_id, import_run_id, imported_at)
                 VALUES (NULL, X'FF00', 'unreadable', NULL, 1, '2026-12-27T00:00:00+09:00')",
                [],
            )
            .unwrap();
    }

    let second = env.run_strs(&[&gallery_text]);
    assert_eq!(second.code, 0, "{}", second.log);
    assert!(
        second
            .log
            .contains("取り込み済みのため DB 書き込みをスキップ"),
        "完全一致コンテナより mixed-case リーフを優先する\n{}",
        second.log
    );
    assert!(!second.log.contains("[失敗]"), "{}", second.log);

    let connection = Connection::open(&db_path).unwrap();
    assert_eq!(count(&connection, "galleries"), 3);
    assert_eq!(count(&connection, "stories"), 1);
    assert_eq!(count(&connection, "pages"), 1);
    assert_eq!(count(&connection, "segments"), 1);
    assert_eq!(count(&connection, "placements"), 1);
    let (leaf_story, leaf_root): (Option<i64>, String) = connection
        .query_row(
            "SELECT story_id, root_path FROM galleries WHERE id = ?1",
            [leaf_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert!(leaf_story.is_some());
    assert_eq!(leaf_root, mixed, "保存済み root_path は変更しない");
    let container_story: Option<i64> = connection
        .query_row(
            "SELECT story_id FROM galleries WHERE root_path = ?1",
            [&stored],
            |row| row.get(0),
        )
        .unwrap();
    assert!(container_story.is_none());
    let (gallery_count, page_count): (i64, i64) = connection
        .query_row(
            "SELECT gallery_count, page_count FROM import_runs ORDER BY id DESC LIMIT 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!((gallery_count, page_count), (0, 0));

    // 再実行しても重複 story が作られない
    let third = env.run_strs(&[&gallery_text]);
    assert_eq!(third.code, 0);
    assert!(third
        .log
        .contains("取り込み済みのため DB 書き込みをスキップ"));
    assert_eq!(count(&connection, "stories"), 1);
    assert_eq!(count(&connection, "galleries"), 3);
}

#[test]
fn prefers_leaf_over_smaller_id_container_when_no_exact_match() {
    let env = TestEnv::new("root-path-leaf-over-small-id");
    let gallery = env.work("work/g1");
    write(&gallery, "001.png", &novelai_png());
    let gallery_text = path_string(&gallery);
    assert_eq!(env.run_strs(&[&gallery_text]).code, 0);

    let db_path = env.exe_dir.join("story.db");
    let (leaf_id, stored): (i64, String) = {
        let connection = Connection::open(&db_path).unwrap();
        connection
            .query_row("SELECT id, root_path FROM galleries", [], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .unwrap()
    };
    let mixed_leaf = alternate_case(&stored);
    let mixed_container = stored.to_uppercase();
    assert_ne!(mixed_leaf, mixed_container);
    assert_eq!(mixed_leaf.to_lowercase(), mixed_container.to_lowercase());

    {
        let connection = Connection::open(&db_path).unwrap();
        connection
            .execute(
                "UPDATE galleries SET root_path = ?1 WHERE id = ?2",
                params![mixed_leaf, leaf_id],
            )
            .unwrap();
        // コンテナ行の id をリーフより小さくし、どちらも完全一致ではない状態にする
        connection
            .execute(
                "INSERT INTO galleries (id, parent_id, root_path, name, story_id, import_run_id, imported_at)
                 VALUES (0, NULL, ?1, 'container', NULL, 1, '2026-12-27T00:00:00+09:00')",
                params![mixed_container],
            )
            .unwrap();
    }

    let result = env.run_strs(&[&gallery_text]);
    assert_eq!(result.code, 0, "{}", result.log);
    assert!(
        result
            .log
            .contains("取り込み済みのため DB 書き込みをスキップ"),
        "完全一致が無い場合も story_id ありのリーフを優先する\n{}",
        result.log
    );
    let connection = Connection::open(&db_path).unwrap();
    assert_eq!(count(&connection, "galleries"), 2);
    assert_eq!(count(&connection, "stories"), 1);
    assert_eq!(count(&connection, "pages"), 1);
    assert_eq!(count(&connection, "segments"), 1);
    assert_eq!(count(&connection, "placements"), 1);
    let container_story: Option<i64> = connection
        .query_row("SELECT story_id FROM galleries WHERE id = 0", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert!(container_story.is_none());
}

#[test]
fn exact_leaf_fast_path_skips_scan_and_type_damage_surfaces_as_error() {
    let env = TestEnv::new("root-path-fast-path-and-damage");
    let gallery = env.work("work/g1");
    write(&gallery, "001.png", &novelai_png());
    let gallery_text = path_string(&gallery);
    assert_eq!(env.run_strs(&[&gallery_text]).code, 0);

    let db_path = env.exe_dir.join("story.db");
    let (leaf_id, stored): (i64, String) = {
        let connection = Connection::open(&db_path).unwrap();
        connection
            .query_row("SELECT id, root_path FROM galleries", [], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .unwrap()
    };

    // 型破損行（story_id が整数でない）を、照合対象とは別の root_path で混入させる
    let damaged_root = format!("{stored}\\damaged");
    {
        let connection = Connection::open(&db_path).unwrap();
        connection
            .execute_batch("PRAGMA foreign_keys = OFF;")
            .unwrap();
        connection
            .execute(
                "INSERT INTO galleries (parent_id, root_path, name, story_id, import_run_id, imported_at)
                 VALUES (NULL, ?1, 'damaged', 'not-an-integer', 1, '2026-12-27T00:00:00+09:00')",
                params![damaged_root],
            )
            .unwrap();
    }

    // (a) 完全一致のリーフがある場合は全件走査せず、型破損行に触れずに返せる
    {
        let mut database = Database::open_normal(&db_path).unwrap();
        database.prepare_schema().unwrap();
        let found = database
            .existing_gallery(&stored)
            .unwrap()
            .expect("exact leaf must be found");
        assert_eq!(found.id, leaf_id);
    }

    // (b) 完全一致が無いフォールバック走査では、型破損行を黙って飛ばさずエラーにする
    {
        let mut database = Database::open_normal(&db_path).unwrap();
        database.prepare_schema().unwrap();
        let result = database.existing_gallery(&format!("{stored}\\no-such-row"));
        assert!(result.is_err(), "type-damaged row must surface as an error");
    }
}
