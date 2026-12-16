async function auditPanel() {
  list.innerHTML = `
 <form id="auditFilters">
 <div class="row"><input name="text" type="search" placeholder="@@search@@: #ID, @@name_or_path@@" aria-label="@@search@@"><input name="actor" placeholder="@@exact_actor_name@@" aria-label="@@actor@@">
 <select name="category" aria-label="@@container@@">
 <option value="">@@all_sections@@</option><option value="resource">@@resources@@</option><option value="element">@@elements@@</option><option value="access">@@permissions_and_forms@@</option><option value="manager">@@manager@@</option><option value="visitor">@@visitors@@</option><option value="package">@@extensions@@</option><option value="download">@@protected_files@@</option><option value="file">@@files@@</option><option value="media">@@media_library@@</option><option value="system">@@system@@</option></select></div>
 <div class="row"><select name="outcome" aria-label="@@result@@"><option value="">@@all_results@@</option><option value="done">@@success@@</option><option value="failed">@@error@@</option><option value="pending">@@pending@@</option></select><button type="button" id="exportAudit">@@export@@ JSON</button><label>@@from@@<input type="date" name="from"></label><label>@@to@@<input type="date" name="until"></label><button class="primary">@@find@@</button></div>
 </form><p><small>@@local_time@@. @@for_elements@@: + @@create_2@@, ~ @@edit@@, − @@delete_2@@.</small></p><div id="auditRows"></div>`;
  const form = $("#auditFilters"),
    rows = $("#auditRows");
  const labels = {
    "resource.create": "@@page_creation@@",
    "resource.update": "@@editing@@",
    "resource.publish": "@@publication@@",
    "resource.unpublish": "@@unpublishing@@",
    "resource.trash": "@@move_to_trash@@",
    "resource.restore": "@@restoration@@",
    "resource.purge": "@@page_deletion@@",
    "resource.move": "@@address_or_move@@",
    "resource.reorder": "@@page_order@@",
    "manager.disconnect": "@@end_session@@",
    "manager.reset": "@@staff_password_reset@@",
    "manager.change": "@@staff_password_change@@",
    "visitor.registration": "@@applications@@",
    "visitor.approve": "@@application_approval@@",
    "visitor.reject": "@@application_rejection@@",
    "visitor.reset": "@@visitor_password_reset@@",
    "visitor.change": "@@visitor_password_change@@",
    "manager.login": "@@sign_in@@",
    "manager.logout": "@@sign_out_2@@",
    "manager.create": "@@user_creation@@",
    "manager.revoke": "@@access_revoked@@",
    "visitor.create": "@@visitor_creation@@",
    "visitor.groups": "@@visitor_groups@@",
    "visitor.revoke": "@@visitor_deletion@@",
    "media.crop": "@@cropping@@",
    "media.upload": "@@image_upload@@",
    "media.delete": "@@image_deletion@@",
    "download.upload": "@@private_file_upload@@",
    "download.groups": "@@private_file_access@@",
    "download.delete": "@@private_file_deletion@@",
    "file.mkdir": "@@new_folder@@",
    "file.move": "@@file_move@@",
    "file.delete": "@@file_deletion@@",
    "file.upload": "@@file_upload@@",
    "package.rollback": "@@package_rollback@@",
    "package.install": "@@package_installation@@",
    "package.enable": "@@package_enabled@@",
    "package.disable": "@@package_disabled@@",
    "package.remove": "@@package_removal@@",
    "access.group": "@@resource_group@@",
    "access.audience": "@@section_restriction@@",
    "access.dashboard": "@@role_dashboard@@",
    "access.form": "@@form@@",
    "access.policy": "@@policy@@",
    "element.template": "@@template@@",
    "element.chunk": "@@chunk@@",
    "element.plugin": "@@plugin@@",
    "element.snippet": "@@snippet@@",
    "access.category": "@@category_permissions@@",
    "element.redirect": "@@redirect@@",
    "element.error_page": "@@error_page@@",
    "element.dictionary": "@@dictionary@@",
    "element.write": "@@element_file_write@@",
    "element.file": "@@file_binding@@",
    "system.schedule": "@@schedule_task@@",
    "system.cancel": "@@cancel_task@@",
    "system.retry": "@@retry_task@@",
    "system.mfa_on": "@@two_factor_authentication_enabled@@",
    "system.mfa_off": "@@two_factor_authentication_disabled@@",
    "system.mfa_backup": "@@backup_code_login@@",
    "system.verify": "@@email_confirmation@@",
    "system.recover": "@@password_recovery@@",
    "system.resolve": "@@resolve_error@@",
    "element.webform": "@@public_form@@",
    "element.crawler": "@@sitemap@@",
    "element.site": "@@context@@",
    "element.context": "@@branch_settings@@",
    "element.folder": "@@category_tree@@",
    "element.category": "@@category@@",
    "element.setting": "@@setting@@",
    "element.variable": "@@field@@ TV",
    "system.clear": "@@clear_cache@@",
  };
  let generation = 0;
  function timestamp(value, upper) {
    if (!value) return null;
    const date = new Date(value + "T00:00:00");
    if (upper) date.setDate(date.getDate() + 1);
    return Math.floor(date.getTime() / 1000);
  }
  async function load(filters, previous = null) {
    const request = ++generation;
    const result = JSON.parse(await api("audit", filters));
    if (!rows.isConnected || request !== generation) return;
    if (previous) previous.remove();
    else rows.replaceChildren();
    if (!result.events.length) rows.append("@@no_events_found@@");
    for (const entry of result.events) {
      const event = document.createElement("div");
      event.className = "auditEvent";
      const heading = document.createElement("small");
      heading.textContent = [
        new Date(entry.ts * 1000).toLocaleString("ru"),
        entry.actor,
        entry.version ? "@@version@@ " + entry.version : "",
        entry.outcome === "failed"
          ? "@@error_2@@"
          : entry.outcome === "pending"
            ? "@@unconfirmed@@"
            : "",
      ]
        .filter(Boolean)
        .join(" · ");
      const detail = document.createElement("div");
      detail.textContent =
        (labels[entry.action] || entry.action) + " · " + entry.target;
      detail.title = entry.action;
      event.append(heading, detail);
      rows.append(event);
    }
    if (result.more) {
      const more = button(rows, "@@show_more@@", () =>
        load({ ...filters, before: result.events.at(-1).id }, more),
      );
    }
  }
  function filters() {
    const data = Object.fromEntries(new FormData(form));
    data.from = timestamp(data.from, false);
    data.until = timestamp(data.until, true);
    return data;
  }
  form.onsubmit = guarded(async (e) => {
    e.preventDefault();
    await load(filters());
  });
  $("#exportAudit").onclick = guarded(async () => {
    const query = filters(),
      events = [];
    for (;;) {
      const result = JSON.parse(await api("audit", query));
      events.push(...result.events);
      if (!result.more) break;
      if (events.length >= 5000)
        throw Error("@@more_than@@ 5000 @@events@@. @@narrow_the_time_range_or_filters@@.");
      query.before = events.at(-1).id;
    }
    const a = document.createElement("a");
    a.href = URL.createObjectURL(
      new Blob([JSON.stringify(events, null, 2)], { type: "application/json" }),
    );
    a.download = "terra-audit.json";
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 30000);
  });
  await load({});
}
