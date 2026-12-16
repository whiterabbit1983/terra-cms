//! Deliberately exclude live pages, accounts, scripts, file paths and ACLs.
use super::{Fields, Model, SettingSpec, Site, Variable};
use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use laravel::prelude::Session;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Deserialize, Serialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Bundle {
    format: u8,
    templates: Fields,
    chunks: Fields,
    settings: Fields,
    setting_specs: BTreeMap<String, SettingSpec>,
    variables: BTreeMap<String, Variable>,
    models: BTreeMap<String, Model>,
    crop_presets: BTreeMap<String, [u32; 2]>,
    dictionaries: BTreeMap<String, Fields>,
}

impl Bundle {
    fn export(site: &Site) -> Self {
        let stored = |kind: &str, map: &Fields| {
            map.iter()
                .filter(|(k, _)| !site.element_files.contains_key(&format!("{kind}:{k}")))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect()
        };
        Self {
            format: 1,
            templates: stored("templates", &site.templates),
            chunks: stored("chunks", &site.chunks),
            settings: site.settings.clone(),
            setting_specs: site.setting_specs.clone(),
            variables: site.variables.clone(),
            models: site.models.clone(),
            crop_presets: site.crop_presets.clone(),
            dictionaries: site.dictionaries.clone(),
        }
    }
    fn merge(self, next: &mut Site) -> Result<Vec<String>, &'static str> {
        if self.format != 1 {
            return Err("Неизвестный формат конфигурации.");
        }
        let mut plan = Vec::new();
        macro_rules! apply{($($field:ident),*)=>{$(
            for (k,v) in self.$field{
                let key=format!("{}:{}",stringify!($field),k);
                if next.element_files.contains_key(&key){return Err("Нельзя заменять файловые элементы.")}
                let previous=next.$field.get(&k);
                if previous!=Some(&v){
                    plan.push(format!("{} {key}",if previous.is_some(){"~"}else{"+"}));
                    next.$field.insert(k,v);
                }
            }
        )*}}
        apply!(
            templates,
            chunks,
            settings,
            setting_specs,
            variables,
            models,
            crop_presets,
            dictionaries
        );
        next.validate()?;
        Ok(plan)
    }
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "lowercase", deny_unknown_fields)]
pub enum Command {
    Export,
    Merge {
        version: u64,
        bundle: Box<Bundle>,
        approval: Option<String>,
    },
}
fn reply(value: Value) -> Response {
    ([("cache-control", "no-store")], Json(value)).into_response()
}

pub async fn manage(s: Session, Json(cmd): Json<Command>) -> Response {
    let _guard = crate::SAVE.lock().await;
    let Some(admin) = crate::user(&s).await.filter(|u| u.admin()) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    let Ok(old) = crate::db().materialize(crate::site()).await else {
        return axum::http::StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let Command::Merge {
        version,
        bundle,
        approval,
    } = cmd
    else {
        return reply(json!(Bundle::export(&old)));
    };
    if old.version != version {
        return StatusCode::CONFLICT.into_response();
    }
    let token = crate::store::digest(&serde_json::to_string(&(version, &bundle)).unwrap());
    let mut next = (*old).clone();
    let plan = match bundle.merge(&mut next) {
        Ok(plan) => plan,
        Err(msg) => return (StatusCode::UNPROCESSABLE_ENTITY, msg).into_response(),
    };
    let Some(approval) = approval else {
        return reply(json!({"plan":plan,"approval":token}));
    };
    if token != approval || plan.is_empty() {
        return StatusCode::CONFLICT.into_response();
    }
    crate::commit(&admin, &old, next, false).await
}
