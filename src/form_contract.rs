use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

#[derive(Serialize, Deserialize, PartialEq, Clone)]
#[serde(deny_unknown_fields)]
pub struct Definition {
    pub(crate) title: String,
    pub(crate) message: String,
    pub(crate) enabled: bool,
    pub(crate) fields: Vec<Field>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) attachment: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) handlers: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) retention_days: Option<u32>,
}

#[derive(Serialize, Deserialize, PartialEq, Clone)]
#[serde(deny_unknown_fields)]
pub(crate) struct Field {
    pub(crate) key: String,
    pub(crate) label: String,
    pub(crate) kind: String,
    pub(crate) required: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) options: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) when: Option<(String, String)>,
}

pub(crate) type Values = BTreeMap<String, String>;

impl Definition {
    pub(crate) fn handles(&self, step: &str) -> bool {
        self.handlers
            .as_ref()
            .map_or(step == "email", |items| items.iter().any(|k| k == step))
    }
    fn valid_chain(&self) -> bool {
        let Some(items) = &self.handlers else {
            return true;
        };
        let mut steps = ["trim", "verified", "notice", "audit", "email"].into_iter();
        items.iter().all(|key| steps.any(|step| step == key))
    }
    pub fn valid(&self, name: &str) -> bool {
        let valid = |k: &str| {
            !k.is_empty()
                && k.len() <= 48
                && k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        };
        let mut keys = HashSet::new();
        valid(name)
            && self.valid_chain()
            && self.retention_days.is_none_or(|d| (1..=36500).contains(&d))
            && !self.title.trim().is_empty()
            && self.title.len() <= 240
            && !self.message.trim().is_empty()
            && self.message.len() <= 1024
            && (1..=16).contains(&self.fields.len())
            && self.fields.iter().all(|f| {
                valid(&f.key)
                    && f.when.as_ref().is_none_or(|(key, value)| {
                        keys.contains(key)
                            && self.fields.iter().any(|other| {
                                &other.key == key
                                    && other.when.is_none()
                                    && ((other.kind == "checkbox" && value == "1")
                                        || (other.kind == "select"
                                            && other.options.contains(value)))
                            })
                    })
                    && keys.insert(&f.key)
                    && !f.label.trim().is_empty()
                    && f.label.len() <= 240
                    && if f.kind == "select" {
                        (1..=32).contains(&f.options.len())
                            && f.options.iter().collect::<HashSet<_>>().len() == f.options.len()
                            && f.options.iter().all(|s| {
                                !s.trim().is_empty()
                                    && s.len() <= 128
                                    && !s.chars().any(char::is_control)
                            })
                    } else {
                        f.options.is_empty()
                            && matches!(
                                f.kind.as_str(),
                                "text"
                                    | "email"
                                    | "textarea"
                                    | "tel"
                                    | "checkbox"
                                    | "date"
                                    | "number"
                                    | "time"
                            )
                    }
            })
    }
    pub(crate) fn accepts(&self, values: &Values) -> bool {
        if values
            .keys()
            .any(|k| !self.fields.iter().any(|f| &f.key == k))
        {
            return false;
        }
        self.fields.iter().all(|f| {
            let v = values.get(&f.key).map(String::as_str).unwrap_or_default();
            if f.when
                .as_ref()
                .is_some_and(|(key, expected)| values.get(key) != Some(expected))
            {
                return v.is_empty();
            }
            if v.trim().is_empty() {
                return !f.required && v.len() <= 256;
            }
            if v.contains('\0') {
                return false;
            }
            match f.kind.as_str() {
                "textarea" => v.chars().count() <= 4000,
                "email" => v.len() <= 254 && v.parse::<lettre::Address>().is_ok(),
                "checkbox" => v == "1",
                "select" => f.options.iter().any(|o| o == v),
                "date" => valid_date(v),
                "number" => v.len() <= 64 && v.parse::<f64>().is_ok_and(f64::is_finite),
                "time" => {
                    v.len() == 5
                        && v.as_bytes()[2] == b':'
                        && v.bytes()
                            .enumerate()
                            .all(|(i, b)| i == 2 || b.is_ascii_digit())
                        && &v[..2] < "24"
                        && &v[3..] < "60"
                }
                _ => v.chars().count() <= 256 && !v.chars().any(char::is_control),
            }
        })
    }

    pub(crate) fn normalize(&self, values: &mut Values) {
        if self.handles("trim") {
            for f in &self.fields {
                if matches!(f.kind.as_str(), "text" | "email" | "tel" | "textarea")
                    && let Some(v) = values.get_mut(&f.key)
                {
                    *v = v.trim().to_owned()
                }
            }
        }
    }
    pub(crate) fn supported(&self) -> bool {
        !self.attachment
            && self.retention_days.is_none()
            && self
                .handlers
                .as_ref()
                .is_some_and(|h| h.iter().all(|v| v == "trim"))
            && self.fields.iter().all(|f| f.when.is_none())
    }
    pub(crate) fn fingerprint(&self) -> String {
        data_encoding::HEXLOWER.encode(
            ring::digest::digest(
                &ring::digest::SHA256,
                &serde_json::to_vec(self).expect("form schema"),
            )
            .as_ref(),
        )
    }
}
pub(crate) fn valid_date(value: &str) -> bool {
    if value.len() != 10 || !value.is_ascii() {
        return false;
    }
    let (year, rest) = value.split_at(4);
    let Some((month, day)) = rest.strip_prefix('-').and_then(|v| v.split_once('-')) else {
        return false;
    };
    if month.len() != 2
        || day.len() != 2
        || !year
            .bytes()
            .chain(month.bytes())
            .chain(day.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return false;
    }
    let Ok(month) = time::Month::try_from(month.parse::<u8>().unwrap()) else {
        return false;
    };
    year != "0000"
        && time::Date::from_calendar_date(year.parse().unwrap(), month, day.parse().unwrap())
            .is_ok()
}
