// The last acknowledged site and local drafts are intentionally separate.
let baseline;
function acknowledge() {
  baseline = structuredClone(site);
  dirty = false;
}
function hasOtherEdits(id) {
  // A page write never reorders existing siblings; that belongs to Save all.
  const projected = site.pages.filter((p) => p.id !== id);
  const old = baseline.pages.find((p) => p.id === id);
  if (old) {
    const index = site.pages.findIndex((p) => p.id === id);
    projected.splice(index, 0, old);
  }
  return (
    JSON.stringify({ ...site, pages: projected }) !== JSON.stringify(baseline)
  );
}

async function savePage() {
  const page = site.pages.find((p) => p.id === key);
  if (!page || page.restricted || tab !== "pages" || $("#savePage").hidden)
    return;
  const keepDrafts = hasOtherEdits(page.id);
  $("main").inert = true;
  try {
    const committed = JSON.parse(
      await api("resources", {
        action: "save",
        version: baseline.version,
        page,
        allow_rebase: !keepDrafts,
      }),
    );
    clearDraft(page.id);
    const merged = committed.version > baseline.version + 1;
    if (keepDrafts) {
      site.version = committed.version;
      baseline.version = committed.version;
      for(const [path,rule] of Object.entries(committed.redirects||{})){
        if(!Object.hasOwn(baseline.redirects||{},path)){
          (baseline.redirects??={})[path]=structuredClone(rule);
          (site.redirects??={})[path]??=rule;
        }
      }
      const i = baseline.pages.findIndex((p) => p.id === page.id);
      if (i < 0) baseline.pages.push(structuredClone(page));
      else baseline.pages[i] = structuredClone(page);
    } else {
      site = structuredClone(committed);
      baseline = committed;
    }
    dirty = keepDrafts;
    draw();
    statusText(
      "@@page_saved@@ · @@version@@ " +
        site.version +
        (keepDrafts
          ? ". @@other_edits_are_still_unsaved@@."
          : merged
            ? ". @@changes_to_other_pages_loaded@@."
            : ""),
    );
  } catch (e) {
    statusText(e.message, true);
    if (e.status === 409 && !keepDrafts) {
      try {
        await comparePage(page);
      } catch (failure) {
        statusText(failure.message, true);
      }
    }
  } finally {
    $("main").inert = false;
  }
}

// Three-way comparison: changes made on only one side are unambiguous.
// Conflicting values require explicit choices; applying them never publishes.
async function comparePage(local) {
  const before = baseline.pages.find((p) => p.id === local.id);
  if (!before) return;
  const latest = JSON.parse(await api("site"));
  const remote = latest.pages.find((p) => p.id === local.id);
  if (!remote || remote.restricted || remote.deleted) return;
  workspacePanel("@@compare_versions@@ · #" + local.id);
  row(
    "@@different_fields_merge_automatically@@. @@choose_a_value_for_every_conflict@@. @@site_will_not_change_until_you_save@@.",
  );
  const merged = structuredClone(remote);
  const fields = {
    title: "@@title@@",
    slug: "@@address_2@@",
    template: "@@template@@",
    content: "@@content@@",
    published: "@@published_2@@",
    parent: "@@parent@@",
    menu: "@@in_menu@@",
    lang: "@@language@@",
    domain: "@@domain@@",
    format: "@@page_format@@",
    start: "@@display_start@@",
    end: "@@display_end@@",
    resource: "@@type_and_source@@",
    mirror_local: "@@mirror_layout@@",
    seo: "@@search_appearance@@",
    redirect_status: "@@redirect_status@@",
    audience: "@@visitor_access@@",
    fields: "@@additional_fields@@",
  };
  const equal = (a, b) => JSON.stringify(a) === JSON.stringify(b);
  const choices = [];
  for (const [k, name] of Object.entries(fields)) {
    if (equal(local[k], before[k]) || equal(local[k], remote[k])) continue;
    if (equal(remote[k], before[k])) {
      merged[k] = local[k];
      row(name + " — @@your_edit_will_apply@@");
      continue;
    }
    const select = document.createElement("select");
    select.add(new Option("@@choose_value@@", ""));
    select.add(new Option("@@mine@@", "mine"));
    select.add(new Option("@@on_server_2@@", "server"));
    row(name).append(select);
    choices.push({ k, select });
    for (const [label, value] of [
      ["@@mine@@", local[k]],
      ["@@on_server_2@@", remote[k]],
    ]) {
      const pre = document.createElement("pre");
      pre.textContent =
        label +
        ": " +
        (typeof value === "string" ? value : JSON.stringify(value, null, 2));
      list.append(pre);
    }
  }
  const apply = button(list, "@@merge_in_editor@@", () => {
    for (const { k, select } of choices) {
      if (!select.value) throw Error("@@choose_a_value_for_every_conflict@@");
      merged[k] = select.value === "mine" ? local[k] : remote[k];
    }
    baseline = latest;
    site = structuredClone(latest);
    site.pages[site.pages.findIndex((p) => p.id === local.id)] = merged;
    panel.close();
    permissions();
    draw();
    changed();
    statusText("@@versions_merged@@. @@review_result_and_save_page@@.");
  });
  apply.id = "resolve";
}

let draggedPage = null;
async function treeActions(id, node) {
  const page = site.pages.find((p) => p.id === id);
  if (!page || page.restricted) return;
  const actions = baseline.pages.some((p) => p.id === id)
    ? JSON.parse(await api("v1/tree-actions/" + id))
    : { version: site.version };
  if (!node.isConnected || actions.version !== site.version) return;
  const menu = document.createElement("dialog");
  menu.id = "treeActions";
  menu.setAttribute("aria-label", page.title);
  menu.onclose = () => menu.remove();
  const select = (selector) => {
    menu.close();
    if (!node.isConnected) return;
    node.click();
    if (selector) $(selector)?.click();
  };
  button(menu, "@@open@@", () => select());
  button(menu, "@@preview@@", () => select("#preview"));
  if (actions.create) button(menu, "@@new_child_page@@", () => select("#add"));
  if (actions.trash) button(menu, "@@move_to_trash@@", () => select("#remove"));
  button(menu, "@@close@@", () => menu.close());
  document.body.append(menu);
  menu.showModal();
}
function treeDrag(node, id) {
  node.dataset.pageId = id;
  const page = site.pages.find((p) => p.id === id);
  if (
    page.restricted ||
    !(
      role === "admin" ||
      role === "editor" ||
      (site.policies?.[role]?.grants.includes("publish") &&
        site.policies[role].grants.includes("edit"))
    )
  )
    return;
  if (id !== 1) {
    node.draggable = true;
    node.title =
      "@@drag_to_row_center_to_nest_or_to_its_edge@@";
    node.ondragstart = (e) => {
      if (dirty) {
        e.preventDefault();
        statusText("@@save_changes_before_moving@@", true);
        return;
      }
      draggedPage = id;
      e.dataTransfer.effectAllowed = "move";
      e.dataTransfer.setData("application/x-terra-page", String(id));
    };
    node.ondragend = () => {
      draggedPage = null;
      document
        .querySelectorAll("#tree [data-drop]")
        .forEach((n) => delete n.dataset.drop);
    };
  }
  node.ondragover = (e) => {
    if (!draggedPage || draggedPage === id) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = "move";
    const rect = node.getBoundingClientRect(),
      part = (e.clientY - rect.top) / rect.height;
    node.dataset.drop =
      id === 1
        ? "inside"
        : part < 0.25
          ? "before"
          : part > 0.75
            ? "after"
            : "inside";
  };
  node.ondragleave = (e) => {
    if (!node.contains(e.relatedTarget)) delete node.dataset.drop;
  };
  node.ondrop = async (e) => {
    e.preventDefault();
    const source = draggedPage,
      position = node.dataset.drop;
    draggedPage = null;
    delete node.dataset.drop;
    if (!source || source === id || !position || dirty) return;
    const title = site.pages.find((p) => p.id === source).title;
    const label = { before: "@@before_2@@", after: "@@after@@", inside: "@@inside@@" }[
      position
    ];
    if (
      !confirm(
        "@@move@@ «" +
          title +
          "» " +
          label +
          " «" +
          page.title +
          "»? @@branch_and_urls_will_change_immediately@@. @@check_inherited_access@@.",
      )
    )
      return;
    $("main").inert = true;
    try {
      site = JSON.parse(
        await api("resources", {
          action: "place",
          id: source,
          target: id,
          position,
          version: site.version,
        }),
      );
      acknowledge();
      draw();
      statusText("@@branch_moved@@ · @@version@@ " + site.version);
    } catch (error) {
      statusText(error.message || "@@no_permission_to_move@@", true);
    } finally {
      $("main").inert = false;
    }
  };
}
