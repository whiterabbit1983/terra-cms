const formControls = {
  published: "@@publication@@",
  menu: "@@menu_visibility@@",
  slug: "@@alias@@",
  parent: "@@parent@@",
  template: "@@template@@",
  lang: "@@language@@",
  resource: "@@type_and_source@@",
  seo: "@@search_appearance@@",
  schedule: "@@schedule@@",
  custom: "@@custom_fields@@",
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
    const tabName = config.tab || "@@general@@";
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
  title: "@@title@@",
  template: "@@template@@",
  parent: "@@parent@@",
  slug: "@@alias@@ URL",
  published: "@@publication@@",
  menu: "@@in_menu@@",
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
      field.title = "@@required_for_publication@@";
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
