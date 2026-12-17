//! Server-owned Operator credentials. No database or project may grant permissions.
use anyhow::{Result, bail, ensure};
use axum::http::{HeaderMap, StatusCode};
use serde::Deserialize;
use std::{collections::BTreeMap, env};
#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Role {
    Reader,
    Agent,
    Auditor,
    Owner,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Actor {
    pub name: String,
    role: Role,
    sha256: String,
    #[serde(default)]
    expires: Option<i64>,
}
impl Actor {
    pub fn read(&self) -> bool {
        !matches!(self.role, Role::Auditor)
    }
    pub fn write(&self) -> bool {
        matches!(self.role, Role::Agent | Role::Owner)
    }
    pub fn inventory(&self) -> bool {
        matches!(self.role, Role::Owner)
    }
    pub fn audit(&self) -> bool {
        matches!(self.role, Role::Auditor | Role::Owner)
    }
}
pub struct Access(BTreeMap<String, Actor>);
fn valid(s: &str) -> bool {
    s.len() == 64 && data_encoding::HEXLOWER.decode(s.as_bytes()).is_ok()
}
impl Access {
    pub fn load() -> Result<Self> {
        let actors: Vec<Actor> = match (
            env::var("TERRA_OFFICE_TOKEN"),
            env::var("TERRA_OFFICE_USERS"),
        ) {
            (Ok(raw), Err(env::VarError::NotPresent)) => {
                ensure!(valid(&raw), "Invalid office token");
                vec![Actor {
                    name: "operator".to_string(),
                    role: Role::Owner,
                    sha256: crate::core::hash(raw.as_bytes()),
                    expires: None,
                }]
            }
            (Err(env::VarError::NotPresent), Ok(raw)) => serde_json::from_str(&raw)
                .map_err(|_| anyhow::anyhow!("Invalid office credential list"))?,
            _ => bail!("Configure exactly one office credential source"),
        };
        ensure!(
            (1..=64).contains(&actors.len()),
            "Provide 1 to 64 office users"
        );
        let mut names = std::collections::BTreeSet::new();
        let mut entries = BTreeMap::new();
        for a in actors {
            ensure!(
                crate::core::identifier(&a.name)
                    && names.insert(a.name.clone())
                    && valid(&a.sha256)
                    && a.expires.is_none_or(|t| t > 0),
                "Invalid or duplicate office user"
            );
            ensure!(
                entries.insert(a.sha256.clone(), a).is_none(),
                "Shared credential rejected"
            );
        }
        Ok(Self(entries))
    }
    pub fn actor(&self, h: &HeaderMap, now: i64) -> Result<&Actor, StatusCode> {
        let raw = h
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .filter(|s| valid(s))
            .ok_or(StatusCode::UNAUTHORIZED)?;
        self.0
            .get(&crate::core::hash(raw.as_bytes()))
            .filter(|a| a.expires.is_none_or(|t| t > now))
            .ok_or(StatusCode::UNAUTHORIZED)
    }
}
