use super::{IntoResponse, Json, Response, Session, StatusCode as Code, db, json};
use serde::{Deserialize, Serialize};
use sqlx::{Result, query, query_as};

#[derive(Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Profile {
    display: String,
    first: String,
    last: String,
    city: String,
    bio: String,
}
impl Profile {
    fn valid(&self) -> bool {
        [&self.display, &self.first, &self.last, &self.city]
            .iter()
            .all(|v| v.len() <= 128 && !v.chars().any(char::is_control))
            && self.bio.len() <= 2000
            && !self.bio.contains('\0')
    }
}
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Read,
    Save { token: String, profile: Profile },
}
async fn run(s: Session, cmd: Command) -> Result<Response> {
    let _lock = crate::recovery::LOCK.lock().await;
    let Some(visitor) = super::current(&s).await? else {
        return Ok(Code::UNAUTHORIZED.into_response());
    };
    let name = visitor.name;
    let mut tx = db().0.begin().await?;
    let (mut token, raw) =
        query_as::<_, (String, String)>("SELECT token,data FROM visitor_profile WHERE owner=$1")
            .bind(&name)
            .fetch_optional(&mut *tx)
            .await?
            .unwrap_or_else(|| ("".into(), "{}".into()));
    let profile = match cmd {
        Command::Read => {
            serde_json::from_str::<Profile>(&raw).map_err(|e| sqlx::Error::Decode(Box::new(e)))?
        }
        Command::Save {
            token: expected,
            profile,
        } => {
            if expected != token {
                return Ok(Code::CONFLICT.into_response());
            }
            if !profile.valid() {
                return Ok(Code::UNPROCESSABLE_ENTITY.into_response());
            }
            token = format!("{:032x}", rand::random::<u128>());
            query("INSERT INTO visitor_profile(owner,token,data) VALUES($1,$2,$3) ON CONFLICT(owner) DO UPDATE SET token=excluded.token,data=excluded.data").bind(&name).bind(&token).bind(json!(profile).to_string()).execute(&mut *tx).await?;
            crate::audit::record(&mut tx, "visitor", "visitor.profile", &name, 0).await?;
            profile
        }
    };
    tx.commit().await?;
    let data = json!({"name":name,"token":token,"profile":profile});
    Ok(([("cache-control", "private, no-store")], Json(data)).into_response())
}
pub async fn manage(s: Session, Json(cmd): Json<Command>) -> Response {
    run(s, cmd)
        .await
        .unwrap_or_else(|_| Code::SERVICE_UNAVAILABLE.into_response())
}
