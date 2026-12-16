function workspacePanel(title) {
  list.replaceChildren();
  $("#panel h2").textContent = title;
  panel.showModal();
}
let presenceTimer;
function watchEditors(parent, page) {
  clearTimeout(presenceTimer);
  const label = document.createElement("span");
  label.id = "otherEditors";
  parent.append(label);
  async function poll() {
    if (!label.isConnected || key !== page || tab !== "pages") return;
    if (!document.hidden) {
      try {
        const { editors, lease } = JSON.parse(
          await api("team", { action: "present", page }),
        );
        label.textContent = [
          editors.length ? "@@also_open_by@@: " + editors.join(", ") : "",
          lease ? "@@lock@@: " + lease.owner : "",
        ]
          .filter(Boolean)
          .join(" · ");
      } catch {
        label.textContent = "";
      }
    }
    if (label.isConnected) presenceTimer = setTimeout(poll, 25000);
  }
  presenceTimer = setTimeout(poll, 350);
}
async function leasePanel(page, action = "status") {
  const { lease, editors } = JSON.parse(await api("team", { page, action }));
  workspacePanel("@@lock@@ · #" + page);
  if (editors.length) row("@@also_open_by@@: " + editors.join(", "));
  row(
    lease
      ? "@@editing_2@@: " + lease.owner + " · @@remaining@@ " + lease.seconds + " @@s@@"
      : "@@document_unlocked@@",
  );
  if (!lease || lease.mine)
    button(list, lease ? "@@extend@@" : "@@lock_for@@ 5 @@minutes@@", () =>
      leasePanel(page, "lock"),
    );
  if (lease && (lease.mine || role === "admin"))
    button(list, "@@release@@", () => leasePanel(page, "unlock"));
  button(list, "@@refresh@@", () => leasePanel(page));
}
async function noticePanel() {
  const items = JSON.parse(await api("notices", { action: "list" }));
  list.replaceChildren();
  const top = row("@@unread@@: " + items.filter((n) => !n.seen).length);
  button(top, "@@refresh@@", noticePanel);
  if (role === "admin")
    button(top, "@@send@@", async () => {
      const recipient = prompt("@@staff_name@@");
      if (!recipient) return;
      const message = prompt("@@message_up_to@@ 2000 @@bytes@@");
      if (!message) return;
      await api("notices", { action: "send", recipient, message });
      await noticePanel();
    });
  for (const n of items) {
    const item = row(
      (n.seen ? "" : "● ") +
        n.actor +
        " · " +
        new Date(n.ts * 1000).toLocaleString() +
        " · " +
        n.message,
    );
    if (n.page) button(item, "#" + n.page, () => editorial(n.page));
    if (!n.seen)
      button(item, "@@read@@", async () => {
        await api("notices", { action: "read", id: n.id });
        await noticePanel();
      });
  }
}
async function editorialCalendar(date = new Date()) {
  const y = date.getFullYear(),
    m = date.getMonth();
  const first = new Date(y, m, 1),
    next = new Date(y, m + 1, 1);
  const target = document.createElement("div");
  list.replaceChildren(target);
  const entries = JSON.parse(
    await api("editorial", {
      action: "calendar",
      page: 0,
      from: first.getTime() / 1000,
      until: next.getTime() / 1000,
    }),
  );
  if (!target.isConnected) return;
  const top = row(
    first.toLocaleDateString("ru", { month: "long", year: "numeric" }),
  );
  if (y > 1970 || m > 0)
    button(top, "←", () => editorialCalendar(new Date(y, m - 1, 1)));
  button(top, "@@today@@", () => editorialCalendar());
  button(top, "→", () => editorialCalendar(next));
  row(
    "@@saved_dates_in_local_time@@. @@visibility_also_depends_on_permissions_and@@.",
  );
  const pages = new Map(site.pages.map((p) => [p.id, p]));
  let day = "";
  for (const [ts, id, kind] of entries) {
    const p = pages.get(id);
    if (!p || p.restricted) continue;
    const date = new Date(ts * 1000),
      label = date.toLocaleDateString("ru", {
        day: "numeric",
        month: "long",
        weekday: "long",
      });
    if (day !== label) {
      day = label;
      row(day);
    }
    const entry = row(
      date.toLocaleTimeString() +
        " · " +
        { start: "@@start@@", end: "@@end_2@@", revision: "@@working_copy@@" }[
          kind
        ] +
        " · #" +
        id +
        " " +
        p.title,
    );
    button(entry, "@@open@@", () => openPage(id));
  }
  if (!day) row("@@no_publications_scheduled_this_month@@");
}
async function editorial(id) {
  const call = async (action, options = {}) =>
    JSON.parse(await api("editorial", { action, page: id, ...options }));
  const {
    draft,
    live,
    stale,
    publisher,
    actor,
    allowed,
    date,
    mandatory,
    eligible,
    changed_route,cover,
  } = await call("read");
  const token = draft?.token || "";
  workspacePanel("@@working_copy@@ · #" + id);
  if (mandatory) row("@@your_role_requires_approval@@.");
  row(
    "@@shared_editorial_draft@@. @@saving_does_not_change_the_site@@. @@title@@, @@text_2@@, @@fields_and@@ SEO @@are_published_together@@.",
  );
  if (draft)
    row(
      "@@author@@: " +
        draft.author +
        " · " +
        new Date(draft.ts * 1000).toLocaleString(),
    );
  if (stale)
    row(
      "@@document_changed@@. @@copy_any_needed_text_before_deleting_the_o@@.",
    );
  const title = document.createElement("input"),
    content = document.createElement("textarea");
  title.value = (draft || live).title;
  content.value = (draft || live).content;
  title.setAttribute("aria-label", "@@working_title@@");
  content.setAttribute("aria-label", "@@working_text@@");
  content.rows = 14;
  list.append(title, content);
  const fields = document.createElement("textarea"),
    seo = document.createElement("textarea");
  for (const [input, name, label] of [
    [fields, "fields", "@@fields_and_2@@ TV"],
    [seo, "seo", "SEO"],
  ]) {
    row(label + " · JSON");
    input.setAttribute("aria-label", label);
    input.rows = 5;
    input.value = JSON.stringify(draft?.[name] ?? live[name], null, 2);
    input.defaultValue = input.value;
    list.append(input);
  }
  const modified = () =>
    title.value !== draft.title ||
    content.value !== draft.content ||
    fields.value !== fields.defaultValue ||
    seo.value !== seo.defaultValue;
  const controls = row("");
  if (draft) {
    row(
      "@@status@@: " +
        { draft: "@@draft_2@@", review: "@@in_review@@", approved: "@@approved@@" }[
          draft.state
        ] +
        (draft.reviewer ? " · " + draft.reviewer : ""),
    );
    if (changed_route)
      row(
        "@@workflow_changed@@. @@return_the_document_for_revision_and_resub@@.",
      );
    if (draft.route.length)
      row(
        "@@workflow@@: " +
          draft.route.join(" → ") +
          " · @@approved_by@@: " +
          (draft.approvers.join(", ") || "@@nobody_yet@@"),
      );
    if (draft.origin)
      row(
        "@@revert_to_text_from_version@@ №" +
          draft.origin +
          " · @@approve_and_schedule@@",
      );
    if(cover)row("@@covering_for@@: "+cover);
    const team = row("@@assignee@@: " + (draft.assignee || "@@unassigned@@"));
    const annotate = async (action, options) => {
      if (modified()) throw Error("@@save_text_first@@");
      await call(action, { token, ...options });
      await editorial(id);
    };
    if (publisher && allowed.includes("assign"))
      button(team, "@@assign@@", async () => {
        const assignee = prompt(
          "@@staff_name_or_leave_blank_to_unassign@@",
          draft.assignee,
        );
        if (assignee !== null) await annotate("assign", { assignee });
      });
    for (const n of draft.notes)
      row(
        n.author +
          " · " +
          new Date(n.ts * 1000).toLocaleString() +
          " — " +
          n.text,
      );
    if (allowed.includes("note"))
      button(team, "@@comment@@", async () => {
        const message = prompt("@@internal_comment@@ (@@to_2@@ 2000 @@bytes@@)");
        if (message) await annotate("note", { message });
      });
    const transition = (label, action) =>
      allowed.includes(action) &&
      button(controls, label, async () => {
        if (modified()) throw Error("@@save_text_first@@");
        if (
          action === "publish" &&
          (dirty || !confirm("@@publish_approved_version@@?"))
        )
          throw Error("@@publication_cancelled@@. @@save_editor_changes@@.");
        await call(action, { token });
        if (action !== "publish") return editorial(id);
        const saved = JSON.parse(await api("site"));
        if (dirty)
          throw Error(
            "@@version_published@@. @@save_local_edits_separately_before_refresh@@.",
          );
        site = saved;
        acknowledge();
        permissions();
        if (
          !site.pages.some((p) => p.id === key && !p.deleted && !p.restricted)
        )
          key = 1;
        panel.close();
        draw();
        statusText(
          "@@working_copy_published@@ · @@site_version@@ " + site.version,
        );
      });
    if (date) {
      row(
        (date[1] ? "@@publication_blocked@@ · " : "@@scheduled@@ · ") +
          new Date(date[0] * 1000).toLocaleString(),
      );
      if (actor === "root")
        button(controls, "@@unschedule@@", () => annotate("cancel", {}));
    } else if (!stale) {
      if (
        actor === "root" &&
        draft.state === "approved" &&
        allowed.includes("publish")
      ) {
        const when = document.createElement("input");
        when.type = "datetime-local";
        when.setAttribute("aria-label", "@@publication_date@@");
        list.append(when);
        button(list, "@@schedule_publication@@", async () => {
          const due = new Date(when.value).getTime() / 1000;
          if (!due || due <= Date.now() / 1000)
            throw Error("@@enter_a_future_date@@");
          if (
            confirm(
              "@@replace_text@@ " + new Date(due * 1000).toLocaleString() + "?",
            )
          )
            await annotate("schedule", { due });
        });
      }
      if (draft.state === "draft") transition("@@submit_for_review@@", "submit");
      else transition("@@request_revisions@@", "return");
      if (publisher && draft.state === "review" && eligible)
        transition("@@approve@@", "approve");
      if (publisher && draft.state === "approved")
        transition("@@publish@@", "publish");
    }
  }
  fields.readOnly =
    seo.readOnly =
    title.readOnly =
    content.readOnly =
      !allowed.includes("save") ||
      stale ||
      !!(draft && draft.state !== "draft");
  if (!title.readOnly)
    button(controls, "@@save_draft@@", async () => {
      await call("save", {
        token,
        base: live.base,
        title: title.value,
        content: content.value,
        fields: JSON.parse(fields.value),
        seo: JSON.parse(seo.value),
      });
      await editorial(id);
    });
  if (draft && !date && allowed.includes("discard"))
    button(controls, "@@delete_draft@@", async () => {
      if (confirm("@@delete_shared_working_copy@@?")) {
        await call("discard", { token });
        panel.close();
      }
    });
}
