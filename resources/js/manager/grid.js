if (role === "admin") {
  $("#resourceGrid").hidden = false;
  $("#resourceGrid").onclick = guarded(resourceGrid);
}
function resourceGrid() {
  if (role !== "admin" || dirty) throw Error("@@save_changes_first@@");
  workspacePanel("@@resource_grid@@");
  list.innerHTML =
    '<details><summary>@@columns@@</summary><div id="gridCols" class="row"></div></details><div class="row" id="gridFilters"><input type="search" id="gridQuery" placeholder="ID, @@title_or_alias@@"></div><div style="overflow:auto"><table id="gridTable"></table></div>';
  const columns = { ...gridColumns };
  for (const name of Object.keys(site.variables))
    columns["tv:" + name] = "TV · " + name;
  const visible = new Set(["id", "title", "slug", "template", "published"]),
    selected = new Set();
  const query = $("#gridQuery"),
    table = $("#gridTable"),
    footer = row(""),
    actions = row("@@actions@@");
  let start = 0,
    rows = [];
  const prev = button(footer, "@@back@@", () => {
      start -= 25;
      show();
    }),
    next = button(footer, "@@next@@", () => {
      start += 25;
      show();
    });
  const batch = button(actions, "@@bulk_actions@@", () => {
    panel.close();
    bulkPanel([...selected]);
  });
  button(footer, "@@deselect@@", () => {
    selected.clear();
    show();
  });
  for (const [k, name] of Object.entries(columns)) {
    const label = document.createElement("label"),
      box = document.createElement("input");
    box.type = "checkbox";
    box.value = k;
    box.checked = visible.has(k);
    box.disabled = ["id", "title"].includes(k);
    box.onchange = () => {
      if (box.checked) visible.add(k);
      else visible.delete(k);
      show();
    };
    label.append(box, name);
    $("#gridCols").append(label);
  }
  function refresh() {
    matches.replaceChildren();
    start = 0;
    rows = gridOrder(
      gridRows(site.pages, query.value),
      rules.map(readRule),
      site.variables,
    );
    show();
  }
  function count() {
    invalidate();
    footer.firstChild.textContent =
      "@@found@@: " +
      rows.length +
      " · @@selected@@: " +
      selected.size +
      " · " +
      (rows.length ? start + 1 : 0) +
      "–" +
      Math.min(rows.length, start + 25);
    batch.disabled = !selected.size || selected.has(1);
  }
  function show() {
    prev.disabled = start === 0;
    next.disabled = start + 25 >= rows.length;
    table.replaceChildren();
    const head = table.createTHead().insertRow(),
      body = table.createTBody();
    for (const label of ["@@selection_2@@", ...[...visible].map((k) => columns[k])]) {
      const th = document.createElement("th");
      th.textContent = label;
      head.append(th);
    }
    for (const p of rows.slice(start, start + 25)) {
      const line = body.insertRow(),
        cb = document.createElement("input");
      cb.type = "checkbox";
      cb.checked = selected.has(p.id);
      cb.setAttribute("aria-label", "@@select@@ #" + p.id);
      cb.onchange = () => {
        if (cb.checked) selected.add(p.id);
        else selected.delete(p.id);
        count();
      };
      line.insertCell().append(cb);
      for (const k of visible) {
        const cell = line.insertCell();
        if (k === "title")
          button(cell, p.title, () => {
            panel.close();
            tab = "pages";
            key = p.id;
            $("#filter").value = "";
            draw();
          });
        else {
          const value = gridValue(p, k);
          cell.textContent =
            value.length > 256
              ? Array.from(value).slice(0, 256).join("") + "…"
              : value;
        }
      }
    }
    count();
  }
  query.oninput = refresh;
  const rules = [0, 1].map(() => {
    const el = document.createElement("div");
    el.className = "row";
    el.innerHTML =
      '<select aria-label="@@field@@"></select><select aria-label="@@comparison@@"><option value="has">@@contains@@</option><option value="eq">@@equals@@</option></select><input placeholder="@@value@@"><select aria-label="@@order@@"><option value="">@@no_sorting@@</option><option value="asc">↑</option><option value="desc">↓</option></select>';
    const field = el.firstChild;
    field.add(new Option("@@no_condition@@", ""));
    for (const [k, name] of Object.entries(columns))
      field.add(new Option(name, k));
    $("#gridFilters").before(el);
    el.oninput = refresh;
    return el.children;
  });
  function readRule([key, mode, term, sort]) {
    return {
      key: key.value,
      term: term.value,
      mode: mode.value,
      sort: sort.value,
    };
  }
  const views = row("@@personal_views@@"),
    slot = document.createElement("select");
  for (let i = 1; i <= 3; i++) slot.add(new Option("@@view@@ " + i, "grid" + i));
  views.append(slot);
  button(views, "@@save_view@@", async () => {
    const encoded = encodeURIComponent(
      JSON.stringify({
        visible: [...visible],
        rules: rules.map(readRule),
        query: query.value,
      }),
    );
    if (encoded.length > 8192) throw Error("@@conditions_too_long@@");
    await prefer(slot.value, encoded);
    views.firstChild.textContent = "@@view_saved@@";
  }).id = "saveGrid";
  button(views, "@@open_view@@", () => {
    const data = choices[slot.value];
    if (!data) throw Error("@@empty_view@@");
    const v = gridDecode(data, columns);
    visible.clear();
    for (const k of v.visible) visible.add(k);
    for (const box of $("#gridCols").querySelectorAll("input"))
      box.checked = visible.has(box.value);
    query.value = v.query;
    rules.forEach((els, i) =>
      ["key", "mode", "term", "sort"].forEach(
        (k, j) => (els[j].value = v.rules[i][k]),
      ),
    );
    selected.clear();
    refresh();
  }).id = "loadGrid";
  button(views, "@@delete_view@@", async () => {
    await prefer(slot.value, "");
    views.firstChild.textContent = "@@view_deleted@@";
  });
  const controls = document.createElement("details");
  controls.innerHTML =
    '<summary>@@check_and_apply_changes@@</summary><div id="gridPlan"></div>';
  list.append(controls);
  const review = $("#gridPlan");
  function operation(title) {
    const el = document.createElement("div");
    el.className = "row";
    el.append(title);
    controls.insertBefore(el, review);
    return el;
  }
  function pick(parent, options) {
    const select = document.createElement("select");
    for (const [v, label] of options) select.add(new Option(label, v));
    parent.append(select);
    return select;
  }
  let generation = 0;
  function invalidate() {
    generation++;
    review.replaceChildren();
  }
  controls.oninput = invalidate;
  async function preview(change) {
    invalidate();
    if (dirty || !selected.size || selected.size > 256)
      throw Error("@@select_2@@ 1–256 @@pages_in_saved_version@@");
    const seq = generation,
      base = site,
      request = { version: site.version, ids: [...selected], change };
    const valid = () =>
      seq === generation &&
      review.isConnected &&
      panel.open &&
      base === site &&
      !dirty;
    const data = JSON.parse(await api("v1/grid", request));
    if (!valid()) return;
    const pre = document.createElement("pre");
    pre.style.cssText = "max-height:40vh;overflow:auto;white-space:pre-wrap";
    pre.textContent = JSON.stringify(data.changes, null, 2);
    review.append(pre);
    const confirm = button(
      review,
      "@@apply_now@@ · " + data.changes.length,
      async () => {
        if (!valid()) throw Error("@@check_again@@");
        invalidate();
        const saved = JSON.parse(
          await api("v1/grid", { ...request, approval: data.approval }),
        );
        if (dirty || base !== site || !panel.open || !review.isConnected)
          throw Error("@@saved@@. @@refresh_workspace@@");
        site = saved;
        acknowledge();
        panel.close();
        permissions();
        draw();
        statusText("@@changes_saved@@");
      },
    );
    confirm.id = "applyGrid";
    confirm.hidden = data.background;
    const queued = button(review, "@@run_in_background@@ · " + data.changes.length, async () => {
      if (!valid()) throw Error("@@check_again@@");
      invalidate();
      const job = JSON.parse(await api("v1/queue", { ...request, approval: data.approval }));
      review.textContent = "@@job@@ " + job.id.slice(0, 8) + " @@submitted@@. @@status@@ — @@in_table@@, @@jobs_section@@. @@refresh_the_site_after_completion@@.";
    });
    (data.background ? queued : confirm).scrollIntoView({ block: "nearest" });
  }
  const tplRow = operation("@@template@@"),
    tpl = pick(
      tplRow,
      Object.keys(site.templates).map((n) => [n, n]),
    );
  button(tplRow, "@@check_template@@", () =>
    preview({ action: "template", name: tpl.value }),
  ).id = "checkTemplate";
  const moveRow = operation("@@parent@@"),
    destination = document.createElement("input");
  destination.type = "number";
  destination.min = 1;
  destination.placeholder = "ID @@of_section@@";
  moveRow.append(destination);
  button(moveRow, "@@check_move@@", () =>
    preview({ action: "move", parent: destination.valueAsNumber }),
  ).id = "checkMove";
  const suffix = document.createElement("input");
  suffix.placeholder = "@@root_suffix@@";
  suffix.value = "-copy";
  moveRow.append(suffix);
  const rewrite = gridInput(
    moveRow,
    "@@remap_links@@ Markdown @@and@@ HTML",
    "checkbox",
  );
  const unique = gridInput(moveRow, "@@pick_available_addresses@@", "checkbox");
  const children = gridInput(
    moveRow,
    "@@descendants@@: @@all_2@@ (*), @@none@@ (-) @@or@@ ID @@comma_separated@@",
  );
  children.value = "*";
  const preserve = gridInput(
    moveRow,
    "@@keep_publication_and_schedule@@",
    "checkbox",
  );
  button(moveRow, "@@check_copy@@", () =>
    preview({
      action: "copy",
      parent: destination.valueAsNumber,
      suffix: suffix.value,
      preserve: preserve.checked,
      unique: unique.checked,
      rewrite: rewrite.checked,
      descendants:
        children.value.trim() === "*"
          ? undefined
          : children.value.trim() === "-"
            ? []
            : children.value.split(",").map((s) => Number(s.trim())),
    }),
  ).id = "checkCopy";
  function gridInput(parent, label, type = "text") {
    const el = document.createElement("input"),
      wrap = document.createElement("label");
    el.type = type;
    wrap.append(label, el);
    parent.append(wrap);
    return el;
  }
  const schedule = operation("@@schedule@@ · @@local_time_2@@, @@empty@@ = @@reset_3@@"),
    from = gridInput(schedule, "@@from@@", "datetime-local"),
    until = gridInput(schedule, "@@up_to_2@@", "datetime-local");
  function stamp(el) {
    if (!el.checkValidity()) throw Error("@@check_date@@");
    return el.value ? Math.floor(new Date(el.value).getTime() / 1000) : 0;
  }
  button(schedule, "@@check_dates@@", () =>
    preview({ action: "schedule", start: stamp(from), end: stamp(until) }),
  ).id = "checkDates";
  const vis = operation("SEO @@and_visibility@@");
  const flags = Object.entries({
    menu: "@@menu@@",
    noindex: "Noindex",
    hide_list: "@@hide_from_lists@@",
    hide_search: "@@hide_from_search@@",
    omit_sitemap: "@@hide_from@@ sitemap",
  }).map(([k, label]) => {
    const el = pick(vis, [
      ["", label + " · @@keep@@"],
      ["yes", label + " · @@yes_2@@"],
      ["no", label + " · @@none@@"],
    ]);
    return [k, el];
  });
  const seoText = ["title", "description"].map((k) => [
    k,
    gridInput(vis, "@@edit_2@@ SEO " + k, "checkbox"),
    gridInput(vis, "@@value@@"),
  ]);
  button(vis, "@@check_visibility@@", () => {
    const change = { action: "visibility" };
    for (const [k, el] of flags) if (el.value) change[k] = el.value === "yes";
    for (const [k, cb, input] of seoText)
      if (cb.checked) change[k] = input.value;
    return preview(change);
  }).id = "checkVisibility";
  const tvRow = operation("@@local_fields@@ · @@to_2@@ 16"),
    patches = new Map();
  button(tvRow, "@@add@@ TV", () => {
    if (patches.size >= 16) throw Error("@@up_to_2@@ 16 @@fields_2@@");
    invalidate();
    const line = operation("TV"),
      name = pick(
        line,
        Object.keys(site.variables).map((k) => [k, k]),
      ),
      val = gridInput(line, "@@value@@"),
      reset = gridInput(line, "@@reset@@", "checkbox");
    reset.onchange = () => (val.disabled = reset.checked);
    patches.set(line, () => [name.value, reset.checked ? null : val.value]);
    button(line, "@@remove@@", () => {
      invalidate();
      patches.delete(line);
      line.remove();
    });
  }).id = "addGridTV";
  button(tvRow, "@@check_fields@@", () =>
    preview({
      action: "fields",
      values: [...patches.values()].map((read) => read()),
    }),
  ).id = "checkFields";
  const substitute = operation(
    "@@replace_in_document_source@@, @@including_markup@@",
  );
  const needle = document.createElement("textarea"),
    replacement = document.createElement("textarea");
  needle.placeholder = "@@find@@";
  replacement.placeholder = "@@replace_with@@";
  substitute.append(needle, replacement);
  button(substitute, "@@check_replacement@@", () =>
    preview({
      action: "replace",
      find: needle.value,
      replace: replacement.value,
    }),
  ).id = "checkReplace";
  const matches = document.createElement("div");
  list.append(matches);
  function compare(ref) {
    matches.replaceChildren();
    const pairs = gridSimilar(rows, ref);
    matches.append("@@pairs@@ (@@to_2@@ 100): " + pairs.length);
    for (const [a, b, score] of pairs) {
      const line = document.createElement("p");
      line.append(
        score === 1
          ? "@@match@@ · "
          : "@@similarity@@ " + Math.floor(score * 100) + "% · ",
      );
      for (const p of [a, b])
        button(line, "#" + p.id + " " + p.title, () => {
          panel.close();
          tab = "pages";
          key = p.id;
          $("#filter").value = "";
          draw();
        });
      matches.append(line);
    }
  }
  button(actions, "@@duplicates_in_results@@", () => compare(null)).id = "gridDuplicates";
  button(actions, "@@similar_to_selected@@", () => {
    if (selected.size !== 1) throw Error("@@select_a_single_page@@");
    compare(site.pages.find((p) => selected.has(p.id)));
  }).id = "gridSimilar";
  button(actions, "CSV · @@all_results_2@@", () => {
    const blob = new Blob([gridCSV(rows, [...visible])], {
      type: "text/csv;charset=utf-8",
    });
    const link = document.createElement("a");
    link.href = URL.createObjectURL(blob);
    link.download = "resources-" + site.version + ".csv";
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 30000);
  }).id = "gridCSV";
  const undo = operation(
    "@@revert_selected_pages_to_version@@ " +
      (site.version - 1) +
      " · @@trash_new_pages@@",
  );
  button(undo, "@@check_rollback@@", () => preview({ action: "undo" })).id =
    "checkUndo";
  refresh();
}
