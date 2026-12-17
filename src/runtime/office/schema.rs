//! Shared, immutable Operator schema. Never execute SQL from an archive.
pub fn contract(hash: fn(&[u8]) -> String) -> Vec<String> {
    let baseline = [IDENTITY, LEDGER]
        .into_iter()
        .chain(INBOX.iter().chain(SHOP).chain(MEMBERS).copied())
        .collect::<Vec<_>>()
        .join("\n");
    std::iter::once(hash(baseline.as_bytes()))
        .chain(
            MIGRATIONS
                .iter()
                .map(|steps| hash(steps.join("\n").as_bytes())),
        )
        .collect()
}
pub const INBOX: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS terra_inbox(id TEXT PRIMARY KEY,created BIGINT NOT NULL,contact TEXT NOT NULL,message TEXT NOT NULL,closed BIGINT NOT NULL,revision BIGINT NOT NULL)",
    "CREATE TABLE IF NOT EXISTS terra_inbox_actors(id TEXT NOT NULL,revision BIGINT NOT NULL,actor TEXT NOT NULL,PRIMARY KEY(id,revision))",
    "CREATE INDEX IF NOT EXISTS terra_inbox_recent ON terra_inbox(created,id)",
    "CREATE TABLE IF NOT EXISTS terra_inbox_events(id TEXT NOT NULL,revision BIGINT NOT NULL,closed BIGINT NOT NULL,changed BIGINT NOT NULL,PRIMARY KEY(id,revision))",
];
pub const SHOP: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS terra_stock(sku TEXT PRIMARY KEY,quantity BIGINT NOT NULL CHECK(quantity>=0),revision BIGINT NOT NULL)",
    "CREATE TABLE IF NOT EXISTS terra_stock_events(sku TEXT NOT NULL,revision BIGINT NOT NULL,quantity BIGINT NOT NULL,actor TEXT NOT NULL,source TEXT NOT NULL,changed BIGINT NOT NULL,PRIMARY KEY(sku,revision))",
    "CREATE TABLE IF NOT EXISTS terra_orders(id TEXT PRIMARY KEY,request_key TEXT NOT NULL UNIQUE,fingerprint TEXT NOT NULL,created BIGINT NOT NULL,contact TEXT NOT NULL,quote TEXT NOT NULL,status TEXT NOT NULL,actor TEXT NOT NULL,changed BIGINT NOT NULL)",
    "CREATE INDEX IF NOT EXISTS terra_orders_recent ON terra_orders(created,id)",
];
pub const MEMBERS: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS terra_invites(digest TEXT PRIMARY KEY,expires BIGINT NOT NULL,issuer TEXT NOT NULL)",
    "CREATE TABLE IF NOT EXISTS terra_members(id TEXT PRIMARY KEY,display TEXT NOT NULL,secret TEXT NOT NULL UNIQUE,created BIGINT NOT NULL,disabled BIGINT NOT NULL,issuer TEXT NOT NULL)",
    "CREATE TABLE IF NOT EXISTS terra_member_sessions(digest TEXT PRIMARY KEY,member TEXT NOT NULL,expires BIGINT NOT NULL)",
    "CREATE INDEX IF NOT EXISTS terra_member_expiry ON terra_member_sessions(expires)",
    "CREATE INDEX IF NOT EXISTS terra_member_logins ON terra_member_sessions(member,expires)",
    "CREATE TABLE IF NOT EXISTS terra_member_orders(order_id TEXT PRIMARY KEY,member TEXT NOT NULL)",
    "CREATE INDEX IF NOT EXISTS terra_member_history ON terra_member_orders(member)",
];
pub const MIGRATIONS: &[&[&str]] = &[
    &[
        "CREATE TABLE terra_comments(id TEXT PRIMARY KEY,page BIGINT NOT NULL,member TEXT NOT NULL,body TEXT NOT NULL,created BIGINT NOT NULL,status TEXT NOT NULL,revision BIGINT NOT NULL)",
        "CREATE INDEX terra_comments_public ON terra_comments(page,status,created,id)",
        "CREATE INDEX terra_comments_pending ON terra_comments(status,created,id)",
        "CREATE TABLE terra_comment_events(id TEXT NOT NULL,revision BIGINT NOT NULL,actor TEXT NOT NULL,status TEXT NOT NULL,changed BIGINT NOT NULL,PRIMARY KEY(id,revision))",
    ],
    &[
        "CREATE TABLE terra_private_files(id TEXT PRIMARY KEY,member TEXT NOT NULL,created BIGINT NOT NULL,name TEXT NOT NULL,size_bytes BIGINT NOT NULL,checksum TEXT NOT NULL,payload TEXT NOT NULL)",
        "CREATE INDEX terra_private_owner ON terra_private_files(member,created,id)",
        "CREATE TABLE terra_upload_limits(member TEXT PRIMARY KEY,bytes_used BIGINT NOT NULL CHECK(bytes_used>=0),files_used BIGINT NOT NULL CHECK(files_used>=0))",
    ],
    &[
        "CREATE TABLE terra_records(model TEXT NOT NULL,id TEXT NOT NULL,revision BIGINT NOT NULL,body TEXT NOT NULL,published BIGINT NOT NULL,changed BIGINT NOT NULL,PRIMARY KEY(model,id))",
        "CREATE INDEX terra_record_feed ON terra_records(model,published,changed,id)",
        "CREATE TABLE terra_record_events(model TEXT NOT NULL,id TEXT NOT NULL,revision BIGINT NOT NULL,actor TEXT NOT NULL,changed BIGINT NOT NULL,action TEXT NOT NULL,PRIMARY KEY(model,id,revision))",
    ],
    &[
        "CREATE TABLE terra_member_mail(member TEXT PRIMARY KEY,email TEXT NOT NULL UNIQUE)",
        "CREATE TABLE terra_member_proofs(member TEXT NOT NULL,purpose TEXT NOT NULL,email TEXT NOT NULL,digest TEXT NOT NULL UNIQUE,expires BIGINT NOT NULL,PRIMARY KEY(member,purpose))",
        "CREATE INDEX terra_proof_expiry ON terra_member_proofs(expires)",
    ],
    &[
        "CREATE TABLE terra_checkouts(order_id TEXT PRIMARY KEY,created BIGINT NOT NULL,amount BIGINT NOT NULL,currency TEXT NOT NULL,session TEXT UNIQUE,url TEXT NOT NULL,paid BIGINT NOT NULL)",
        "CREATE TABLE terra_payment_events(event_id TEXT PRIMARY KEY,order_id TEXT NOT NULL,received BIGINT NOT NULL)",
    ],
    &[
        "CREATE TABLE terra_gallery(id TEXT PRIMARY KEY,member TEXT NOT NULL,created BIGINT NOT NULL,status TEXT NOT NULL,revision BIGINT NOT NULL,checksum TEXT NOT NULL,payload TEXT NOT NULL)",
        "CREATE INDEX terra_gallery_feed ON terra_gallery(status,created,id)",
        "CREATE INDEX terra_gallery_owner ON terra_gallery(member)",
        "CREATE TABLE terra_gallery_events(id TEXT NOT NULL,revision BIGINT NOT NULL,status TEXT NOT NULL,actor TEXT NOT NULL,changed BIGINT NOT NULL,PRIMARY KEY(id,revision))",
    ],
    &[
        "CREATE TABLE terra_charge_state(order_id TEXT PRIMARY KEY,charge_id TEXT UNIQUE,refunded BIGINT NOT NULL,disputed BIGINT NOT NULL,observed BIGINT NOT NULL,attempted BIGINT NOT NULL,revision BIGINT NOT NULL)",
        "CREATE TABLE terra_charge_audit(order_id TEXT NOT NULL,revision BIGINT NOT NULL,refunded BIGINT NOT NULL,disputed BIGINT NOT NULL,actor TEXT NOT NULL,observed BIGINT NOT NULL,PRIMARY KEY(order_id,revision))",
    ],
    &[
        "CREATE TABLE terra_refund_requests(order_id TEXT PRIMARY KEY,charge_id TEXT NOT NULL UNIQUE,amount BIGINT NOT NULL,currency TEXT NOT NULL,actor TEXT NOT NULL,requested BIGINT NOT NULL,state TEXT NOT NULL,provider_id TEXT NOT NULL)",
    ],
    &[
        "CREATE TABLE terra_member_admin(member TEXT NOT NULL,revision BIGINT NOT NULL,actor TEXT NOT NULL,action TEXT NOT NULL,changed BIGINT NOT NULL,PRIMARY KEY(member,revision))",
    ],
    &[
        "CREATE TABLE terra_order_cancellations(order_id TEXT PRIMARY KEY,accepted_by TEXT NOT NULL,accepted_at BIGINT NOT NULL,cancelled_by TEXT NOT NULL,cancelled_at BIGINT NOT NULL)",
    ],
    &[
        "CREATE TABLE terra_dispute_reviews(order_id TEXT NOT NULL,revision BIGINT NOT NULL,actor TEXT NOT NULL,observed BIGINT NOT NULL,summary TEXT NOT NULL,PRIMARY KEY(order_id,revision))",
    ],
];
pub const IDENTITY: &str = "CREATE TABLE IF NOT EXISTS terra_identity(singleton BIGINT PRIMARY KEY,site TEXT NOT NULL,schema_version BIGINT NOT NULL)";
pub const LEDGER: &str = "CREATE TABLE IF NOT EXISTS terra_migrations(version BIGINT PRIMARY KEY,digest TEXT NOT NULL,applied BIGINT NOT NULL)";
