//! Presentation metadata, independent of chemistry, finances and replay inputs.
use serde::{Deserialize, Deserializer, Serialize, de::Error};

pub use crate::saved::DEFAULT_INSTITUTION_NAME;

/// Validated Unicode scalar count (1..=20), with surrounding whitespace removed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct InstitutionName(String);

impl Default for InstitutionName {
    fn default() -> Self {
        Self(DEFAULT_INSTITUTION_NAME.into())
    }
}

impl InstitutionName {
    pub fn parse(input: &str) -> Result<Self, &'static str> {
        let name = input.trim();
        if !(1..=20).contains(&name.chars().count())
            || input
                .chars()
                .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
        {
            return Err("invalid institution name");
        }
        Ok(Self(name.into()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn is_default(&self) -> bool {
        self.0 == DEFAULT_INSTITUTION_NAME
    }
}

impl<'de> Deserialize<'de> for InstitutionName {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::parse(&String::deserialize(deserializer)?).map_err(D::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_trimmed_unicode_names_at_both_length_limits() {
        for input in [
            " 院　",
            "  中央理化研究院  ",
            &"研".repeat(20),
            &"🔬".repeat(20),
        ] {
            assert_eq!(
                InstitutionName::parse(input).unwrap().as_str(),
                input.trim()
            );
        }
    }

    #[test]
    fn rejects_empty_long_and_control_or_multiline_names() {
        for input in [
            "",
            " 　",
            &"研".repeat(21),
            "院\n所",
            "院\r所",
            "院\t所",
            "院\0所",
            "院\u{7f}所",
            "院\u{85}所",
            "院\u{2028}所",
            "院\u{2029}所",
            "\n研究院",
        ] {
            assert!(InstitutionName::parse(input).is_err(), "{input:?}");
            assert!(serde_json::from_value::<InstitutionName>(serde_json::json!(input)).is_err());
        }
    }
}
