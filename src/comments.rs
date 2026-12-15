use crate::{db, render::escape, site, user, visitors};
use axum::{
    Form, Json,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use laravel::prelude::{Router, Session};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{AnyPool, query, query_as, query_scalar};

pub async fn init(pool: &AnyPool) -> sqlx::Result<()> {
    query("CREATE TABLE IF NOT EXISTS comments(id TEXT PRIMARY KEY,page BIGINT NOT NULL,author TEXT NOT NULL,created BIGINT NOT NULL,body TEXT NOT NULL,state TEXT NOT NULL)").execute(pool).await?;
    query("CREATE INDEX IF NOT EXISTS comment_page ON comments(page,state,created)")
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn html(page: u32, signed_in: bool, token: &str) -> sqlx::Result<String> {
    let entries=query_as::<_,(String,String)>("SELECT author,body FROM comments WHERE page=$1 AND state='public' ORDER BY created DESC,id DESC LIMIT 50").bind(i64::from(page)).fetch_all(&db().0).await?;
    let mut html = String::from("<section class=\"comments\"><h2>Комментарии</h2>");
    for (author, body) in entries {
        html.push_str(&format!(
            "<article><strong>{}</strong><p>{}</p></article>",
            escape(&author),
            escape(&body).replace('\n', "<br>")
        ));
    }
    if signed_in {
        html.push_str(&format!(r#"<form method="post" action="/account/comment"><input type="hidden" name="_token" value="{}"><input type="hidden" name="page" value="{page}"><label>Сообщение<textarea required maxlength="2000" name="body"></textarea></label><p>После проверки будут видны текст и имя вашей учётной записи.</p><button>Отправить на проверку</button></form>"#,escape(token)))
    } else {
        html.push_str(r#"<a href="/account">Войдите, чтобы оставить комментарий</a>"#)
    }
    html.push_str("</section>");
    Ok(html)
}

#[derive(Deserialize)]
struct Message {
    page: u32,
    body: String,
}

async fn submit(s: Session, headers: HeaderMap, Form(input): Form<Message>) -> Response {
    let Some(v) = visitors::current(&s).await.ok().flatten() else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let body = input.body.trim();
    if body.is_empty() || body.chars().count() > 2000 || body.contains('\0') {
        return StatusCode::UNPROCESSABLE_ENTITY.into_response();
    }
    let host = headers
        .get("host")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .split(':')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let _guard = crate::SAVE.lock().await;
    let committed = site();
    let current = committed.public_view(Some(&v.groups));
    if !current.comment_target(input.page, &host) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let now = site::now() as i64;
    let Ok(count) =
        query_scalar::<_, i64>("SELECT COUNT(*) FROM comments WHERE author=$1 AND created>$2")
            .bind(&v.name)
            .bind(now - 60)
            .fetch_one(&db().0)
            .await
    else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    if count >= 3 {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    }
    match query("INSERT INTO comments(id,page,author,created,body,state) SELECT $1,$2,$3,$4,$5,'pending' WHERE (SELECT COUNT(*) FROM comments)<20000")
        .bind(format!("{:032x}",rand::random::<u128>())).bind(i64::from(input.page)).bind(v.name).bind(now).bind(body).execute(&db().0).await{
        Ok(r) if r.rows_affected()==1=>(StatusCode::ACCEPTED,"Комментарий отправлен на проверку.").into_response(),
        Ok(_)=>StatusCode::TOO_MANY_REQUESTS.into_response(),
        Err(_)=>StatusCode::SERVICE_UNAVAILABLE.into_response()
    }
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
enum Command {
    List { offset: u32, public: bool },
    Approve { id: String },
    Delete { id: String },
}
async fn run(cmd: Command, actor: &str) -> sqlx::Result<Value> {
    let pool = &db().0;
    if let Command::List { offset, public } = cmd {
        let rows=query_as::<_,(String,i64,String,String,i64)>("SELECT id,page,author,body,created FROM comments WHERE state=$1 ORDER BY created DESC,id DESC LIMIT 25 OFFSET $2")
            .bind(if public{"public"}else{"pending"}).bind(i64::from(offset)).fetch_all(pool).await?;
        return Ok(json!(rows.into_iter().map(|(id,page,author,body,created)|json!({"id":id,"page":page,"author":author,"body":body,"created":created})).collect::<Vec<_>>()));
    }
    let (id, sql, action) = match cmd {
        Command::Approve { id } => (
            id,
            "UPDATE comments SET state='public' WHERE id=$1 AND state='pending' RETURNING id",
            "comment.approve",
        ),
        Command::Delete { id } => (
            id,
            "DELETE FROM comments WHERE id=$1 RETURNING id",
            "comment.delete",
        ),
        _ => unreachable!(),
    };
    let mut tx = pool.begin().await?;
    query(sql).bind(&id).fetch_one(&mut *tx).await?;
    crate::audit::record(&mut tx, actor, action, &id, 0).await?;
    tx.commit().await?;
    Ok(json!(true))
}
async fn manage(s: Session, Json(cmd): Json<Command>) -> Response {
    let Some(u) = user(&s).await.filter(|v| v.admin()) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    match run(cmd, &u.name).await {
        Ok(data) => ([("cache-control", "private, no-store")], Json(data)).into_response(),
        Err(sqlx::Error::RowNotFound) => StatusCode::NOT_FOUND.into_response(),
        Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}
pub fn routes(r: &mut Router) {
    r.post("/admin/comments", manage);
    r.post("/account/comment", submit);
}
