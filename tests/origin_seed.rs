//! placements.origin_seed（元 seed の生の保持）。

mod common;

#[path = "common/harness.rs"]
mod harness;

use common::db::{write_legacy_db, HashColumn};
use common::*;
use harness::{path_string, TestEnv};
use rusqlite::types::Value;
use rusqlite::Connection;
use serde_json::{json, Value as JsonValue};
use std::fs;
use std::path::Path;

fn write(dir: &Path, name: &str, bytes: &[u8]) {
    fs::create_dir_all(dir).expect("ディレクトリを作成できる");
    fs::write(dir.join(name), bytes).expect("ファイルを書き込める");
}

fn novelai_seed_png(pos: &str, neg: &str, seed: Option<JsonValue>) -> Vec<u8> {
    let mut comment = json!({"prompt": pos, "uc": neg});
    if let Some(seed) = seed {
        comment["seed"] = seed;
    }
    png(&PngSpec::default()
        .size(64, 48)
        .text("Description", pos)
        .text("Comment", comment.to_string()))
}

fn swarmui_seed_png(pos: &str, neg: &str, seed: JsonValue) -> Vec<u8> {
    let params = json!({
        "sui_image_params": {
            "prompt": pos,
            "negativeprompt": neg,
            "seed": seed,
        }
    })
    .to_string();
    png(&PngSpec::default().size(64, 48).text("parameters", params))
}

fn invokeai_seed_png(pos: &str, neg: &str, seed: JsonValue) -> Vec<u8> {
    let metadata = json!({
        "positive_prompt": pos,
        "negative_prompt": neg,
        "seed": seed,
    })
    .to_string();
    png(&PngSpec::default()
        .size(64, 48)
        .text("invokeai_metadata", metadata))
}

fn comfyui_seed_png(pos: &str, neg: &str, seed: i64, advanced: bool) -> Vec<u8> {
    let graph = if advanced {
        json!({
            "3": {"class_type": "KSamplerAdvanced", "inputs": {
                "noise_seed": seed,
                "positive": ["7", 0],
                "negative": ["6", 0],
            }},
            "6": {"class_type": "CLIPTextEncode", "inputs": {"text": neg}},
            "7": {"class_type": "CLIPTextEncode", "inputs": {"text": pos}},
        })
    } else {
        json!({
            "3": {"class_type": "KSampler", "inputs": {
                "seed": seed,
                "positive": ["7", 0],
                "negative": ["6", 0],
            }},
            "6": {"class_type": "CLIPTextEncode", "inputs": {"text": neg}},
            "7": {"class_type": "CLIPTextEncode", "inputs": {"text": pos}},
        })
    };
    comfyui_png(&graph.to_string())
}

fn a1111_seed_params(pos: &str, neg: &str, tail: &str) -> Vec<u8> {
    a1111_png(&format!("{pos}\nNegative prompt: {neg}\n{tail}"))
}

#[derive(Debug, PartialEq)]
struct PlacementSeed {
    file_name: String,
    value: Value,
    type_name: String,
}

fn placement_seeds(db_path: &Path) -> Vec<PlacementSeed> {
    let connection = Connection::open(db_path).expect("DB を開ける");
    let mut statement = connection
        .prepare(
            "SELECT p.file_name, pl.origin_seed, typeof(pl.origin_seed)
             FROM placements pl
             JOIN segments s ON s.id = pl.segment_id
             JOIN pages p ON p.segment_id = s.id
             ORDER BY p.seq",
        )
        .unwrap();
    statement
        .query_map([], |row| {
            Ok(PlacementSeed {
                file_name: row.get(0)?,
                value: row.get(1)?,
                type_name: row.get(2)?,
            })
        })
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

fn build_seeded_gallery(dir: &Path) {
    write(
        dir,
        "001.png",
        &novelai_seed_png("pos 001", "neg 001", Some(json!(12345))),
    );
    write(
        dir,
        "002.png",
        &novelai_seed_png("pos 002", "neg 002", Some(json!("0042"))),
    );
    write(
        dir,
        "003.png",
        &novelai_seed_png("pos 003", "neg 003", None),
    );
    write(
        dir,
        "004.png",
        &a1111_seed_params("pos 004", "neg 004", "Steps: 20, Sampler: Euler, Seed: -1"),
    );
    write(
        dir,
        "005.png",
        &a1111_seed_params(
            "pos 005",
            "neg 005",
            "Steps: 20, Sampler: Euler, Seed: 9876543210",
        ),
    );
    write(
        dir,
        "006.png",
        &a1111_seed_params("pos 006", "neg 006", "Steps: 20, Sampler: Euler"),
    );
    write(
        dir,
        "007.png",
        &swarmui_seed_png("pos 007", "neg 007", json!(555)),
    );
    write(
        dir,
        "008.png",
        &swarmui_seed_png("pos 008", "neg 008", json!("0555")),
    );
    write(
        dir,
        "009.png",
        &invokeai_seed_png("pos 009", "neg 009", json!(42)),
    );
    write(
        dir,
        "010.png",
        &invokeai_seed_png("pos 010", "neg 010", json!("0024")),
    );
    write(
        dir,
        "011.png",
        &comfyui_seed_png("pos 011", "neg 011", 777, false),
    );
    write(
        dir,
        "012.png",
        &comfyui_seed_png("pos 012", "neg 012", 888, true),
    );
    write(dir, "013.png", &description_only_png("pos 013"));
    write(
        dir,
        "014.png",
        &a1111_seed_params(
            "pos 014",
            "neg 014",
            "Steps: 20, Sampler: Euler, Lora hashes: \"a: 111, b: 222\", Seed: 4444, Size: 512x512",
        ),
    );
    // ComfyUI のグラフが辿れず A1111 parameters へフォールバックする経路
    let unresolvable = r#"{
      "1": {"class_type":"KSampler","inputs":{"positive":["2",0],"negative":["3",0]}},
      "2": {"class_type":"Mystery Loader","inputs":{}}
    }"#;
    write(
        dir,
        "015.png",
        &png(&PngSpec::default()
            .size(64, 48)
            .text("prompt", unresolvable)
            .text(
                "parameters",
                "pos 015\nNegative prompt: neg 015\nSteps: 20, Sampler: Euler, Seed: 2468",
            )),
    );
}

#[test]
fn origin_seed_is_stored_raw_and_reproduced_on_reimport() {
    let env = TestEnv::new("origin-seed-main");
    let gallery = env.work("work/g1");
    build_seeded_gallery(&gallery);
    let gallery_text = path_string(&gallery);

    let first = env.run_strs(&[&gallery_text]);
    assert_eq!(
        first.code, 0,
        "stderr: {}\nlog:\n{}",
        first.stderr, first.log
    );
    let db1 = env.exe_dir.join("story.db");
    let expected = vec![
        PlacementSeed {
            file_name: "001.png".into(),
            value: Value::Integer(12345),
            type_name: "integer".into(),
        },
        PlacementSeed {
            file_name: "002.png".into(),
            value: Value::Text("0042".into()),
            type_name: "text".into(),
        },
        PlacementSeed {
            file_name: "003.png".into(),
            value: Value::Null,
            type_name: "null".into(),
        },
        PlacementSeed {
            file_name: "004.png".into(),
            value: Value::Integer(-1),
            type_name: "integer".into(),
        },
        PlacementSeed {
            file_name: "005.png".into(),
            value: Value::Integer(9876543210),
            type_name: "integer".into(),
        },
        PlacementSeed {
            file_name: "006.png".into(),
            value: Value::Null,
            type_name: "null".into(),
        },
        PlacementSeed {
            file_name: "007.png".into(),
            value: Value::Integer(555),
            type_name: "integer".into(),
        },
        PlacementSeed {
            file_name: "008.png".into(),
            value: Value::Text("0555".into()),
            type_name: "text".into(),
        },
        PlacementSeed {
            file_name: "009.png".into(),
            value: Value::Integer(42),
            type_name: "integer".into(),
        },
        PlacementSeed {
            file_name: "010.png".into(),
            value: Value::Text("0024".into()),
            type_name: "text".into(),
        },
        PlacementSeed {
            file_name: "011.png".into(),
            value: Value::Integer(777),
            type_name: "integer".into(),
        },
        PlacementSeed {
            file_name: "012.png".into(),
            value: Value::Integer(888),
            type_name: "integer".into(),
        },
        PlacementSeed {
            file_name: "013.png".into(),
            value: Value::Null,
            type_name: "null".into(),
        },
        PlacementSeed {
            file_name: "014.png".into(),
            value: Value::Integer(4444),
            type_name: "integer".into(),
        },
        PlacementSeed {
            file_name: "015.png".into(),
            value: Value::Integer(2468),
            type_name: "integer".into(),
        },
    ];
    assert_eq!(placement_seeds(&db1), expected);

    // 同じ DB への再実行は DB を書き換えず、origin_seed を保持する
    let second = env.run_strs(&[&gallery_text]);
    assert_eq!(second.code, 0, "{}", second.log);
    assert!(second
        .log
        .contains("取り込み済みのため DB 書き込みをスキップ"));
    assert_eq!(placement_seeds(&db1), expected);

    // 生成物を新しい DB へ再取り込みしても元 seed が再現される
    let db2 = env.work("reimport.db");
    let reimport = env.run_strs(&["--db", &path_string(&db2), &gallery_text]);
    assert_eq!(reimport.code, 0, "{}", reimport.log);
    assert_eq!(placement_seeds(&db2), expected);
}

#[test]
fn missing_seed_leaves_null_and_import_completes() {
    let env = TestEnv::new("origin-seed-null");
    let gallery = env.work("work/g1");
    write(
        &gallery,
        "001.png",
        &novelai_seed_png("pos a", "neg a", None),
    );
    write(
        &gallery,
        "002.png",
        &a1111_seed_params("pos b", "neg b", "Steps: 20, Sampler: Euler"),
    );

    let result = env.run_strs(&[&path_string(&gallery)]);
    assert_eq!(result.code, 0, "{}", result.log);
    let seeds = placement_seeds(&env.exe_dir.join("story.db"));
    assert_eq!(seeds.len(), 2);
    for seed in &seeds {
        assert_eq!(seed.value, Value::Null);
        assert_eq!(seed.type_name, "null");
    }
}

#[test]
fn origin_seed_uses_first_page_seed_and_does_not_split_segments() {
    let env = TestEnv::new("origin-seed-first");
    let gallery = env.work("work/g1");
    write(
        &gallery,
        "001.png",
        &novelai_seed_png("same pos", "same neg", Some(json!(100))),
    );
    write(
        &gallery,
        "002.png",
        &novelai_seed_png("same pos", "same neg", Some(json!(200))),
    );

    let result = env.run_strs(&[&path_string(&gallery)]);
    assert_eq!(result.code, 0, "{}", result.log);
    let connection = Connection::open(env.exe_dir.join("story.db")).unwrap();
    let (segments, run_length): (i64, i64) = connection
        .query_row(
            "SELECT COUNT(*), COALESCE(MAX(run_length), 0) FROM segments",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(
        (segments, run_length),
        (1, 2),
        "seed の差では segment を分けない"
    );
    let (seed, type_name): (Value, String) = connection
        .query_row(
            "SELECT origin_seed, typeof(origin_seed) FROM placements",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!((seed, type_name.as_str()), (Value::Integer(100), "integer"));
}

#[test]
fn existing_db_without_origin_seed_is_migrated_without_breaking_data() {
    let env = TestEnv::new("origin-seed-legacy");
    let legacy = env.work("legacy.db");
    write_legacy_db(&legacy, &[("legacy pos", "legacy neg")], HashColumn::Absent).unwrap();
    let gallery = env.work("work/g1");
    write(
        &gallery,
        "001.png",
        &novelai_seed_png("pos 001", "neg 001", Some(json!(12345))),
    );
    let legacy_text = path_string(&legacy);
    let gallery_text = path_string(&gallery);

    let result = env.run_strs(&["--db", &legacy_text, &gallery_text]);
    assert_eq!(
        result.code, 0,
        "stderr: {}\nlog:\n{}",
        result.stderr, result.log
    );
    let connection = Connection::open(&legacy).expect("DB を開ける");

    let columns: Vec<(String, String)> = connection
        .prepare("PRAGMA table_info(placements)")
        .unwrap()
        .query_map([], |row| Ok((row.get(1)?, row.get(2)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    let origin_seed_column = columns
        .iter()
        .find(|(name, _)| name == "origin_seed")
        .expect("既存 DB に origin_seed 列が追加される");
    assert_eq!(origin_seed_column.1, "BLOB");

    let (legacy_seed, legacy_type): (Value, String) = connection
        .query_row(
            "SELECT pl.origin_seed, typeof(pl.origin_seed)
             FROM placements pl JOIN stories s ON s.id = pl.story_id
             WHERE s.title = 'legacy story'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!((legacy_seed, legacy_type.as_str()), (Value::Null, "null"));
    let legacy_line: String = connection
        .query_row("SELECT prompt FROM lines WHERE id = 1", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(legacy_line, "legacy pos");

    let (new_seed, new_type): (Value, String) = connection
        .query_row(
            "SELECT pl.origin_seed, typeof(pl.origin_seed)
             FROM placements pl JOIN stories s ON s.id = pl.story_id
             WHERE s.title = 'g1'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(
        (new_seed, new_type.as_str()),
        (Value::Integer(12345), "integer")
    );

    // 2 回目も冪等に開ける
    let again = env.run_strs(&["--db", &legacy_text, &gallery_text]);
    assert_eq!(again.code, 0, "{}", again.log);
    let count: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('placements') WHERE name = 'origin_seed'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(count, 1);
}
