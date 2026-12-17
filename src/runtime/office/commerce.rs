//! The release owns product descriptions and prices. Stock and accepted quotes survive deployments.
use super::*;
use crate::core::{Inventory, hash};
use serde::Serialize;

pub(super) async fn migrate(
    db: &mut sqlx::AnyConnection,
    inventory: Option<&Inventory>,
) -> Result<()> {
    for &sql in super::schema::SHOP {
        sqlx::query(sql).execute(&mut *db).await?;
    }
    if let Some(items) = inventory {
        for product in &items.items {
            sqlx::query("INSERT INTO terra_stock(sku,quantity,revision) VALUES($1,$2,1) ON CONFLICT(sku) DO NOTHING").bind(&product.sku).bind(product.initial_stock).execute(&mut *db).await?;
        }
    }
    Ok(())
}

pub(super) fn routes() -> Router<Office> {
    Router::new()
        .route("/api/catalog", get(public))
        .route("/api/orders", post(create))
        .route("/office/stock", get(stock))
        .route("/office/stock/{sku}", post(adjust))
        .route("/office/orders", get(orders))
        .route("/office/orders/{id}", post(decide).get(history))
}
fn data(value: serde_json::Value) -> Response {
    (
        [
            ("cache-control", "no-store"),
            ("x-content-type-options", "nosniff"),
        ],
        Json(value),
    )
        .into_response()
}
async fn public(State(o): State<Office>) -> Reply {
    catalog(&o, false).await
}
async fn stock(State(o): State<Office>, h: HeaderMap) -> Reply {
    if !o.auth.actor(&h, now())?.read() {
        return Err(StatusCode::FORBIDDEN);
    }
    let mut response = catalog(&o, true).await?;
    if o.auth.actor(&h, now())?.owner() {
        response
            .headers_mut()
            .insert("x-terra-can-change", "yes".parse().unwrap());
    }
    Ok(response)
}
fn revision(inv: &Inventory) -> String {
    hash(&serde_json::to_vec(inv).expect("product specification"))
}
async fn catalog(o: &Office, private: bool) -> Reply {
    let inv = o.inventory.as_deref().ok_or(StatusCode::NOT_FOUND)?;
    let rows =
        sqlx::query_as::<_, (String, i64, i64)>("SELECT sku,quantity,revision FROM terra_stock")
            .fetch_all(&o.pool)
            .await
            .map_err(unavailable)?;
    let rows: BTreeMap<_, _> = rows.into_iter().map(|(sku, n, r)| (sku, (n, r))).collect();
    let mut items = Vec::new();
    for p in &inv.items {
        let &(n, r) = rows.get(&p.sku).ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
        let mut item =
            json!({"sku":p.sku,"title":p.title,"price_minor":p.price_minor,"available":n>0});
        if private {
            item["quantity"] = json!(n);
            item["version"] = json!(r)
        }
        items.push(item)
    }
    Ok(data(
        json!({"currency":inv.currency,"version":revision(inv),"items":items}),
    ))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Adjustment {
    version: i64,
    quantity: i64,
}
async fn adjust(
    State(o): State<Office>,
    h: HeaderMap,
    Path(sku): Path<String>,
    Json(a): Json<Adjustment>,
) -> Reply {
    let actor = o.auth.actor(&h, now())?;
    if !actor.owner() {
        return Err(StatusCode::FORBIDDEN);
    }
    if !(0..=1_000_000_000).contains(&a.quantity) {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    if !o
        .inventory
        .as_ref()
        .is_some_and(|inv| inv.items.iter().any(|p| p.sku == sku))
    {
        return Err(StatusCode::NOT_FOUND);
    }
    let mut tx = o.pool.begin().await.map_err(unavailable)?;
    let updated = sqlx::query(
        "UPDATE terra_stock SET quantity=$1,revision=revision+1 WHERE sku=$2 AND revision=$3",
    )
    .bind(a.quantity)
    .bind(&sku)
    .bind(a.version)
    .execute(&mut *tx)
    .await
    .map_err(unavailable)?;
    if updated.rows_affected() != 1 {
        return Err(StatusCode::CONFLICT);
    }
    record(&mut tx, &sku, &actor.name, "manual").await?;
    tx.commit().await.map_err(unavailable)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
async fn record(
    db: &mut sqlx::AnyConnection,
    sku: &str,
    actor: &str,
    source: &str,
) -> Result<(), StatusCode> {
    sqlx::query("INSERT INTO terra_stock_events(sku,revision,quantity,actor,source,changed) SELECT sku,revision,quantity,$1,$2,$3 FROM terra_stock WHERE sku=$4")
 .bind(actor).bind(source).bind(now()).bind(sku).execute(db).await.map_err(unavailable)?;
    Ok(())
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Cart {
    request_key: String,
    version: String,
    contact: String,
    items: BTreeMap<String, i64>,
}
#[derive(Deserialize, Serialize)]
pub(super) struct Quote {
    pub(super) currency: String,
    pub(super) total_minor: i64,
    items: BTreeMap<String, Line>,
}
#[derive(Deserialize, Serialize)]
struct Line {
    quantity: i64,
    price_minor: i64,
    title: String,
}
async fn create(State(o): State<Office>, headers: HeaderMap, Json(cart): Json<Cart>) -> Reply {
    let member = super::members::current(&o, &headers).await?;
    let inv = o.inventory.as_deref().ok_or(StatusCode::NOT_FOUND)?;
    if cart.request_key.len() != 32
        || data_encoding::HEXLOWER
            .decode(cart.request_key.as_bytes())
            .is_err()
        || cart.contact.trim().is_empty()
        || cart.contact.len() > 250
        || cart.contact.chars().any(char::is_control)
        || !(1..=32).contains(&cart.items.len())
    {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let fingerprint = if let Some(id) = &member {
        hash(&serde_json::to_vec(&(id, &cart)).unwrap())
    } else {
        hash(&serde_json::to_vec(&cart).unwrap())
    };
    let mut quote = Quote {
        currency: inv.currency.clone(),
        items: BTreeMap::new(),
        total_minor: 0,
    };
    if cart.version != revision(inv) {
        return Err(StatusCode::CONFLICT);
    }
    for (sku, n) in cart.items {
        let p = inv
            .items
            .iter()
            .find(|p| p.sku == sku)
            .ok_or(StatusCode::UNPROCESSABLE_ENTITY)?;
        if !(1..=1000).contains(&n) {
            return Err(StatusCode::UNPROCESSABLE_ENTITY);
        }
        quote.total_minor += n * p.price_minor;
        quote.items.insert(
            sku,
            Line {
                quantity: n,
                title: p.title.clone(),
                price_minor: p.price_minor,
            },
        );
    }
    let id = data_encoding::HEXLOWER.encode(&rand::random::<[u8; 16]>());
    let mut tx = o.pool.begin().await.map_err(unavailable)?;
    let inserted=sqlx::query("INSERT INTO terra_orders(id,request_key,fingerprint,created,contact,quote,status,actor,changed) VALUES($1,$2,$3,$4,$5,$6,'pending','',0) ON CONFLICT(request_key) DO NOTHING")
 .bind(&id).bind(&cart.request_key).bind(&fingerprint).bind(now()).bind(cart.contact).bind(serde_json::to_string(&quote).unwrap()).execute(&mut *tx).await.map_err(unavailable)?;
    let (code, id) = if inserted.rows_affected() == 1 {
        if let Some(user) = member {
            sqlx::query("INSERT INTO terra_member_orders(order_id,member) VALUES($1,$2)")
                .bind(&id)
                .bind(user)
                .execute(&mut *tx)
                .await
                .map_err(unavailable)?;
        }
        (StatusCode::CREATED, id)
    } else {
        let original = sqlx::query_scalar::<_, String>(
            "SELECT id FROM terra_orders WHERE request_key=$1 AND fingerprint=$2",
        )
        .bind(cart.request_key)
        .bind(fingerprint)
        .fetch_optional(&mut *tx)
        .await
        .map_err(unavailable)?
        .ok_or(StatusCode::CONFLICT)?;
        (StatusCode::OK, original)
    };
    tx.commit().await.map_err(unavailable)?;
    Ok((code, data(json!({"id":id,"quote":quote}))).into_response())
}
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct OrderFilter {
    before: String,
    status: String,
    order: String,
}
fn order_id(id: &str) -> bool {
    id.len() == 32 && data_encoding::HEXLOWER.decode(id.as_bytes()).is_ok()
}
async fn orders(
    State(o): State<Office>,
    h: HeaderMap,
    axum::extract::Query(filter): axum::extract::Query<OrderFilter>,
) -> Reply {
    if !o.auth.actor(&h, now())?.read() {
        return Err(StatusCode::FORBIDDEN);
    }
    let can_cancel = o.auth.actor(&h, now())?.owner();
    let owner = o.stripe.is_some() && can_cancel;
    if !matches!(
        filter.status.as_str(),
        "" | "pending" | "accepted" | "rejected" | "cancelled"
    ) || (!filter.order.is_empty() && !order_id(&filter.order))
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let (time, cursor) = if filter.before.is_empty() {
        (i64::MAX, "")
    } else {
        let (ts, id) = filter
            .before
            .split_once(':')
            .filter(|(_, id)| order_id(id))
            .ok_or(StatusCode::BAD_REQUEST)?;
        (ts.parse::<i64>().map_err(|_| StatusCode::BAD_REQUEST)?, id)
    };
    let mut rows=sqlx::query_as::<_,(String,i64,String,String,String,String,i64,i64,String,i64,i64,i64)>("SELECT id,terra_orders.created,contact,quote,status,terra_orders.actor,changed,COALESCE(paid,0),CASE WHEN c.order_id IS NULL THEN 'none' WHEN session IS NULL THEN '' ELSE COALESCE(r.state,'ready') END,COALESCE(s.refunded,0),COALESCE(s.disputed,0),COALESCE(s.observed,0) FROM terra_orders LEFT JOIN terra_checkouts c ON c.order_id=id LEFT JOIN terra_charge_state s ON s.order_id=id LEFT JOIN terra_refund_requests r ON r.order_id=id WHERE (terra_orders.created,id)<($1,$2) AND ($3='' OR status=$3) AND ($4='' OR id=$4) ORDER BY terra_orders.created DESC,id DESC LIMIT 101").bind(time).bind(cursor).bind(&filter.status).bind(&filter.order).fetch_all(&o.pool).await.map_err(unavailable)?;
    let more = rows.len() > 100;
    rows.truncate(100);
    let next = rows
        .last()
        .filter(|_| more)
        .map(|row| format!("{}:{}", row.1, row.0));
    let mut items = Vec::new();
    for (
        id,
        created,
        contact,
        quote,
        status,
        actor,
        changed,
        paid,
        started,
        refunded,
        disputed,
        observed,
    ) in rows
    {
        let quote: Quote =
            serde_json::from_str(&quote).map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
        items.push(json!({"id":id,"created":created,"contact":contact,"quote":quote,"status":status,"actor":actor,"changed":changed,"paid":paid!=0,"cancellable":can_cancel && status=="accepted" && started=="none","reconcile":owner&&!started.is_empty()&&started!="none","refundable":owner&&o.refunds&&started=="ready"&&paid!=0&&refunded==0&&disputed==0,"refund_request":if started=="ready"||started=="none"{""}else{&started},"refunded_minor":refunded,"disputed":disputed!=0,"observed":observed}));
    }
    let mut response = data(json!(items));
    if let Some(cursor) = next {
        response.headers_mut().insert(
            "x-terra-before",
            cursor
                .parse()
                .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?,
        );
    }
    if o.auth.actor(&h, now())?.write() {
        response
            .headers_mut()
            .insert("x-terra-can-change", "yes".parse().unwrap());
    }
    Ok(response)
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Decision {
    status: String,
    confirm_order: Option<String>,
}
async fn history(State(o): State<Office>, h: HeaderMap, Path(id): Path<String>) -> Reply {
    let actor = o.auth.actor(&h, now())?;
    if !(actor.read() || actor.audit()) {
        return Err(StatusCode::FORBIDDEN);
    }
    let (created,status,who,changed,accepted,at)=sqlx::query_as::<_,(i64,String,String,i64,String,i64)>(
        "SELECT created,status,actor,changed,COALESCE(accepted_by,''),COALESCE(accepted_at,0) FROM terra_orders LEFT JOIN terra_order_cancellations ON order_id=id WHERE id=$1")
        .bind(id).fetch_optional(&o.pool).await.map_err(unavailable)?.ok_or(StatusCode::NOT_FOUND)?;
    let mut events = vec![json!({"status":"pending","changed":created})];
    if status == "cancelled" {
        events.push(json!({"status":"accepted","actor":accepted,"changed":at}));
    }
    if status != "pending" {
        events.push(json!({"status":status,"actor":who,"changed":changed}));
    }
    Ok(data(json!(events)))
}
async fn decide(
    State(o): State<Office>,
    h: HeaderMap,
    Path(id): Path<String>,
    Json(d): Json<Decision>,
) -> Reply {
    let actor = o.auth.actor(&h, now())?;
    if !actor.write() {
        return Err(StatusCode::FORBIDDEN);
    }
    let cancel = d.status == "cancelled";
    if cancel && !actor.owner() {
        return Err(StatusCode::FORBIDDEN);
    }
    if cancel && d.confirm_order.as_deref() != Some(&id) {
        return Err(StatusCode::CONFLICT);
    }
    if !matches!(d.status.as_str(), "accepted" | "rejected" | "cancelled") {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let mut tx = o.pool.begin().await.map_err(unavailable)?;
    let changed = now();
    if cancel {
        // Recheck the checkout claim after obtaining the order lock.
        let (prior,at)=sqlx::query_as::<_,(String,i64)>("UPDATE terra_orders SET status=status WHERE id=$1 AND status='accepted' RETURNING actor,changed").bind(&id).fetch_optional(&mut *tx).await.map_err(unavailable)?.ok_or(StatusCode::CONFLICT)?;
        if sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM terra_checkouts WHERE order_id=$1")
            .bind(&id)
            .fetch_one(&mut *tx)
            .await
            .map_err(unavailable)?
            != 0
        {
            return Err(StatusCode::CONFLICT);
        }
        sqlx::query("INSERT INTO terra_order_cancellations(order_id,accepted_by,accepted_at,cancelled_by,cancelled_at) VALUES($1,$2,$3,$4,$5)").bind(&id).bind(prior).bind(at).bind(&actor.name).bind(changed).execute(&mut *tx).await.map_err(unavailable)?;
    }
    let updated = sqlx::query(
        "UPDATE terra_orders SET status=$1,actor=$2,changed=$3 WHERE id=$4 AND status=$5",
    )
    .bind(&d.status)
    .bind(&actor.name)
    .bind(changed)
    .bind(&id)
    .bind(if cancel { "accepted" } else { "pending" })
    .execute(&mut *tx)
    .await
    .map_err(unavailable)?;
    if updated.rows_affected() != 1 {
        return Err(StatusCode::CONFLICT);
    }
    if cancel || d.status == "accepted" {
        let raw = sqlx::query_scalar::<_, String>("SELECT quote FROM terra_orders WHERE id=$1")
            .bind(&id)
            .fetch_one(&mut *tx)
            .await
            .map_err(unavailable)?;
        let quote: Quote =
            serde_json::from_str(&raw).map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
        for (sku, line) in quote.items {
            if !(1..=1000).contains(&line.quantity)
                || !o
                    .inventory
                    .as_ref()
                    .is_some_and(|inv| inv.items.iter().any(|p| p.sku == sku))
            {
                return Err(StatusCode::CONFLICT);
            }
            let updated=sqlx::query("UPDATE terra_stock SET quantity=quantity-$1,revision=revision+1 WHERE sku=$2 AND quantity>=$1 AND quantity-$1<=1000000000").bind(if cancel {-line.quantity}else{line.quantity}).bind(&sku).execute(&mut *tx).await.map_err(unavailable)?;
            if updated.rows_affected() != 1 {
                return Err(StatusCode::CONFLICT);
            }
            record(&mut tx, &sku, &actor.name, &id).await?;
        }
    }
    tx.commit().await.map_err(unavailable)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
