use super::*;
use std::collections::BTreeMap;

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Bundle {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    themes: Fields,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    examples: Vec<Example>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    variables: BTreeMap<String, Variable>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    models: BTreeMap<String, Model>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    setting_specs: BTreeMap<String, SettingSpec>,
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

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Example {
    title: String,
    slug: String,
    template: String,
    #[serde(default)]
    parent: usize,
    #[serde(default)]
    content: String,
    #[serde(default)]
    fields: Fields,
    #[serde(default)]
    model: String,
}

fn add_examples(next: &mut Site, examples: Vec<Example>) -> bool {
    let mut ids = vec![1];
    let mut id = next.pages.iter().map(|p| p.id).max().unwrap_or_default();
    for example in examples {
        let Some(new_id) = id.checked_add(1) else {
            return false;
        };
        id = new_id;
        let Some(parent) = ids.get(example.parent) else {
            return false;
        };
        if example.fields.keys().any(|k| {
            next.variables.get(k).is_none_or(|tv| {
                tv.kind == "resource"
                    || (!tv.template.is_empty() && tv.template != example.template)
            })
        }) {
            return false;
        }
        let Ok(page) = serde_json::from_value::<Page>(serde_json::json!({
        "id":id,"parent":parent,"title":example.title,"slug":example.slug,"template":example.template,"content":example.content,"fields":example.fields,"model":example.model,"menu":false,"published":false
        })) else {
            return false;
        };
        next.pages.push(page);
        ids.push(id);
    }
    true
}
impl Bundle {
    pub(super) fn select(site: &Site, keys: &[String]) -> Option<Self> {
        if !(1..=64).contains(&keys.len()) {
            return None;
        }
        let mut output = Self {
            format: Some(2),
            ..Default::default()
        };
        for key in keys {
            if site.element_files.contains_key(key) {
                return None;
            }
            let (kind, id) = key.split_once(':')?;
            macro_rules! copy {
                ($($field:ident),*) => {
                    match kind {
                        $(stringify!($field) => {
                            output.$field.insert(id.to_owned(), site.$field.get(id)?.clone());
                        },)*
                        _ => return None,
                    }
                };
            }
            copy!(
                themes,
                templates,
                chunks,
                settings,
                variables,
                models,
                setting_specs
            );
        }
        (output.inventory(false).len() == keys.len() && output.valid()).then_some(output)
    }
    pub(crate) fn inventory(&self, update: bool) -> Vec<String> {
        let mut rows = Vec::new();
        macro_rules! list {
            ($($field:ident),*) => {$(
                for key in self.$field.keys() {
                    rows.push(format!("{}:{key}", stringify!($field)));
                }
            )*};
        }
        list!(
            themes,
            templates,
            chunks,
            settings,
            variables,
            models,
            setting_specs
        );
        for (i, page) in self.examples.iter().filter(|_| !update).enumerate() {
            rows.push(format!("draft:{}:{} /{}", i + 1, page.title, page.slug));
        }
        rows
    }
    pub(crate) fn stage(&self, next: &mut Site, previous: Option<&Self>) -> Vec<String> {
        let mut conflicts = vec![];
        macro_rules! merge {
            ($($field:ident),*) => {$(
                for (key,value) in &self.$field {
                    let reference=format!("{}:{key}",stringify!($field));
                    let baseline=previous.and_then(|p|p.$field.get(key));
                    if next.$field.get(key)!=baseline||next.element_files.contains_key(&reference){
                        conflicts.push(reference);
                    }else{
                        next.$field.insert(key.clone(),value.clone());
                    }
                }
            )*};
        }
        merge!(
            themes,
            templates,
            chunks,
            settings,
            variables,
            models,
            setting_specs
        );
        if conflicts.is_empty() {
            if previous.is_none() && !add_examples(next, self.examples.clone()) {
                conflicts.push("Invalid example fields or IDs".into());
            } else if let Err(message) = next.validate() {
                conflicts.push(message.into());
            }
        }
        conflicts
    }
    pub(crate) fn valid(&self) -> bool {
        if self.format != Some(2)
            && (!self.themes.is_empty()
                || !self.examples.is_empty()
                || !self.variables.is_empty()
                || !self.models.is_empty()
                || !self.setting_specs.is_empty())
        {
            return false;
        }
        if self.examples.len() > 32 || self.examples.iter().enumerate().any(|(i, e)| e.parent > i) {
            return false;
        }
        let n = self.themes.len()
            + self.examples.len()
            + self.models.len()
            + self.setting_specs.len()
            + self.variables.len()
            + self.templates.len()
            + self.chunks.len()
            + self.settings.len();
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
                .chain(self.variables.keys())
                .chain(self.models.keys())
                .chain(self.themes.keys())
                .chain(self.setting_specs.keys())
                .all(|k| {
                    !k.is_empty()
                        && k.len() <= 64
                        && k.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
                })
    }
}
