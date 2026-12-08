//! 画像のメタデータ走査と pos/neg 抽出。
//!
//! Phase 2 では NovelAI のみを抽出する。他形式の判定・抽出は Phase 3/4 で追加する。

use fast_meta::{
    extract_to_writer, scan_file, Format, RecordSink, RecordView, ScanOptions, Source,
};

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
    Analysis {
        source: source_kind(result.source),
        pos: result.pos,
        neg: result.neg,
    }
}

#[cfg(test)]
mod tests {
    use super::{analyze, source_kind, source_name, RecordData, SourceKind};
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
            record(Source::PngText, "Comment", r#"{"prompt":"p","uc":"neg text"}"#),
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
            record(Source::PngText, "parameters", "pos text\nNegative prompt: neg text"),
        ];
        let analysis = analyze(&records);
        assert_eq!(analysis.source, SourceKind::Comfyui);
        assert_eq!(analysis.pos.as_deref(), Some("pos text"));
    }
}
