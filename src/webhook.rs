//! One operator-pinned destination. Never accept callback URLs from content.
use data_encoding::{BASE64, HEXLOWER};
use reqwest::{Client, Url};
use ring::hmac;
use std::{sync::OnceLock, time::Duration};

struct Hook {
    url: Url,
    key: hmac::Key,
    pin: String,
    client: Client,
}
static HOOK: OnceLock<Hook> = OnceLock::new();
pub const TARGET: &str = "@webhook";

pub fn configure() {
    if std::env::var_os("TERRA_WEBHOOK_URL").is_none()
        && std::env::var_os("TERRA_WEBHOOK_KEY").is_none()
    {
        return;
    }
    let url = Url::parse(&std::env::var("TERRA_WEBHOOK_URL").expect("Missing webhook URL"))
        .expect("Invalid webhook URL");
    assert!(
        url.username().is_empty()
            && url.password().is_none()
            && url.fragment().is_none()
            && (url.scheme() == "https"
                || url.scheme() == "http" && url.host_str() == Some("127.0.0.1")),
        "Expected HTTPS webhook URL without credentials"
    );
    let raw = std::env::var("TERRA_WEBHOOK_KEY").expect("Missing webhook key");
    let secret = BASE64.decode(raw.as_bytes()).expect("Invalid webhook key");
    assert_eq!(secret.len(), 32, "Expected 32-byte webhook key");
    let client = Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(8))
        .build()
        .expect("Webhook client");
    let pin = crate::store::digest(&format!("{url}\0{raw}"));
    let key = hmac::Key::new(hmac::HMAC_SHA256, &secret);
    assert!(
        HOOK.set(Hook {
            url,
            pin,
            key,
            client
        })
        .is_ok()
    )
}
pub fn subscriber() -> Option<(String, String)> {
    HOOK.get().map(|h| (TARGET.into(), h.pin.clone()))
}

pub async fn send(pin: &str, body: &str) -> bool {
    let Some(h) = HOOK.get().filter(|h| h.pin == pin) else {
        return false;
    };
    let now = crate::site::now().to_string();
    let mac = hmac::sign(&h.key, format!("{now}.{body}").as_bytes());
    h.client
        .post(h.url.clone())
        .header("content-type", "application/json")
        .header("X-Terra-Time", now)
        .header("X-Terra-Signature", HEXLOWER.encode(mac.as_ref()))
        .body(body.to_owned())
        .send()
        .await
        .is_ok_and(|r| r.status().is_success())
}
