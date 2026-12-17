use super::*;
use reqwest::{Client, header};
pub(super) struct Api {
    pub url: String,
    pub user: V,
    pub(super) client: Client,
    cookies: BTreeMap<String, String>,
    csrf: String,
}
fn config() -> Result<std::path::PathBuf> {
    let home = env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|s| std::path::PathBuf::from(s).join(".config")))
        .context("No config home")?;
    ensure!(home.is_absolute(), "Use an absolute config directory");
    Ok(home.join("terra/remotes.json"))
}
fn profiles() -> Result<V> {
    let p = config()?;
    Ok(if p.try_exists()? {
        serde_json::from_slice(&std::fs::read(p)?)?
    } else {
        json!({"profiles":{},"active":null})
    })
}
pub(super) fn remote(n: &str, a: &V) -> Result<V> {
    let mut data = profiles()?;
    if n == "remote.list" {
        return Ok(data);
    }
    let k = string(a, "name")?;
    if n == "remote.add" {
        let u = string(a, "url")?.trim_end_matches('/');
        ensure!(
            crate::installation::origin(u, false)
                && k.len() <= 41
                && k.starts_with(|c: char| c.is_ascii_lowercase())
                && k.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-".contains(&b))
                && data["profiles"][k].is_null(),
            "Invalid profile, origin or duplicate name"
        );
        data["profiles"][k] = json!({"url":u,"production":k=="production"||a["production"]==true});
    } else {
        ensure!(data["profiles"][k].is_object(), "Unknown profile");
        data["active"] = json!(k)
    }
    let p = config()?;
    std::fs::create_dir_all(p.parent().unwrap())?;
    let tmp = p.with_extension(format!("{}.tmp", rand::random::<u64>()));
    std::fs::write(&tmp, serde_json::to_vec_pretty(&data)?)?;
    std::fs::rename(tmp, p)?;
    Ok(data)
}
impl Api {
    pub async fn login(opts: &Options, n: &str) -> Result<Self> {
        let (url, production) = if opts.remote.is_none()
            && let Ok(url) = env::var("TERRA_URL")
        {
            let prod = url.starts_with("https:");
            (url.trim_end_matches('/').to_owned(), prod)
        } else {
            let data = profiles()?;
            let profile = &data["profiles"][opts
                .remote
                .as_deref()
                .or(data["active"].as_str())
                .context("Set TERRA_URL or select a remote")?];
            (
                string(profile, "url")?.to_owned(),
                profile["production"] != false,
            )
        };
        ensure!(crate::installation::origin(&url, false), "Invalid origin");
        ensure!(
            !production || opts.confirm || OPS[n]["effect"] != "write",
            "CONFIRM_REQUIRED: production write"
        );
        let client = Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(std::time::Duration::from_secs(75))
            .build()?;
        let mut s = Self {
            url,
            user: V::Null,
            client,
            cookies: BTreeMap::new(),
            csrf: String::new(),
        };
        if n == "doctor" {
            let r = s
                .client
                .get(format!("{}/account/ready", s.url))
                .send()
                .await?;
            ensure!(r.status() == 204, "Not ready");
            s.user = json!({"ready":true,"role":r.headers().get("x-terra-role").and_then(|v|v.to_str().ok())});
            return Ok(s);
        }
        let token = env::var("TERRA_TOKEN").unwrap_or_default();
        let bound = env::var("TERRA_TOKEN_ORIGIN")
            .or_else(|_| env::var("TERRA_URL"))
            .unwrap_or_default();
        ensure!(
            !token.is_empty() && bound.trim_end_matches('/') == s.url,
            "CREDENTIAL_REQUIRED: bind token to origin"
        );
        for login in [false, true] {
            let session = s.get("v1/session", json!({})).await?;
            s.csrf = string(&session, "csrf")?.into();
            if login {
                s.user = session["user"].clone();
                ensure!(s.user.is_object(), "MFA_REQUIRED: verify enrollment")
            } else {
                s.post("v1/login",json!({"password":token,"client_command":n,"code":env::var("TERRA_MFA_CODE").unwrap_or_default()})).await?;
            }
        }
        Ok(s)
    }
    pub async fn get(&mut self, path: &str, q: V) -> Result<V> {
        self.request(path, q, false).await
    }
    pub async fn post(&mut self, path: &str, a: V) -> Result<V> {
        self.request(path, a, true).await
    }
    async fn request(&mut self, path: &str, a: V, post: bool) -> Result<V> {
        let url = format!("{}/admin/{path}", self.url);
        let mut req = if post {
            self.client
                .post(url)
                .header("x-csrf-token", &self.csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(serde_json::to_vec(&a)?)
        } else {
            self.client.get(url).query(&a)
        };
        if !self.cookies.is_empty() {
            req = req.header(
                header::COOKIE,
                self.cookies
                    .values()
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("; "),
            )
        }
        let res = req
            .send()
            .await
            .context("NETWORK_ERROR: check writer before retrying")?;
        for h in res.headers().get_all(header::SET_COOKIE) {
            if let Some(pair) = h.to_str()?.split(';').next()
                && let Some((k, _)) = pair.split_once('=')
            {
                self.cookies.insert(k.into(), pair.into());
            }
        }
        let status = res.status().as_u16();
        if !res.status().is_success() {
            let code = match status {
                401 => "UNAUTHENTICATED",
                403 => "FORBIDDEN",
                404 => "NOT_FOUND",
                409 => "VERSION_CONFLICT",
                413 => "TOO_LARGE",
                422 => "VALIDATION_FAILED",
                423 => "LOCKED",
                429 => "RATE_LIMIT",
                _ => "HTTP_ERROR",
            };
            bail!("{code}: Manager HTTP {status}")
        }
        let bytes = res.bytes().await?;
        Ok(if bytes.is_empty() {
            V::Null
        } else {
            serde_json::from_slice(&bytes)
                .unwrap_or_else(|_| json!(String::from_utf8_lossy(&bytes)))
        })
    }
}
