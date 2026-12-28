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

#[derive(Debug, PartialEq)]
struct PlacementDetail {
    file_name: String,
    source: String,
    prompt_full: String,
    negative_full: String,
    value: Value,
    type_name: String,
}

fn placement_details(db_path: &Path) -> Vec<PlacementDetail> {
    let connection = Connection::open(db_path).expect("DB を開ける");
    let mut statement = connection
        .prepare(
            "SELECT p.file_name, p.source, s.prompt_full, s.negative_full,
                    pl.origin_seed, typeof(pl.origin_seed)
             FROM placements pl
             JOIN segments s ON s.id = pl.segment_id
             JOIN pages p ON p.segment_id = s.id
             ORDER BY p.seq",
        )
        .unwrap();
    statement
        .query_map([], |row| {
            Ok(PlacementDetail {
                file_name: row.get(0)?,
                source: row.get(1)?,
                prompt_full: row.get(2)?,
                negative_full: row.get(3)?,
                value: row.get(4)?,
                type_name: row.get(5)?,
            })
        })
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

fn workflow_json(pos: &str, neg: &str, seed: i64) -> String {
    json!({
        "nodes": [
            {"id": 1, "type": "CLIPTextEncode", "widgets_values": [pos], "inputs": []},
            {"id": 2, "type": "CLIPTextEncode", "widgets_values": [neg], "inputs": []},
            {"id": 3, "type": "KSampler",
             "widgets_values": [seed, 20, 7.0, "euler", "normal", 1.0],
             "inputs": [
                 {"name": "positive", "link": 1},
                 {"name": "negative", "link": 2}
             ]}
        ],
        "links": [
            [1, 1, 0, 3, 1, "CONDITIONING"],
            [2, 2, 0, 3, 2, "CONDITIONING"]
        ]
    })
    .to_string()
}

#[test]
fn comfyui_multiple_anchor_seed_is_null_when_ambiguous() {
    let env = TestEnv::new("origin-seed-anchors");
    let gallery = env.work("work/g1");
    // 実物 asset: KSampler 2 個が同じ pos/neg、seed だけ異なる
    write(
        &gallery,
        "001.png",
        &comfyui_png(COMFYUI_PROMPT_MULTI_SAMPLER),
    );
    let same_seed = json!({
        "1": {"class_type": "KSampler", "inputs": {
            "seed": 4242, "positive": ["3", 0], "negative": ["4", 0]}},
        "2": {"class_type": "KSampler", "inputs": {
            "seed": 4242, "positive": ["3", 0], "negative": ["4", 0]}},
        "3": {"class_type": "CLIPTextEncode", "inputs": {"text": "same seed pos"}},
        "4": {"class_type": "CLIPTextEncode", "inputs": {"text": "same seed neg"}}
    });
    write(&gallery, "002.png", &comfyui_png(&same_seed.to_string()));
    let linked_seed = json!({
        "1": {"class_type": "KSampler", "inputs": {
            "seed": ["5", 0], "positive": ["3", 0], "negative": ["4", 0]}},
        "3": {"class_type": "CLIPTextEncode", "inputs": {"text": "linked pos"}},
        "4": {"class_type": "CLIPTextEncode", "inputs": {"text": "linked neg"}},
        "5": {"class_type": "Primitive", "inputs": {"value": 555}}
    });
    write(&gallery, "003.png", &comfyui_png(&linked_seed.to_string()));

    let result = env.run_strs(&[&path_string(&gallery)]);
    assert_eq!(result.code, 0, "{}", result.log);
    let db = env.exe_dir.join("story.db");
    let connection = Connection::open(&db).unwrap();
    for name in ["001.png", "002.png", "003.png"] {
        let hash: Option<String> = connection
            .query_row(
                "SELECT prompt_hash FROM pages WHERE file_name = ?1",
                [name],
                |row| row.get(0),
            )
            .unwrap();
        assert!(hash.is_some(), "{name} は抽出済み");
    }
    let details = placement_details(&db);
    assert_eq!(details.len(), 3);
    assert_eq!(
        (details[0].value.clone(), details[0].type_name.as_str()),
        (Value::Null, "null"),
        "実物の複数 anchor（seed 不一致）は NULL"
    );
    assert_eq!(
        (details[1].value.clone(), details[1].type_name.as_str()),
        (Value::Integer(4242), "integer"),
        "複数 anchor でも seed が一致すれば値を保持"
    );
    assert_eq!(
        (details[2].value.clone(), details[2].type_name.as_str()),
        (Value::Null, "null"),
        "リンク入力の seed は辿らない"
    );
}

#[test]
fn seed_matches_adopted_pos_neg_for_duplicate_records() {
    let env = TestEnv::new("origin-seed-duplicates");
    let gallery = env.work("work/g1");

    // NovelAI: Comment 2 件（最初の組を採用）
    let nai_a = json!({"prompt": "nai A", "uc": "nai neg A", "seed": 111}).to_string();
    let nai_b = json!({"prompt": "nai B", "uc": "nai neg B", "seed": 222}).to_string();
    write(
        &gallery,
        "001.png",
        &png(&PngSpec::default()
            .size(64, 48)
            .text("Comment", nai_a)
            .text("Comment", nai_b)),
    );

    // A1111: PNG parameters と eXIf ImageDescription の二重持ち
    let a11_a = "a11 A\nNegative prompt: a11 neg A\nSteps: 20, Seed: 1111";
    let a11_b = "a11 B\nNegative prompt: a11 neg B\nSteps: 20, Seed: 2222";
    write(
        &gallery,
        "002.png",
        &png(&PngSpec::default()
            .size(64, 48)
            .text("parameters", a11_a)
            .exif(tiff(&[(0x010e, 2, a11_b.as_bytes().to_vec())]))),
    );

    // SwarmUI: parameters と eXIf UserComment の二重持ち
    let swarm_a = json!({"sui_image_params": {
        "prompt": "sw A", "negativeprompt": "sw neg A", "seed": 111
    }})
    .to_string();
    let swarm_b = json!({"sui_image_params": {
        "prompt": "sw B", "negativeprompt": "sw neg B", "seed": 222
    }})
    .to_string();
    write(
        &gallery,
        "003.png",
        &png(&PngSpec::default()
            .size(64, 48)
            .text("parameters", swarm_a)
            .exif(tiff(&[(0x9286, 7, exif_user_comment(&swarm_b))]))),
    );

    // InvokeAI: invokeai_metadata 2 件
    let inv_a = json!({"positive_prompt": "inv A", "negative_prompt": "inv neg A", "seed": 111})
        .to_string();
    let inv_b = json!({"positive_prompt": "inv B", "negative_prompt": "inv neg B", "seed": 222})
        .to_string();
    write(
        &gallery,
        "004.png",
        &png(&PngSpec::default()
            .size(64, 48)
            .text("invokeai_metadata", inv_a)
            .text("invokeai_metadata", inv_b)),
    );

    // ComfyUI: prompt と workflow の両持ち（prompt を優先）
    let comfy_a = json!({
        "3": {"class_type": "KSampler", "inputs": {
            "seed": 111, "positive": ["7", 0], "negative": ["6", 0]}},
        "6": {"class_type": "CLIPTextEncode", "inputs": {"text": "comfy neg A"}},
        "7": {"class_type": "CLIPTextEncode", "inputs": {"text": "comfy A"}}
    });
    write(
        &gallery,
        "005.png",
        &png(&PngSpec::default()
            .size(64, 48)
            .text("prompt", comfy_a.to_string())
            .text("workflow", workflow_json("comfy B", "comfy neg B", 222))),
    );

    let result = env.run_strs(&[&path_string(&gallery)]);
    assert_eq!(result.code, 0, "{}", result.log);
    let details = placement_details(&env.exe_dir.join("story.db"));
    assert_eq!(details.len(), 5);
    let expected = [
        ("001.png", "novelai", "nai A", "nai neg A", 111i64),
        ("002.png", "a1111", "a11 A", "a11 neg A", 1111),
        ("003.png", "swarmui", "sw A", "sw neg A", 111),
        ("004.png", "invokeai", "inv A", "inv neg A", 111),
        ("005.png", "comfyui", "comfy A", "comfy neg A", 111),
    ];
    for (detail, expected) in details.iter().zip(expected.iter()) {
        assert_eq!(
            (
                detail.file_name.as_str(),
                detail.source.as_str(),
                detail.prompt_full.as_str(),
                detail.negative_full.as_str()
            ),
            (expected.0, expected.1, expected.2, expected.3)
        );
        assert_eq!(
            (detail.value.clone(), detail.type_name.as_str()),
            (Value::Integer(expected.4), "integer"),
            "{}",
            expected.0
        );
    }
}

#[test]
fn seed_paths_for_jpeg_webp_trailing_and_workflow() {
    let env = TestEnv::new("origin-seed-paths");
    let gallery = env.work("work/g1");
    let a1111 = |pos: &str, neg: &str, seed: i64| {
        format!("{pos}\nNegative prompt: {neg}\nSteps: 20, Sampler: Euler, Seed: {seed}")
    };
    write(&gallery, "001.jpg", &a1111_jpeg(&a1111("p1", "n1", 1111)));
    write(
        &gallery,
        "002.jpg",
        &a1111_jpeg_comment(&a1111("p2", "n2", 2222)),
    );
    write(
        &gallery,
        "003.webp",
        &webp_with_exif_user_comment(&a1111("p3", "n3", 3333)),
    );
    let swarm = |pos: &str, neg: &str, seed: i64| {
        json!({"sui_image_params": {
            "prompt": pos, "negativeprompt": neg, "seed": seed
        }})
        .to_string()
    };
    write(
        &gallery,
        "004.jpg",
        &swarmui_jpeg_user_comment(&swarm("p4", "n4", 4444)),
    );
    write(
        &gallery,
        "005.jpg",
        &swarmui_jpeg_model(&swarm("p5", "n5", 5555)),
    );
    write(
        &gallery,
        "006.png",
        &png_trailing_parameters(&a1111("p6", "n6", 6666)),
    );
    write(
        &gallery,
        "007.png",
        &png(&PngSpec::default()
            .size(64, 48)
            .text("workflow", workflow_json("p7", "n7", 7777))),
    );
    // A1111 の seed 行の後に空白のみの行があっても seed を読む
    write(
        &gallery,
        "008.png",
        &a1111_png("p8\nNegative prompt: n8\nSteps: 20, Sampler: Euler, Seed: 8888\n   "),
    );

    let result = env.run_strs(&[&path_string(&gallery)]);
    assert_eq!(result.code, 0, "{}", result.log);
    let seeds = placement_seeds(&env.exe_dir.join("story.db"));
    let expected_seeds = [1111i64, 2222, 3333, 4444, 5555, 6666, 7777, 8888];
    assert_eq!(seeds.len(), expected_seeds.len());
    for (seed, expected) in seeds.iter().zip(expected_seeds.iter()) {
        assert_eq!(
            (seed.value.clone(), seed.type_name.as_str()),
            (Value::Integer(*expected), "integer"),
            "{}",
            seed.file_name
        );
    }
}

#[test]
fn novelai_jpeg_comment_seed_is_extracted() {
    let env = TestEnv::new("origin-seed-novelai-com");
    let gallery = env.work("work/g1");
    let direct = json!({
        "prompt": "com jpeg pos",
        "uc": "com jpeg neg",
        "seed": 123456,
        "steps": 28,
        "scale": 5.1
    })
    .to_string();
    write(
        &gallery,
        "001.jpg",
        &jpeg(&JpegSpec {
            width: 512,
            height: 512,
            comment: Some(direct),
            ..JpegSpec::default()
        }),
    );
    let nested = json!({
        "prompt": "nested prompt",
        "uc": "pack neg",
        "seed": "0077"
    })
    .to_string();
    let pack = json!({"Comment": nested, "Description": "pack desc"}).to_string();
    write(
        &gallery,
        "002.jpg",
        &jpeg(&JpegSpec {
            width: 512,
            height: 512,
            comment: Some(pack),
            ..JpegSpec::default()
        }),
    );

    let result = env.run_strs(&[&path_string(&gallery)]);
    assert_eq!(result.code, 0, "{}", result.log);
    let details = placement_details(&env.exe_dir.join("story.db"));
    assert_eq!(details.len(), 2);
    assert_eq!(
        (
            details[0].source.as_str(),
            details[0].prompt_full.as_str(),
            details[0].negative_full.as_str(),
            details[0].value.clone(),
            details[0].type_name.as_str()
        ),
        (
            "novelai",
            "com jpeg pos",
            "com jpeg neg",
            Value::Integer(123456),
            "integer"
        )
    );
    assert_eq!(
        (
            details[1].source.as_str(),
            details[1].prompt_full.as_str(),
            details[1].negative_full.as_str(),
            details[1].value.clone(),
            details[1].type_name.as_str()
        ),
        (
            "novelai",
            "pack desc",
            "pack neg",
            Value::Text("0077".to_string()),
            "text"
        )
    );
}

#[test]
fn seed_only_jpeg_comment_is_not_extracted_and_a1111_seed_wins() {
    let env = TestEnv::new("origin-seed-com-negative");
    let gallery = env.work("work/g1");
    let seed_only = r#"{"seed":999,"steps":28}"#;
    write(
        &gallery,
        "001.jpg",
        &jpeg(&JpegSpec {
            width: 512,
            height: 512,
            comment: Some(seed_only.to_string()),
            ..JpegSpec::default()
        }),
    );
    let a1111 = "com a11 pos\nNegative prompt: com a11 neg\nSteps: 20, Seed: 4321";
    write(
        &gallery,
        "002.jpg",
        &jpeg(&JpegSpec {
            width: 512,
            height: 512,
            comment: Some(seed_only.to_string()),
            user_comment: Some(a1111.to_string()),
            ..JpegSpec::default()
        }),
    );

    let result = env.run_strs(&[&path_string(&gallery)]);
    assert_eq!(result.code, 0, "{}", result.log);
    let db = env.exe_dir.join("story.db");
    let connection = Connection::open(&db).unwrap();
    let (source, hash, segment): (String, Option<String>, Option<i64>) = connection
        .query_row(
            "SELECT source, prompt_hash, segment_id FROM pages WHERE file_name = '001.jpg'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(source, "novelai", "検出はされるが pos 無しで未抽出");
    assert!(hash.is_none());
    assert!(segment.is_none());

    let details = placement_details(&db);
    assert_eq!(
        details.len(),
        1,
        "seed のみの COM から placement は作られない"
    );
    assert_eq!(details[0].file_name, "002.jpg");
    assert_eq!(
        details[0].source, "a1111",
        "COM ではなく A1111 parameters を採用"
    );
    assert_eq!(details[0].prompt_full, "com a11 pos");
    assert_eq!(details[0].negative_full, "com a11 neg");
    assert_eq!(
        (details[0].value.clone(), details[0].type_name.as_str()),
        (Value::Integer(4321), "integer"),
        "seed は A1111 側の Seed を取る"
    );
}
