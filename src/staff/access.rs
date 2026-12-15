use super::*;
use std::collections::BTreeMap;

#[derive(Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Group {
    deny: Vec<String>,
}
const GATES: &[&str] = &[
    "upload",
    "files",
    "editorial",
    "media",
    "drafts",
    "team",
    "direct",
];
fn valid(deny: &[String]) -> bool {
    deny.len() <= GATES.len()
        && deny
            .iter()
            .enumerate()
            .all(|(i, g)| GATES.contains(&g.as_str()) && !deny[..i].contains(g))
}
fn inherited(groups: &Groups, team: &str) -> Vec<String> {
    let mut deny = vec![];
    let mut path = team;
    while !path.is_empty() {
        if let Some(group) = groups.get(path) {
            for g in &group.deny {
                if !deny.contains(g) {
                    deny.push(g.clone())
                }
            }
        }
        path = path.rsplit_once('/').map_or("", |p| p.0);
    }
    deny
}
pub(crate) async fn restrictions(owner: &str) -> sqlx::Result<Option<Vec<String>>> {
    let Some((team, data)) =
        sqlx::query_as::<_, (String, String)>("SELECT team,data FROM staff_access WHERE owner=$1")
            .bind(owner)
            .fetch_optional(&db().0)
            .await?
    else {
        return Ok(Some(vec![]));
    };
    let rules = parse::<Rules>(&data)?;
    if rules.blocked {
        return Ok(None);
    }
    let mut groups = Groups::new();
    if !team.is_empty() {
        for (path, data) in
            sqlx::query_as::<_, (String, String)>("SELECT path,data FROM staff_groups")
                .fetch_all(&db().0)
                .await?
        {
            groups.insert(path, parse(&data)?);
        }
    }
    Ok(Some(effective(&groups, &team, &rules)))
}
#[derive(Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Rules {
    review: Vec<String>,
    sessions: u8,
    blocked: bool,
    unlock: String,
    until: u64,
    deny: Vec<String>,
}
fn effective(groups: &Groups, team: &str, rules: &Rules) -> Vec<String> {
    let mut deny = inherited(groups, team);
    deny.extend(
        rules
            .deny
            .iter()
            .filter(|g| rules.until <= crate::site::now() || **g != rules.unlock)
            .cloned(),
    );
    deny.sort();
    deny.dedup();
    deny
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Change {
    List,
    Set {
        owner: String,
        token: String,
        patch: Patch,
    },
    Personal {
        owner: String,
        token: String,
        deny: Vec<String>,
    },
    Policy {
        token: String,
        path: String,
        deny: Vec<String>,
    },
    Create {
        path: String,
        token: String,
    },
    Remove {
        path: String,
        token: String,
    },
    Assign {
        owner: String,
        path: String,
        token: String,
    },
}
fn matrix(role: &str, denied: &[String]) -> BTreeMap<&'static str, bool> {
    let site = crate::site();
    let edit = role == "editor" || site.policy(role, "edit");
    GATES
        .iter()
        .map(|&g| {
            let grant = match g {
                "media" => true,
                "files" => crate::files::visible(role)
                    .as_object()
                    .is_some_and(|s| !s.is_empty()),
                "upload" => role == "editor" || site.policy(role, "upload"),
                _ => edit,
            };
            (g, grant && !denied.iter().any(|d| d == g))
        })
        .collect()
}
#[derive(Serialize, Deserialize)]
#[serde(tag = "field", rename_all = "snake_case", deny_unknown_fields)]
pub enum Patch {
    Cover { substitute: String, until: u64 },
    Review { roles: Vec<String> },
    Limit { sessions: u8 },
    Block { blocked: bool },
    Temporary { gate: String, until: u64 },
}
pub(crate) async fn limit(conn: &mut sqlx::AnyConnection, name: &str) -> sqlx::Result<u8> {
    let data = query_scalar::<_, String>("SELECT data FROM staff_access WHERE owner=$1")
        .bind(name)
        .fetch_optional(conn)
        .await?;
    Ok(data
        .map(|d| parse::<Rules>(&d))
        .transpose()?
        .unwrap_or_default()
        .sessions)
}
async fn rules_for(name: &str) -> sqlx::Result<Rules> {
    let data = query_scalar::<_, String>("SELECT data FROM staff_access WHERE owner=$1")
        .bind(name)
        .fetch_optional(&db().0)
        .await?;
    Ok(data
        .map(|d| parse::<Rules>(&d))
        .transpose()?
        .unwrap_or_default())
}
pub(crate) async fn review(name: &str) -> sqlx::Result<Vec<String>> {
    Ok(rules_for(name).await?.review)
}
pub(crate) async fn eligible(
    conn: &mut sqlx::AnyConnection,
    name: &str,
    id: u32,
) -> sqlx::Result<bool> {
    if name == "root" {
        return Ok(true);
    }
    let Some((role,team,data))=sqlx::query_as::<_,(String,String,String)>("SELECT a.role,COALESCE(s.team,''),COALESCE(s.data,'{}') FROM accounts a LEFT JOIN staff_access s ON s.owner=a.name WHERE a.name=$1").bind(name).fetch_optional(&mut *conn).await? else{return Ok(false)};
    let rules = parse::<Rules>(&data)?;
    if rules.blocked || !crate::site().can_draft(&role, id) {
        return Ok(false);
    }
    if role == "admin" {
        return Ok(true);
    }
    let mut groups = Groups::new();
    if !team.is_empty() {
        for (path, data) in
            sqlx::query_as::<_, (String, String)>("SELECT path,data FROM staff_groups")
                .fetch_all(&mut *conn)
                .await?
        {
            groups.insert(path, parse(&data)?);
        }
    }
    Ok(matrix(&role, &effective(&groups, &team, &rules))["editorial"])
}
pub(crate) async fn substitute(
    conn: &mut sqlx::AnyConnection,
    name: &str,
    id: u32,
) -> sqlx::Result<Option<String>> {
    if !name.is_empty()
        && let Some(other) = query_scalar::<_, String>(
            "SELECT substitute FROM staff_cover WHERE owner=$1 AND until_at>$2",
        )
        .bind(name)
        .bind(crate::site::now() as i64)
        .fetch_optional(&mut *conn)
        .await?
        && eligible(conn, &other, id).await?
    {
        return Ok(Some(other));
    }
    Ok(None)
}
type Groups = BTreeMap<String, Group>;
fn valid_path(path: &str, groups: &Groups) -> bool {
    path.len() <= 256
        && path.split('/').count() <= 8
        && path.split('/').all(|s| {
            !s.is_empty() && s.trim() == s && s.len() <= 64 && !s.chars().any(char::is_control)
        })
        && path
            .rsplit_once('/')
            .is_none_or(|(parent, _)| groups.contains_key(parent))
}
fn parse<T: serde::de::DeserializeOwned>(data: &str) -> sqlx::Result<T> {
    serde_json::from_str(data).map_err(|e| sqlx::Error::Decode(Box::new(e)))
}
pub(super) async fn run(actor: &str, cmd: &Change) -> sqlx::Result<Response> {
    let mut tx = db().0.begin().await?;
    let mut groups = Groups::new();
    for (path, data) in
        sqlx::query_as::<_, (String, String)>("SELECT path,data FROM staff_groups ORDER BY path")
            .fetch_all(&mut *tx)
            .await?
    {
        groups.insert(path, parse(&data)?);
    }
    let mut members = BTreeMap::new();
    for (owner,role,team,data) in sqlx::query_as::<_,(String,String,String,String)>("SELECT a.name,a.role,COALESCE(s.team,''),COALESCE(s.data,'{}') FROM accounts a LEFT JOIN staff_access s ON s.owner=a.name WHERE a.role<>'admin'").fetch_all(&mut *tx).await?{
 members.insert(owner,(role,team,parse::<Rules>(&data)?));
 }
    let mut cover = BTreeMap::new();
    for (owner, substitute, until) in sqlx::query_as::<_, (String, String, i64)>(
        "SELECT owner,substitute,until_at FROM staff_cover",
    )
    .fetch_all(&mut *tx)
    .await?
    {
        cover.insert(owner, (substitute, until));
    }
    let token = crate::store::digest(&serde_json::to_string(&(&groups, &members, &cover)).unwrap());
    let expected = match cmd {
        Change::List => {
            let rights = members
                .iter()
                .map(|(owner, (role, team, rules))| {
                    let denied = if rules.blocked {
                        GATES.iter().map(|g| g.to_string()).collect()
                    } else {
                        effective(&groups, team, rules)
                    };
                    (
                        owner,
                        json!({"inherited":inherited(&groups,team),"allowed":matrix(role,&denied)}),
                    )
                })
                .collect::<BTreeMap<_, _>>();
            return Ok(reply(
                json!({"token":token,"groups":groups,"members":members,"gates":GATES,"rights":rights,"cover":cover}),
            ));
        }
        Change::Set { token, .. }
        | Change::Personal { token, .. }
        | Change::Policy { token, .. }
        | Change::Create { token, .. }
        | Change::Remove { token, .. }
        | Change::Assign { token, .. } => token,
    };
    if expected != &token {
        return Ok(Code::CONFLICT.into_response());
    }
    let (event, target) = match cmd {
        Change::List => unreachable!(),
        Change::Set { owner, patch, .. } => {
            if let Patch::Cover { substitute, until } = patch {
                let now = crate::site::now();
                if !(substitute.is_empty() && *until == 0
                    || substitute != owner
                        && *until > now
                        && *until <= now + 86400 * 90
                        && members.get(substitute).is_some_and(|(role, team, r)| {
                            !r.blocked && matrix(role, &effective(&groups, team, r))["editorial"]
                        }))
                {
                    return Ok(Code::UNPROCESSABLE_ENTITY.into_response());
                }
            }
            let Some((role, team, rules)) = members.get_mut(owner) else {
                return Ok(Code::NOT_FOUND.into_response());
            };
            let event = match patch {
                Patch::Cover { substitute, until } => {
                    query("DELETE FROM staff_cover WHERE owner=$1")
                        .bind(owner)
                        .execute(&mut *tx)
                        .await?;
                    if *until != 0 {
                        query(
                            "INSERT INTO staff_cover(owner,substitute,until_at) VALUES($1,$2,$3)",
                        )
                        .bind(owner)
                        .bind(substitute)
                        .bind(*until as i64)
                        .execute(&mut *tx)
                        .await?;
                    }
                    "staff.cover"
                }
                Patch::Review { roles } => {
                    if roles.len() > 3
                        || roles.iter().any(|r| {
                            !matches!(r.as_str(), "admin" | "editor")
                                && !(crate::site().policy(r, "publish")
                                    && crate::site().policy(r, "edit"))
                        })
                    {
                        return Ok(Code::UNPROCESSABLE_ENTITY.into_response());
                    }
                    rules.review.clone_from(roles);
                    "staff.review"
                }
                Patch::Limit { sessions } => {
                    if *sessions > 16 {
                        return Ok(Code::UNPROCESSABLE_ENTITY.into_response());
                    }
                    rules.sessions = *sessions;
                    if *sessions > 0 {
                        crate::sessions::trim(&mut tx, owner, *sessions).await?
                    }
                    "staff.limit"
                }
                Patch::Block { blocked } => {
                    rules.blocked = *blocked;
                    if *blocked {
                        crate::sessions::clear(&mut tx, crate::sessions::MANAGER, owner).await?;
                        rules.until = 0;
                        rules.unlock.clear();
                        "staff.block"
                    } else {
                        "staff.unblock"
                    }
                }
                Patch::Temporary { gate, until } => {
                    let now = crate::site::now();
                    if !(*until == 0 && gate.is_empty()
                        || *until > now
                            && *until <= now + 86400 * 30
                            && rules.deny.contains(gate)
                            && matrix(role, &inherited(&groups, team)).get(gate.as_str())
                                == Some(&true))
                    {
                        return Ok(Code::UNPROCESSABLE_ENTITY.into_response());
                    }
                    rules.unlock.clone_from(gate);
                    rules.until = *until;
                    "staff.temporary"
                }
            };
            query("INSERT INTO staff_access(owner,team,data) VALUES($1,$2,$3) ON CONFLICT(owner) DO UPDATE SET data=excluded.data").bind(owner).bind(&*team).bind(serde_json::to_string(rules).unwrap()).execute(&mut *tx).await?;
            (event, owner)
        }
        Change::Personal { owner, deny, .. } => {
            let Some((_, team, rules)) = members.get_mut(owner) else {
                return Ok(Code::NOT_FOUND.into_response());
            };
            if !valid(deny) {
                return Ok(Code::UNPROCESSABLE_ENTITY.into_response());
            }
            rules.unlock.clear();
            rules.until = 0;
            rules.deny.clone_from(deny);
            query("INSERT INTO staff_access(owner,team,data) VALUES($1,$2,$3) ON CONFLICT(owner) DO UPDATE SET data=excluded.data").bind(owner).bind(&*team).bind(serde_json::to_string(rules).unwrap()).execute(&mut *tx).await?;
            ("staff.personal", owner)
        }
        Change::Policy { path, deny, .. } => {
            if !groups.contains_key(path) || !valid(deny) {
                return Ok(Code::UNPROCESSABLE_ENTITY.into_response());
            }
            query("UPDATE staff_groups SET data=$1 WHERE path=$2")
                .bind(json!({"deny":deny}).to_string())
                .bind(path)
                .execute(&mut *tx)
                .await?;
            ("staff.policy", path)
        }
        Change::Create { path, .. } => {
            if groups.len() >= 128 || !valid_path(path, &groups) || groups.contains_key(path) {
                return Ok(Code::UNPROCESSABLE_ENTITY.into_response());
            }
            query("INSERT INTO staff_groups(path,data) VALUES($1,'{}')")
                .bind(path)
                .execute(&mut *tx)
                .await?;
            ("staff.create", path)
        }
        Change::Remove { path, .. } => {
            if !groups.contains_key(path)
                || groups.keys().any(|p| p.starts_with(&format!("{path}/")))
                || members.values().any(|(_, t, _)| t == path)
            {
                return Ok(Code::CONFLICT.into_response());
            }
            query("DELETE FROM staff_groups WHERE path=$1")
                .bind(path)
                .execute(&mut *tx)
                .await?;
            ("staff.remove", path)
        }
        Change::Assign { owner, path, .. } => {
            if !members.contains_key(owner) || !path.is_empty() && !groups.contains_key(path) {
                return Ok(Code::UNPROCESSABLE_ENTITY.into_response());
            }
            query("INSERT INTO staff_access(owner,team,data) VALUES($1,$2,'{}') ON CONFLICT(owner) DO UPDATE SET team=excluded.team").bind(owner).bind(path).execute(&mut *tx).await?;
            ("staff.assign", owner)
        }
    };
    let change = match cmd {
        Change::Set { patch, .. } => json!(patch),
        Change::Personal { deny, .. } | Change::Policy { deny, .. } => json!({"deny":deny}),
        Change::Assign { path, .. } => json!({"team":path}),
        _ => Value::Null,
    };
    let detail = json!({"target":target,"change":change}).to_string();
    audit::record(&mut tx, actor, event, &detail, 0).await?;
    tx.commit().await?;
    if event == "staff.block" {
        crate::site::team::forget(target)
    }
    Ok(reply(json!(true)))
}
