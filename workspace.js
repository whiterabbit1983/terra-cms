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
      "Страница сохранена · версия " +
        site.version +
        (keepDrafts
          ? ". Другие правки ещё не сохранены."
          : merged
            ? ". Изменения других страниц загружены."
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
  workspacePanel("Сравнение версий · #" + local.id);
  row(
    "Разные поля объединятся автоматически. Выберите значение для каждого конфликта. Сайт не изменится до сохранения.",
  );
  const merged = structuredClone(remote);
  const fields = {
    title: "Заголовок",
    slug: "Адрес",
    template: "Шаблон",
    content: "Содержимое",
    published: "Опубликовано",
    parent: "Родитель",
    menu: "В меню",
    lang: "Язык",
    domain: "Домен",
    format: "Формат страницы",
    start: "Начало показа",
    end: "Конец показа",
    resource: "Тип и источник",
    mirror_local: "Оформление зеркала",
    seo: "Поисковое оформление",
    redirect_status: "Статус перенаправления",
    audience: "Доступ посетителей",
    fields: "Дополнительные поля",
  };
  const equal = (a, b) => JSON.stringify(a) === JSON.stringify(b);
  const choices = [];
  for (const [k, name] of Object.entries(fields)) {
    if (equal(local[k], before[k]) || equal(local[k], remote[k])) continue;
    if (equal(remote[k], before[k])) {
      merged[k] = local[k];
      row(name + " — применится ваша правка");
      continue;
    }
    const select = document.createElement("select");
    select.add(new Option("Выберите значение", ""));
    select.add(new Option("Моё", "mine"));
    select.add(new Option("На сервере", "server"));
    row(name).append(select);
    choices.push({ k, select });
    for (const [label, value] of [
      ["Моё", local[k]],
      ["На сервере", remote[k]],
    ]) {
      const pre = document.createElement("pre");
      pre.textContent =
        label +
        ": " +
        (typeof value === "string" ? value : JSON.stringify(value, null, 2));
      list.append(pre);
    }
  }
  const apply = button(list, "Объединить в редакторе", () => {
    for (const { k, select } of choices) {
      if (!select.value) throw Error("Выберите значение для каждого конфликта");
      merged[k] = select.value === "mine" ? local[k] : remote[k];
    }
    baseline = latest;
    site = structuredClone(latest);
    site.pages[site.pages.findIndex((p) => p.id === local.id)] = merged;
    panel.close();
    permissions();
    draw();
    changed();
    statusText("Версии объединены. Проверьте результат и сохраните страницу.");
  });
  apply.id = "resolve";
}

let draggedPage = null;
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
      "Перетащите на середину строки для вложения или к краю для изменения порядка";
    node.ondragstart = (e) => {
      if (dirty) {
        e.preventDefault();
        statusText("Перед переносом сохраните изменения", true);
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
    const label = { before: "перед", after: "после", inside: "внутрь" }[
      position
    ];
    if (
      !confirm(
        "Переместить «" +
          title +
          "» " +
          label +
          " «" +
          page.title +
          "»? Ветка и адреса изменятся сразу. Проверьте наследуемый доступ.",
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
      statusText("Ветка перемещена · версия " + site.version);
    } catch (error) {
      statusText(error.message || "Нет прав на перенос", true);
    } finally {
      $("main").inert = false;
    }
  };
}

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
          editors.length ? "Также открыли: " + editors.join(", ") : "",
          lease ? "Блокировка: " + lease.owner : "",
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
  workspacePanel("Блокировка · #" + page);
  if (editors.length) row("Также открыли: " + editors.join(", "));
  row(
    lease
      ? "Редактирует: " + lease.owner + " · осталось " + lease.seconds + " с"
      : "Документ свободен",
  );
  if (!lease || lease.mine)
    button(list, lease ? "Продлить" : "Занять на 5 минут", () =>
      leasePanel(page, "lock"),
    );
  if (lease && (lease.mine || role === "admin"))
    button(list, "Освободить", () => leasePanel(page, "unlock"));
  button(list, "Обновить", () => leasePanel(page));
}
async function noticePanel() {
  const items = JSON.parse(await api("notices", { action: "list" }));
  list.replaceChildren();
  const top = row("Непрочитанных: " + items.filter((n) => !n.seen).length);
  button(top, "Обновить", noticePanel);
  if (role === "admin")
    button(top, "Отправить", async () => {
      const recipient = prompt("Имя сотрудника");
      if (!recipient) return;
      const message = prompt("Сообщение до 2000 байт");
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
      button(item, "Прочитано", async () => {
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
  button(top, "Сегодня", () => editorialCalendar());
  button(top, "→", () => editorialCalendar(next));
  row(
    "Сохранённые даты по местному времени. Видимость также зависит от прав и родительских страниц.",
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
        { start: "Начало", end: "Окончание", revision: "Рабочая версия" }[
          kind
        ] +
        " · #" +
        id +
        " " +
        p.title,
    );
    button(entry, "Открыть", () => openPage(id));
  }
  if (!day) row("На этот месяц публикации не запланированы");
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
    changed_route,
  } = await call("read");
  const token = draft?.token || "";
  workspacePanel("Рабочая версия · #" + id);
  if (mandatory) row("Для вашей роли согласование обязательно.");
  row(
    "Общий черновик редакторов. Сохранение не меняет сайт. Заголовок, текст, поля и SEO публикуются вместе.",
  );
  if (draft)
    row(
      "Автор: " +
        draft.author +
        " · " +
        new Date(draft.ts * 1000).toLocaleString(),
    );
  if (stale)
    row(
      "Документ изменён. Скопируйте нужный текст перед удалением устаревшей версии.",
    );
  const title = document.createElement("input"),
    content = document.createElement("textarea");
  title.value = (draft || live).title;
  content.value = (draft || live).content;
  title.setAttribute("aria-label", "Рабочий заголовок");
  content.setAttribute("aria-label", "Рабочий текст");
  content.rows = 14;
  list.append(title, content);
  const fields = document.createElement("textarea"),
    seo = document.createElement("textarea");
  for (const [input, name, label] of [
    [fields, "fields", "Поля и TV"],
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
      "Статус: " +
        { draft: "Черновик", review: "На проверке", approved: "Согласован" }[
          draft.state
        ] +
        (draft.reviewer ? " · " + draft.reviewer : ""),
    );
    if (changed_route)
      row(
        "Маршрут изменён. Верните документ на доработку и отправьте повторно.",
      );
    if (draft.route.length)
      row(
        "Маршрут: " +
          draft.route.join(" → ") +
          " · согласовали: " +
          (draft.approvers.join(", ") || "пока никто"),
      );
    if (draft.origin)
      row(
        "Откат к тексту версии №" +
          draft.origin +
          " · согласуйте и назначьте дату",
      );
    const team = row("Ответственный: " + (draft.assignee || "не назначен"));
    const annotate = async (action, options) => {
      if (modified()) throw Error("Сначала сохраните текст");
      await call(action, { token, ...options });
      await editorial(id);
    };
    if (publisher && allowed.includes("assign"))
      button(team, "Назначить", async () => {
        const assignee = prompt(
          "Имя сотрудника или пустая строка для снятия назначения",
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
      button(team, "Комментарий", async () => {
        const message = prompt("Внутренний комментарий (до 2000 байт)");
        if (message) await annotate("note", { message });
      });
    const transition = (label, action) =>
      allowed.includes(action) &&
      button(controls, label, async () => {
        if (modified()) throw Error("Сначала сохраните текст");
        if (
          action === "publish" &&
          (dirty || !confirm("Опубликовать согласованную версию?"))
        )
          throw Error("Публикация отменена. Сохраните изменения в редакторе.");
        await call(action, { token });
        if (action !== "publish") return editorial(id);
        const saved = JSON.parse(await api("site"));
        if (dirty)
          throw Error(
            "Версия опубликована. Сохраните локальные правки отдельно перед обновлением.",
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
          "Рабочая версия опубликована · версия сайта " + site.version,
        );
      });
    if (date) {
      row(
        (date[1] ? "Публикация заблокирована · " : "Назначено · ") +
          new Date(date[0] * 1000).toLocaleString(),
      );
      if (actor === "root")
        button(controls, "Снять задание", () => annotate("cancel", {}));
    } else if (!stale) {
      if (
        actor === "root" &&
        draft.state === "approved" &&
        allowed.includes("publish")
      ) {
        const when = document.createElement("input");
        when.type = "datetime-local";
        when.setAttribute("aria-label", "Дата публикации");
        list.append(when);
        button(list, "Запланировать публикацию", async () => {
          const due = new Date(when.value).getTime() / 1000;
          if (!due || due <= Date.now() / 1000)
            throw Error("Укажите будущую дату");
          if (
            confirm(
              "Заменить текст " + new Date(due * 1000).toLocaleString() + "?",
            )
          )
            await annotate("schedule", { due });
        });
      }
      if (draft.state === "draft") transition("На проверку", "submit");
      else transition("На доработку", "return");
      if (publisher && draft.state === "review" && eligible)
        transition("Согласовать", "approve");
      if (publisher && draft.state === "approved")
        transition("Опубликовать", "publish");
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
    button(controls, "Сохранить черновик", async () => {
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
    button(controls, "Удалить черновик", async () => {
      if (confirm("Удалить общую рабочую версию?")) {
        await call("discard", { token });
        panel.close();
      }
    });
}
function searchSite() {
  workspacePanel("Поиск по сайту");
  list.innerHTML =
    '<input id="query" type="search" placeholder="ID, адрес, содержимое, категория или имя"><p id="count"></p><div id="results"></div>';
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
  function refresh() {
    results.replaceChildren();
    const terms = input.value.toLowerCase().trim().split(/\s+/);
    const matches = entries.filter((item) =>
      terms.every((t) => item.body.includes(t)),
    );
    $("#count").textContent = "Найдено: " + matches.length;
    for (const hit of matches) {
      button(results, hit.label, () => {
        panel.close();
        $("#filter").value = "";
        tab = hit.section;
        key = hit.id;
        draw();
      }).className = "item";
    }
  }
  input.oninput = refresh;
  input.onkeydown = (e) => {
    if (e.key === "Enter") results.firstElementChild?.click();
  };
  refresh();
  input.focus();
}

function childrenTable(parent) {
  workspacePanel("Дочерние страницы · " + parent.title);
  const items = site.pages.filter(
    (p) => p.parent === parent.id && !p.deleted && !p.restricted,
  );
  list.innerHTML =
    '<div class="row"><input id="childSearch" type="search" placeholder="Название, адрес или шаблон"><select id="childState"><option value="">Все</option><option value="yes">Опубликованные</option><option value="no">Не опубликованы</option></select><select id="childSort"><option value="">Порядок дерева</option><option value="title">Название</option><option value="id">ID</option></select></div><table id="childTable"><thead><tr><th>Выбор</th><th>ID</th><th>Название</th><th>Адрес</th><th>Шаблон</th><th>Публикация</th></tr></thead><tbody></tbody></table>';
  const footer = row(""),
    chosen = new Set();
  let start = 0;
  const prev = button(footer, "Назад", () => {
    start -= 25;
    show();
  });
  const next = button(footer, "Далее", () => {
    start += 25;
    show();
  });
  const apply = button(footer, "Групповые действия", () => {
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
        "Найдено: " + filtered.length + " · выбрано: " + chosen.size;
      apply.disabled = !chosen.size || dirty || $("#batch").hidden;
      apply.title = dirty ? "Сначала сохраните изменения" : "";
    }
    for (const p of filtered.slice(start, start + 25)) {
      const line = body.insertRow(),
        cb = document.createElement("input");
      cb.type = "checkbox";
      cb.checked = chosen.has(p.id);
      cb.setAttribute("aria-label", "Выбрать " + p.title);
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
      for (const value of [p.slug, p.template, p.published ? "Да" : "Нет"])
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
      "Есть несохранённые правки. Сохраните их перед групповыми действиями.",
      true,
    );
  workspacePanel("Групповые действия");
  list.innerHTML = `
    <div class="row"><select id="command" aria-label="Действие">
      <option value="publish">Опубликовать</option><option value="unpublish">Снять с публикации</option>
      <option value="move">Переместить ветки</option><option value="trash">В корзину с потомками</option>
      <option value="restore">Восстановить с потомками</option>
      <option value="tv">Изменить TV</option>
    </select><select id="destination" aria-label="Новый родитель"></select></div>
    <div id="bulkTV" hidden><select id="tvName" aria-label="Поле TV"></select><textarea id="tvRaw" placeholder="Значение поля"></textarea><label><input id="tvReset" type="checkbox"> Сбросить локальное значение</label></div>
    <p id="explain"></p>
    <div class="row"><input id="bulkQuery" type="search" placeholder="Название или ID"><label><input id="allVisible" type="checkbox"> Все найденные</label></div>
    <div id="candidates"></div>
    <div class="row"><span id="selection" class="spacer"></span><button class="primary" id="apply">Применить</button></div>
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
    $("#selection").textContent = "Выбрано: " + checked.size;
    $("#bulkError").textContent = "";
  }
  function show() {
    box.replaceChildren();
    dest.hidden = cmd.value !== "move";
    $("#bulkTV").hidden = cmd.value !== "tv";
    $("#explain").textContent =
      {
        tv: "До 256 страниц. Введите хранимое значение TV. Пустая строка отличается от сброса. При ошибке изменения не применятся.",
        move: "Родители и потомки перемещаются вместе. Вложенность сохраняется.",
        trash: "В корзину попадут все потомки выбранных страниц.",
        restore: "Восстановятся все потомки, включая ранее удалённые.",
      }[cmd.value] ||
      "Меняется только флаг публикации отмеченных страниц. Расписание сохраняется.";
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
    if (!box.children.length) box.textContent = "Нет подходящих страниц";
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
          " · выбрано: " +
          checked.size +
          "? Изменения применятся сразу.",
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
      statusText("Групповое действие выполнено · версия " + site.version);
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
