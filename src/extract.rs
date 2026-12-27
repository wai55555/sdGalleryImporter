//! 画像のメタデータ走査と pos/neg 抽出。
//!
//! Phase 2 では NovelAI のみを抽出する。他形式の判定・抽出は Phase 3/4 で追加する。

use crate::seed::SeedValue;
use fast_meta::{
    extract_to_writer, scan_file, Format, RecordSink, RecordView, ScanOptions, Source,
};
use prompt_extract::flat::{self, Candidates};
use prompt_extract::graph::{normalize, Graph, Input};
use prompt_extract::records::{is_exif_source, is_png_parameters_source};
use prompt_extract::resolver::{AnchorResolution, Resolver};

#[derive(Debug, Clone)]
pub struct RecordData {
    pub source: Source,
    pub keyword: Option<String>,
    pub body: String,
}

#[derive(Debug, Default)]
pub struct ScanData {
    pub format: Option<Format>,
    pub record_count: usize,
    pub records: Vec<RecordData>,
    pub read_error: Option<String>,
}

#[derive(Default)]
struct Collector {
    records: Vec<RecordData>,
}

impl RecordSink for Collector {
    fn on_record(&mut self, record: &RecordView<'_>) {
        self.records.push(RecordData {
            source: record.source,
            keyword: record.keyword.as_ref().map(ToString::to_string),
            body: record.body.to_string(),
        });
    }
}

pub fn scan(path: &std::path::Path) -> ScanData {
    let mut collector = Collector::default();
    match scan_file(path, &ScanOptions::default(), &mut collector) {
        Ok(outcome) => ScanData {
            format: outcome.format,
            record_count: outcome.record_count,
            records: collector.records,
            read_error: None,
        },
        Err(error) => ScanData {
            read_error: Some(error.to_string()),
            ..ScanData::default()
        },
    }
}

/// CLI と同一の txt 本文（REQ-5.2）。
pub fn render_text(path: &std::path::Path) -> Result<Vec<u8>, String> {
    let mut output = Vec::new();
    extract_to_writer(path, &ScanOptions::default(), &mut output)
        .map(|_| output)
        .map_err(|error| error.to_string())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceKind {
    Novelai,
    Comfyui,
    A1111,
    Swarmui,
    Invokeai,
    Unknown,
    None,
    Error,
}

impl SourceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Novelai => "novelai",
            Self::Comfyui => "comfyui",
            Self::A1111 => "a1111",
            Self::Swarmui => "swarmui",
            Self::Invokeai => "invokeai",
            Self::Unknown => "unknown",
            Self::None => "none",
            Self::Error => "error",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Analysis {
    pub source: SourceKind,
    pub pos: Option<String>,
    pub neg: Option<String>,
    /// segment 先頭ページの元 seed（生の型）。取得できない場合は None。
    pub seed: Option<SeedValue>,
}

/// fast_meta の `Source` → 本ライブラリの Source 名（文字列）。
fn source_name(source: Source) -> &'static str {
    match source {
        Source::PngText => "PngText",
        Source::PngExif => "PngExif",
        Source::PngXmp => "PngXmp",
        Source::PngStealth => "PngStealth",
        Source::JpegExif => "JpegExif",
        Source::JpegXmp => "JpegXmp",
        Source::JpegComment => "JpegComment",
        Source::JpegIptc => "JpegIptc",
        Source::WebpExif => "WebpExif",
        Source::WebpXmp => "WebpXmp",
        Source::TiffXmp => "TiffXmp",
        Source::Trailing => "Trailing",
        Source::C2pa => "C2pa",
    }
}

fn source_kind(name: &str) -> SourceKind {
    match name {
        "novelai" => SourceKind::Novelai,
        "comfyui" => SourceKind::Comfyui,
        "a1111" => SourceKind::A1111,
        "swarmui" => SourceKind::Swarmui,
        "invokeai" => SourceKind::Invokeai,
        "none" => SourceKind::None,
        "error" => SourceKind::Error,
        _ => SourceKind::Unknown,
    }
}

/// レコードから pos/neg と生成元を決める。
///
/// 抽出の意味論は共通ライブラリ（`prompt_extract`）が正本である（仕様 §6）。
/// `workflow`（UI 形式）も候補に含まれるため、workflow 形式のみの画像も
/// ここで抽出対象になる（U-L3）。
pub fn analyze(records: &[RecordData]) -> Analysis {
    let converted: Vec<prompt_extract::Record> = records
        .iter()
        .map(|record| prompt_extract::Record {
            source: source_name(record.source).to_string(),
            keyword: record.keyword.clone(),
            body: record.body.clone(),
        })
        .collect();
    let result = prompt_extract::extract(&converted);
    let source = source_kind(result.source);
    let seed = if result.pos.is_some() {
        let candidates = flat::collect(&converted);
        let provenance_kind = result
            .provenance
            .get("kind")
            .and_then(|value| value.as_str());
        extract_seed(source, provenance_kind, &converted, &candidates)
    } else {
        None
    };
    Analysis {
        source,
        pos: result.pos,
        neg: result.neg,
        seed,
    }
}

fn extract_seed(
    source: SourceKind,
    provenance_kind: Option<&str>,
    records: &[prompt_extract::Record],
    candidates: &Candidates,
) -> Option<SeedValue> {
    match source {
        SourceKind::Novelai => novelai_seed(records, candidates),
        SourceKind::Comfyui => {
            if provenance_kind == Some("comfyui.parameters_fallback") {
                candidates.a1111.first().and_then(|text| a1111_seed(text))
            } else {
                comfyui_seed(candidates)
            }
        }
        SourceKind::A1111 => candidates.a1111.first().and_then(|text| a1111_seed(text)),
        SourceKind::Swarmui => swarmui_seed(records),
        SourceKind::Invokeai => invokeai_seed(records),
        _ => None,
    }
}

fn novelai_seed(records: &[prompt_extract::Record], candidates: &Candidates) -> Option<SeedValue> {
    for record in records {
        if record.is_xmp() {
            continue;
        }
        let source = record.source.as_str();
        if source == "PngText" && record.keyword.as_deref() == Some("Comment") {
            let Some(object) = flat::parse_json_object(&record.body) else {
                continue;
            };
            if object.get("prompt").is_none() && object.get("uc").is_none() {
                continue;
            }
            if flat::novelai_pair(&record.body, candidates.description.as_deref()).is_some() {
                return object.get("seed").and_then(SeedValue::from_json);
            }
        } else if source == "JpegComment"
            && flat::is_novelai_settings_json(&record.body)
            && flat::novelai_comment_pair(&record.body).is_some()
        {
            return novelai_jpeg_comment_seed(&record.body);
        }
    }
    None
}

fn novelai_jpeg_comment_seed(body: &str) -> Option<SeedValue> {
    let object = flat::parse_json_object(body)?;
    if object.get("prompt").is_some() || object.get("uc").is_some() {
        return object.get("seed").and_then(SeedValue::from_json);
    }
    if let Some(serde_json::Value::String(nested)) = object.get("Comment") {
        if let Some(nested_object) = flat::parse_json_object(nested) {
            return nested_object.get("seed").and_then(SeedValue::from_json);
        }
    }
    object.get("seed").and_then(SeedValue::from_json)
}

fn swarmui_seed(records: &[prompt_extract::Record]) -> Option<SeedValue> {
    for record in records {
        if record.is_xmp() {
            continue;
        }
        let source = record.source.as_str();
        let candidate = match record.keyword.as_deref() {
            Some("parameters") if is_png_parameters_source(source) => {
                flat::swarmui_params(&record.body)
            }
            Some("UserComment") if is_exif_source(source) => {
                if flat::parse_json_object(&record.body).is_some() {
                    flat::swarmui_params(&record.body)
                } else {
                    None
                }
            }
            Some("Model") if is_exif_source(source) => flat::swarmui_params(&record.body),
            _ if source == "JpegComment" => flat::swarmui_params(&record.body),
            _ => None,
        };
        let Some(params) = candidate else {
            continue;
        };
        if flat::swarmui_pair(&params).is_none() {
            continue;
        }
        return params.get("seed").and_then(SeedValue::from_json);
    }
    None
}

fn invokeai_seed(records: &[prompt_extract::Record]) -> Option<SeedValue> {
    for record in records {
        if record.is_xmp() {
            continue;
        }
        if record.keyword.as_deref() != Some("invokeai_metadata") {
            continue;
        }
        if flat::invokeai_pair(&record.body).is_none() {
            continue;
        }
        return flat::parse_json_object(&record.body)
            .and_then(|object| object.get("seed").and_then(SeedValue::from_json));
    }
    None
}

fn comfyui_seed(candidates: &Candidates) -> Option<SeedValue> {
    for (kind, body) in &candidates.comfy {
        let Some(graph) = normalize(kind, body) else {
            continue;
        };
        let mut resolver = Resolver::new(&graph);
        let resolution = resolver.resolve();
        if !resolution.extracted() {
            continue;
        }
        return anchor_seed(&graph, &resolution.anchors);
    }
    None
}

/// ComfyUI の anchor 群から元 seed を決める。
///
/// 単一 anchor はリテラル入力のときだけ採用する。複数 anchor は全ての anchor が
/// リテラル seed を持ち、かつ値が一致するときだけ採用する（不一致・欠落・リンク入力は
/// 曖昧なため NULL）。
fn anchor_seed(graph: &Graph, anchors: &[AnchorResolution]) -> Option<SeedValue> {
    if anchors.is_empty() {
        return None;
    }
    let mut seeds = Vec::with_capacity(anchors.len());
    for anchor in anchors {
        let node = graph.node(&anchor.node)?;
        let input = node
            .inputs
            .get("seed")
            .or_else(|| node.inputs.get("noise_seed"))?;
        let Input::Lit(value) = input else {
            return None;
        };
        seeds.push(SeedValue::from_json(value)?);
    }
    let first = seeds.first()?.clone();
    if seeds.iter().all(|seed| seed == &first) {
        Some(first)
    } else {
        None
    }
}

fn a1111_seed(text: &str) -> Option<SeedValue> {
    let line = a1111_parameter_line(text)?;
    for field in split_parameter_fields(line) {
        let field = field.trim_start();
        if let Some(value) = field.strip_prefix("Seed:") {
            return SeedValue::from_a1111_text(value);
        }
    }
    None
}

fn a1111_parameter_line(text: &str) -> Option<&str> {
    let mut lines: Vec<&str> = text
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .collect();
    while lines.last().is_some_and(|line| line.trim().is_empty()) {
        lines.pop();
    }
    let last = *lines.last()?;
    last.starts_with("Steps:").then_some(last)
}

/// カンマ区切りのパラメータ行を、引用符内のカンマを避けて分割する。
fn split_parameter_fields(line: &str) -> Vec<&str> {
    let mut fields = Vec::new();
    let mut start = 0usize;
    let mut in_quotes = false;
    let mut escaped = false;
    for (index, character) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match character {
            '\\' if in_quotes => escaped = true,
            '"' => in_quotes = !in_quotes,
            ',' if !in_quotes => {
                fields.push(&line[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    fields.push(&line[start..]);
    fields
}

#[cfg(test)]
mod tests {
    use super::{a1111_seed, analyze, source_kind, source_name, RecordData, SourceKind};
    use fast_meta::Source;

    fn record(source: Source, keyword: &str, body: &str) -> RecordData {
        RecordData {
            source,
            keyword: Some(keyword.to_string()),
            body: body.to_string(),
        }
    }

    #[test]
    fn source_names_round_trip() {
        assert_eq!(source_name(Source::PngText), "PngText");
        assert_eq!(source_name(Source::Trailing), "Trailing");
        assert_eq!(source_kind("novelai"), SourceKind::Novelai);
        assert_eq!(source_kind("comfyui"), SourceKind::Comfyui);
        assert_eq!(source_kind("none"), SourceKind::None);
        assert_eq!(source_kind("whatever"), SourceKind::Unknown);
    }

    #[test]
    fn novelai_description_and_uc() {
        let records = vec![
            record(Source::PngText, "Description", "pos text"),
            record(
                Source::PngText,
                "Comment",
                r#"{"prompt":"p","uc":"neg text"}"#,
            ),
        ];
        let analysis = analyze(&records);
        assert_eq!(analysis.source, SourceKind::Novelai);
        assert_eq!(analysis.pos.as_deref(), Some("pos text"));
        assert_eq!(analysis.neg.as_deref(), Some("neg text"));
    }

    #[test]
    fn a1111_parameters_are_split() {
        let records = vec![record(
            Source::PngText,
            "parameters",
            "pos text\nNegative prompt: neg text\nSteps: 20",
        )];
        let analysis = analyze(&records);
        assert_eq!(analysis.source, SourceKind::A1111);
        assert_eq!(analysis.pos.as_deref(), Some("pos text"));
        assert_eq!(analysis.neg.as_deref(), Some("neg text"));
    }

    #[test]
    fn comfyui_prompt_is_traversed() {
        let graph = r#"{
            "1": {"class_type": "KSampler", "inputs": {"positive": ["2", 0], "negative": ["3", 0]}},
            "2": {"class_type": "CLIPTextEncode", "inputs": {"text": "pos"}},
            "3": {"class_type": "CLIPTextEncode", "inputs": {"text": "neg"}}
        }"#;
        let analysis = analyze(&[record(Source::PngText, "prompt", graph)]);
        assert_eq!(analysis.source, SourceKind::Comfyui);
        assert_eq!(analysis.pos.as_deref(), Some("pos"));
        assert_eq!(analysis.neg.as_deref(), Some("neg"));
    }

    #[test]
    fn a1111_seed_ignores_trailing_whitespace_lines() {
        use crate::seed::SeedValue;
        assert_eq!(
            a1111_seed("pos\nNegative prompt: neg\nSteps: 20, Seed: 7777\n   \n\t"),
            Some(SeedValue::Integer(7777))
        );
    }

    #[test]
    fn workflow_only_image_is_extracted() {
        // U-L3: prompt を持たず workflow だけの画像も抽出対象。
        let workflow = r#"{
            "nodes": [
                {"id": 1, "type": "CLIPTextEncode", "widgets_values": ["pos"], "inputs": []},
                {"id": 2, "type": "CLIPTextEncode", "widgets_values": ["neg"], "inputs": []},
                {"id": 3, "type": "KSampler", "widgets_values": [1, 20, 7.0, "euler", "normal", 1.0],
                 "inputs": [{"name": "positive", "link": 1}, {"name": "negative", "link": 2}]}
            ],
            "links": [[1, 1, 0, 3, 1, "CONDITIONING"], [2, 2, 0, 3, 2, "CONDITIONING"]]
        }"#;
        let analysis = analyze(&[record(Source::PngText, "workflow", workflow)]);
        assert_eq!(analysis.source, SourceKind::Comfyui);
        assert_eq!(analysis.pos.as_deref(), Some("pos"));
        assert_eq!(analysis.neg.as_deref(), Some("neg"));
    }

    #[test]
    fn multiple_samplers_must_agree() {
        let graph = r#"{
            "1": {"class_type": "KSampler", "inputs": {"positive": ["3", 0], "negative": ["4", 0]}},
            "2": {"class_type": "KSampler", "inputs": {"positive": ["5", 0], "negative": ["6", 0]}},
            "3": {"class_type": "CLIPTextEncode", "inputs": {"text": "pos a"}},
            "4": {"class_type": "CLIPTextEncode", "inputs": {"text": "neg a"}},
            "5": {"class_type": "CLIPTextEncode", "inputs": {"text": "pos b"}},
            "6": {"class_type": "CLIPTextEncode", "inputs": {"text": "neg b"}}
        }"#;
        let analysis = analyze(&[record(Source::PngText, "prompt", graph)]);
        assert_eq!(analysis.source, SourceKind::Comfyui);
        assert!(analysis.pos.is_none());
    }

    #[test]
    fn parameters_fallback_fires_when_graph_is_unresolvable() {
        let graph = r#"{
            "1": {"class_type": "KSampler", "inputs": {"positive": ["2", 0], "negative": ["2", 0]}},
            "2": {"class_type": "Mystery Loader", "inputs": {}}
        }"#;
        let records = vec![
            record(Source::PngText, "prompt", graph),
            record(
                Source::PngText,
                "parameters",
                "pos text\nNegative prompt: neg text",
            ),
        ];
        let analysis = analyze(&records);
        assert_eq!(analysis.source, SourceKind::Comfyui);
        assert_eq!(analysis.pos.as_deref(), Some("pos text"));
    }
}
