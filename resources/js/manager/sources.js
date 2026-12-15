function fileBinding(el, code, reference) {
  const label = document.createElement("label"),
    input = document.createElement("input"),
    note = document.createElement("small");
  label.append(
    "Файл элемента · относительно закрытой папки элементов",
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
      ? "Активен файл. Ниже — сохранённый код из базы, который вернётся после отвязки."
      : "Оставьте пустым для редактирования в базе.";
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
    button(panel, "Открыть файл", async () => {
      if (dirty) throw Error("Сначала сохраните изменения сайта.");
      const state = JSON.parse(
        await api("element", { action: "read", reference }),
      );
      if (state.version !== site.version) throw Error("Обновите страницу.");
      panel.replaceChildren();
      const text = document.createElement("textarea");
      text.id = "fileSource";
      text.className = "code";
      text.spellcheck = false;
      text.value = state.source;
      panel.append(
        "Запись сразу изменит сайт. Предыдущий текст сохранится в истории файла.",
        text,
      );
      const history = document.createElement("div");
      async function versions(before) {
        const entries = JSON.parse(
          await api("element", { action: "history", reference, before }),
        );
        history.replaceChildren();
        if (!entries.length) history.textContent = "Нет более ранних копий.";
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
                  "Загрузить копию в редактор вместо текущего текста? Файл не изменится до записи.",
                )
              )
                text.value = old.source;
            },
          );
        }
        if (entries.length === 25)
          button(history, "Ранее", () => versions(entries.at(-1)[0]));
      }
      button(panel, "История файла", () => versions()).id = "fileHistory";
      panel.append(history);
      button(panel, "Записать файл", async () => {
        if (dirty) throw Error("Сначала сохраните изменения сайта.");
        if (
          !confirm(
            "Записать файл на сервере? Изменения затронут все его привязки.",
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
        statusText("Файл записан.");
      }).id = "writeElement";
    }).id = "openElement";
  }
}

function categoryField(el) {
  site.categories ??= {};
  const reference = tab + ":" + key;
  const field = document.createElement("label");
  field.textContent = "Категория";
  const input = document.createElement("input"),
    options = document.createElement("datalist");
  options.id = "categories";
  input.id = "category";
  input.setAttribute("list", options.id);
  input.maxLength = 80;
  input.placeholder = "Без категории";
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
      throw Error("Цикл или более 16 уровней категорий");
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
  row("Элементы с категориями. Для применения правок нажмите «Сохранить всё».");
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
    row("Нет доступных элементов");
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
  button(list, "← Категории", reload);
  row(
    categoryPath(name).join(" / ") +
      " · По умолчанию доступно чтение. Ближайшее правило заменяет родительское. Правка только для доверенных сотрудников: шаблоны и чанки влияют на весь сайт.",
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
      ["", "Наследовать"],
      ["deny", "Скрыть исходник"],
      ["read", "Чтение"],
      ["edit", "Правка разметки"],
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
  button(list, "Применить", () => {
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
    "Названия уникальны во всём дереве. После изменений нажмите «Сохранить всё».",
  );
  const names = categoryNames();
  function edit(name) {
    const r = row(name ? categoryPath(name).join(" / ") : "Новая категория");
    const field = document.createElement("input"),
      parent = document.createElement("select");
    field.value = name;
    field.placeholder = "Название";
    parent.add(new Option("Корень", ""));
    for (const option of names)
      if (!categoryPath(option).includes(name))
        parent.add(new Option(categoryPath(option).join(" / "), option));
    parent.value = categoryPath(name).at(-2) || "";
    r.append(field, parent);
    button(r, name ? "Применить" : "Создать", () => {
      const next = field.value.trim();
      if (
        !next ||
        Array.from(next).length > 80 ||
        (next !== name && names.includes(next))
      )
        throw Error("Проверьте название и уникальность категории");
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
    if (name) button(r, "Права", () => categoryPermissions(name, reload));
    if (
      name &&
      !Object.hasOwn(site.category_access || {}, name) &&
      !Object.values(site.categories || {}).includes(name) &&
      !Object.values(site.category_parents || {}).includes(name)
    ) {
      button(r, "Удалить", () => {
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
    const full = path.join(" / ") || "Без категории";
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
    heading.textContent = category || "Без категории";
    root.append(heading);
    for (const name of groups.get(category))
      item(
        name,
        name,
        level,
        false,
        categoryPath(category).join(" / ") || "Без категории",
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
