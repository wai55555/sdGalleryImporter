//! `placements.origin_seed` に保持する元 seed の値。
//!
//! メタデータ上の型をそのまま保つ（整数は整数、文字列は文字列、`-1` などの
//! 番兵値もそのまま）。importer 側で正規化・変換はしない。

use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
pub enum SeedValue {
    Integer(i64),
    Real(f64),
    Text(String),
}

impl SeedValue {
    /// JSON の値をそのままの型で取り出す。
    pub fn from_json(value: &Value) -> Option<Self> {
        match value {
            Value::Number(number) => {
                if let Some(integer) = number.as_i64() {
                    Some(Self::Integer(integer))
                } else if let Some(unsigned) = number.as_u64() {
                    if let Ok(integer) = i64::try_from(unsigned) {
                        Some(Self::Integer(integer))
                    } else {
                        // SQLite の INTEGER は符号付き64bit。範囲外は桁を保つため文字列で保持する。
                        Some(Self::Text(unsigned.to_string()))
                    }
                } else {
                    number.as_f64().map(Self::Real)
                }
            }
            Value::String(text) => Some(Self::Text(text.clone())),
            _ => None,
        }
    }

    /// A1111 の `Seed: <値>` テキストから取り出す。
    ///
    /// 正準の十進整数（`-1` を含む）だけを整数とし、それ以外の表記は文字列のまま保持する。
    pub fn from_a1111_text(text: &str) -> Option<Self> {
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        if is_canonical_integer(text) {
            if let Ok(value) = text.parse::<i64>() {
                return Some(Self::Integer(value));
            }
        }
        Some(Self::Text(text.to_string()))
    }
}

fn is_canonical_integer(text: &str) -> bool {
    let digits = text.strip_prefix('-').unwrap_or(text);
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return false;
    }
    if digits.len() > 1 && digits.starts_with('0') {
        return false;
    }
    if text.starts_with("-0") {
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::SeedValue;
    use serde_json::json;

    #[test]
    fn json_values_keep_their_types() {
        assert_eq!(
            SeedValue::from_json(&json!(12345)),
            Some(SeedValue::Integer(12345))
        );
        assert_eq!(
            SeedValue::from_json(&json!(-1)),
            Some(SeedValue::Integer(-1))
        );
        assert_eq!(
            SeedValue::from_json(&json!("0042")),
            Some(SeedValue::Text("0042".to_string()))
        );
        assert_eq!(
            SeedValue::from_json(&json!("-1")),
            Some(SeedValue::Text("-1".to_string()))
        );
        assert_eq!(
            SeedValue::from_json(&json!(1.5)),
            Some(SeedValue::Real(1.5))
        );
        assert_eq!(SeedValue::from_json(&json!(null)), None);
        assert_eq!(SeedValue::from_json(&json!(true)), None);
    }

    #[test]
    fn a1111_seed_text_is_parsed_without_normalizing_odd_forms() {
        assert_eq!(
            SeedValue::from_a1111_text("3090255886"),
            Some(SeedValue::Integer(3090255886))
        );
        assert_eq!(
            SeedValue::from_a1111_text("-1"),
            Some(SeedValue::Integer(-1))
        );
        assert_eq!(
            SeedValue::from_a1111_text("0042"),
            Some(SeedValue::Text("0042".to_string()))
        );
        assert_eq!(
            SeedValue::from_a1111_text("abc"),
            Some(SeedValue::Text("abc".to_string()))
        );
        assert_eq!(SeedValue::from_a1111_text("  "), None);
        assert_eq!(
            SeedValue::from_a1111_text("18446744073709551615"),
            Some(SeedValue::Text("18446744073709551615".to_string()))
        );
    }
}
