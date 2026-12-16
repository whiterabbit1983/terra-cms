//! Virtual organization of public images; membership never changes URLs.
use crate::{audit, db, user};
use axum::{
    Json,
    http::StatusCode as Code,
    response::{IntoResponse, Response},
};
use laravel::prelude::Session;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{query, query_scalar};

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Folders,
    Replace {
        id: i64,
        data: String,
        approval: Option<String>,
    },
    Restore {
        id: i64,
        revision: i64,
        approval: Option<String>,
    },
    History {
        id: i64,
    },
    Duplicates,
    Metadata {
        ids: Vec<i64>,
        caption: Option<String>,
        credit: Option<String>,
        alt: Option<String>,
    },
    Tags {
        ids: Vec<i64>,
        tags: Vec<String>,
    },
    Move {
        ids: Vec<i64>,
        folder: String,
    },
    Create {
        path: String,
    },
    Remove {
        path: String,
    },
}
fn valid_tags(tags: &[String]) -> bool {
    tags.len() <= 16
        && tags.iter().all(|t| {
            !t.is_empty()
                && t.len() <= 80
                && t.trim() == t
                && !t.contains(',')
                && !t.chars().any(char::is_control)
                && t.split(':').all(|s| !s.trim().is_empty())
        })
        && tags
            .iter()
            .map(|t| t.to_lowercase())
            .collect::<std::collections::HashSet<_>>()
            .len()
            == tags.len()
}
fn valid_ids(ids: &[i64]) -> bool {
    (1..=50).contains(&ids.len())
        && ids
            .iter()
            .copied()
            .collect::<std::collections::HashSet<_>>()
            .len()
            == ids.len()
}
fn valid_path(path: &str) -> bool {
    path.len() <= 512
        && path.split('/').count() <= 8
        && path.split('/').all(|part| {
            !part.is_empty()
                && part.len() <= 80
                && part.trim() == part
                && !matches!(part, "." | "..")
                && !part.contains('\\')
                && !part.chars().any(char::is_control)
        })
}
fn reply(data: Value) -> Response {
    ([("cache-control", "no-store")], Json(data)).into_response()
}

pub(crate) fn retention() -> Option<i64> {
    std::env::var_os("TERRA_MEDIA_KEEP").map(|v| {
        v.to_str()
            .and_then(|v| v.parse().ok())
            .filter(|n| (1..=10000).contains(n))
            .expect("TERRA_MEDIA_KEEP must be 1..10000")
    })
}
async fn replace(
    actor: &str,
    id: i64,
    data: String,
    approval: Option<String>,
    restore: Option<i64>,
) -> sqlx::Result<Response> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let Some((name, mime, old)) = sqlx::query_as::<_, (String, String, Vec<u8>)>(
        "SELECT name,mime,bytes FROM media WHERE id=$1",
    )
    .bind(id)
    .fetch_optional(&db().0)
    .await?
    else {
        return Ok(Code::NOT_FOUND.into_response());
    };
    let Ok(raw) = STANDARD.decode(data) else {
        return Ok(Code::BAD_REQUEST.into_response());
    };
    if raw.len() > 1_000_000
        || crate::manager::image_type(&raw) != Some(mime.as_str())
        || raw == old
    {
        return Ok((
            Code::UNPROCESSABLE_ENTITY,
            "Нужен другой файл того же формата до 1 МБ",
        )
            .into_response());
    }
    let Some(upload) = crate::thumbnails::prepare(raw).await else {
        return Ok(Code::UNPROCESSABLE_ENTITY.into_response());
    };
    let widths = query_scalar::<_, i64>("SELECT width FROM media_webp WHERE id=$1")
        .bind(id)
        .fetch_all(&db().0)
        .await?;
    if widths
        .iter()
        .any(|w| !upload.webp.iter().any(|(new, _)| i64::from(*new) == *w))
    {
        return Ok((
            Code::CONFLICT,
            "Изменятся адреса WebP. Выберите изображение с теми же размерами.",
        )
            .into_response());
    }
    let focus = sqlx::query_as::<_, (i64, i64)>("SELECT x,y FROM image_crops WHERE id=$1")
        .bind(id)
        .fetch_optional(&db().0)
        .await?;
    let presets = &crate::site().crop_presets;
    let before = crate::store::checksum(&old);
    let after = crate::store::checksum(&upload.bytes);
    let revision =
        query_scalar::<_, i64>("SELECT COALESCE(MAX(revision),0) FROM media_history WHERE id=$1")
            .bind(id)
            .fetch_one(&db().0)
            .await?
            + 1;
    let token = crate::store::digest(
        &serde_json::to_string(&(
            "replace", id, revision, restore, &before, &after, focus, presets,
        ))
        .unwrap(),
    );
    let Some(approval) = approval else {
        return Ok(reply(
            json!({"approval":token,"name":name,"before":before,"after":after,"width":upload.width,"height":upload.height,"bytes":upload.bytes.len(),"focus":focus}),
        ));
    };
    if approval != token {
        return Ok(Code::CONFLICT.into_response());
    }
    if let Err(message) = crate::packages::validate("upload", name) {
        return Ok((Code::UNPROCESSABLE_ENTITY, message).into_response());
    }
    let crops = if let Some((x, y)) = focus {
        let Some(crops) =
            crate::thumbnails::variants(upload.bytes.clone(), x as u32, y as u32, presets.clone())
                .await
        else {
            return Ok(Code::UNPROCESSABLE_ENTITY.into_response());
        };
        Some(crops)
    } else {
        None
    };
    let mut tx = db().0.begin().await?;
    query("INSERT INTO media_blobs(checksum,bytes) VALUES($1,$2) ON CONFLICT(checksum) DO NOTHING")
        .bind(&before)
        .bind(&old)
        .execute(&mut *tx)
        .await?;
    if query_scalar::<_, Vec<u8>>("SELECT bytes FROM media_blobs WHERE checksum=$1")
        .bind(&before)
        .fetch_one(&mut *tx)
        .await?
        != old
    {
        return Ok(Code::CONFLICT.into_response());
    }
    query("INSERT INTO media_history(id,revision,actor,created,mime,checksum,bytes) VALUES($1,$2,$3,$4,$5,$6,$7)").bind(id).bind(revision).bind(actor).bind(crate::site::now() as i64).bind(mime).bind(before).bind(Vec::<u8>::new()).execute(&mut *tx).await?;
    if let Some(keep) = retention()
        && revision > keep
    {
        let expired = query_scalar::<_, String>(
            "DELETE FROM media_history WHERE id=$1 AND revision<=$2 RETURNING checksum",
        )
        .bind(id)
        .bind(revision - keep)
        .fetch_all(&mut *tx)
        .await?;
        if !expired.is_empty() {
            audit::record(
                &mut tx,
                actor,
                "media.expire",
                &format!("#{id}:{}", expired.len()),
                0,
            )
            .await?;
            for key in expired
                .into_iter()
                .collect::<std::collections::HashSet<_>>()
            {
                query("DELETE FROM media_blobs WHERE checksum=$1 AND NOT EXISTS(SELECT 1 FROM media_history WHERE checksum=$1)").bind(key).execute(&mut *tx).await?;
            }
        }
    }
    query("UPDATE media SET bytes=$1 WHERE id=$2")
        .bind(upload.bytes.as_slice())
        .bind(id)
        .execute(&mut *tx)
        .await?;
    for sql in [
        "DELETE FROM media_info WHERE id=$1",
        "DELETE FROM media_webp WHERE id=$1",
        "DELETE FROM thumbnails WHERE id=$1",
        "DELETE FROM crop_queue WHERE id=$1",
        "DELETE FROM named_crops WHERE id=$1",
    ] {
        query(sql).bind(id).execute(&mut *tx).await?;
    }
    crate::store::Store::derivatives(&mut tx, id, upload).await?;
    if let Some(crops) = crops {
        query("UPDATE image_crops SET square=$1,wide=$2 WHERE id=$3")
            .bind(crops.square)
            .bind(crops.wide)
            .bind(id)
            .execute(&mut *tx)
            .await?;
        for (name, bytes) in crops.custom {
            query("INSERT INTO named_crops(id,name,bytes) VALUES($1,$2,$3)")
                .bind(id)
                .bind(name)
                .bind(bytes)
                .execute(&mut *tx)
                .await?;
        }
    }
    audit::record(
        &mut tx,
        actor,
        if restore.is_some() {
            "media.restore"
        } else {
            "media.replace"
        },
        &format!("#{id}"),
        0,
    )
    .await?;
    tx.commit().await?;
    Ok(reply(json!(true)))
}
async fn execute(actor: &str, cmd: Command) -> sqlx::Result<Response> {
    let mut tx = db().0.begin().await?;
    let folders = query_scalar::<_, String>("SELECT path FROM media_folders ORDER BY path")
        .fetch_all(&mut *tx)
        .await?;
    let (event, target) = match cmd {
        Command::Restore {
            id,
            revision,
            approval,
        } => {
            use base64::Engine;
            let Some((hash, bytes)) = sqlx::query_as::<_, (String, Vec<u8>)>(
                "SELECT h.checksum,CASE WHEN length(h.bytes)>0 THEN h.bytes ELSE COALESCE(b.bytes,h.bytes) END FROM media_history h LEFT JOIN media_blobs b ON b.checksum=h.checksum WHERE h.id=$1 AND h.revision=$2",
            )
            .bind(id)
            .bind(revision)
            .fetch_optional(&mut *tx)
            .await?
            else {
                return Ok(Code::NOT_FOUND.into_response());
            };
            tx.rollback().await?;
            if crate::store::checksum(&bytes) != hash {
                return Ok(Code::CONFLICT.into_response());
            }
            return replace(
                actor,
                id,
                base64::engine::general_purpose::STANDARD.encode(bytes),
                approval,
                Some(revision),
            )
            .await;
        }
        Command::History { id } => {
            let revisions=sqlx::query_as::<_,(i64,String,i64,String,String)>("SELECT revision,actor,created,mime,checksum FROM media_history WHERE id=$1 ORDER BY revision DESC LIMIT 50").bind(id).fetch_all(&mut *tx).await?;
            return Ok(reply(json!(revisions.into_iter().map(|(revision,actor,created,mime,checksum)|json!({"revision":revision,"actor":actor,"created":created,"mime":mime,"checksum":checksum})).collect::<Vec<_>>())));
        }
        Command::Duplicates => {
            let ids=query_scalar::<_,i64>("SELECT m.id FROM media m LEFT JOIN media_info i ON i.id=m.id WHERE i.checksum IS NULL OR i.checksum='' ORDER BY m.id LIMIT 17").fetch_all(&mut *tx).await?;
            for id in ids.iter().take(16) {
                let raw = query_scalar::<_, Vec<u8>>("SELECT bytes FROM media WHERE id=$1")
                    .bind(id)
                    .fetch_one(&mut *tx)
                    .await?;
                query("INSERT INTO media_info(id,width,height,optimized,checksum) VALUES($1,0,0,0,$2) ON CONFLICT(id) DO UPDATE SET checksum=excluded.checksum").bind(id).bind(crate::store::checksum(&raw)).execute(&mut *tx).await?;
            }
            let mut groups = std::collections::BTreeMap::<String, Vec<i64>>::new();
            if ids.len() <= 16 {
                for (id, key) in sqlx::query_as::<_, (i64, String)>(
                    "SELECT id,checksum FROM media_info WHERE checksum<>'' ORDER BY id",
                )
                .fetch_all(&mut *tx)
                .await?
                {
                    groups.entry(key).or_default().push(id);
                }
            }
            tx.commit().await?;
            let duplicates = groups
                .into_values()
                .filter(|v| v.len() > 1)
                .collect::<Vec<_>>();
            return Ok(reply(json!({"more":ids.len()>16,"groups":duplicates})));
        }
        Command::Replace { id, data, approval } => {
            tx.rollback().await?;
            return replace(actor, id, data, approval, None).await;
        }
        Command::Folders => return Ok(reply(json!(folders))),
        Command::Create { path } => {
            if !valid_path(&path)
                || folders.len() >= 256
                || path
                    .rsplit_once('/')
                    .is_some_and(|(p, _)| !folders.iter().any(|f| f == p))
            {
                return Ok(Code::UNPROCESSABLE_ENTITY.into_response());
            }
            if folders.contains(&path) {
                return Ok(Code::CONFLICT.into_response());
            }
            query("INSERT INTO media_folders(path) VALUES($1)")
                .bind(&path)
                .execute(&mut *tx)
                .await?;
            ("media.folder_create", path)
        }
        Command::Metadata {
            ids,
            caption,
            credit,
            alt,
        } => {
            if !valid_ids(&ids)
                || (caption.is_none() && credit.is_none() && alt.is_none())
                || caption.as_ref().is_some_and(|s| s.len() > 2048)
                || credit.as_ref().is_some_and(|s| s.len() > 256)
                || alt.as_ref().is_some_and(|s| s.len() > 512)
            {
                return Ok(Code::UNPROCESSABLE_ENTITY.into_response());
            }
            for id in &ids {
                if query("INSERT INTO media_meta(id,caption,credit) SELECT id,COALESCE($1,''),COALESCE($2,'') FROM media WHERE id=$3 ON CONFLICT(id) DO UPDATE SET caption=COALESCE($1,media_meta.caption),credit=COALESCE($2,media_meta.credit)").bind(caption.as_deref()).bind(credit.as_deref()).bind(id).execute(&mut *tx).await?.rows_affected()!=1{return Ok(Code::CONFLICT.into_response())}
                if let Some(text) = &alt {
                    query("INSERT INTO media_descriptions(id,alt) VALUES($1,$2) ON CONFLICT(id) DO UPDATE SET alt=excluded.alt").bind(id).bind(text).execute(&mut *tx).await?;
                }
            }
            ("media.metadata", format!("{ids:?}"))
        }
        Command::Tags { ids, tags } => {
            if !valid_ids(&ids) || !valid_tags(&tags) {
                return Ok(Code::UNPROCESSABLE_ENTITY.into_response());
            }
            let value = serde_json::to_string(&tags).unwrap();
            for id in &ids {
                if query("INSERT INTO media_meta(id,tags) SELECT id,$1 FROM media WHERE id=$2 ON CONFLICT(id) DO UPDATE SET tags=excluded.tags").bind(&value).bind(id).execute(&mut *tx).await?.rows_affected()!=1{return Ok(Code::CONFLICT.into_response())}
            }
            ("media.tags", format!("{ids:?}"))
        }
        Command::Move { ids, folder } => {
            if !valid_ids(&ids) || (!folder.is_empty() && !folders.contains(&folder)) {
                return Ok(Code::UNPROCESSABLE_ENTITY.into_response());
            }
            let value = folder;
            for id in &ids {
                if query("INSERT INTO media_meta(id,folder) SELECT id,$1 FROM media WHERE id=$2 ON CONFLICT(id) DO UPDATE SET folder=excluded.folder").bind(&value).bind(id).execute(&mut *tx).await?.rows_affected()!=1{return Ok(Code::CONFLICT.into_response())}
            }
            ("media.folder", format!("{ids:?}"))
        }
        Command::Remove { path } => {
            if query_scalar::<_, i64>("SELECT COUNT(*) FROM media_meta WHERE folder=$1")
                .bind(&path)
                .fetch_one(&mut *tx)
                .await?
                > 0
            {
                return Ok(Code::CONFLICT.into_response());
            }
            if !folders.contains(&path)
                || folders.iter().any(|f| f.starts_with(&format!("{path}/")))
            {
                return Ok(Code::CONFLICT.into_response());
            }
            query("DELETE FROM media_folders WHERE path=$1")
                .bind(&path)
                .execute(&mut *tx)
                .await?;
            ("media.folder_remove", path)
        }
    };
    audit::record(&mut tx, actor, event, &target, 0).await?;
    tx.commit().await?;
    Ok(reply(json!(true)))
}
pub async fn manage(s: Session, Json(cmd): Json<Command>) -> Response {
    let _guard = crate::SAVE.lock().await;
    let Some(u) = user(&s).await else {
        return Code::UNAUTHORIZED.into_response();
    };
    if !u.allows("media") || !u.admin() && !matches!(cmd, Command::Folders) {
        return Code::FORBIDDEN.into_response();
    }
    execute(&u.name, cmd)
        .await
        .unwrap_or_else(|_| Code::INTERNAL_SERVER_ERROR.into_response())
}
