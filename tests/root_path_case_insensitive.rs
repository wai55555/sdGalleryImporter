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
