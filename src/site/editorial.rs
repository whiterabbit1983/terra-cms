//! Shared work-in-progress, deliberately outside the published Site.
use super::{Page, Resource, now};
use crate::{db, store::digest};
use axum::{
    Json,
    http::StatusCode as Code,
    response::{IntoResponse, Response},
};
use laravel::prelude::Session;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{query, query_scalar};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    action: String,
    page: u32,
    #[serde(default)]
    token: String,
    #[serde(default)]
    base: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    content: String,
    #[serde(default)]
    message: String,
    #[serde(default)]
    fields: Option<super::Fields>,
    #[serde(default)]
    seo: Option<super::seo::Seo>,
    #[serde(default)]
    from: u64,
    #[serde(default)]
    until: u64,
    #[serde(default)]
    due: u64,
    #[serde(default)]
    revision: i64,
    #[serde(default)]
    assignee: String,
}

#[derive(Serialize, Deserialize)]
struct Note {
    author: String,
    ts: u64,
    text: String,
}

#[derive(Serialize, Deserialize)]
struct Draft {
    token: String,
    base: String,
    title: String,
    content: String,
    #[serde(default)]
    state: Stage,
    #[serde(default)]
    fields: Option<super::Fields>,
    #[serde(default)]
    seo: Option<super::seo::Seo>,
    #[serde(default)]
    reviewer: String,
    #[serde(default)]
    route: Vec<String>,
    #[serde(default)]
    approvers: Vec<String>,
    #[serde(default)]
    origin: Option<i64>,
    #[serde(default)]
    assignee: String,
    #[serde(default)]
    notes: Vec<Note>,
    author: String,
    ts: u64,
}

#[derive(Serialize, Deserialize, Default, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum Stage {
    #[default]
    Draft,
    Review,
    Approved,
}

type Rules = std::collections::BTreeMap<String, Vec<String>>;
static RULES: std::sync::OnceLock<Rules> = std::sync::OnceLock::new();
const ACTIONS: [&str; 8] = [
    "assign", "note", "save", "submit", "return", "approve", "publish", "discard",
];
static MANDATORY: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();

pub fn needs_review(role: &str) -> bool {
    MANDATORY
        .get()
        .is_some_and(|roles| roles.iter().any(|r| r == role))
}

pub fn direct_allowed(old: &super::Site, next: &super::Site, role: &str) -> bool {
    !needs_review(role)
        || (old.same_elements(next)
            && old
                .pages
                .iter()
                .filter(|p| p.published)
                .eq(next.pages.iter().filter(|p| p.published)))
}

static ROUTE: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
fn route() -> &'static [String] {
    ROUTE.get().map_or(&[], Vec::as_slice)
}
impl Draft {
    async fn required(&self) -> sqlx::Result<Vec<String>> {
        let mut roles = route().to_vec();
        roles.extend(crate::staff::access::review(&self.author).await?);
        Ok(roles)
    }
    fn eligible(&self, user: &crate::User, required: &[String]) -> bool {
        self.route == required
            && self.author != user.name
            && !self.approvers.contains(&user.name)
            && (self.route.is_empty() || self.route.get(self.approvers.len()) == Some(&user.role))
    }
}
pub fn configure() {
    if let Some(raw) = std::env::var_os("TERRA_REVIEW_ROUTE") {
        let roles: Vec<_> = raw
            .to_str()
            .expect("Invalid review route")
            .split(',')
            .map(|s| s.trim().to_owned())
            .collect();
        assert!(
            roles.len() <= 6
                && roles.iter().all(|r| !r.is_empty()
                    && r.bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))),
            "Invalid TERRA_REVIEW_ROUTE"
        );
        ROUTE.set(roles).unwrap();
    }
    if let Some(value) = std::env::var_os("TERRA_REQUIRED_REVIEW") {
        let roles: Vec<_> = value
            .to_str()
            .expect("Invalid review policy")
            .split(',')
            .map(|r| r.trim().to_owned())
            .collect();
        assert!(
            roles.iter().all(|r| !r.is_empty()
                && r != "admin"
                && r.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))),
            "Invalid TERRA_REQUIRED_REVIEW"
        );
        MANDATORY.set(roles).unwrap();
    }
    if let Some(raw) = std::env::var_os("TERRA_REVIEW_ROLES") {
        let rules: Rules = serde_json::from_str(raw.to_str().expect("Invalid review roles"))
            .expect("Invalid TERRA_REVIEW_ROLES");
        assert!(
            rules
                .iter()
                .all(|(name, roles)| ACTIONS.contains(&name.as_str())
                    && roles.iter().all(|role| !role.is_empty()
                        && role
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b)))),
            "Invalid TERRA_REVIEW_ROLES"
        );
        RULES.set(rules).unwrap();
    }
}

fn allowed(action: &str, role: &str) -> bool {
    RULES
        .get()
        .and_then(|r| r.get(action))
        .is_none_or(|roles| roles.iter().any(|r| r == role))
}
impl Draft {
    fn apply(self, page: &mut Page) {
        page.title = self.title;
        page.content = self.content.into();
        if let Some(fields) = self.fields {
            page.fields = fields
        }
        if let Some(seo) = self.seo {
            page.seo = seo
        }
    }
}
fn fingerprint(page: &Page) -> String {
    digest(&serde_json::to_string(page).unwrap())
}

async fn load(id: u32) -> sqlx::Result<Option<Draft>> {
    query_scalar::<_, String>("SELECT data FROM editorial WHERE page=$1")
        .bind(i64::from(id))
        .fetch_optional(&db().0)
        .await?
        .map(|s| serde_json::from_str(&s).map_err(|e| sqlx::Error::Decode(Box::new(e))))
        .transpose()
}

async fn notify(
    conn: &mut sqlx::AnyConnection,
    work: &Draft,
    id: u32,
    actor: &str,
    event: &str,
) -> sqlx::Result<()> {
    let text = match event {
        "assign" => "Изменён ответственный",
        "submit" => "Материал на проверке",
        "approve" if work.state == Stage::Approved => "Материал согласован",
        "approve" => "Пройден этап проверки",
        "return" => "Материал возвращён на доработку",
        "schedule" => "Публикация запланирована",
        "cancel" => "Публикация отменена",
        "publish" => "Материал опубликован",
        "blocked" => "Отложенная публикация заблокирована",
        "note" => "Новый комментарий",
        _ => return Ok(()),
    };
    let mut names =
        std::collections::BTreeSet::from([work.author.as_str(), work.assignee.as_str()]);
    if matches!(event, "blocked" | "submit") {
        names.insert("root");
    }
    let cover = crate::staff::access::substitute(conn, &work.assignee, id).await?;
    if let Some(other) = cover.as_deref() {
        names.insert(other);
    }
    names.extend(work.approvers.iter().map(String::as_str));
    for name in names {
        if !name.is_empty() && name != actor {
            crate::notices::push(conn, actor, name, text, id).await?;
        }
    }
    Ok(())
}

pub async fn publication(
    conn: &mut sqlx::AnyConnection,
    id: u32,
    actor: &str,
    event: &str,
) -> sqlx::Result<()> {
    let raw = query_scalar::<_, String>("SELECT data FROM editorial WHERE page=$1")
        .bind(i64::from(id))
        .fetch_optional(&mut *conn)
        .await?;
    if let Some(raw) = raw {
        let draft = serde_json::from_str(&raw).map_err(|e| sqlx::Error::Decode(Box::new(e)))?;
        notify(conn, &draft, id, actor, event).await?;
    }
    Ok(())
}
async fn execute(s: Session, req: Request) -> sqlx::Result<Response> {
    let _guard = crate::SAVE.lock().await;
    let Some(u) = crate::user(&s)
        .await
        .filter(|u| u.editor() && u.allows("editorial"))
    else {
        return Ok(Code::FORBIDDEN.into_response());
    };
    let site = crate::site();
    if req.action == "calendar" {
        if req.until <= req.from || req.until - req.from > 32 * 86400 {
            return Ok(Code::BAD_REQUEST.into_response());
        }
        let mut events = Vec::new();
        for page in &site.pages {
            for (ts, event) in [(page.start, "start"), (page.end, "end")] {
                if ts != 0
                    && (req.from..req.until).contains(&ts)
                    && page.published
                    && site.can_draft(&u.role, page.id)
                {
                    events.push((ts, page.id, event));
                }
            }
        }
        let dates = sqlx::query_as::<_, (i64, i64)>(
            "SELECT page,due FROM editorial_dates WHERE failed=0 AND due>=$1 AND due<$2",
        )
        .bind(req.from as i64)
        .bind(req.until as i64)
        .fetch_all(&db().0)
        .await?;
        for (page, due) in dates {
            if site.can_draft(&u.role, page as u32) {
                events.push((due as u64, page as u32, "revision"))
            }
        }
        events.sort_unstable();
        return Ok(([("cache-control", "no-store")], Json(events)).into_response());
    }
    let id = req.page;
    let Some(_) = site
        .by_id(id)
        .filter(|p| site.can_draft(&u.role, id) && p.published && p.resource == Resource::Document)
    else {
        return Ok(Code::NOT_FOUND.into_response());
    };
    let site = if req.action == "publish" {
        crate::db().materialize(site).await?
    } else {
        site.with_source(id).await?
    };
    let p = site.by_id(id).unwrap();
    let draft = load(id).await?;
    let required = if let Some(work) = &draft {
        work.required().await?
    } else {
        vec![]
    };
    let base = fingerprint(p);
    let stale = draft.as_ref().is_some_and(|d| d.base != base);
    let publisher = u.admin()
        || ((u.role == "editor" || site.policy(&u.role, "publish"))
            && !site.denied(&u.role, p, "publish"));
    let date =
        sqlx::query_as::<_, (i64, i64)>("SELECT due,failed FROM editorial_dates WHERE page=$1")
            .bind(i64::from(id))
            .fetch_optional(&db().0)
            .await?;
    if req.action == "read" {
        let cover = if let Some(work) = &draft {
            let mut conn = db().0.acquire().await?;
            crate::staff::access::substitute(&mut conn, &work.assignee, id).await?
        } else {
            None
        };
        return Ok(([("cache-control","no-store")],Json(json!({"cover":cover,"eligible":draft.as_ref().is_some_and(|d|d.eligible(&u,&required)),"changed_route":draft.as_ref().is_some_and(|d|d.state!=Stage::Draft&&d.route!=required),"mandatory":needs_review(&u.role),"date":date,"allowed":ACTIONS.into_iter().filter(|a|allowed(a,&u.role)).collect::<Vec<_>>(),"publisher":publisher,"actor":u.name,"draft":draft,"live":{"base":base,"title":p.title,"content":p.content,"fields":p.fields,"seo":p.seo},"stale":stale}))).into_response());
    }
    if !matches!(req.action.as_str(), "note" | "cancel") && super::team::blocked(id, &u.name) {
        return Ok(Code::LOCKED.into_response());
    }
    if !allowed(&req.action, &u.role) {
        return Ok(Code::FORBIDDEN.into_response());
    }
    if draft.as_ref().map_or("", |d| &d.token) != req.token {
        return Ok(Code::CONFLICT.into_response());
    }
    if date.is_some() && !matches!(req.action.as_str(), "cancel" | "note" | "assign") {
        return Ok(Code::CONFLICT.into_response());
    }
    let next = match req.action.as_str() {
        "schedule" | "cancel" => {
            if !u.admin() || u.name != "root" {
                return Ok(Code::FORBIDDEN.into_response());
            }
            let Some(work) = draft else {
                return Ok(Code::CONFLICT.into_response());
            };
            if req.action == "schedule" {
                if !allowed("publish", "admin") {
                    return Ok(Code::FORBIDDEN.into_response());
                }
                if stale
                    || work.route != required
                    || work.state != Stage::Approved
                    || req.due <= now()
                    || req.due > now() + 366 * 86400
                {
                    return Ok(Code::CONFLICT.into_response());
                }
            } else if date.is_none() {
                return Ok(Code::CONFLICT.into_response());
            }
            Some(work)
        }
        "discard" if draft.is_some() => None,
        "assign" | "note" => {
            let Some(mut work) = draft else {
                return Ok(Code::CONFLICT.into_response());
            };
            if req.action == "note" {
                if req.message.trim().is_empty()
                    || req.message.len() > 2000
                    || work.notes.len() >= 100
                {
                    return Ok(Code::UNPROCESSABLE_ENTITY.into_response());
                }
                work.notes.push(Note {
                    author: u.name.clone(),
                    ts: now(),
                    text: req.message,
                });
            } else {
                if !publisher {
                    return Ok(Code::FORBIDDEN.into_response());
                }
                if !req.assignee.is_empty() && req.assignee != "root" {
                    let mut conn = db().0.acquire().await?;
                    if !crate::staff::access::eligible(&mut conn, &req.assignee, id).await? {
                        return Ok(Code::UNPROCESSABLE_ENTITY.into_response());
                    }
                }
                work.assignee = req.assignee;
            }
            Some(work)
        }
        "submit" | "return" | "approve" | "publish" => {
            let Some(mut work) = draft.filter(|_| !stale) else {
                return Ok(Code::CONFLICT.into_response());
            };
            match (work.state, req.action.as_str()) {
                (Stage::Draft, "submit") => {
                    work.state = Stage::Review;
                    work.route = required
                }
                (Stage::Approved | Stage::Review, "return") => {
                    work.state = Stage::Draft;
                    work.approvers.clear();
                    work.route.clear();
                    work.reviewer.clear()
                }
                (Stage::Review, "approve") => {
                    if !publisher || !work.eligible(&u, &required) {
                        return Ok(Code::FORBIDDEN.into_response());
                    }
                    work.approvers.push(u.name.clone());
                    if work.approvers.len() >= work.route.len() {
                        work.state = Stage::Approved;
                    }
                    work.reviewer.clone_from(&u.name);
                }
                (Stage::Approved, "publish") => {
                    if work.route != required {
                        return Ok(Code::CONFLICT.into_response());
                    }
                    if !publisher {
                        return Ok(Code::FORBIDDEN.into_response());
                    }
                    let mut next = site.as_ref().clone();
                    let q = next.pages.iter_mut().find(|q| q.id == id).unwrap();
                    work.apply(q);
                    return Ok(crate::commit_with_draft(&u, &site, next, false, Some(id)).await);
                }
                _ => return Ok(Code::CONFLICT.into_response()),
            }
            Some(work)
        }
        "rollback" => {
            if !u.admin() || !allowed("save", &u.role) {
                return Ok(Code::FORBIDDEN.into_response());
            }
            if draft.is_some() || req.base != base {
                return Ok(Code::CONFLICT.into_response());
            }
            let old = match db().page_revision(id, req.revision).await {
                Ok(v) => serde_json::from_value::<Page>(v)
                    .map_err(|e| sqlx::Error::Decode(Box::new(e)))?,
                Err(sqlx::Error::RowNotFound) => return Ok(Code::NOT_FOUND.into_response()),
                Err(e) => return Err(e),
            };
            if old.resource != Resource::Document
                || old.deleted
                || old.content.len() > 1_000_000
                || old.title.len() > 4096
            {
                return Ok(Code::UNPROCESSABLE_ENTITY.into_response());
            }
            Some(Draft {
                token: String::new(),
                assignee: String::new(),
                notes: vec![],
                state: Stage::Draft,
                reviewer: String::new(),
                author: u.name.clone(),
                ts: now(),
                base,
                title: old.title.clone(),
                content: old.content.to_string(),
                route: vec![],
                approvers: vec![],
                origin: Some(req.revision),
                fields: None,
                seo: None,
            })
        }
        "save" => {
            if req.base != base || stale || draft.as_ref().is_some_and(|d| d.state != Stage::Draft)
            {
                return Ok(Code::CONFLICT.into_response());
            }
            if req.title.trim().is_empty()
                || req.title.len() > 4096
                || req.content.len() > 1_000_000
            {
                return Ok(Code::UNPROCESSABLE_ENTITY.into_response());
            }
            let mut next = site.as_ref().clone();
            let page = next.pages.iter_mut().find(|q| q.id == id).unwrap();
            page.title.clone_from(&req.title);
            page.content = req.content.as_str().into();
            let fields = req
                .fields
                .or_else(|| draft.as_ref().and_then(|d| d.fields.clone()));
            let seo = req
                .seo
                .or_else(|| draft.as_ref().and_then(|d| d.seo.clone()));
            if let Some(v) = &fields {
                page.fields.clone_from(v)
            }
            if let Some(v) = &seo {
                page.seo.clone_from(v)
            }
            if let Err(msg) = next.validate_change(&site) {
                return Ok((Code::UNPROCESSABLE_ENTITY, msg).into_response());
            }
            if !u.admin()
                && (!site.permits(&next, &u.role) || site.check_forms(&next, &u.role).is_err())
            {
                return Ok(Code::FORBIDDEN.into_response());
            }
            Some(Draft {
                token: String::new(),
                assignee: draft
                    .as_ref()
                    .map(|d| d.assignee.clone())
                    .unwrap_or_default(),
                notes: draft.map(|d| d.notes).unwrap_or_default(),
                state: Stage::Draft,
                reviewer: String::new(),
                route: vec![],
                approvers: vec![],
                origin: None,
                author: u.name.clone(),
                ts: now(),
                base,
                title: req.title,
                content: req.content,
                fields,
                seo,
            })
        }
        _ => return Ok(Code::BAD_REQUEST.into_response()),
    };
    let mut tx = db().0.begin().await?;
    if req.action == "schedule" {
        query("INSERT INTO editorial_dates(page,due,failed) VALUES($1,$2,0)")
            .bind(i64::from(id))
            .bind(req.due as i64)
            .execute(&mut *tx)
            .await?;
    } else if req.action == "cancel" {
        query("DELETE FROM editorial_dates WHERE page=$1")
            .bind(i64::from(id))
            .execute(&mut *tx)
            .await?;
    }
    if let Some(mut work) = next {
        notify(&mut tx, &work, id, &u.name, &req.action).await?;
        work.token = format!("{:032x}", rand::random::<u128>());
        query("INSERT INTO editorial(page,data) VALUES($1,$2) ON CONFLICT(page) DO UPDATE SET data=excluded.data").bind(i64::from(id)).bind(serde_json::to_string(&work).unwrap()).execute(&mut *tx).await?;
    } else {
        query("DELETE FROM editorial WHERE page=$1")
            .bind(i64::from(id))
            .execute(&mut *tx)
            .await?;
    }
    crate::audit::record(
        &mut tx,
        &u.name,
        &format!("editorial.{}", req.action),
        &id.to_string(),
        site.version,
    )
    .await?;
    tx.commit().await?;
    Ok(Json(true).into_response())
}

pub(crate) async fn activity() -> sqlx::Result<serde_json::Value> {
    let now = now() as i64;
    let recent=sqlx::query_as::<_,(String,String,i64,i64)>("SELECT actor,action,COUNT(*),MAX(ts) FROM admin_audit WHERE action LIKE 'editorial.%' AND ts>=$1 AND outcome='done' GROUP BY actor,action ORDER BY MAX(ts) DESC,actor,action LIMIT 100").bind(now-7*86400).fetch_all(&db().0).await?;
    let online=sqlx::query_as::<_,(String,i64,i64)>("SELECT account,COUNT(*),MAX(seen) FROM active_logins WHERE kind='manager' AND started>$1 AND seen>=$2 GROUP BY account ORDER BY MAX(seen) DESC,account LIMIT 50").bind(now-crate::sessions::TTL).bind(now-900).fetch_all(&db().0).await?;
    let total = query_scalar::<_, i64>("SELECT COUNT(*) FROM editorial")
        .fetch_one(&db().0)
        .await?;
    let mut tasks = vec![];
    let mut rows=sqlx::query_as::<_,(i64,String,i64,i64)>("SELECT e.page,e.data,COALESCE(d.due,0),COALESCE(d.failed,0) FROM editorial e LEFT JOIN editorial_dates d ON e.page=d.page ORDER BY COALESCE(d.failed,0) DESC,e.page LIMIT 25").fetch(&db().0);
    use futures_util::TryStreamExt;
    while let Some((id, data, due, failed)) = rows.try_next().await? {
        let d: Draft = serde_json::from_str(&data).map_err(|e| sqlx::Error::Decode(Box::new(e)))?;
        tasks.push(json!({"page":id,"author":d.author,"assignee":d.assignee,"state":d.state,"due":due,"failed":failed!=0}));
    }
    Ok(json!({"recent":recent,"online":online,"tasks":tasks,"total":total}))
}

pub async fn tick() -> sqlx::Result<()> {
    let due = now() as i64;
    let Some(id) = query_scalar::<_, i64>(
        "SELECT page FROM editorial_dates WHERE failed=0 AND due<=$1 ORDER BY due,page LIMIT 1",
    )
    .bind(due)
    .fetch_optional(&db().0)
    .await?
    else {
        return Ok(());
    };
    let _guard = crate::SAVE.lock().await;
    if query_scalar::<_, i64>(
        "SELECT page FROM editorial_dates WHERE page=$1 AND failed=0 AND due<=$2",
    )
    .bind(id)
    .bind(due)
    .fetch_optional(&db().0)
    .await?
    .is_none()
    {
        return Ok(());
    }
    let site = crate::db().materialize(crate::site()).await?;
    let page = id as u32;
    if let Some(work) = load(page).await?
        && work.route == work.required().await?
        && work.state == Stage::Approved
        && allowed("publish", "admin")
        && site
            .by_id(page)
            .is_some_and(|p| p.published && !p.deleted && work.base == fingerprint(p))
    {
        let mut next = site.as_ref().clone();
        let p = next.pages.iter_mut().find(|p| p.id == page).unwrap();
        work.apply(p);
        let actor = crate::User {
            restrictions: vec![],
            name: "system.editorial".into(),
            role: "admin".into(),
        };
        if crate::commit_with_draft(&actor, &site, next, false, Some(page))
            .await
            .status()
            .is_success()
        {
            return Ok(());
        }
    }
    let mut tx = db().0.begin().await?;
    publication(&mut tx, page, "system.editorial", "blocked").await?;
    query("UPDATE editorial_dates SET failed=1 WHERE page=$1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    crate::audit::record(
        &mut tx,
        "system.editorial",
        "editorial.blocked",
        &id.to_string(),
        site.version,
    )
    .await?;
    tx.commit().await
}

pub async fn manage(s: Session, Json(req): Json<Request>) -> Response {
    execute(s, req)
        .await
        .unwrap_or_else(|_| Code::INTERNAL_SERVER_ERROR.into_response())
}
