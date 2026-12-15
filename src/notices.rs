use crate::{audit, db, site, user};
use axum::{
    Json,
    http::StatusCode as Code,
    response::{IntoResponse, Response},
};
use laravel::prelude::Session;
use serde::Deserialize;
use serde_json::json;
use sqlx::{AnyConnection, query, query_as, query_scalar};
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    List,
    Read { id: String },
    Send { recipient: String, message: String },
}

pub async fn push(
    conn: &mut AnyConnection,
    actor: &str,
    name: &str,
    text: &str,
    page: u32,
) -> sqlx::Result<bool> {
    if name != "root"
        && query_scalar::<_, String>("SELECT name FROM accounts WHERE name=$1")
            .bind(name)
            .fetch_optional(&mut *conn)
            .await?
            .is_none()
    {
        return Ok(false);
    }
    query("INSERT INTO manager_notices(id,recipient,actor,ts,message,page,seen) VALUES($1,$2,$3,$4,$5,$6,0)").bind(format!("{:032x}",rand::random::<u128>())).bind(name).bind(actor).bind(site::now() as i64).bind(text).bind(i64::from(page)).execute(&mut *conn).await?;
    query("DELETE FROM manager_notices WHERE recipient=$1 AND id NOT IN (SELECT id FROM manager_notices WHERE recipient=$1 ORDER BY ts DESC,id DESC LIMIT 100)").bind(name).execute(&mut *conn).await?;
    Ok(true)
}
async fn run(s: Session, cmd: Command) -> sqlx::Result<Response> {
    let _guard = crate::recovery::LOCK.lock().await;
    let Some(u) = user(&s).await else {
        return Ok(Code::UNAUTHORIZED.into_response());
    };
    let mut tx = db().0.begin().await?;
    let data = match cmd {
        Command::List => {
            let current = crate::site();
            let rows=query_as::<_,(String,String,i64,String,i64,i64)>("SELECT id,actor,ts,message,page,seen FROM manager_notices WHERE recipient=$1 ORDER BY ts DESC,id DESC").bind(&u.name).fetch_all(&mut *tx).await?;
            json!(rows.into_iter().filter(|r|r.4==0||u.editor()&&u.allows("editorial")&&current.can_draft(&u.role,r.4 as u32)).map(|(id,actor,ts,message,page,seen)|json!({"id":id,"actor":actor,"ts":ts,"message":message,"page":page,"seen":seen!=0})).collect::<Vec<_>>())
        }
        Command::Read { id } => json!(
            query("UPDATE manager_notices SET seen=1 WHERE id=$1 AND recipient=$2")
                .bind(id)
                .bind(&u.name)
                .execute(&mut *tx)
                .await?
                .rows_affected()
                == 1
        ),
        Command::Send { recipient, message } => {
            if !u.admin() {
                return Ok(Code::FORBIDDEN.into_response());
            }
            if message.trim().is_empty() || message.len() > 2000 {
                return Ok(Code::UNPROCESSABLE_ENTITY.into_response());
            }
            if !push(&mut tx, &u.name, &recipient, &message, 0).await? {
                return Ok(Code::NOT_FOUND.into_response());
            }
            audit::record(&mut tx, &u.name, "notice.send", &recipient, 0).await?;
            json!(true)
        }
    };
    tx.commit().await?;
    Ok(([("cache-control", "no-store")], Json(data)).into_response())
}
pub async fn manage(s: Session, Json(cmd): Json<Command>) -> Response {
    run(s, cmd)
        .await
        .unwrap_or_else(|_| Code::INTERNAL_SERVER_ERROR.into_response())
}
