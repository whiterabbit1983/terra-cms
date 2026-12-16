use super::*;

// Only expand tokens in embedded manager assets, before injecting runtime data.
fn localized(source: &str, en: bool) -> String {
    use std::{collections::HashMap, sync::LazyLock};
    type Messages = HashMap<&'static str, &'static str>;
    static RU: LazyLock<Messages> = LazyLock::new(|| {
        serde_json::from_str(include_str!("../resources/ru.json")).expect("Russian manager catalog")
    });
    static EN: LazyLock<Messages> = LazyLock::new(|| {
        serde_json::from_str(include_str!("../resources/en.json")).expect("English manager catalog")
    });
    let messages = if en { &EN } else { &RU };
    let mut output = String::with_capacity(source.len());
    let mut parts = source.split("@@");
    while let Some(literal) = parts.next() {
        output.push_str(literal);
        if let Some(key) = parts.next() {
            output.push_str(
                messages
                    .get(key)
                    .or_else(|| RU.get(key))
                    .copied()
                    .unwrap_or(key),
            );
        }
    }
    output = output.replacen(
        "</style>",
        concat!(include_str!("../resources/css/access.css"), "</style>"),
        1,
    );
    if en {
        output = output.replacen("lang=\"ru\"", "lang=\"en\"", 1);
    }
    output
}

pub(super) async fn admin(s: Session, uri: Uri) -> Response {
    let mode = uri.query().unwrap_or("").split('&').next().unwrap_or("");
    let mut en = uri
        .query()
        .is_some_and(|q| q.split('&').any(|p| p == "lang=en"));
    let mut settings = None;
    let source = if let Some(u) = user(&s).await {
        let prefs = site::team::preferences(&u.name).await;
        if !uri
            .query()
            .is_some_and(|q| q.split('&').any(|p| matches!(p, "lang=en" | "lang=ru")))
        {
            en = prefs.get("language").is_some_and(|l| l == "en");
        }
        if mode == "sections" {
            if !u.admin() {
                return StatusCode::FORBIDDEN.into_response();
            }
            include_str!("../resources/views/sections.html")
                .replace("__STYLE__", include_str!("../resources/css/sections.css"))
                .replace(
                    "__SECTION__",
                    include_str!("../resources/js/manager/section.js"),
                )
        } else if mode == "elements" {
            include_str!("../resources/views/elements.html")
                .replace("__STYLE__", include_str!("../resources/css/elements.css"))
                .replace("__CODE__", include_str!("../resources/js/manager/code.js"))
                .replace(
                    "__LINES__",
                    include_str!("../resources/js/manager/lines.js"),
                )
        } else if mode == "table" {
            include_str!("../resources/views/table.html")
                .replace("__STYLE__", include_str!("../resources/css/table.css"))
                .replace(
                    "__TABLE__",
                    include_str!("../resources/js/manager/table.js"),
                )
        } else if mode == "tree" || (uri.query().is_none() && site().pages.len() > 250) {
            include_str!("../resources/views/tree.html")
                .replace("__STYLE__", include_str!("../resources/css/tree.css"))
        } else {
            settings = Some((
                serde_json::to_string(&prefs).unwrap(),
                files::visible(&u.role).to_string(),
                u.role.clone(),
            ));
            include_str!("../resources/views/admin.html").replace("__STYLE__",include_str!("../resources/css/admin.css"))
            .replace("__STAFF__",concat!(include_str!("../resources/js/manager/staff.js"),"\n",include_str!("../resources/js/manager/seo.js")))
            .replace("__PERSONAL__",include_str!("../resources/js/manager/personal.js"))
            .replace("__FAVORITES__",include_str!("../resources/js/manager/favorites.js"))
            .replace("__TABS__",include_str!("../resources/js/manager/tabs.js"))
            .replace("__CANVAS__",include_str!("../resources/js/manager/canvas.js"))
            .replace("__AUDIT__", include_str!("../resources/js/manager/audit.js"))
            .replace("__REVISIONS__", concat!(include_str!("../resources/js/manager/lines.js"),"\n",include_str!("../resources/js/manager/revisions.js")))
            .replace("__DASHBOARD__", include_str!("../resources/js/manager/dashboard.js"))
            .replace("__DRAFTS__", include_str!("../resources/js/manager/drafts.js"))
            .replace("__TEAM__", concat!(include_str!("../resources/js/manager/team.js"),"\n",include_str!("../resources/js/manager/profiles.js"),"\n",include_str!("../resources/js/manager/contexts.js"),"\n",include_str!("../resources/js/manager/customize.js")))
            .replace("__WEBFORMS__",include_str!("../resources/js/manager/webforms.js"))
            .replace("__WORKSPACE__", concat!(include_str!("../resources/js/manager/content.js"),"\n",concat!(include_str!("../resources/js/manager/workspace.js"),"\n",include_str!("../resources/js/manager/sources.js"),"\n",include_str!("../resources/js/manager/editorial.js"),"\n",include_str!("../resources/js/manager/collections.js"),"\n",include_str!("../resources/js/manager/grid-data.js"),"\n",include_str!("../resources/js/manager/grid.js"))))
            .replace("__MORE__", concat!(include_str!("../resources/js/manager/components.js"),"\n",include_str!("../resources/js/manager/more.js")))
            .replace("__TOOLS__", concat!(include_str!("../resources/js/manager/queries.js"),"\n",include_str!("../resources/js/manager/section.js"),"\n",concat!(include_str!("../resources/js/manager/media.js"),"\n",include_str!("../resources/js/manager/tools.js"),"\n",include_str!("../resources/js/manager/blocks.js"),"\n",include_str!("../resources/js/manager/fields.js"),"\n",include_str!("../resources/js/manager/page.js"))))
            .replace("__MFA__",if mfa::enabled(){r#"<button onclick="window.open('/account/mfa?manager','_blank','noopener')">@@two_factor_authentication@@</button>"#}else{""})
            .replace("__OWNER__", if u.name == "root" { "true" } else { "false" })
            .replace(
                "__MAIL_ENABLED__",
                if recovery::configured() {
                    "true"
                } else {
                    "false"
                },
            )
            .replace(
                "__ELEMENT_WRITE__",
                if site::elements::editor::enabled() {
                    "true"
                } else {
                    "false"
                },
            )
        }
    } else {
        include_str!("../resources/views/login.html")
            .replace("__STYLE__", include_str!("../resources/css/login.css"))
            .replace(
                "__MAIL__",
                if recovery::configured() {
                    r#"<a href="/account/recovery?manager">@@forgot_password@@?</a>"#
                } else {
                    ""
                },
            )
    };
    let mut html = localized(&source, en).replace("__TOKEN__", &s.token());
    if let Some((prefs, files, role)) = settings {
        html = html
            .replace("__ROLE__", &role)
            .replace("__FILE_SOURCES__", &files.replace('<', "\\u003c"))
            .replace("__CHOICES__", &prefs.replace('<', "\\u003c"));
    }
    (
        [("cache-control", "no-store"), ("x-frame-options", "DENY")],
        Html(html),
    )
        .into_response()
}
