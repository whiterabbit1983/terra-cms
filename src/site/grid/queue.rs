//! Confirmed jobs execute on the sole writer. Never replay an interrupted commit.
use super::{Code, IntoResponse, Json, Request, Response, Session, json};
use crate::{sessions, site::now};
use sqlx::{Result, query, query_as, query_scalar};

pub async fn enqueue(s: Session, Json(mut req): Json<Request>) -> Response {
    let _guard = crate::SAVE.lock().await;
    let Some(user) = crate::user(&s)
        .await
        .filter(|u| u.admin() && u.allows("direct"))
    else {
        return Code::FORBIDDEN.into_response();
    };
    let Some(login) = sessions::handle(&s, sessions::MANAGER) else {
        return Code::FORBIDDEN.into_response();
    };
    if req.version != crate::site().version {
        return Code::CONFLICT.into_response();
    }
    if req.approval.as_deref().is_none_or(str::is_empty) {
        return Code::BAD_REQUEST.into_response();
    }
    req.compact = true;
    let id = format!("{:032x}", rand::random::<u128>());
    let data = serde_json::to_string(&req).unwrap();
    match query("INSERT INTO grid_jobs(id,actor,login,created,state,payload,revision) SELECT $1,$2,$3,$4,'queued',$5,$6 WHERE (SELECT COUNT(*) FROM grid_jobs WHERE state IN ('queued','running'))<16").bind(&id).bind(user.name).bind(login).bind(now() as i64).bind(data).bind(req.version as i64).execute(&crate::db().0).await{
Ok(r) if r.rows_affected()==1=>Json(json!({"id":id})).into_response(),Ok(_)=>Code::TOO_MANY_REQUESTS.into_response(),Err(_)=>Code::INTERNAL_SERVER_ERROR.into_response()
}
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tasks {
    cancel: Option<String>,
}
pub async fn tasks(s: Session, Json(req): Json<Tasks>) -> Response {
    let Some(user) = crate::user(&s).await.filter(|u| u.admin()) else {
        return Code::FORBIDDEN.into_response();
    };
    let pool = &crate::db().0;
    if let Some(id) = req.cancel {
        return match query("UPDATE grid_jobs SET state='cancelled',login='',payload='' WHERE actor=$1 AND id=$2 AND state='queued'").bind(user.name).bind(id).execute(pool).await{
Ok(r) if r.rows_affected()==1=>Json(true).into_response(),Ok(_)=>Code::CONFLICT.into_response(),Err(_)=>Code::INTERNAL_SERVER_ERROR.into_response()
};
    }
    let rows=query_as::<_,(String,String,i64,i64,String)>("SELECT id,state,revision,created,CASE WHEN state IN ('running','done') THEN payload ELSE '' END FROM grid_jobs WHERE actor=$1 ORDER BY created DESC,id DESC LIMIT 25").bind(user.name).fetch_all(pool).await;
    let Ok(rows) = rows else {
        return Code::INTERNAL_SERVER_ERROR.into_response();
    };
    let tasks=rows.into_iter().map(|(id,state,revision,created,count)|{
        let planned=count.parse::<usize>().ok();
        let phase=match state.as_str(){
            "queued"=>0,"running" if planned.is_none()=>1,"running"=>2,"done"=>3,_=>0
        };
        json!({"id":id,"state":state,"version":revision,"created":created,"phase":phase,"count":planned})
    }).collect::<Vec<_>>();
    ([("cache-control", "no-store")], Json(tasks)).into_response()
}

// After claim no replay is permitted; replace the request with a count only.
pub(super) async fn planned(id: &str, count: usize) -> Result<()> {
    query("UPDATE grid_jobs SET payload=$1 WHERE id=$2 AND state='running'")
        .bind(count.to_string())
        .bind(id)
        .execute(&crate::db().0)
        .await?;
    Ok(())
}
pub(super) async fn authorized(login: &str, actor: &str) -> Result<bool> {
    let pool = &crate::db().0;
    let live=query_scalar::<_,i64>("SELECT COUNT(*) FROM active_logins WHERE id=$1 AND account=$2 AND kind='manager' AND started>$3 AND (account='root' OR EXISTS (SELECT 1 FROM accounts WHERE name=$2 AND role='admin'))").bind(login).bind(actor).bind(now() as i64-sessions::TTL).fetch_one(pool).await?;
    Ok(live == 1)
}
async fn tick() -> Result<()> {
    let pool = &crate::db().0;
    let Some((id,actor,login,data))=query_as::<_,(String,String,String,String)>("SELECT id,actor,login,payload FROM grid_jobs WHERE state='queued' AND created<=$1 ORDER BY created,id LIMIT 1").bind(now() as i64-3).fetch_optional(pool).await? else{return Ok(())};
    let live = authorized(&login, &actor).await?;
    if query("UPDATE grid_jobs SET state='running',payload='' WHERE id=$1 AND state='queued'")
        .bind(&id)
        .execute(pool)
        .await?
        .rows_affected()
        == 0
    {
        return Ok(());
    }
    let state = if !live {
        "expired"
    } else if let Ok(req) = serde_json::from_str::<Request>(&data)
        && req.approval.is_some()
    {
        let user = crate::User {
            name: actor,
            role: "admin".into(),
            restrictions: vec![],
        };
        match super::execute(&user, req, &login, Some(&id)).await.status() {
            Code::OK => "done",
            Code::CONFLICT => "conflict",
            _ => "failed",
        }
    } else {
        "failed"
    };
    query("UPDATE grid_jobs SET state=$1,payload=CASE WHEN $1='done' THEN payload ELSE '' END,login='' WHERE id=$2")
        .bind(state)
        .bind(id)
        .execute(pool)
        .await?;
    query("DELETE FROM grid_jobs WHERE state NOT IN ('queued','running') AND id NOT IN (SELECT id FROM grid_jobs ORDER BY created DESC,id DESC LIMIT 200)").execute(pool).await?;
    Ok(())
}
pub async fn worker() {
    let pool = &crate::db().0;
    while query(
        "UPDATE grid_jobs SET state='interrupted',payload='',login='' WHERE state='running'",
    )
    .execute(pool)
    .await
    .is_err()
    {
        eprintln!("Grid recovery unavailable; retrying before accepting claims");
        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
    }
    loop {
        if tick().await.is_err() {
            eprintln!("Grid job unavailable")
        }
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    }
}
