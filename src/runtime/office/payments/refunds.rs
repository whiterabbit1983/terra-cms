//! A single full refund per order, initiated only by an explicitly enabled owner.
//! Persist the claim before network I/O; never resubmit on an ambiguous result.
use super::*;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Approval {
    confirm_order: String,
    amount_minor: i64,
    currency: String,
}
pub(in crate::office) fn routes() -> Router<Office> {
    Router::new().route("/office/payments/{id}/refund", post(request))
}
async fn request(
    State(o): State<Office>,
    h: HeaderMap,
    Path(id): Path<String>,
    Json(approval): Json<Approval>,
) -> Reply {
    members::same_origin(&h)?;
    let actor = o.auth.actor(&h, now())?;
    if !actor.owner() {
        return Err(StatusCode::FORBIDDEN);
    }
    let stripe = o.stripe.as_ref().ok_or(StatusCode::NOT_FOUND)?;
    if approval.confirm_order != id || approval.amount_minor <= 0 {
        return Err(StatusCode::CONFLICT);
    }
    // The operator must explicitly confirm an existing paid quote, never a browser-defined price.
    let eligible=sqlx::query_scalar::<_,i64>("SELECT COUNT(*) FROM terra_checkouts c WHERE c.order_id=$1 AND c.amount=$2 AND c.currency=$3 AND c.paid=1 AND NOT EXISTS (SELECT 1 FROM terra_refund_requests r WHERE r.order_id=c.order_id)").bind(&id).bind(approval.amount_minor).bind(approval.currency.to_ascii_lowercase()).fetch_one(&o.pool).await.map_err(unavailable)?;
    if eligible != 1 {
        return Err(StatusCode::CONFLICT);
    }
    let _ = sync(&o, &id, &actor.name).await?;
    let time = now();
    let claim=sqlx::query_as::<_,(String,i64,String)>("INSERT INTO terra_refund_requests(order_id,charge_id,amount,currency,actor,requested,state,provider_id) SELECT c.order_id,s.charge_id,c.amount,c.currency,$1,$2,'unconfirmed','' FROM terra_checkouts c JOIN terra_charge_state s ON c.order_id=s.order_id WHERE c.order_id=$3 AND c.paid=1 AND c.amount=$4 AND c.currency=$5 AND s.charge_id IS NOT NULL AND s.refunded=0 AND s.disputed=0 AND s.observed>=$6 ON CONFLICT(order_id) DO NOTHING RETURNING charge_id,amount,currency")
        .bind(&actor.name).bind(time).bind(&id).bind(approval.amount_minor).bind(approval.currency.to_ascii_lowercase()).bind(time-60).fetch_optional(&o.pool).await.map_err(unavailable)?.ok_or(StatusCode::CONFLICT)?;
    let (charge, amount, currency) = claim;
    let url = stripe.endpoint();
    let origin = url
        .strip_suffix("/checkout/sessions")
        .ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    let response = stripe
        .http
        .post(format!("{origin}/refunds"))
        .bearer_auth(&stripe.secret)
        .header(
            "Idempotency-Key",
            format!("terra:refund:{}:{id}", stripe.site),
        )
        .form(&[("charge", charge.clone()), ("amount", amount.to_string())])
        .send()
        .await
        .map_err(|_| StatusCode::BAD_GATEWAY)?;
    let result = provider_json(response).await?;
    let provider = result["id"]
        .as_str()
        .filter(|v| v.starts_with("re_") && v.len() <= 255)
        .ok_or(StatusCode::BAD_GATEWAY)?;
    let status = result["status"]
        .as_str()
        .filter(|v| {
            matches!(
                *v,
                "succeeded" | "pending" | "failed" | "canceled" | "requires_action"
            )
        })
        .ok_or(StatusCode::BAD_GATEWAY)?;
    if result["charge"] != charge
        || result["amount"] != amount
        || result["currency"] != currency
        || result["object"] != "refund"
    {
        return Err(StatusCode::BAD_GATEWAY);
    }
    sqlx::query("UPDATE terra_refund_requests SET state=$1,provider_id=$2 WHERE order_id=$3 AND state='unconfirmed'").bind(status).bind(provider).bind(&id).execute(&o.pool).await.map_err(unavailable)?;
    Ok((
        StatusCode::ACCEPTED,
        [("cache-control", "no-store")],
        Json(json!({"request_status":status})),
    )
        .into_response())
}
