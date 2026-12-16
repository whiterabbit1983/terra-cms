function fileBinding(el, code, reference) {
  const label = document.createElement("label"),
    input = document.createElement("input"),
    note = document.createElement("small");
  label.append(
    "@@element_file@@ · @@relative_to_private_elements_directory@@",
    input,
    note,
  );
  input.id = "elementPath";
  input.placeholder = ["plugins", "snippets"].includes(tab)
    ? "scripts/example.rhai"
    : "layout/example.html";
  input.value = site.element_files?.[reference] || "";
  function refresh() {
    code.readOnly = !!input.value.trim();
    note.textContent = code.readOnly
      ? "@@file_active@@. @@below@@ — @@saved_database_code@@, @@restored_after_unbinding@@."
      : "@@leave_blank_to_edit_in_database@@.";
  }
  input.oninput = () => {
    site.element_files ??= {};
    if (input.value.trim()) site.element_files[reference] = input.value.trim();
    else delete site.element_files[reference];
    refresh();
    changed();
  };
  refresh();
  code.closest("label").before(label);
  if (
    __ELEMENT_WRITE__ &&
    role === "admin" &&
    baseline.element_files?.[reference]
  ) {
    const panel = document.createElement("div");
    label.after(panel);
    button(panel, "@@open_file@@", async () => {
      if (dirty) throw Error("@@save_site_changes_first@@.");
      const state = JSON.parse(
        await api("element", { action: "read", reference }),
      );
      if (state.version !== site.version) throw Error("@@reload_the_page@@.");
      panel.replaceChildren();
      const text = document.createElement("textarea");
      text.id = "fileSource";
      text.className = "code";
      text.spellcheck = false;
      text.value = state.source;
      panel.append(
        "@@writing_changes_the_site_immediately@@. @@previous_text_saved_in_file_history@@.",
        text,
      );
      const history = document.createElement("div");
      async function versions(before) {
        const entries = JSON.parse(
          await api("element", { action: "history", reference, before }),
        );
        history.replaceChildren();
        if (!entries.length) history.textContent = "@@no_earlier_copies@@.";
        for (const [id, actor, ts] of entries) {
          button(
            history,
            "№" +
              id +
              " · " +
              actor +
              " · " +
              new Date(ts * 1000).toLocaleString(),
            async () => {
              const old = JSON.parse(
                await api("element", { action: "revision", reference, id }),
              );
              if (
                confirm(
                  "@@replace_current_editor_text_with_copy@@? @@file_remains_unchanged_until_written@@.",
                )
              )
                text.value = old.source;
            },
          );
        }
        if (entries.length === 25)
          button(history, "@@earlier@@", () => versions(entries.at(-1)[0]));
      }
      button(panel, "@@file_history@@", () => versions()).id = "fileHistory";
      panel.append(history);
      button(panel, "@@write_file@@", async () => {
        if (dirty) throw Error("@@save_site_changes_first@@.");
        if (
          !confirm(
            "@@write_file_on_server@@? @@changes_affect_all_bindings@@.",
          )
        )
          return;
        const result = JSON.parse(
          await api("element", {
            action: "write",
            reference,
            hash: state.hash,
            version: state.version,
            source: text.value,
          }),
        );
        state.hash = result.hash;
        statusText("@@file_written@@.");
      }).id = "writeElement";
    }).id = "openElement";
  }
}

function categoryField(el) {
  site.categories ??= {};
  const reference = tab + ":" + key;
  const field = document.createElement("label");
  field.textContent = "@@category@@";
  const input = document.createElement("input"),
    options = document.createElement("datalist");
  options.id = "categories";
  input.id = "category";
  input.setAttribute("list", options.id);
  input.maxLength = 80;
  input.placeholder = "@@uncategorized@@";
  input.value = site.categories[reference] || "";
  for (const name of categoryNames())
    options.append(new Option(categoryPath(name).join(" / "), name));
  input.oninput = () => {
    if (input.value.trim()) site.categories[reference] = input.value.trim();
    else delete site.categories[reference];
    changed();
    tree();
  };
  field.append(input, options);
  el.prepend(field);
}

function categoryPath(name, parents = site.category_parents || {}) {
  const path = [];
  while (name) {
    if (path.includes(name) || path.length === 16)
      throw Error("@@cycle_or_more_than@@ 16 @@category_levels@@");
    path.unshift(name);
    name = Object.hasOwn(parents, name) ? parents[name] : "";
  }
  return path;
}
function categoryNames() {
  return [
    ...new Set([
      ...Object.keys(site.category_parents || {}),
      ...Object.values(site.categories || {}),
    ]),
  ].sort((a, b) =>
    categoryPath(a).join("/").localeCompare(categoryPath(b).join("/"), "ru"),
  );
}
function sourceTools() {
  row("@@categorized_elements@@. @@to_apply_edits_click@@ «@@save_all@@».");
  const select = document.createElement("select"),
    code = document.createElement("textarea");
  code.className = "code";
  code.spellcheck = false;
  code.style.width = "100%";
  code.rows = 16;
  for (const [ref, category] of Object.entries(site.categories || {})) {
    if (role !== "admin" && !Object.hasOwn(site.element_access || {}, ref))
      continue;
    select.add(
      new Option(categoryPath(category).join(" / ") + " · " + ref, ref),
    );
  }
  if (!select.options.length) {
    row("@@no_accessible_elements@@");
    return;
  }
  list.append(select, code);
  select.onchange = () => {
    const [kind, name] = select.value.split(":");
    code.value = site[kind][name];
    code.readOnly =
      !!site.element_files?.[select.value] ||
      (role !== "admin" && site.element_access[select.value] !== "edit");
    code.oninput = () => {
      site[kind][name] = code.value;
      changed();
      if (tab === kind && key === name) draw();
    };
  };
  select.onchange();
}
function categoryPermissions(name, reload) {
  list.replaceChildren();
  button(list, "← @@categories@@", reload);
  row(
    categoryPath(name).join(" / ") +
      " · @@read_access_by_default@@. @@nearest_rule_overrides_parent@@. @@only_trusted_staff_should_edit@@: @@templates_and_chunks_affect_the_entire_sit@@.",
  );
  const rules = Object.hasOwn(site.category_access || {}, name)
    ? site.category_access[name]
    : {};
  const controls = new Map();
  for (const roleName of new Set([
    "editor",
    "viewer",
    ...Object.keys(site.policies || {}),
    ...Object.keys(rules),
  ])) {
    const select = document.createElement("select");
    for (const [id, title] of [
      ["", "@@inherit@@"],
      ["deny", "@@hide_source@@"],
      ["read", "@@read_3@@"],
      ["edit", "@@edit_markup@@"],
    ]) {
      if (
        id === "edit" &&
        roleName !== "editor" &&
        !site.policies?.[roleName]?.grants?.includes("edit")
      )
        continue;
      select.add(new Option(title, id));
    }
    select.value = Object.hasOwn(rules, roleName) ? rules[roleName] : "";
    row(roleName).append(select);
    controls.set(roleName, select);
  }
  button(list, "@@apply@@", () => {
    const entries = [...controls]
      .filter(([, s]) => s.value)
      .map(([k, s]) => [k, s.value]);
    const access = new Map(Object.entries(site.category_access || {}));
    if (entries.length) access.set(name, Object.fromEntries(entries));
    else access.delete(name);
    site.category_access = Object.fromEntries(access);
    site.category_parents = {
      ...site.category_parents,
      [name]: categoryPath(name).at(-2) || "",
    };
    changed();
    reload();
  });
}
function categoryTools(reload) {
  row(
    "@@names_are_unique_across_the_tree@@. @@after_changes_click@@ «@@save_all@@».",
  );
  const names = categoryNames();
  function edit(name) {
    const r = row(name ? categoryPath(name).join(" / ") : "@@new_category@@");
    const field = document.createElement("input"),
      parent = document.createElement("select");
    field.value = name;
    field.placeholder = "@@title_3@@";
    parent.add(new Option("@@root@@", ""));
    for (const option of names)
      if (!categoryPath(option).includes(name))
        parent.add(new Option(categoryPath(option).join(" / "), option));
    parent.value = categoryPath(name).at(-2) || "";
    r.append(field, parent);
    button(r, name ? "@@apply@@" : "@@create@@", () => {
      const next = field.value.trim();
      if (
        !next ||
        Array.from(next).length > 80 ||
        (next !== name && names.includes(next))
      )
        throw Error("@@check_category_name_and_uniqueness@@");
      const parents = new Map(
        names.map((n) => [n, categoryPath(n).at(-2) || ""]),
      );
      if (name) parents.delete(name);
      parents.set(next, parent.value);
      if (name)
        for (const [child, p] of parents)
          if (p === name) parents.set(child, next);
      const updated = Object.fromEntries(parents);
      for (const n of parents.keys()) categoryPath(n, updated);
      site.category_parents = updated;
      if (
        name &&
        name !== next &&
        Object.hasOwn(site.category_access || {}, name)
      ) {
        site.category_access = {
          ...site.category_access,
          [next]: site.category_access[name],
        };
        delete site.category_access[name];
      }
      if (name)
        for (const [ref, n] of Object.entries(site.categories || {}))
          if (n === name) site.categories[ref] = next;
      changed();
      draw();
      reload();
    });
    if (name) button(r, "@@permissions@@", () => categoryPermissions(name, reload));
    if (
      name &&
      !Object.hasOwn(site.category_access || {}, name) &&
      !Object.values(site.categories || {}).includes(name) &&
      !Object.values(site.category_parents || {}).includes(name)
    ) {
      button(r, "@@delete@@", () => {
        delete site.category_parents[name];
        changed();
        draw();
        reload();
      });
    }
  }
  edit("");
  names.forEach(edit);
}

function elementTree(root, item) {
  const groups = new Map();
  for (const name of Object.keys(site[tab])) {
    const category = site.categories?.[tab + ":" + name] || "";
    const path = categoryPath(category);
    const full = path.join(" / ") || "@@uncategorized@@";
    if (
      !(name + " " + full)
        .toLowerCase()
        .includes($("#filter").value.trim().toLowerCase())
    )
      continue;
    if (!groups.has(category)) groups.set(category, []);
    groups.get(category).push(name);
    for (const ancestor of path)
      if (!groups.has(ancestor)) groups.set(ancestor, []);
  }
  function branch(category, level) {
    const heading = document.createElement("small");
    heading.className = "category";
    heading.style.marginLeft = level * 12 + "px";
    heading.textContent = category || "@@uncategorized@@";
    root.append(heading);
    for (const name of groups.get(category))
      item(
        name,
        name,
        level,
        false,
        categoryPath(category).join(" / ") || "@@uncategorized@@",
      );
    if (category)
      for (const child of children.get(category) || [])
        branch(child, level + 1);
  }
  const children = new Map();
  for (const name of categoryNames())
    if (groups.has(name)) {
      const parent = categoryPath(name).at(-2) || "";
      if (!children.has(parent)) children.set(parent, []);
      children.get(parent).push(name);
    }
  for (const name of children.get("") || []) branch(name, 0);
  if (groups.has("")) branch("", 0);
}
