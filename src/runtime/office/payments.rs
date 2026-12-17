//! Hosted checkout only. A redirect never settles an order; a signed provider event does.
use super::*;
mod disputes;
pub(super) mod refunds;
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
        .merge(disputes::routes())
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
    // Serialize the durable checkout claim with cancellation, never with provider I/O.
    let mut tx = o.pool.begin().await.map_err(unavailable)?;
    let raw=sqlx::query_scalar::<_,String>("UPDATE terra_orders SET status=status WHERE id=$1 AND status='accepted' AND EXISTS (SELECT 1 FROM terra_member_orders WHERE order_id=$1 AND member=$2) RETURNING quote").bind(&id).bind(user).fetch_optional(&mut *tx).await.map_err(unavailable)?.ok_or(StatusCode::NOT_FOUND)?;
    let quote: commerce::Quote =
        serde_json::from_str(&raw).map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    if !(1..=99_999_999).contains(&quote.total_minor) {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let amount = quote.total_minor;
    let currency = quote.currency.to_ascii_lowercase();
    let key = format!("terra:{}:{}", stripe.site, id);
    sqlx::query("INSERT INTO terra_checkouts(order_id,created,amount,currency,session,url,paid) VALUES($1,$2,$3,$4,NULL,'',0) ON CONFLICT(order_id) DO NOTHING").bind(&id).bind(now()).bind(amount).bind(&currency).execute(&mut *tx).await.map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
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
    sync(&o, &id, &actor.name).await
}

pub(super) fn schedule(o: &Office) -> Result<()> {
    let Some(value) = env::var_os("TERRA_RECONCILE_SECONDS") else {
        return Ok(());
    };
    let seconds = value
        .to_str()
        .context("Expected interval")?
        .parse::<u64>()?;
    ensure!(
        o.stripe.is_some() && (300..=86400).contains(&seconds),
        "Enable Stripe and choose a reconciliation interval of 300..86400 seconds"
    );
    let o = o.clone();
    tokio::spawn(async move {
        loop {
            if let Err(e) = batch(&o).await {
                eprintln!("Checkout reconciliation failed: {e}")
            }
            tokio::time::sleep(std::time::Duration::from_secs(seconds)).await;
        }
    });
    Ok(())
}
async fn batch(o: &Office) -> Result<(), StatusCode> {
    let ids=sqlx::query_scalar::<_,String>("SELECT c.order_id FROM terra_checkouts c LEFT JOIN terra_charge_state s ON c.order_id=s.order_id WHERE c.session IS NOT NULL AND (c.paid=1 OR c.created>=$1) ORDER BY COALESCE(s.attempted,0),c.created,c.order_id LIMIT 20").bind(now()-7*86400).fetch_all(&o.pool).await.map_err(unavailable)?;
    for id in ids {
        if let Err(code) = sync(o, &id, "system:reconcile").await {
            eprintln!("Checkout not reconciled: {code}");
        }
    }
    Ok(())
}
async fn sync(o: &Office, id: &str, actor: &str) -> Reply {
    let stripe = o.stripe.as_ref().ok_or(StatusCode::NOT_FOUND)?;
    let sid = sqlx::query_scalar::<_, String>(
        "SELECT session FROM terra_checkouts WHERE order_id=$1 AND session IS NOT NULL",
    )
    .bind(id)
    .fetch_optional(&o.pool)
    .await
    .map_err(unavailable)?
    .filter(|s| session_id(s))
    .ok_or(StatusCode::NOT_FOUND)?;
    // Reserve a generation before network I/O; stale responses cannot overwrite newer observations.
    let generation=sqlx::query_scalar::<_,i64>("INSERT INTO terra_charge_state(order_id,refunded,disputed,observed,attempted,revision) VALUES($1,0,0,0,$2,1) ON CONFLICT(order_id) DO UPDATE SET attempted=excluded.attempted,revision=terra_charge_state.revision+1 RETURNING revision").bind(id).bind(now()).fetch_one(&o.pool).await.map_err(unavailable)?;
    let response = stripe
        .http
        .get(format!("{}/{sid}", stripe.endpoint()))
        .query(&[("expand[]", "payment_intent.latest_charge")])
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
    let intent = &session["payment_intent"];
    let charge = &intent["latest_charge"];
    let charge_id = charge["id"]
        .as_str()
        .filter(|v| {
            v.starts_with("ch_")
                && v.len() <= 255
                && v.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
        })
        .ok_or(StatusCode::CONFLICT)?;
    let refunded = charge["amount_refunded"]
        .as_i64()
        .ok_or(StatusCode::CONFLICT)?;
    let disputed = charge["disputed"].as_bool().ok_or(StatusCode::CONFLICT)?;
    if !intent["id"].as_str().is_some_and(|s| s.starts_with("pi_"))
        || intent["status"] != "succeeded"
        || intent["livemode"] != stripe.live
        || charge["livemode"] != stripe.live
        || charge["payment_intent"] != intent["id"]
        || charge["paid"] != true
        || charge["captured"] != true
        || charge["currency"] != session["currency"]
        || charge["amount_captured"] != session["amount_total"]
        || !(0..=session["amount_total"].as_i64().unwrap_or(-1)).contains(&refunded)
    {
        return Err(StatusCode::CONFLICT);
    }
    settle(
        o,
        stripe,
        &session,
        &format!("reconcile:{actor}:{sid}"),
        Some(Observation {
            generation,
            charge_id,
            refunded,
            disputed: i64::from(disputed),
            actor,
        }),
    )
    .await
}
struct Observation<'a> {
    generation: i64,
    charge_id: &'a str,
    refunded: i64,
    disputed: i64,
    actor: &'a str,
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
    settle(&o, stripe, session, event, None).await
}
async fn settle(
    o: &Office,
    stripe: &Stripe,
    session: &Value,
    event: &str,
    observation: Option<Observation<'_>>,
) -> Reply {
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
    if let Some(obs) = observation {
        let at = now();
        let changed=sqlx::query("UPDATE terra_charge_state SET charge_id=$1,refunded=$2,disputed=$3,observed=$4 WHERE order_id=$5 AND revision=$6 AND (charge_id IS NULL OR charge_id=$1)").bind(obs.charge_id).bind(obs.refunded).bind(obs.disputed).bind(at).bind(reference).bind(obs.generation).execute(&mut *tx).await.map_err(unavailable)?;
        if changed.rows_affected() != 1 {
            return Err(StatusCode::CONFLICT);
        }
        sqlx::query("INSERT INTO terra_charge_audit(order_id,revision,refunded,disputed,actor,observed) SELECT $1,$2,$3,$4,$5,$6 WHERE NOT EXISTS (SELECT 1 FROM terra_charge_audit WHERE order_id=$1 AND revision=(SELECT MAX(revision) FROM terra_charge_audit WHERE order_id=$1) AND refunded=$3 AND disputed=$4)").bind(reference).bind(obs.generation).bind(obs.refunded).bind(obs.disputed).bind(obs.actor).bind(at).execute(&mut *tx).await.map_err(unavailable)?;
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
