use super::*;

pub(super) async fn admin(s: Session, uri: Uri) -> Response {
    let source = if let Some(u) = user(&s).await {
        if uri.query() == Some("sections") {
            if !u.admin() {
                return StatusCode::FORBIDDEN.into_response();
            }
            include_str!("../resources/views/sections.html")
                .replace("__STYLE__", include_str!("../resources/css/sections.css"))
                .replace(
                    "__SECTION__",
                    include_str!("../resources/js/manager/section.js"),
                )
        } else if uri.query() == Some("elements") {
            include_str!("../resources/views/elements.html")
                .replace("__STYLE__", include_str!("../resources/css/elements.css"))
                .replace("__CODE__", include_str!("../resources/js/manager/code.js"))
                .replace(
                    "__LINES__",
                    include_str!("../resources/js/manager/lines.js"),
                )
        } else if uri.query() == Some("tree") || (uri.query().is_none() && site().pages.len() > 250)
        {
            include_str!("../resources/views/tree.html")
                .replace("__STYLE__", include_str!("../resources/css/tree.css"))
        } else {
            include_str!("../resources/views/admin.html").replace("__STYLE__",include_str!("../resources/css/admin.css"))
            .replace("__TABS__",include_str!("../resources/js/manager/tabs.js"))
            .replace("__CANVAS__",include_str!("../resources/js/manager/canvas.js"))
            .replace("__AUDIT__", include_str!("../resources/js/manager/audit.js"))
            .replace("__REVISIONS__", concat!(include_str!("../resources/js/manager/lines.js"),"\n",include_str!("../resources/js/manager/revisions.js")))
            .replace("__DASHBOARD__", include_str!("../resources/js/manager/dashboard.js"))
            .replace("__DRAFTS__", include_str!("../resources/js/manager/drafts.js"))
            .replace("__TEAM__", concat!(include_str!("../resources/js/manager/team.js"),"\n",include_str!("../resources/js/manager/profiles.js"),"\n",include_str!("../resources/js/manager/contexts.js"),"\n",include_str!("../resources/js/manager/customize.js")))
            .replace("__WEBFORMS__",include_str!("../resources/js/manager/webforms.js"))
            .replace("__WORKSPACE__", concat!(include_str!("../resources/js/manager/content.js"),"\n",concat!(include_str!("../resources/js/manager/workspace.js"),"\n",include_str!("../resources/js/manager/sources.js"),"\n",include_str!("../resources/js/manager/editorial.js"),"\n",include_str!("../resources/js/manager/collections.js"))))
            .replace("__MORE__", include_str!("../resources/js/manager/more.js"))
            .replace("__TOOLS__", concat!(include_str!("../resources/js/manager/section.js"),"\n",concat!(include_str!("../resources/js/manager/tools.js"),"\n",include_str!("../resources/js/manager/blocks.js"),"\n",include_str!("../resources/js/manager/fields.js"),"\n",include_str!("../resources/js/manager/page.js"))))
            .replace("__MFA__",if mfa::enabled(){r#"<button onclick="window.open('/account/mfa?manager','_blank','noopener')">Двойная проверка</button>"#}else{""})
            .replace("__OWNER__", if u.name == "root" { "true" } else { "false" })
            .replace("__FILE_SOURCES__", &files::visible(&u.role).to_string())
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
            .replace("__ROLE__", &u.role)
        }
    } else {
        include_str!("../resources/views/login.html")
            .replace("__STYLE__", include_str!("../resources/css/login.css"))
            .replace(
                "__MAIL__",
                if recovery::configured() {
                    r#"<a href="/account/recovery?manager">Забыли пароль?</a>"#
                } else {
                    ""
                },
            )
    };
    (
        [("cache-control", "no-store"), ("x-frame-options", "DENY")],
        Html(source.replace("__TOKEN__", &s.token())),
    )
        .into_response()
}
