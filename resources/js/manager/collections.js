function searchSite() {
  workspacePanel(isEnglish ? "Commands and search" : "@@commands_and_search@@");
  list.innerHTML =
    '<input id="query" type="search" placeholder="ID, @@address@@, @@content_2@@, @@category_or_name@@"><p id="count"></p><div id="results"></div>';
  const entries = [];
  for (const p of site.pages) {
    if (p.deleted || p.restricted) continue;
    const label = "#" + p.id + " · " + p.title;
    entries.push({
      label,
      section: "pages",
      id: p.id,
      body: [
        label,
        p.slug,
        p.content,
        p.template,
        p.resource?.target,
        ...Object.keys(p.fields),
        ...Object.values(p.fields),
      ]
        .join(" ")
        .toLowerCase(),
    });
  }
  if (role === "admin") {
    for (const node of document.querySelectorAll("nav [data-tab]")) {
      const section = node.dataset.tab;
      if (section === "pages") continue;
      for (const [id, value] of Object.entries(site[section])) {
        const category = categoryPath(
          site.categories?.[section + ":" + id],
        ).join(" / ");
        const label = [node.textContent.trim(), category, id]
          .filter(Boolean)
          .join(" · ");
        entries.push({
          label,
          section,
          id,
          body: (label + " " + value).toLowerCase(),
        });
      }
    }
  }
  const input = $("#query"),
    results = $("#results");
  input.placeholder = isEnglish
    ? "Search content or type > for commands"
    : "@@search_site_or@@ > @@for_commands@@";
  const commands = [
    ...document.querySelectorAll("#tools [data-tool],nav [data-tab]"),
  ].filter(
    (el) =>
      !el.hidden &&
      !el.disabled &&
      !["clear", "import"].includes(el.dataset.tool),
  );
  function refresh() {
    results.replaceChildren();
    const terms = input.value.toLowerCase().trim().split(/\s+/);
    const matches = terms[0].startsWith(">")
      ? []
      : entries.filter((item) => terms.every((t) => item.body.includes(t)));
    const q = input.value.trim().replace(/^>/, "").trim().toLowerCase();
    const tools = commands.filter((el) =>
      el.textContent.toLowerCase().includes(q),
    );
    $("#count").textContent =
      (isEnglish ? "Content: " : "@@content_3@@: ") +
      matches.length +
      (matches.length > 100
        ? " · " + (isEnglish ? "first 100" : "@@first@@ 100")
        : "");
    const renderCommands = () => {
      for (const el of tools) {
        const cmd = button(results, "› " + el.textContent.trim(), () => {
          panel.close();
          if (!el.hidden && !el.disabled) el.click();
        });
        cmd.dataset.command = el.dataset.tool || el.dataset.tab;
      }
    };
    if (!matches.length || !q) renderCommands();
    for (const hit of matches.slice(0, 100)) {
      button(results, hit.label, () => {
        panel.close();
        $("#filter").value = "";
        tab = hit.section;
        key = hit.id;
        draw();
      }).className = "item";
    }
    if (matches.length && q) renderCommands();
  }
  input.oninput = refresh;
  results.onkeydown = (e) => {
    if (["ArrowUp", "ArrowDown"].includes(e.key)) {
      e.preventDefault();
      (e.key === "ArrowUp"
        ? e.target.previousElementSibling || input
        : e.target.nextElementSibling || input
      ).focus();
    }
  };
  input.onkeydown = (e) => {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      results.firstElementChild?.focus();
    }
    if (e.key === "Enter") {
      e.preventDefault();
      results.firstElementChild?.click();
    }
  };
  refresh();
  input.focus();
}

function childrenTable(parent) {
  workspacePanel("@@child_pages@@ · " + parent.title);
  const items = site.pages.filter(
    (p) => p.parent === parent.id && !p.deleted && !p.restricted,
  );
  list.innerHTML =
    '<div class="row"><input id="childSearch" type="search" placeholder="@@title_3@@, @@address_or_template@@"><select id="childState"><option value="">@@all@@</option><option value="yes">@@published_4@@</option><option value="no">@@unpublished@@</option></select><select id="childSort"><option value="">@@tree_order@@</option><option value="title">@@title_3@@</option><option value="id">ID</option></select></div><table id="childTable"><thead><tr><th>@@selection_2@@</th><th>ID</th><th>@@title_3@@</th><th>@@address_2@@</th><th>@@template@@</th><th>@@publication@@</th></tr></thead><tbody></tbody></table>';
  const footer = row(""),
    chosen = new Set();
  let start = 0;
  const prev = button(footer, "@@back@@", () => {
    start -= 25;
    show();
  });
  const next = button(footer, "@@next@@", () => {
    start += 25;
    show();
  });
  const apply = button(footer, "@@bulk_actions@@", () => {
    panel.close();
    bulkPanel([...chosen]);
  });
  apply.id = "childBatch";
  function show() {
    const q = $("#childSearch").value.trim().toLowerCase(),
      state = $("#childState").value,
      sort = $("#childSort").value;
    const filtered = items.filter(
      (p) =>
        (!state || p.published === (state === "yes")) &&
        [p.id, p.slug, p.title, p.template].join(" ").toLowerCase().includes(q),
    );
    if (sort)
      filtered.sort((a, b) =>
        sort === "id" ? a.id - b.id : a.title.localeCompare(b.title, "ru"),
      );
    prev.disabled = !start;
    next.disabled = start + 25 >= filtered.length;
    const body = $("#childTable tbody");
    body.replaceChildren();
    function count() {
      footer.querySelector("span").textContent =
        "@@found@@: " + filtered.length + " · @@selected@@: " + chosen.size;
      apply.disabled = !chosen.size || dirty || $("#batch").hidden;
      apply.title = dirty ? "@@save_changes_first@@" : "";
    }
    for (const p of filtered.slice(start, start + 25)) {
      const line = body.insertRow(),
        cb = document.createElement("input");
      cb.type = "checkbox";
      cb.checked = chosen.has(p.id);
      cb.setAttribute("aria-label", "@@select@@ " + p.title);
      cb.onchange = () => {
        if (cb.checked) chosen.add(p.id);
        else chosen.delete(p.id);
        count();
      };
      line.insertCell().append(cb);
      line.insertCell().textContent = p.id;
      button(line.insertCell(), p.title, () => {
        panel.close();
        $("#filter").value = "";
        tab = "pages";
        key = p.id;
        draw();
      });
      for (const value of [p.slug, p.template, p.published ? "@@yes@@" : "@@no@@"])
        line.insertCell().textContent = value;
    }
    count();
  }
  for (const id of ["childSearch", "childState", "childSort"])
    $("#" + id).oninput = () => {
      start = 0;
      show();
    };
  show();
}

function bulkPanel(initial = []) {
  if (dirty)
    return statusText(
      "@@there_are_unsaved_changes@@. @@save_them_before_bulk_actions@@.",
      true,
    );
  workspacePanel("@@bulk_actions@@");
  list.innerHTML = `
    <div class="row"><select id="command" aria-label="@@action@@">
      <option value="publish">@@publish@@</option><option value="unpublish">@@unpublish@@</option>
      <option value="move">@@move_branches@@</option><option value="trash">@@trash_with_descendants@@</option>
      <option value="restore">@@restore_with_descendants@@</option>
      <option value="tv">@@edit_2@@ TV</option>
    </select><select id="destination" aria-label="@@new_parent@@"></select></div>
    <div id="bulkTV" hidden><select id="tvName" aria-label="@@field@@ TV"></select><textarea id="tvRaw" placeholder="@@field_value@@"></textarea><label><input id="tvReset" type="checkbox"> @@reset_local_value@@</label></div>
    <p id="explain"></p>
    <div class="row"><input id="bulkQuery" type="search" placeholder="@@title_or@@ ID"><label><input id="allVisible" type="checkbox"> @@all_matches@@</label></div>
    <div id="candidates"></div>
    <div class="row"><span id="selection" class="spacer"></span><button class="primary" id="apply">@@apply@@</button></div>
    <p id="bulkError" role="alert"></p>`;
  const cmd = $("#command"),
    dest = $("#destination"),
    apply = $("#apply"),
    query = $("#bulkQuery"),
    all = $("#allVisible"),
    box = $("#candidates");
  const checked = new Set(initial);
  for (const [name, v] of Object.entries(site.variables))
    $("#tvName").add(new Option(name + " · " + v.kind, name));
  $("#tvReset").onchange = () => ($("#tvRaw").disabled = $("#tvReset").checked);
  for (const p of site.pages)
    if (!p.deleted) dest.add(new Option("#" + p.id + " · " + p.title, p.id));
  const options = () => [...box.querySelectorAll("input")];
  function count() {
    const visible = options();
    all.checked = !!visible.length && visible.every((el) => el.checked);
    all.indeterminate = !all.checked && visible.some((el) => el.checked);
    apply.disabled = !checked.size;
    $("#selection").textContent = "@@selected_2@@: " + checked.size;
    $("#bulkError").textContent = "";
  }
  function show() {
    box.replaceChildren();
    dest.hidden = cmd.value !== "move";
    $("#bulkTV").hidden = cmd.value !== "tv";
    $("#explain").textContent =
      {
        tv: "@@up_to_2@@ 256 @@pages_2@@. @@enter_the_stored_value@@ TV. @@an_empty_string_differs_from_a_reset@@. @@no_changes_will_be_applied_on_error@@.",
        move: "@@parents_and_descendants_move_together@@. @@nesting_is_preserved@@.",
        trash: "@@all_descendants_of_selected_pages_will_go@@.",
        restore: "@@all_descendants_will_be_restored@@, @@including_previously_deleted_pages@@.",
      }[cmd.value] ||
      "@@only_publication_flags_of_selected_pages_w@@. @@schedules_are_preserved@@.";
    const term = query.value.trim().toLowerCase();
    for (const p of site.pages) {
      const title = "#" + p.id + " · " + p.title;
      if (
        p.id === 1 ||
        p.restricted ||
        !!p.deleted !== (cmd.value === "restore") ||
        !title.toLowerCase().includes(term)
      )
        continue;
      const label = document.createElement("label"),
        cb = document.createElement("input");
      cb.type = "checkbox";
      cb.value = p.id;
      cb.checked = checked.has(p.id);
      cb.onchange = () => {
        if (cb.checked) checked.add(p.id);
        else checked.delete(p.id);
        count();
      };
      label.append(cb, " " + title);
      box.append(label);
    }
    if (!box.children.length) box.textContent = "@@no_matching_pages@@";
    count();
  }
  query.oninput = show;
  let restoring = false;
  cmd.onchange = () => {
    const nextRestore = cmd.value === "restore";
    if (restoring !== nextRestore || !initial.length) checked.clear();
    restoring = nextRestore;
    show();
  };
  all.onchange = () => {
    for (const el of options()) {
      el.checked = all.checked;
      if (el.checked) checked.add(+el.value);
      else checked.delete(+el.value);
    }
    count();
  };
  apply.onclick = async () => {
    if (
      !checked.size ||
      !confirm(
        cmd.selectedOptions[0].textContent +
          " · @@selected@@: " +
          checked.size +
          "? @@changes_take_effect_immediately@@.",
      )
    )
      return;
    panel.inert = true;
    $("main").inert = true;
    panel.oncancel = (e) => e.preventDefault();
    try {
      const data = {
        action: "batch",
        version: site.version,
        ids: [...checked],
        command: cmd.value,
        parent: Number(dest.value),
      };
      if (cmd.value === "tv") {
        delete data.command;
        delete data.parent;
        Object.assign(data, {
          action: "tv",
          name: $("#tvName").value,
          reset: $("#tvReset").checked,
        });
        if (!data.reset) data.value = $("#tvRaw").value;
      }
      site = JSON.parse(await api("resources", data));
      acknowledge();
      panel.close();
      if (
        tab === "pages" &&
        !site.pages.some((p) => p.id === key && !p.deleted)
      )
        key = 1;
      draw();
      statusText("@@bulk_action_complete@@ · @@version@@ " + site.version);
    } catch (e) {
      $("#bulkError").textContent = e.message;
    } finally {
      panel.inert = false;
      $("main").inert = false;
      panel.oncancel = null;
    }
  };
  show();
}
$("#savePage").onclick = savePage;
$("#searchSite").onclick = searchSite;
$("#batch").onclick = () => bulkPanel();
document.addEventListener("keydown", (event) => {
  if (
    !(event.ctrlKey || event.metaKey) ||
    $("main").inert ||
    document.querySelector("dialog[open]")
  )
    return;
  if (event.code === "KeyK") {
    event.preventDefault();
    searchSite();
  }
  if (event.code === "KeyS" && !$("#savePage").hidden) {
    event.preventDefault();
    savePage();
  }
});
