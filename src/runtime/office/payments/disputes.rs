//! Read-only provider evidence review. Never copy free text, files or customer identifiers.
use super::*;

pub(super) fn routes() -> Router<Office> {
    Router::new().route("/office/payments/{id}/disputes", get(history).post(refresh))
}
fn output(value: Value) -> Reply {
    Ok(([("cache-control", "private, no-store")], Json(value)).into_response())
}
fn cases(
    list: &Value,
    charge: &str,
    amount: i64,
    currency: &str,
    live: bool,
) -> Result<Vec<Value>, StatusCode> {
    let conflict = StatusCode::CONFLICT;
    if list["object"] != "list" || list["has_more"] != false {
        return Err(conflict);
    }
    let mut ids = std::collections::BTreeSet::new();
    let mut data = Vec::new();
    for row in list["data"].as_array().ok_or(conflict)? {
        let id = row["id"].as_str().ok_or(conflict)?;
        let reason = row["reason"].as_str().ok_or(conflict)?;
        let state = row["status"].as_str().ok_or(conflict)?;
        let sum = row["amount"].as_i64().ok_or(conflict)?;
        let details = &row["evidence_details"];
        let due = details.get("due_by").ok_or(conflict)?;
        let submitted = details["submission_count"].as_i64().ok_or(conflict)?;
        let present = details["has_evidence"].as_bool().ok_or(conflict)?;
        let late = details["past_due"].as_bool().ok_or(conflict)?;
        if data.len() >= 10
            || !ids.insert(id)
            || !id.starts_with("dp_")
            || id.len() > 255
            || !id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
            || row["object"] != "dispute"
            || row["livemode"] != live
            || row["charge"] != charge
            || !(1..=amount).contains(&sum)
            || row["currency"] != currency
            || submitted < 0
            || !(1..=80).contains(&reason.len())
            || !reason.bytes().all(|c| c.is_ascii_lowercase() || c == b'_')
            || !(due.is_null()
                || due
                    .as_i64()
                    .is_some_and(|t| (1..=253402300799).contains(&t)))
            || !matches!(
                state,
                "warning_needs_response"
                    | "warning_under_review"
                    | "warning_closed"
                    | "needs_response"
                    | "under_review"
                    | "won"
                    | "lost"
                    | "prevented"
            )
        {
            return Err(conflict);
        }
        data.push(
            json!({"id":id,"status":state,"reason":reason,"amount_minor":sum,"currency":currency,
            "due_by":due,"has_evidence":present,"past_due":late,"submission_count":submitted}),
        );
    }
    data.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    Ok(data)
}
async fn history(State(o): State<Office>, h: HeaderMap, Path(id): Path<String>) -> Reply {
    if !o.auth.actor(&h, now())?.audit() {
        return Err(StatusCode::FORBIDDEN);
    }
    let rows=sqlx::query_as::<_,(i64,String,i64,String)>("SELECT revision,actor,observed,summary FROM terra_dispute_reviews WHERE order_id=$1 ORDER BY revision DESC LIMIT 50")
        .bind(id).fetch_all(&o.pool).await.map_err(unavailable)?;
    let mut events = Vec::new();
    for (revision, actor, time, summary) in rows {
        let data: Value =
            serde_json::from_str(&summary).map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
        events.push(json!({"revision":revision,"actor":actor,"observed":time,"cases":data}));
    }
    output(json!(events))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Review {}
async fn refresh(
    State(o): State<Office>,
    h: HeaderMap,
    Path(id): Path<String>,
    Json(_): Json<Review>,
) -> Reply {
    members::same_origin(&h)?;
    let actor = o.auth.actor(&h, now())?;
    if !actor.owner() {
        return Err(StatusCode::FORBIDDEN);
    }
    let stripe = o.stripe.as_ref().ok_or(StatusCode::NOT_FOUND)?;
    // Concurrent reviewers start with the same revision. Only the first can append.
    let (charge,amount,currency,revision)=sqlx::query_as::<_,(String,i64,String,i64)>(
        "SELECT s.charge_id,c.amount,c.currency,COALESCE((SELECT MAX(revision) FROM terra_dispute_reviews WHERE order_id=c.order_id),0) FROM terra_checkouts c JOIN terra_charge_state s ON s.order_id=c.order_id WHERE c.order_id=$1 AND c.paid=1 AND s.charge_id IS NOT NULL")
        .bind(&id).fetch_optional(&o.pool).await.map_err(unavailable)?.ok_or(StatusCode::NOT_FOUND)?;
    let url = stripe.endpoint();
    let origin = url
        .strip_suffix("/checkout/sessions")
        .ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    let response = stripe
        .http
        .get(format!("{origin}/disputes"))
        .query(&[("charge", charge.as_str()), ("limit", "10")])
        .bearer_auth(&stripe.secret)
        .send()
        .await
        .map_err(|_| StatusCode::BAD_GATEWAY)?;
    let data = cases(
        &provider_json(response).await?,
        &charge,
        amount,
        &currency,
        stripe.live,
    )?;
    let summary = json!(data).to_string();
    let time = now();
    let next = revision.checked_add(1).ok_or(StatusCode::CONFLICT)?;
    let written=sqlx::query("INSERT INTO terra_dispute_reviews(order_id,revision,actor,observed,summary) VALUES($1,$2,$3,$4,$5) ON CONFLICT(order_id,revision) DO NOTHING")
        .bind(id).bind(next).bind(&actor.name).bind(time).bind(summary).execute(&o.pool).await.map_err(unavailable)?;
    if written.rows_affected() != 1 {
        return Err(StatusCode::CONFLICT);
    }
    output(json!({"revision":next,"observed":time,"cases":data}))
}
