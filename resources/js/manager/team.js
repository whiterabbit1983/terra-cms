// Manager roles and public visitor memberships are deliberately independent.
function showPassword(key, message) {
  list.replaceChildren();
  const input = document.createElement("input");
  input.readOnly = true;
  input.value = key;
  row(
    message + " Скопируйте пароль сейчас: он больше не будет показан.",
  ).append(input);
  input.select();
}
function passwordTools() {
  if (__MAIL_ENABLED__)
    list.insertAdjacentHTML(
      "beforeend",
      '<a href="/account/recovery?manager&bind" target="_blank" rel="noopener">Подтвердить почту для восстановления пароля</a>',
    );
  const r = row(
    "Сохраните изменения перед сменой пароля. Все входы в панель будут завершены.",
  );
  const input = document.createElement("input");
  input.type = "password";
  input.placeholder = "Текущий пароль";
  input.autocomplete = "current-password";
  r.append(input);
  button(r, "Получить новый пароль", async () => {
    const { key } = JSON.parse(
      await api("password", { password: input.value }),
    );
    showPassword(key, "Входы завершены.");
    button(list, "Войти снова", () => location.reload());
  });
}
function resetButton(r, kind, name) {
  button(r, "Сбросить пароль", async () => {
    if (!confirm("Заменить пароль и завершить все входы: " + name + "?"))
      return;
    const { key } = JSON.parse(await api("reset", { kind, name }));
    showPassword(key, "Новый пароль: " + name + ".");
  });
}

async function sessionTools(reload) {
  const format = (ts) => new Date(ts * 1000).toLocaleString("ru");
  button(
    row("Входы за последние 12 часов. Активность обновляется раз в минуту."),
    "Обновить",
    reload,
  );
  for (const entry of JSON.parse(await api("sessions", { action: "list" }))) {
    const type = entry.kind === "manager" ? "Панель" : "Посетитель";
    const r = row(
      type +
        " · " +
        entry.name +
        " · вход " +
        format(entry.started) +
        " · активность " +
        format(entry.seen),
    );
    if (entry.current) r.append("Текущая");
    else
      button(r, "Завершить", async () => {
        if (!confirm("Завершить этот вход: " + entry.name + "?")) return;
        await api("sessions", { action: "revoke", id: entry.id });
        await reload();
      });
  }
}

async function downloadTools(reload) {
  const request = async (action, args = {}) =>
    JSON.parse(await api("downloads", { action, ...args }));
  row(
    "Скачивание доступно после входа через /account участникам хотя бы одной указанной группы. Права страницы не применяются. Изменения действуют сразу.",
  );
  const upload = row("До 1 МБ");
  upload.insertAdjacentHTML(
    "beforeend",
    '<input type="file" id="privateFile" aria-label="Файл"><input id="privateGroups" aria-label="Группы" placeholder="Группы через запятую">',
  );
  button(upload, "Загрузить", async () => {
    const file = $("#privateFile").files[0];
    const groups = groupNames($("#privateGroups").value);
    if (!groups.length || !file?.size || file.size > 1000000)
      throw Error("Укажите группы и непустой файл до 1 МБ");
    const data = await new Promise((resolve, reject) => {
      const reader = new FileReader();
      reader.onload = () => resolve(reader.result.split(",")[1]);
      reader.onerror = () => reject(reader.error);
      reader.readAsDataURL(file);
    });
    await request("upload", { name: file.name, data, groups });
    await reload();
  });
  for (const { id, name, groups, size } of await request("list")) {
    const r = row(name + " · " + Math.ceil(size / 1000) + " КБ");
    const input = document.createElement("input");
    input.value = groups.join(", ");
    input.setAttribute("aria-label", "Группы: " + name);
    r.append(input);
    button(r, "Изменить доступ", async () => {
      await request("assign", { id, groups: groupNames(input.value) });
      await reload();
    });
    button(r, "Удалить", async () => {
      if (confirm("Удалить " + name + " без возможности восстановления?")) {
        await request("delete", { id });
        await reload();
      }
    });
    const link = document.createElement("input");
    link.value = "/account/download/" + id;
    link.readOnly = true;
    link.setAttribute("aria-label", "Ссылка: " + name);
    link.onclick = () => link.select();
    link.style.width = "100%";
    r.append(link);
  }
}

function groupNames(input) {
  return [
    ...new Set(
      input
        .split(",")
        .map((g) => g.trim())
        .filter(Boolean),
    ),
  ];
}

function pageAudience(page, anchor) {
  const groups = page.audience || [];
  const ancestors = [];
  let parent = site.pages.find((p) => p.id === page.parent);
  const seen = new Set();
  while (parent && !seen.has(parent.id)) {
    seen.add(parent.id);
    if (parent.audience?.length)
      ancestors.push(parent.title + ": " + parent.audience.join(" / "));
    parent = site.pages.find((p) => p.id === parent.parent);
  }
  if (role !== "admin" && !ancestors.length && !groups.length) return;
  const block = document.createElement("section");
  block.className = "audience";
  anchor.before(block);
  const hint = document.createElement("small");
  hint.textContent = ancestors.length
    ? "Унаследованные ограничения: " + ancestors.reverse().join(" → ")
    : "Нет ограничений родителей";
  if (role === "admin") {
    block.innerHTML =
      '<div class="row"><label>Доступ посетителей<select id="accessMode"><option value="inherit">Как у родителя</option><option value="members">Только вошедшие</option><option value="groups">Указанные группы</option></select></label><label>Группы через запятую<input id="audience" placeholder="Клиенты, Партнёры"></label></div>';
    const mode = $("#accessMode"),
      input = $("#audience");
    mode.value = groups.includes("*")
      ? "members"
      : groups.length
        ? "groups"
        : "inherit";
    input.value = groups.filter((g) => g !== "*").join(", ");
    input.parentElement.hidden = mode.value !== "groups";
    mode.onchange = input.oninput = () => {
      input.parentElement.hidden = mode.value !== "groups";
      const names = groupNames(input.value);
      // An incomplete restriction must fail validation rather than publish to everyone.
      page.audience =
        mode.value === "members"
          ? ["*"]
          : mode.value === "groups"
            ? names.length
              ? names
              : [""]
            : [];
      changed();
    };
    const note = document.createElement("small");
    note.textContent =
      "Ограничение действует на всю ветку. Файлы и изображения по прямым адресам остаются публичными.";
    block.append(note, document.createElement("br"));
  } else {
    block.append(
      "Доступ посетителей: " + (groups.join(", ") || "по родителю"),
      document.createElement("br"),
    );
  }
  block.append(hint);
}

async function registrationTools(reload) {
  const request = async (action, args = {}) =>
    JSON.parse(await api("registration", { action, ...args }));
  const { enabled, items } = await request("list");
  const header = row(
    "Заявки через /account: " +
      (enabled ? "открыты" : "закрыты") +
      " · ожидают: " +
      items.length,
  );
  button(
    header,
    enabled ? "Закрыть регистрацию" : "Открыть регистрацию",
    async () => {
      await request("configure", { enabled: !enabled });
      await reload();
    },
  ).id = "registrationToggle";
  if (items.length)
    row(
      "Проверьте личность заявителя до одобрения. Даже без групп посетитель получит доступ к разделам для всех вошедших.",
    );
  for (const { id, name, created } of items) {
    const r = row(name + " · " + new Date(created * 1000).toLocaleString("ru"));
    const input = document.createElement("input");
    input.placeholder = "Группы через запятую";
    r.append(input);
    button(r, "Одобрить", async () => {
      if (!confirm("Разрешить вход: " + name + "?")) return;
      await request("approve", { id, groups: groupNames(input.value) });
      await reload();
    });
    button(r, "Отклонить", async () => {
      if (!confirm("Удалить заявку: " + name + "?")) return;
      await request("reject", { id });
      await reload();
    });
  }
}

async function visitorTools(reload) {
  const request = async (action, args = {}) =>
    JSON.parse(await api("visitors", { action, ...args }));
  row(
    "Посетители входят через /account. У них нет доступа к панели. Изменения применяются сразу.",
  );
  list.insertAdjacentHTML(
    "beforeend",
    '<div id="invite" class="row"><input id="visitorName" placeholder="Имя для входа" autocomplete="off"><input id="visitorGroups" placeholder="Группы через запятую"></div>',
  );
  await registrationTools(reload);
  const invite = $("#invite");
  button(invite, "Создать", async () => {
    const name = $("#visitorName").value.trim();
    const groups = groupNames($("#visitorGroups").value);
    const v = await request("create", { name, groups });
    await reload();
    const key = document.createElement("input");
    key.readOnly = true;
    key.value = v.key;
    key.id = "visitorKey";
    const line = row(
      "Пароль для " +
        name +
        " · скопируйте сейчас, он не будет показан повторно",
    );
    line.append(key);
    list.prepend(line);
    key.select();
  });
  for (const visitor of await request("list")) {
    const r = row(visitor.name);
    resetButton(r, "visitor", visitor.name);
    const groups = document.createElement("input");
    groups.placeholder = "Без групп";
    groups.value = visitor.groups.join(", ");
    r.append(groups);
    button(r, "Изменить группы", async () => {
      await request("assign", {
        name: visitor.name,
        groups: groupNames(groups.value),
      });
      await reload();
    });
    button(r, "Отозвать доступ", async () => {
      if (confirm("Удалить учётную запись " + visitor.name + "?")) {
        await request("revoke", { name: visitor.name });
        await reload();
      }
    });
  }
}

const formControls = {
  published: "Публикация",
  menu: "Отображение в меню",
  slug: "Псевдоним",
  parent: "Родитель",
  template: "Шаблон",
  lang: "Язык",
  resource: "Тип и источник",
  seo: "Поисковое оформление",
  schedule: "Расписание",
  custom: "Произвольные поля",
};
function formFor(page) {
  const action = baseline.pages.some((p) => p.id === page.id)
    ? "update/"
    : "create/";
  const template = role + ":" + page.template;
  return (
    site.forms?.[action + template] ||
    site.forms?.[action + role] ||
    site.forms?.[template] ||
    site.forms?.[role]
  );
}
function newPageDefaults(page, copy = false) {
  const form = formFor(page);
  if (!form) return;
  const locks = form.hidden || [];
  if (!copy) {
    page.content = form.content || "";
    page.fields = { ...form.defaults };
    page.menu = !!form.menu;
  } else {
    if (locks.includes("menu")) page.menu = !!form.menu;
    if (locks.includes("schedule")) page.start = page.end = 0;
    if (locks.includes("lang")) page.lang = "";
    if (locks.includes("seo")) delete page.seo;
    if (locks.includes("resource")) {
      page.resource = { type: "document" };
      page.mirror_local = false;
      page.redirect_status = 302;
    }
    for (const k of Object.keys(page.fields)) {
      if (locks.includes("custom") && !Object.hasOwn(site.variables, k))
        delete page.fields[k];
      if (locks.includes("tv:" + k)) delete page.fields[k];
    }
    for (const [k, v] of Object.entries(form.defaults || {}))
      if (locks.includes("tv:" + k)) page.fields[k] = v;
  }
}

function switchTemplate(page, next) {
  const before = formFor(page);
  page.template = next;
  // Existing content must never be replaced with a creation default.
  if (baseline.pages.some((p) => p.id === page.id)) return;
  const after = formFor(page);
  if (before === after) return;
  if (page.content === (before?.content || ""))
    page.content = after?.content || "";
  if (page.menu === !!before?.menu) page.menu = !!after?.menu;
  for (const [k, v] of Object.entries(before?.defaults || {})) {
    if (page.fields[k] === v) delete page.fields[k];
  }
  for (const [k, v] of Object.entries(after?.defaults || {})) {
    if (!Object.hasOwn(page.fields, k)) page.fields[k] = v;
  }
  newPageDefaults(page, true);
  if (after?.hidden?.includes("published")) page.published = false;
}
let activeFieldTab;
function layoutFields(page, form) {
  const layout = form.layout || {};
  if (!Object.keys(layout).length) return;
  const root = $("#fields");
  const visible = [...root.querySelectorAll(".field")].filter(
    (el) => !el.hidden,
  );
  const groups = new Map();
  for (const el of visible) {
    const name = el.dataset.tv,
      config = Object.hasOwn(layout, name) ? layout[name] : {};
    const tabName = config.tab || "Общие";
    if (!groups.has(tabName)) groups.set(tabName, []);
    groups.get(tabName).push({ el, order: config.order || 0 });
    if (config.label) {
      el.children[0].value =
        config.label + (form.required?.includes(name) ? " *" : "");
      el.children[0].title = name;
      el.children[1].setAttribute("aria-label", config.label);
    }
  }
  const tabs = document.createElement("div");
  tabs.className = "row";
  tabs.id = "fieldTabs";
  const buttons = new Map();
  function activate(name) {
    activeFieldTab = { id: page.id, name };
    for (const [tab, items] of groups) {
      for (const { el } of items) el.hidden = tab !== name;
      const b = buttons.get(tab);
      b.classList.toggle("active", tab === name);
      b.setAttribute("aria-pressed", String(tab === name));
    }
  }
  for (const [tab, items] of groups) {
    items.sort((a, b) => a.order - b.order);
    for (const { el } of items) root.append(el);
    buttons.set(
      tab,
      button(tabs, tab, () => activate(tab)),
    );
  }
  if (groups.size > 1) {
    root.prepend(tabs);
    activate(
      activeFieldTab?.id === page.id && groups.has(activeFieldTab.name)
        ? activeFieldTab.name
        : groups.keys().next().value,
    );
  }
}
const coreFields = {
  title: "Заголовок",
  template: "Шаблон",
  parent: "Родитель",
  slug: "Псевдоним URL",
  published: "Публикация",
  menu: "В меню",
};
function coreOrder(form) {
  return [...new Set([...(form.core || []), ...Object.keys(coreFields)])];
}

function applyForm(p) {
  const initial = baseline.pages.find((original) => original.id === p.id);
  const oldForm = initial && formFor(initial);
  const form = formFor(p) || {};
  if (!oldForm && !formFor(p)) return;
  for (const [k, id] of [
    ["title", "name"],
    ["content", "content"],
  ]) {
    if (form.labels?.[k])
      $("#" + id).parentElement.firstChild.textContent = form.labels[k];
  }
  const hidden = [
    ...new Set([...(form.hidden || []), ...(oldForm?.hidden || [])]),
  ];
  for (const k of hidden) {
    if (k === "seo") $("#seoFields").hidden = true;
    else if (k === "resource") $("#resourceKind").closest(".row").hidden = true;
    else if (k === "schedule") {
      for (const el of document.querySelectorAll(
        '#editor input[type="datetime-local"]',
      ))
        el.parentElement.hidden = true;
    } else if (k === "custom") $("#field").hidden = true;
    else if (Object.hasOwn(formControls, k)) {
      const el = $("#" + k);
      if (el) el.parentElement.hidden = true;
    }
  }
  for (const field of document.querySelectorAll("#fields .field")) {
    const k = field.children[0].value;
    field.dataset.tv = k;
    field.hidden =
      hidden.includes("tv:" + k) ||
      (hidden.includes("custom") && !Object.hasOwn(site.variables, k));
    if (form.required?.includes(k)) {
      field.children[0].value = k + " *";
      field.children[1].setAttribute("aria-required", "true");
      field.title = "Обязательно для публикации";
    }
  }
  if (form.core?.length) {
    const labels = coreOrder(form)
      .map((k) => $(k === "title" ? "#name" : "#" + k)?.closest("label"))
      .filter(Boolean);
    const rows = [...document.querySelectorAll("#editor > .row")].filter(
      (row) => labels.some((label) => label.parentElement === row),
    );
    for (const [i, label] of labels.entries())
      rows[Math.floor(i / 2)].append(label);
  }
  layoutFields(p, form);
}

function routeTools(reload) {
  const panel = row("Индексация · sitemap.xml и robots.txt");
  panel.insertAdjacentHTML(
    "beforeend",
    '<select id="crawlRoot"></select><input id="crawlOrigin" placeholder="https://example.org"><textarea id="crawlRules" aria-label="robots.txt"></textarea>',
  );
  const root = $("#crawlRoot");
  for (const p of site.pages)
    if (p.id === 1 || p.domain)
      root.add(new Option(p.domain || "Основной сайт", p.id));
  root.onchange = () => {
    const c = site.crawlers?.[root.value];
    $("#crawlOrigin").value = c?.origin || "";
    $("#crawlRules").value = c?.robots ?? "User-agent: *\nDisallow: /admin";
  };
  root.onchange();
  button(panel, "Применить индексацию", () => {
    site.crawlers ??= {};
    const origin = $("#crawlOrigin").value.trim().replace(/\/$/, "");
    if (origin)
      site.crawlers[root.value] = { origin, robots: $("#crawlRules").value };
    else delete site.crawlers[root.value];
    changed();
    reload();
  });
  row(
    "Пустой адрес отключает генерацию. Строка Sitemap добавляется автоматически. После применения сохраните всё.",
  );
  site.redirects ??= {};
  site.error_pages ??= {};
  row(
    "Действующие страницы имеют приоритет. Цель должна быть опубликована и доступна на том же домене. Для применения нажмите «Сохранить всё».",
  );
  function target(r, id) {
    const select = document.createElement("select");
    select.add(new Option("Не выбрана", ""));
    for (const p of site.pages)
      if (!p.deleted && p.resource?.type !== "weblink")
        select.add(new Option("#" + p.id + " · " + p.title, p.id));
    select.value = id || "";
    r.append(select);
    return select;
  }
  for (const code of [403, 404, 500]) {
    const select = target(row("Ошибка " + code), site.error_pages[code]);
    select.onchange = () => {
      if (select.value) site.error_pages[code] = Number(select.value);
      else delete site.error_pages[code];
      changed();
    };
  }
  const r = row("Старый путь");
  r.insertAdjacentHTML(
    "beforeend",
    '<input id="oldPath" placeholder="/old/page.html"><select id="redirectCode"><option>301</option><option>302</option><option>307</option><option>308</option></select>',
  );
  const dest = target(r);
  dest.id = "redirectDest";
  button(r, "Применить", () => {
    const path = $("#oldPath").value.trim();
    if (!path.startsWith("/") || !dest.value)
      throw Error("Укажите путь и страницу");
    site.redirects[path] = {
      status: Number($("#redirectCode").value),
      target: Number(dest.value),
    };
    changed();
    reload();
  });
  for (const [path, rule] of Object.entries(site.redirects)) {
    const line = row(rule.status + " · " + path + " → #" + rule.target);
    button(line, "Изменить", () => {
      $("#oldPath").value = path;
      $("#redirectCode").value = rule.status;
      dest.value = rule.target;
    });
    button(line, "Удалить", () => {
      delete site.redirects[path];
      changed();
      reload();
    });
  }
}

function dictionaryTools(locale = "ru") {
  list.replaceChildren();
  site.dictionaries ??= {};
  row(
    "Язык страницы → базовый язык → ru. Вызов: [[%nav.home]]. Для применения нажмите «Сохранить всё».",
  );
  const line = row("Язык");
  line.insertAdjacentHTML(
    "beforeend",
    '<input id="locale" placeholder="en-gb" maxlength="16"><input id="word" placeholder="nav.home" maxlength="100"><textarea id="translation" placeholder="Перевод"></textarea>',
  );
  $("#locale").value = locale;
  const entries = Object.entries(site.dictionaries);
  button(line, "Применить", () => {
    const lang = $("#locale").value.trim().toLowerCase().replaceAll("_", "-"),
      key = $("#word").value.trim();
    if (
      !/^[a-z0-9]+(-[a-z0-9]+)*$/.test(lang) ||
      !/^[a-zA-Z0-9_.-]+$/.test(key)
    )
      throw Error("Проверьте код языка и ключ");
    const dict = Object.hasOwn(site.dictionaries, lang)
      ? site.dictionaries[lang]
      : {};
    site.dictionaries = {
      ...site.dictionaries,
      [lang]: { ...dict, [key]: $("#translation").value },
    };
    changed();
    dictionaryTools(lang);
  });
  const filter = row("Языки");
  for (const [lang] of entries)
    button(filter, lang, () => dictionaryTools(lang)).classList.toggle(
      "active",
      lang === locale,
    );
  const keys = new Set(entries.flatMap(([, dict]) => Object.keys(dict)));
  for (const key of [...keys].sort()) {
    const dict = Object.hasOwn(site.dictionaries, locale)
      ? site.dictionaries[locale]
      : {};
    const own = Object.hasOwn(dict, key);
    const r = row(key + " · " + (own ? dict[key] : "нет перевода"));
    button(r, own ? "Изменить" : "Перевести", () => {
      $("#locale").value = locale;
      $("#word").value = key;
      $("#translation").value = own ? dict[key] : "";
      $("#translation").focus();
    });
    if (own)
      button(r, "Удалить", () => {
        delete dict[key];
        if (!Object.keys(dict).length) delete site.dictionaries[locale];
        changed();
        dictionaryTools(locale);
      });
  }
}

function siteContexts(reload) {
  site.contexts ??= {};
  row(
    "Корни контекстов — главная или страницы первого уровня с доменом. Для нового контекста создаётся черновик. Сохраните всё для применения.",
  );
  const form = row("Контекст");
  form.insertAdjacentHTML(
    "beforeend",
    '<select id="contextRoot"><option value="">Новая страница</option></select><input id="contextName" placeholder="Название"><input id="contextHost" placeholder="example.org"><input id="contextLang" placeholder="Язык"><label><input id="isolated" type="checkbox">Только свои настройки</label><label><input id="disabledContext" type="checkbox">Отключён</label>',
  );
  const root = $("#contextRoot");
  for (const p of site.pages)
    if (
      (p.id === 1 || p.parent === 1) &&
      p.resource?.type !== "weblink" &&
      (!p.deleted || site.contexts[p.id])
    )
      root.add(new Option("#" + p.id + " " + p.title, p.id));
  root.onchange = () => {
    const page = site.pages.find((p) => p.id === Number(root.value)),
      ctx = site.contexts[root.value];
    $("#contextName").value = ctx?.name || page?.title || "";
    $("#contextHost").value = page?.domain || "";
    $("#contextLang").value = page?.lang || "";
    $("#isolated").checked = ctx?.isolated ?? !page;
    $("#disabledContext").checked = !!ctx?.disabled;
  };
  root.onchange();
  button(form, "Применить", () => {
    const name = $("#contextName").value.trim(),
      domain = $("#contextHost").value.trim().toLowerCase();
    if (!name || (!domain && root.value !== "1"))
      throw Error("Укажите название и домен");
    if (
      domain &&
      site.pages.some((p) => p.id !== Number(root.value) && p.domain === domain)
    )
      throw Error("Домен уже занят");
    let page = site.pages.find((p) => p.id === Number(root.value));
    if (!page) {
      const id = Math.max(...site.pages.map((p) => p.id)) + 1;
      page = {
        id,
        parent: 1,
        slug: "context-" + id,
        title: name,
        content: "",
        template: site.pages.find((p) => p.id === 1).template,
        fields: {},
        published: false,
        menu: false,
        audience: [],
      };
      site.pages.push(page);
    }
    page.domain = domain;
    page.lang = $("#contextLang").value.trim();
    site.contexts[page.id] = {
      name,
      isolated: $("#isolated").checked,
      disabled: $("#disabledContext").checked,
    };
    changed();
    draw();
    reload();
  }).id = "applyContext";
  for (const [id, c] of Object.entries(site.contexts)) {
    const p = site.pages.find((p) => p.id === Number(id));
    const r = row(
      c.name +
        " · " +
        (p?.domain || "Основной сайт") +
        (c.disabled ? " · отключён" : ""),
    );
    button(r, "Изменить", () => {
      root.value = id;
      root.onchange();
    });
    if (p) {
      button(r, "Настройки", () => contextTools(p));
      button(r, "К странице", () => {
        panel.close();
        key = p.id;
        tab = "pages";
        draw();
      });
    }
    button(r, "Снять профиль", () => {
      if (
        !confirm(
          "Домен и страницы сохранятся. Отключение и изоляция настроек будут сняты. Продолжить?",
        )
      )
        return;
      delete site.contexts[id];
      changed();
      reload();
    });
  }
}
function translationTools(p) {
  workspacePanel("Переводы · " + p.title);
  const pages = site.pages.filter((x) => !x.deleted && !x.restricted),
    byId = new Map(pages.map((x) => [x.id, x]));
  function lang(x) {
    while (x && !x.lang && !x.domain && x.id !== 1) x = byId.get(x.parent);
    return (x?.lang || "ru").toLowerCase().replaceAll("_", "-");
  }
  const group = p.fields.translation;
  const members = group
    ? pages.filter((x) => x.fields.translation === group)
    : [p];
  const used = new Set(members.map(lang));
  const options = pages.filter((x) => !used.has(lang(x)));
  const missing = [...new Set(options.map(lang))];
  row(
    "Язык: " +
      lang(p) +
      " · отсутствуют: " +
      (missing.join(", ") || "нет") +
      ". Сохраните весь сайт после изменений.",
  );
  function link(x) {
    const id = group || "tr-" + crypto.randomUUID();
    p.fields.translation = id;
    x.fields.translation = id;
    changed();
    panel.close();
    draw();
    translationTools(p);
  }
  for (const x of members) {
    const line = row(
      lang(x) +
        " · #" +
        x.id +
        " " +
        x.title +
        (x.published ? "" : " · черновик"),
    );
    if (x !== p)
      button(line, "Открыть", () => {
        panel.close();
        key = x.id;
        draw();
      });
    if (group)
      button(line, "Отвязать", () => {
        delete x.fields.translation;
        changed();
        panel.close();
        draw();
        translationTools(p);
      });
  }
  for (const create of [false, true]) {
    const line = row(create ? "Родитель нового перевода" : "Готовый перевод");
    const select = document.createElement("select");
    select.id = create ? "translationParent" : "translationTarget";
    line.append(select);
    for (const x of options)
      if (create || !x.fields.translation)
        select.add(new Option(lang(x) + " · #" + x.id + " " + x.title, x.id));
    button(line, create ? "Создать черновик" : "Связать", () => {
      const target = byId.get(+select.value);
      if (!target) return;
      if (!create) return link(target);
      if (
        !confirm(
          "Скопировать текст и поля в другую ветку? Проверьте унаследованные права перед публикацией.",
        )
      )
        return;
      const id = Math.max(...site.pages.map((x) => x.id)) + 1;
      const copy = {
        ...structuredClone(p),
        id,
        parent: target.id,
        slug: "translation-" + id,
        lang: "",
        domain: "",
        published: false,
        start: 0,
        end: 0,
        menu: false,
        seo: {},
      };
      site.pages.push(copy);
      link(copy);
    }).disabled =
      !select.length ||
      (create && (p.resource?.type || "document") !== "document");
  }
}
function preferenceTools(reload) {
  const specs = (site.setting_specs ??= {});
  const header = row(
    "Публичные значения [[++ключ]]. Не храните здесь пароли или ключи доступа.",
  );
  header.insertAdjacentHTML(
    "beforeend",
    '<input id="prefKey" placeholder="Ключ"><input id="prefGroup" placeholder="Группа"><input id="prefLabel" placeholder="Подпись"><select id="prefKind"><option value="text">Строка</option><option value="textarea">Текст</option><option value="number">Число</option><option value="checkbox">Флажок</option><option value="date">Дата</option><option value="color">Цвет</option><option value="image">Изображение</option></select><label><input id="prefRequired" type="checkbox"> Обязательно</label>',
  );
  button(header, "Настроить", () => {
    const k = $("#prefKey").value.trim();
    if (!/^[a-zA-Z0-9_-]+$/.test(k) || k in Object.prototype)
      throw Error("Проверьте ключ");
    specs[k] = {
      group: $("#prefGroup").value.trim() || "Общие",
      label: $("#prefLabel").value.trim() || k,
      kind: $("#prefKind").value,
      required: $("#prefRequired").checked,
    };
    site.settings[k] ??= specs[k].kind === "checkbox" ? "0" : "";
    changed();
    reload();
  }).id = "applyPref";
  let last = "";
  for (const [key, s] of Object.entries(specs).sort((a, b) =>
    a[1].group.localeCompare(b[1].group, "ru"),
  )) {
    if (last !== s.group) {
      last = s.group;
      const h = document.createElement("h3");
      h.textContent = last;
      list.append(h);
    }
    const line = row(
      s.label + (s.required ? " *" : "") + " · [[++" + key + "]]",
    );
    if (s.kind === "image") {
      const input = document.createElement("input");
      input.value = site.settings[key] || "";
      input.placeholder = "/media/1";
      input.oninput = () => {
        site.settings[key] = input.value;
        changed();
      };
      line.append(input);
      button(line, "Выбрать", async () => {
        const files = await action("media");
        list.replaceChildren();
        button(row("Изображения"), "Назад", reload);
        for (const f of files)
          button(row(f.name), "Выбрать", () => {
            site.settings[key] = "/media/" + f.id;
            changed();
            reload();
          });
      });
    } else
      line.append(
        tvControl({ fields: site.settings }, key, {
          kind: s.kind,
          options: [],
        }),
      );
    button(line, "Свойства", () => {
      $("#prefKey").value = key;
      $("#prefGroup").value = s.group;
      $("#prefLabel").value = s.label;
      $("#prefRequired").checked = s.required;
      $("#prefKind").value = s.kind;
      $("#prefKey").focus();
    });
    button(line, "Снять тип", () => {
      delete specs[key];
      changed();
      reload();
    });
  }
}
function contextTools(page) {
  if (!panel.open) workspacePanel("Настройки ветки · #" + page.id);
  list.replaceChildren();
  row(
    "Значения действуют с этой страницы и ниже. Пустое значение заменяет родительское. Для применения нажмите «Сохранить всё».",
  );
  const settings = site.context_settings || {};
  const values = new Map(Object.entries(settings[page.id] || {}));
  const inherited = new Map(
    Object.entries(site.settings || {}).map(([k, v]) => [
      k,
      { v, source: "Сайт" },
    ]),
  );
  let parent = site.pages.find((p) => p.id === page.parent);
  const chain = [];
  while (parent && !chain.includes(parent)) {
    chain.unshift(parent);
    parent = site.pages.find((p) => p.id === parent.parent);
  }
  for (const p of chain) {
    if (site.contexts?.[p.id]?.isolated) inherited.clear();
    for (const [k, v] of Object.entries(settings[p.id] || {}))
      inherited.set(k, { v, source: "#" + p.id });
  }
  if (site.contexts?.[page.id]?.isolated) inherited.clear();
  const line = row("Ключ и значение");
  line.insertAdjacentHTML(
    "beforeend",
    '<input id="contextKey" placeholder="site_name"><input id="contextValue" placeholder="Значение">',
  );
  function update() {
    site.context_settings ??= {};
    if (values.size)
      site.context_settings[page.id] = Object.fromEntries(values);
    else delete site.context_settings[page.id];
    changed();
    contextTools(page);
  }
  button(line, "Применить", () => {
    const k = $("#contextKey").value.trim();
    if (!/^[A-Za-z0-9_-]+$/.test(k))
      throw Error("Укажите ключ латиницей без пробелов");
    values.set(k, $("#contextValue").value);
    update();
  });
  for (const k of new Set([...values.keys(), ...inherited.keys()])) {
    const own = values.has(k);
    const v = own ? values.get(k) : inherited.get(k).v;
    const r = row(
      "[[++" +
        k +
        "]] · " +
        (own ? "здесь" : inherited.get(k).source) +
        " · " +
        v,
    );
    button(r, own ? "Изменить" : "Переопределить", () => {
      $("#contextKey").value = k;
      $("#contextValue").value = v;
    });
    if (own)
      button(r, "Наследовать", () => {
        values.delete(k);
        update();
      });
  }
}

function workspaceBuilder() {
  const profiles = (site.workspaces ??= {});
  const roles = document.createElement("select"),
    pick = document.createElement("select"),
    area = document.createElement("div");
  for (const name of [
    "admin",
    "editor",
    "viewer",
    ...Object.keys(site.policies || {}),
  ])
    roles.add(new Option(name, name));
  const names = new Map(
    [...document.querySelectorAll("#tools [data-tool]")]
      .filter((b) => b.dataset.tool !== "workspaces")
      .map((b) => [b.dataset.tool, b.textContent]),
  );
  const line = row(
    "Быстрый доступ по ролям · до 10 инструментов. Недоступные действия не появятся.",
  );
  roles.id = "workspaceRole";
  pick.id = "workspaceTool";
  line.append(roles, pick);
  list.append(area);
  let entries = [];
  function render() {
    area.replaceChildren();
    pick.replaceChildren();
    for (const [key, text] of names)
      if (!entries.includes(key)) pick.add(new Option(text, key));
    entries.forEach((key, i) => {
      const item = document.createElement("div");
      item.className = "row";
      item.textContent = names.get(key);
      area.append(item);
      button(item, "Выше", () => {
        [entries[i], entries[i - 1]] = [entries[i - 1], entries[i]];
        render();
      }).disabled = !i;
      button(item, "Убрать", () => {
        entries.splice(i, 1);
        render();
      });
    });
  }
  roles.onchange = () => {
    entries = Object.hasOwn(profiles, roles.value)
      ? [...profiles[roles.value]]
      : [];
    render();
  };
  roles.onchange();
  button(line, "Добавить", () => {
    if (entries.length >= 10) throw Error("До 10 инструментов");
    if (pick.value) entries.push(pick.value);
    render();
  });
  button(list, "Применить для роли", () => {
    if (entries.length) profiles[roles.value] = [...entries];
    else delete profiles[roles.value];
    changed();
    permissions();
    statusText("Сохраните весь сайт для применения рабочего пространства.");
  });
}

function sortableProfile(area, done) {
  let source = null;
  for (const line of area.children) {
    line.draggable = true;
    line.title = "Перетащите на другую строку";
    line.ondragstart = (e) => {
      source = line;
      e.dataTransfer.effectAllowed = "move";
      e.dataTransfer.setData("text/plain", "profile-row");
    };
    line.ondragend = () => {
      source = null;
    };
    line.ondragover = (e) => {
      if (source && source !== line) e.preventDefault();
    };
    line.ondrop = (e) => {
      if (!source || source === line) return;
      e.preventDefault();
      const rows = [...area.children],
        from = rows.indexOf(source),
        to = rows.indexOf(line);
      if (from >= 0 && to >= 0) done(from, to);
      source = null;
    };
  }
}
function formTools() {
  site.forms ??= {};
  list.innerHTML = `<p>Для какой команды настроить редактор? Сначала ищется форма действия для шаблона, затем для всей роли. Если их нет, используется общая форма шаблона или роли. Правила не складываются. Скрытые поля нельзя изменить при сохранении.</p>
 <div class="row"><label>Роль<select id="profileRole"></select></label>
 <label>Действие<select id="profileAction"><option value="">Оба действия</option><option value="create/">Создание</option><option value="update/">Редактирование</option></select></label>
 <label>Шаблон<select id="profileTemplate"><option value="">Все шаблоны</option></select></label></div>
 <div class="row"><label>Подпись заголовка<input id="titleLabel" placeholder="Заголовок" maxlength="80"></label><label>Подпись текста<input id="contentLabel" placeholder="Содержимое" maxlength="80"></label></div>
 <label>Начальный текст новых страниц<textarea id="initialContent"></textarea></label>
 <label><input id="initialMenu" type="checkbox"> Новые страницы показывать в меню</label>
 <h3>Порядок основных полей</h3><div id="coreOrder"></div>
 <h3>Скрыть и заблокировать</h3><div id="hiddenFields"></div>
 <h3>Дополнительные поля</h3><p>Поля без вкладки попадают в «Общие». Порядок внутри вкладки — от 0 до 65535. Подпись не меняет имя TV.</p><div id="tvRules"></div><div class="row" id="profileActions"></div><small id="profileNote"></small>`;
  const roles = $("#profileRole"),
    templates = $("#profileTemplate");
  roles.add(new Option("Редактор", "editor"));
  for (const [name, policy] of Object.entries(site.policies || {}))
    if (policy.grants.includes("edit")) roles.add(new Option(name, name));
  for (const template of Object.keys(site.templates))
    templates.add(new Option(template, template));
  const ref = () =>
    $("#profileAction").value +
    roles.value +
    (templates.value ? ":" + templates.value : "");
  const locks = {};
  for (const [key, text] of Object.entries(formControls)) {
    const label = document.createElement("label"),
      box = document.createElement("input");
    box.type = "checkbox";
    box.value = key;
    label.append(box, text);
    $("#hiddenFields").append(label);
    locks[key] = box;
  }
  let tvRules = [],
    orderFields = [];
  function renderOrder() {
    const area = $("#coreOrder");
    area.replaceChildren();
    orderFields.forEach((key, i) => {
      const line = document.createElement("div");
      line.className = "row";
      line.textContent = coreFields[key];
      area.append(line);
      for (const delta of [-1, 1]) {
        const direction = delta < 0 ? "Вверх" : "Вниз";
        const b = button(line, direction, () => {
          const next = i + delta;
          [orderFields[next], orderFields[i]] = [
            orderFields[i],
            orderFields[next],
          ];
          renderOrder();
        });
        b.disabled = i + delta < 0 || i + delta >= orderFields.length;
        b.setAttribute("aria-label", direction + " · " + coreFields[key]);
      }
    });
    sortableProfile(area, (from, to) => {
      orderFields.splice(to, 0, orderFields.splice(from, 1)[0]);
      renderOrder();
    });
  }
  function loadForm() {
    const form = site.forms[ref()] || {};
    orderFields = coreOrder(form);
    renderOrder();
    const editing = $("#profileAction").value === "update/";
    $("#initialContent").closest("label").hidden = editing;
    $("#initialMenu").closest("label").hidden = editing;
    $("#titleLabel").value = form.labels?.title || "";
    $("#contentLabel").value = form.labels?.content || "";
    $("#initialContent").value = form.content || "";
    $("#initialMenu").checked = !!form.menu;
    for (const [name, box] of Object.entries(locks))
      box.checked = !!form.hidden?.includes(name);
    $("#tvRules").replaceChildren();
    tvRules = [];
    for (const [name, tv] of Object.entries(site.variables || {})) {
      if (templates.value && tv.template && tv.template !== templates.value)
        continue;
      const line = document.createElement("div");
      line.className = "row";
      line.innerHTML =
        '<b></b><input placeholder="По умолчанию"><label><input type="checkbox"> Скрыть</label><label><input type="checkbox"> Обязательно</label>';
      line.querySelector("b").textContent = name;
      const [value, hidden, required] = line.querySelectorAll("input");
      value.value = form.defaults?.[name] || "";
      hidden.checked = !!form.hidden?.includes("tv:" + name);
      required.checked = !!form.required?.includes(name);
      hidden.onchange = () => {
        if (hidden.checked) required.checked = false;
      };
      required.onchange = () => {
        if (required.checked) hidden.checked = false;
      };
      const place = Object.hasOwn(form.layout || {}, name)
        ? form.layout[name]
        : {};
      const inputs = document.createElement("div");
      inputs.className = "row";
      inputs.innerHTML =
        '<input placeholder="Подпись" maxlength="80"><input placeholder="Вкладка" maxlength="48"><input type="number" placeholder="Порядок" min="0" max="65535">';
      const [label, tab, order] = inputs.children;
      label.value = place.label || "";
      tab.value = place.tab || "";
      order.value = place.order ?? "";
      line.append(inputs);
      tvRules.push({ line, name, value, hidden, required, label, tab, order });
      $("#tvRules").append(line);
    }
    const area = $("#tvRules");
    tvRules.sort((a, b) => Number(a.order.value) - Number(b.order.value));
    for (const entry of tvRules) area.append(entry.line);
    sortableProfile(area, (from, to) => {
      tvRules.splice(to, 0, tvRules.splice(from, 1)[0]);
      tvRules.forEach(({ line, order }, index) => {
        order.value = index + 1;
        area.append(line);
      });
    });
    if (!tvRules.length)
      $("#tvRules").textContent = "Нет полей TV для выбранного шаблона.";
    $("#profileNote").textContent = site.forms[ref()]
      ? "Открыта существующая форма"
      : "Отдельная форма не задана";
  }
  $("#profileAction").onchange = roles.onchange = templates.onchange = loadForm;
  loadForm();
  button($("#profileActions"), "Применить", () => {
    const form = {
      labels: {
        title: $("#titleLabel").value.trim(),
        content: $("#contentLabel").value.trim(),
      },
      menu: $("#initialMenu").checked,
      content: $("#initialContent").value,
      hidden: Object.keys(locks).filter((k) => locks[k].checked),
      core: [...orderFields],
      defaults: {},
      required: [],
      layout: {},
    };
    for (const {
      name,
      value,
      hidden,
      required,
      label,
      tab,
      order,
    } of tvRules) {
      if (!order.checkValidity())
        throw Error("Порядок: целое число от 0 до 65535");
      if (label.value.trim() || tab.value.trim() || order.value)
        form.layout[name] = {
          label: label.value.trim(),
          tab: tab.value.trim(),
          order: Number(order.value),
        };
      if (value.value) form.defaults[name] = value.value;
      if (hidden.checked) form.hidden.push("tv:" + name);
      if (required.checked) form.required.push(name);
    }
    site.forms[ref()] = form;
    changed();
    $("#profileNote").textContent =
      "Применено в редакторе. Нажмите «Сохранить всё».";
  });
  button($("#profileActions"), "Сбросить", () => {
    delete site.forms[ref()];
    changed();
    loadForm();
    $("#profileNote").textContent =
      "Для завершения сброса нажмите «Сохранить всё».";
  });
}
