// Revisions are loaded into the editor; applying one never publishes by itself.
function compareStored(page, left, right, a, b) {
  list.replaceChildren();
  button(list, "← @@all_versions@@", () => pageVersions(page));
  row("@@comparison@@ №" + a + " → №" + b + " · @@read_only_2@@");
  const keys = new Set([...Object.keys(left), ...Object.keys(right)]);
  let count = 0;
  for (const key of keys) {
    if (JSON.stringify(left[key]) === JSON.stringify(right[key])) continue;
    count++;
    row(key);
    if (key === "content") {
      const lines = document.createElement("section");
      list.append(lines);
      showChanges(lines, left.content, right.content);
    }
    for (const [n, version] of [
      [a, left],
      [b, right],
    ]) {
      const pre = document.createElement("pre"),
        value = version[key];
      pre.textContent =
        "№" +
        n +
        " · " +
        (value === undefined
          ? "(@@missing_2@@)"
          : typeof value === "string"
            ? value
            : JSON.stringify(value, null, 2));
      list.append(pre);
    }
  }
  if (!count) row("@@no_differences@@");
}
async function pageVersions(page, before, first = null) {
  if (!panel.open) workspacePanel("@@page_versions@@ · #" + page.id);
  list.replaceChildren();
  const revisions = await action("page_history", { id: page.id, before });
  if (!revisions.length) row("@@no_earlier_versions_3@@.");
  if (first !== null)
    button(list, "@@deselect@@ №" + first, () => pageVersions(page, before));
  if (before)
    button(list, "@@latest_versions@@", () =>
      pageVersions(page, undefined, first),
    );
  for (const entry of revisions) {
    const r = row(
      "№ " + entry.version + " · " + entry.author + " · " + entry.created,
    );
    if (
      page.published &&
      !page.deleted &&
      (page.resource?.type || "document") === "document"
    )
      button(r, "@@prepare_rollback@@", async () => {
        const state = JSON.parse(
          await api("editorial", { action: "read", page: page.id }),
        );
        if (state.draft) throw Error("@@document_already_has_a_working_copy@@");
        if (
          !confirm(
            "@@copy_title_and_text_of_version@@ №" +
              entry.version +
              " @@into_shared_draft@@? @@document_editors_will_be_able_to_access_th@@. @@approval_required_to_publish@@.",
          )
        )
          return;
        await api("editorial", {
          action: "rollback",
          page: page.id,
          base: state.live.base,
          revision: entry.version,
        });
        await editorial(page.id);
      });
    if (first === null)
      button(r, "@@select@@ №" + entry.version, () =>
        pageVersions(page, before, entry.version),
      );
    else if (first !== entry.version)
      button(r, "@@compare_with@@ №" + entry.version, async () => {
        const [a, b] = await Promise.all(
          [first, entry.version].map((version) =>
            action("page_revision", { id: page.id, version }),
          ),
        );
        if (r.isConnected) compareStored(page, a, b, first, entry.version);
      });
    button(r, "@@compare@@", async () => {
      const old = await action("page_revision", {
        id: page.id,
        version: entry.version,
      });
      compareRevision(page, old, entry.version);
    });
  }
  if (revisions.length === 25)
    button(list, "@@earlier_2@@ →", () =>
      pageVersions(page, revisions.at(-1).version, first),
    );
}

function compareRevision(page, old, version, back = null) {
  list.replaceChildren();
  button(
    list,
    back ? "← @@autosaves@@" : "← @@all_versions@@",
    back || (() => pageVersions(page)),
  );
  row(
    (back ? "@@autosave_based_on_version@@ №" : "@@version_2@@ №") +
      version +
      " @@and_open_page@@. @@check_fields_to_restore@@. @@access@@, @@address@@, @@parent_and_publication_are_preserved@@.",
  );
  const labels = {
    title: "@@title@@",
    content: "@@content@@",
    fields: "@@additional_fields@@",
    template: "@@template@@",
    resource: "@@type_and_source@@",
    menu: "@@in_menu@@",
    lang: "@@language@@",
  };
  const changes = [];
  for (const [key, label] of Object.entries(labels)) {
    if (!Object.hasOwn(old, key)) continue;
    if (JSON.stringify(old[key]) === JSON.stringify(page[key])) continue;
    const r = row(label),
      check = document.createElement("input");
    check.type = "checkbox";
    check.checked = true;
    check.setAttribute("aria-label", label);
    r.prepend(check);
    changes.push({ key, check });
    for (const [title, value] of [
      ["@@before@@", old[key]],
      ["@@now@@", page[key]],
    ]) {
      const text = document.createElement("pre");
      text.textContent =
        title +
        ": " +
        (typeof value === "string" ? value : JSON.stringify(value, null, 2));
      list.append(text);
    }
  }
  if (!changes.length) {
    row("@@no_differences_in_restorable_fields@@.");
    return;
  }
  button(list, "@@restore_selection_to_editor@@", () => {
    if (!changes.some((c) => c.check.checked)) throw Error("@@choose_fields@@");
    const patch = Object.fromEntries(
      changes.filter((c) => c.check.checked).map((c) => [c.key, old[c.key]]),
    );
    if (patch.template && !Object.hasOwn(site.templates, patch.template))
      throw Error(
        "@@previous_template_no_longer_exists@@. @@uncheck_the_field@@ «@@template@@».",
      );
    Object.assign(page, patch);
    openPage(page.id);
    statusText(
      "@@loaded_fields_from_version@@ №" + version + ". @@review_and_save_the_page@@.",
    );
  }).id = "applyRevision";
  list.children[1].after($("#applyRevision"));
  panel.scrollTop = 0;
}
