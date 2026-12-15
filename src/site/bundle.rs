use super::*;
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Bundle {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) format: Option<u8>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) description: String,
    #[serde(default)]
    pub(crate) templates: BTreeMap<String, String>,
    #[serde(default)]
    pub(crate) chunks: BTreeMap<String, String>,
    #[serde(default)]
    pub(crate) settings: BTreeMap<String, String>,
}

impl Bundle {
    pub(crate) fn valid(&self) -> bool {
        let n = self.templates.len() + self.chunks.len() + self.settings.len();
        matches!(self.format, None | Some(1 | 2))
            && self.description.len() <= 1024
            && (self.description.is_empty() || self.format == Some(2))
            && (1..=64).contains(&n)
            && serde_json::to_vec(self).is_ok_and(|v| v.len() <= 256000)
            && self
                .templates
                .keys()
                .chain(self.chunks.keys())
                .chain(self.settings.keys())
                .all(|k| {
                    !k.is_empty()
                        && k.len() <= 64
                        && k.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
                })
    }
}
