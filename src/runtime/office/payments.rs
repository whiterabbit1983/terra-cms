//! Hosted checkout only. A redirect never settles an order; a signed provider event does.
use super::*;
use axum::body::Bytes;
use ring::hmac;
use serde_json::Value;
pub(super) struct Stripe {
    secret: String,
    webhook: hmac::Key,
    live: bool,
    origin: String,
    site: String,
    http: reqwest::Client,
}
impl Stripe {
    pub(super) fn load(site: &str) -> Result<Self> {
        let secret = env::var("TERRA_STRIPE_KEY")?;
        let live = secret.starts_with("sk_live_");
        let signing = env::var("TERRA_STRIPE_WEBHOOK_SECRET")?;
        ensure!(
            (live || secret.starts_with("sk_test_"))
                && secret.len() >= 24
                && signing.starts_with("whsec_")
                && signing.len() >= 24,
            "Invalid provider configuration"
        );
        let origin = env::var("TERRA_CHECKOUT_ORIGIN")?;
        let parsed = reqwest::Url::parse(&origin)?;
        ensure!(
            parsed.scheme() == "https" && parsed.origin().ascii_serialization() == origin,
            "Expected canonical HTTPS origin without trailing slash"
        );
        let http = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(std::time::Duration::from_secs(12))
            .build()?;
        Ok(Self {
            secret,
            webhook: hmac::Key::new(hmac::HMAC_SHA256, signing.as_bytes()),
            live,
            site: site.into(),
            origin,
            http,
        })
    }
    fn endpoint(&self) -> String {
        #[cfg(debug_assertions)]
        if !self.live
            && self.secret == "sk_test_terra_fixture_only"
            && let Some(port) = env::var("TERRA_TEST_CHECKOUT_PORT")
                .ok()
                .and_then(|v| v.parse::<u16>().ok())
        {
            return format!("http://127.0.0.1:{port}/v1/checkout/sessions");
        }
        "https://api.stripe.com/v1/checkout/sessions".into()
    }
    fn authentic(&self, header: &str, body: &[u8]) -> bool {
        let Some(ts) = header
            .split(',')
            .find_map(|s| s.trim().strip_prefix("t="))
            .and_then(|v| v.parse::<i64>().ok())
        else {
            return false;
        };
        if ts.abs_diff(now()) > 300 {
            return false;
        }
        let mut signed = format!("{ts}.").into_bytes();
        signed.extend_from_slice(body);
        header
            .split(',')
            .filter_map(|s| s.trim().strip_prefix("v1="))
            .filter_map(|s| data_encoding::HEXLOWER.decode(s.as_bytes()).ok())
            .any(|sig| hmac::verify(&self.webhook, &signed, &sig).is_ok())
    }
}
pub(super) fn routes() -> Router<Office> {
    Router::new()
        .route("/api/member/checkout/{id}", post(checkout))
        .route("/api/payments/stripe", post(event))
        .route("/office/payments/{id}/reconcile", post(reconcile))
}
fn redirect(url: String) -> Reply {
    let parsed = reqwest::Url::parse(&url).map_err(|_| StatusCode::BAD_GATEWAY)?;
    if parsed.origin().ascii_serialization() != "https://checkout.stripe.com"
        || !parsed.username().is_empty()
        || parsed.password().is_some()
    {
        return Err(StatusCode::BAD_GATEWAY);
    }
    Ok((
        [("cache-control", "private, no-store")],
        Json(json!({"url":url})),
    )
        .into_response())
}
async fn checkout(
    State(o): State<Office>,
    h: HeaderMap,
    Path(id): Path<String>,
    Json(_): Json<Value>,
) -> Reply {
    members::same_origin(&h)?;
    let stripe = o.stripe.as_ref().ok_or(StatusCode::NOT_FOUND)?;
    let user = members::current(&o, &h)
        .await?
        .ok_or(StatusCode::UNAUTHORIZED)?;
    let raw=sqlx::query_scalar::<_,String>("SELECT o.quote FROM terra_orders o JOIN terra_member_orders m ON m.order_id=o.id WHERE o.id=$1 AND m.member=$2 AND o.status='accepted'").bind(&id).bind(user).fetch_optional(&o.pool).await.map_err(unavailable)?.ok_or(StatusCode::NOT_FOUND)?;
    let quote: commerce::Quote =
        serde_json::from_str(&raw).map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    if !(1..=99_999_999).contains(&quote.total_minor) {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let amount = quote.total_minor;
    let currency = quote.currency.to_ascii_lowercase();
    let key = format!("terra:{}:{}", stripe.site, id);
    sqlx::query("INSERT INTO terra_checkouts(order_id,created,amount,currency,session,url,paid) VALUES($1,$2,$3,$4,NULL,'',0) ON CONFLICT(order_id) DO NOTHING").bind(&id).bind(now()).bind(amount).bind(&currency).execute(&o.pool).await.map_err(unavailable)?;
    let (created, paid, url) = sqlx::query_as::<_, (i64, i64, String)>(
        "SELECT created,paid,url FROM terra_checkouts WHERE order_id=$1",
    )
    .bind(&id)
    .fetch_one(&o.pool)
    .await
    .map_err(unavailable)?;
    if paid != 0 || now() - created >= 23 * 3600 {
        return Err(StatusCode::CONFLICT);
    }
    if !url.is_empty() {
        return redirect(url);
    }
    let params = [
        ("mode", "payment".to_owned()),
        ("client_reference_id", key.clone()),
        ("success_url", format!("{}/account", stripe.origin)),
        ("cancel_url", format!("{}/account", stripe.origin)),
        ("line_items[0][price_data][currency]", currency),
        ("line_items[0][price_data][unit_amount]", amount.to_string()),
        (
            "line_items[0][price_data][product_data][name]",
            format!("Order {id}"),
        ),
        ("line_items[0][quantity]", "1".into()),
    ];
    let response = stripe
        .http
        .post(stripe.endpoint())
        .bearer_auth(&stripe.secret)
        .header("Idempotency-Key", &key)
        .form(&params)
        .send()
        .await
        .map_err(|_| StatusCode::BAD_GATEWAY)?;
    let session = provider_json(response).await?;
    let sid = session["id"]
        .as_str()
        .filter(|v| session_id(v))
        .ok_or(StatusCode::BAD_GATEWAY)?;
    let url = session["url"].as_str().ok_or(StatusCode::BAD_GATEWAY)?;
    let reply = redirect(url.into())?;
    let updated=sqlx::query("UPDATE terra_checkouts SET session=$1,url=$2 WHERE order_id=$3 AND paid=0 AND (session IS NULL OR session=$1)").bind(sid).bind(url).bind(id).execute(&o.pool).await.map_err(unavailable)?;
    if updated.rows_affected() != 1 {
        return Err(StatusCode::CONFLICT);
    }
    Ok(reply)
}
async fn provider_json(mut response: reqwest::Response) -> Result<Value, StatusCode> {
    if !response.status().is_success() {
        return Err(StatusCode::BAD_GATEWAY);
    }
    let mut raw = Vec::new();
    while let Some(bytes) = response
        .chunk()
        .await
        .map_err(|_| StatusCode::BAD_GATEWAY)?
    {
        if raw.len() + bytes.len() > 256_000 {
            return Err(StatusCode::BAD_GATEWAY);
        }
        raw.extend_from_slice(&bytes);
    }
    serde_json::from_slice(&raw).map_err(|_| StatusCode::BAD_GATEWAY)
}
fn session_id(value: &str) -> bool {
    value.starts_with("cs_")
        && value.len() <= 255
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
}
async fn reconcile(
    State(o): State<Office>,
    h: HeaderMap,
    Path(id): Path<String>,
    Json(_): Json<Value>,
) -> Reply {
    let actor = o.auth.actor(&h, now())?;
    if !actor.owner() {
        return Err(StatusCode::FORBIDDEN);
    }
    let stripe = o.stripe.as_ref().ok_or(StatusCode::NOT_FOUND)?;
    let sid = sqlx::query_scalar::<_, String>(
        "SELECT session FROM terra_checkouts WHERE order_id=$1 AND session IS NOT NULL",
    )
    .bind(&id)
    .fetch_optional(&o.pool)
    .await
    .map_err(unavailable)?
    .filter(|s| session_id(s))
    .ok_or(StatusCode::NOT_FOUND)?;
    let response = stripe
        .http
        .get(format!("{}/{sid}", stripe.endpoint()))
        .bearer_auth(&stripe.secret)
        .send()
        .await
        .map_err(|_| StatusCode::BAD_GATEWAY)?;
    let session = provider_json(response).await?;
    if session["id"] != sid
        || session["livemode"] != stripe.live
        || session["client_reference_id"] != format!("terra:{}:{id}", stripe.site)
        || session["payment_status"] != "paid"
        || session["status"] != "complete"
    {
        return Err(StatusCode::CONFLICT);
    }
    settle(
        &o,
        stripe,
        &session,
        &format!("reconcile:{}:{sid}", actor.name),
    )
    .await
}
async fn event(State(o): State<Office>, headers: HeaderMap, raw: Bytes) -> Reply {
    let stripe = o.stripe.as_ref().ok_or(StatusCode::NOT_FOUND)?;
    let signature = headers
        .get("stripe-signature")
        .and_then(|s| s.to_str().ok())
        .ok_or(StatusCode::UNAUTHORIZED)?;
    if !stripe.authentic(signature, &raw) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let e: Value = serde_json::from_slice(&raw).map_err(|_| StatusCode::BAD_REQUEST)?;
    let session = &e["data"]["object"];
    if e["livemode"] != stripe.live {
        return Err(StatusCode::BAD_REQUEST);
    }
    if !matches!(
        e["type"].as_str(),
        Some("checkout.session.completed" | "checkout.session.async_payment_succeeded")
    ) || session["payment_status"] != "paid"
    {
        return Ok(StatusCode::NO_CONTENT.into_response());
    }
    let event = e["id"]
        .as_str()
        .filter(|s| s.starts_with("evt_"))
        .ok_or(StatusCode::BAD_REQUEST)?;
    settle(&o, stripe, session, event).await
}
async fn settle(o: &Office, stripe: &Stripe, session: &Value, event: &str) -> Reply {
    let sid = session["id"]
        .as_str()
        .filter(|v| session_id(v))
        .ok_or(StatusCode::BAD_REQUEST)?;
    let reference = session["client_reference_id"]
        .as_str()
        .and_then(|s| s.strip_prefix(&format!("terra:{}:", stripe.site)))
        .ok_or(StatusCode::BAD_REQUEST)?;
    let mut tx = o.pool.begin().await.map_err(unavailable)?;
    let (amount, currency) = sqlx::query_as::<_, (i64, String)>(
        "SELECT amount,currency FROM terra_checkouts WHERE order_id=$1 AND session=$2",
    )
    .bind(reference)
    .bind(sid)
    .fetch_optional(&mut *tx)
    .await
    .map_err(unavailable)?
    .ok_or(StatusCode::CONFLICT)?;
    if session["amount_total"] != amount
        || session["currency"] != currency
        || session["mode"] != "payment"
    {
        return Err(StatusCode::CONFLICT);
    }
    let fresh=sqlx::query("INSERT INTO terra_payment_events(event_id,order_id,received) VALUES($1,$2,$3) ON CONFLICT(event_id) DO NOTHING").bind(event).bind(reference).bind(now()).execute(&mut *tx).await.map_err(unavailable)?;
    if fresh.rows_affected() == 1 {
        sqlx::query("UPDATE terra_checkouts SET paid=1,url='' WHERE order_id=$1 AND paid=0")
            .bind(reference)
            .execute(&mut *tx)
            .await
            .map_err(unavailable)?;
    }
    tx.commit().await.map_err(unavailable)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
