//! 移行後の importer を importer DB に対して **読み取り専用**で比較する（仕様 §8 の実測再現）。
//!
//! DB の `pages.source` / `pages.prompt_hash`（移行前の意味論で格納済み）と、
//! 移行後の `extract::analyze`（本ライブラリ経由）の結果をページ単位で突き合わせる。
//!
//! ```bash
//! cargo run --example verify_section8 -- /mnt/c/tool/gallery-dl/story.db
//! ```

use std::collections::HashMap;
use std::path::Path;

use fast_meta::Source;
use rusqlite::{Connection, OpenFlags};
use sd_gallery_importer::extract::{analyze, RecordData};
use sha2::{Digest, Sha256};

const EXPECTED_NEWLY: usize = 841;
const EXPECTED_CHANGED: usize = 0;
const EXPECTED_LOST: usize = 0;

fn to_wsl(path: &str) -> String {
    let mut text = path.replace('\\', "/");
    if text.len() > 1 && text.as_bytes()[1] == b':' {
        let drive = text[0..1].to_lowercase();
        text = format!("/mnt/{}{}", drive, &text[2..]);
    }
    text
}

/// サイドカーの見出し → (Source, keyword)。
const LABELS: &[(&str, Source, Option<&str>)] = &[
    ("Stable Diffusion (A1111)", Source::PngText, Some("parameters")),
    ("EXIF UserComment", Source::JpegExif, Some("UserComment")),
    ("EXIF ImageDescription", Source::JpegExif, Some("ImageDescription")),
    ("NovelAI [Settings]", Source::PngText, Some("Comment")),
    ("NovelAI [Prompt]", Source::PngText, Some("Description")),
    ("prompt", Source::PngText, Some("prompt")),
    ("workflow", Source::PngText, Some("workflow")),
    ("Stealth PNG Info (Alpha) [stealth_pngcomp]", Source::PngStealth, None),
];

fn sections(text: &str) -> HashMap<String, String> {
    let mut lines: Vec<&str> = text.split('\n').collect();
    if lines.last().is_some_and(|line| line.is_empty()) {
        lines.pop();
    }
    let index: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line.starts_with("--- ") && line.ends_with(" ---"))
        .map(|(i, _)| i)
        .collect();
    let mut out = HashMap::new();
    for (n, i) in index.iter().enumerate() {
        let end = index.get(n + 1).copied().unwrap_or(lines.len());
        let label = &lines[*i][4..lines[*i].len() - 4];
        out.insert(label.to_string(), lines[i + 1..end].join("\n"));
    }
    out
}

fn prompt_hash(pos: &str, neg: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(pos.as_bytes());
    hasher.update(b"\x00");
    hasher.update(neg.as_bytes());
    format!("{:x}", hasher.finalize())
}

fn main() {
    let db_path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "/mnt/c/tool/gallery-dl/story.db".to_string());
    let con = Connection::open_with_flags(&db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .expect("open db read-only");
    let mut stmt = con
        .prepare(
            "select g.root_path, p.file_name, p.source, p.prompt_hash
             from pages p join galleries g on g.id = p.gallery_id",
        )
        .expect("prepare");
    let rows = stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Option<String>>(3)?,
            ))
        })
        .expect("query");

    let mut pages = 0usize;
    let mut same = 0usize;
    let mut newly = 0usize;
    let mut changed = 0usize;
    let mut lost = 0usize;
    let mut both_unextracted = 0usize;
    let mut workflow_only_pages = 0usize;
    let mut workflow_only_extracted = 0usize;
    let mut missing_sidecar = 0usize;

    for row in rows {
        let (root, file_name, db_source, db_hash) = row.expect("row");
        pages += 1;
        let stem = Path::new(&file_name)
            .file_stem()
            .map(|value| value.to_string_lossy().to_string())
            .unwrap_or_default();
        let sidecar = Path::new(&to_wsl(&root)).join(format!("{stem}.txt"));
        let Ok(text) = std::fs::read_to_string(&sidecar) else {
            missing_sidecar += 1;
            continue;
        };
        let sections = sections(&text);
        let has_prompt = sections.contains_key("prompt");
        let has_workflow = sections.contains_key("workflow");
        if has_workflow && !has_prompt {
            workflow_only_pages += 1;
        }
        let records: Vec<RecordData> = LABELS
            .iter()
            .filter_map(|(label, source, keyword)| {
                sections.get(*label).map(|body| RecordData {
                    source: *source,
                    keyword: keyword.map(ToString::to_string),
                    body: body.clone(),
                })
            })
            .collect();
        let analysis = analyze(&records);
        let ours_hash = analysis
            .pos
            .as_ref()
            .map(|pos| prompt_hash(pos, analysis.neg.as_deref().unwrap_or("")));
        if has_workflow && !has_prompt && ours_hash.is_some() {
            workflow_only_extracted += 1;
        }
        match (db_hash.as_ref(), ours_hash.as_ref()) {
            (Some(db), Some(ours)) => {
                if db == ours {
                    same += 1;
                } else {
                    changed += 1;
                }
            }
            (None, Some(_)) => newly += 1,
            (Some(_), None) => lost += 1,
            (None, None) => both_unextracted += 1,
        }
        let _ = db_source;
    }

    println!(
        "{{\"pages\":{pages},\"missing_sidecar\":{missing_sidecar},\"same\":{same},\
\"newly_extracted\":{newly},\"content_changed\":{changed},\"lost\":{lost},\
\"both_unextracted\":{both_unextracted},\"workflow_only\":{workflow_only_pages},\
\"workflow_only_extracted\":{workflow_only_extracted}}}"
    );
    if newly != EXPECTED_NEWLY || changed != EXPECTED_CHANGED || lost != EXPECTED_LOST {
        eprintln!(
            "NG: §8 実測と不一致（expected newly={EXPECTED_NEWLY} changed={EXPECTED_CHANGED} lost={EXPECTED_LOST}）"
        );
        std::process::exit(1);
    }
    if workflow_only_extracted != 0 {
        eprintln!("NG: workflow 形式のみの新規抽出が 0 でない（{workflow_only_extracted}）");
        std::process::exit(1);
    }
    println!("OK: §8 実測（841/0/0、workflow 形式のみ 0）と一致");
}
