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
async fn tick() -> Result<()> {
    let pool = &crate::db().0;
    let Some((id,actor,login,data))=query_as::<_,(String,String,String,String)>("SELECT id,actor,login,payload FROM grid_jobs WHERE state='queued' AND created<=$1 ORDER BY created,id LIMIT 1").bind(now() as i64-3).fetch_optional(pool).await? else{return Ok(())};
    let _guard = crate::SAVE.lock().await;
    let live=query_scalar::<_,i64>("SELECT COUNT(*) FROM active_logins WHERE id=$1 AND account=$2 AND kind='manager' AND started>$3 AND (account='root' OR EXISTS (SELECT 1 FROM accounts WHERE name=$2 AND role='admin'))").bind(login).bind(&actor).bind(now() as i64-sessions::TTL).fetch_one(pool).await?;
    if query("UPDATE grid_jobs SET state='running' WHERE id=$1 AND state='queued'")
        .bind(&id)
        .execute(pool)
        .await?
        .rows_affected()
        == 0
    {
        return Ok(());
    }
    let state = if live != 1 {
        "expired"
    } else if let Ok(req) = serde_json::from_str::<Request>(&data)
        && req.approval.is_some()
    {
        let user = crate::User {
            name: actor,
            role: "admin".into(),
            restrictions: vec![],
        };
        match super::execute(&user, req).await.status() {
            Code::OK => "done",
            Code::CONFLICT => "conflict",
            _ => "failed",
        }
    } else {
        "failed"
    };
    query("UPDATE grid_jobs SET state=$1,payload='',login='' WHERE id=$2")
        .bind(state)
        .bind(id)
        .execute(pool)
        .await?;
    query("DELETE FROM grid_jobs WHERE state NOT IN ('queued','running') AND id NOT IN (SELECT id FROM grid_jobs ORDER BY created DESC,id DESC LIMIT 200)").execute(pool).await?;
    Ok(())
}
pub async fn worker() {
    let pool = &crate::db().0;
    if query("UPDATE grid_jobs SET state='interrupted',payload='',login='' WHERE state='running'")
        .execute(pool)
        .await
        .is_err()
    {
        eprintln!("Grid recovery unavailable");
        return;
    }
    loop {
        if tick().await.is_err() {
            eprintln!("Grid job unavailable")
        }
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    }
}
