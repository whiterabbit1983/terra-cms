// Generate only for new pages created with Add. Manual edits always win.
const slugDrafts = new WeakSet();
function orphanCandidates(snapshot, report) {
  const docs = seoDocuments(snapshot, report),
    paths = new Map(docs.map(({ p, path }) => [path, p.id])),
    incoming = new Set(),
    visited = new Map(),
    menus = new Map();
  let budget = 16000000;
  function scan(source, host, id, markup) {
    if (typeof source !== "string") return;
    budget -= source.length;
    if (budget < 0) throw Error("Слишком большой объём проверки ссылок");
    for (const m of source.matchAll(
      /\bhref\s*=\s*["'](\/(?!\/)[^"'\s]*)["']|(?<!!)\[[^\[\]\n]*\]\((\/(?!\/)[^\s)]*)/gi,
    )) {
      const target = paths.get(host + (m[1] || m[2]).split(/[?#]/)[0]);
      if (target && target !== id) incoming.add(target);
    }
    if (!markup) return;
    for (const m of source.matchAll(/\[\[!?~(\d+)\b/g))
      if (+m[1] !== id) incoming.add(+m[1]);
    if (/\[\[!?Menu(?:\?|\]\])/.test(source)) {
      if (!menus.has(host)) menus.set(host, new Set());
      menus.get(host).add(id);
    }
  }
  for (const { p, host } of docs) {
    scan(p.content, host, p.id, false);
    const queue = [["templates", p.template]];
    while (queue.length) {
      const [kind, name] = queue.pop(),
        key = JSON.stringify([host, kind, name]);
      if (!visited.has(key)) visited.set(key, new Set());
      const refs = visited.get(key);
      if (refs.has(p.id) || refs.size === 2) continue;
      refs.add(p.id);
      const source = snapshot[kind]?.[name];
      if (typeof source !== "string") continue;
      scan(source, host, p.id, true);
      for (const m of source.matchAll(/\[\[!?\$([\w-]+)/g))
        queue.push(["chunks", m[1]]);
    }
  }
  return docs.filter(
    ({ p, path, host }) =>
      path !== host + "/" &&
      !incoming.has(p.id) &&
      !(
        p.menu &&
        menus.has(host) &&
        (menus.get(host).size > 1 || !menus.get(host).has(p.id))
      ),
  );
}
function seoDocuments(snapshot, report) {
  if (report.version !== snapshot.version)
    throw Error("Версия изменилась. Обновите страницу.");
  const paths = new Map(
    report.routes
      .filter(([, path, seen]) => path && seen)
      .map(([id, path]) => [id, path]),
  );
  return snapshot.pages
    .filter(
      (p) =>
        paths.has(p.id) &&
        !p.deleted &&
        (p.resource?.type || "document") === "document" &&
        (!p.format || ["html", "default"].includes(p.format)) &&
        !p.suffix,
    )
    .map((p) => ({
      p,
      path: paths.get(p.id),
      host: paths.get(p.id).match(/^\/\/[^/]+/)?.[0] || "",
    }));
}
function seoDuplicates(snapshot, report) {
  const groups = new Map();
  for (const { p, host } of seoDocuments(snapshot, report)) {
    if (p.seo?.noindex) continue;
    for (const [field, value] of [
      ["title", p.seo?.title || p.title],
      ["description", p.seo?.description || ""],
    ]) {
      const text = value
        .normalize("NFC")
        .trim()
        .replace(/\s+/g, " ")
        .toLowerCase();
      if (!text) continue;
      const key = JSON.stringify([host, field, text]);
      if (!groups.has(key)) groups.set(key, { host, field, text, ids: [] });
      groups.get(key).ids.push(p.id);
    }
  }
  return [...groups.values()]
    .filter((g) => g.ids.length > 1)
    .sort((a, b) => b.ids.length - a.ids.length);
}
function inspectSeo(id) {
  panel.close();
  tab = "pages";
  key = id;
  $("#filter").value = "";
  draw();
  $("#seoFields").open = true;
  $("#seoFields").scrollIntoView();
}
async function discoveryPanel(mode) {
  if (dirty) throw Error("Сохраните изменения перед проверкой");
  const report = await action("link_audit");
  if (dirty || !panel.open || !$("#seoDuplicates")) return;
  if (mode === "orphans") {
    const candidates = orphanCandidates(site, report);
    workspacePanel("Без входящих ссылок");
    row(
      "Кандидатов: " +
        candidates.length +
        " · первые 250. Проверяются явные ссылки и меню. Динамические списки, внешние источники и условия могут изменить результат.",
    );
    for (const { p, path } of candidates.slice(0, 250))
      button(row("#" + p.id + " · " + p.title + " · " + path), "Открыть", () =>
        inspectSeo(p.id),
      );
    return;
  }
  const groups = seoDuplicates(site, report);
  workspacePanel("Повторы SEO");
  row(
    "Групп: " +
      groups.length +
      " · до 100 групп и 20 адресов в каждой. Публичные HTML-документы без noindex; сравниваются поля, не вывод шаблонов.",
  );
  for (const g of groups.slice(0, 100)) {
    const r = row(
      (g.host || "/") +
        " · " +
        g.field +
        " × " +
        g.ids.length +
        " · " +
        g.text.slice(0, 180),
    );
    for (const id of g.ids.slice(0, 20))
      button(r, "#" + id, () => inspectSeo(id));
  }
}
function snippetData(snapshot, page) {
  const meta = page.seo || {},
    parts = [];
  let p = page;
  while (p && p.id !== 1 && !p.domain && parts.length < 33) {
    parts.unshift(p.slug);
    p = snapshot.pages.find((q) => q.id === p.parent);
  }
  const prefix =
    snapshot.crawlers?.[p?.id]?.origin || (p?.domain ? "//" + p.domain : "");
  const suffix =
    page.suffix ||
    (page.format && page.format !== "default" ? "." + page.format : "");
  return {
    title: meta.title || page.title,
    description: meta.description || "",
    url: meta.canonical || prefix + "/" + parts.join("/") + suffix,
  };
}
function snippetPreview(seo, p) {
  const card = document.createElement("section");
  card.id = "snippetPreview";
  card.style.cssText =
    "padding:1em;overflow-wrap:anywhere;border:1px solid currentColor";
  const url = document.createElement("small"),
    title = document.createElement("h3"),
    copy = document.createElement("p"),
    note = document.createElement("small");
  card.append(url, title, copy, note);
  seo.append(card);
  function render() {
    const s = snippetData(site, p);
    const clip = (v, n) =>
      [...v].length > n ? [...v].slice(0, n).join("") + "…" : v;
    title.textContent = clip(s.title, 60);
    url.textContent = s.url;
    copy.textContent = clip(s.description, 160) || "Нет SEO-описания";
    note.textContent =
      (p.seo?.noindex ? "noindex · " : "") +
      "Пример выдачи · символов: " +
      [...s.title].length +
      " / " +
      [...s.description].length;
  }
  for (const el of [seo, $("#name"), $("#slug")])
    el?.addEventListener("input", render);
  seo.ontoggle = render;
  render();
}
function seoPlan(snapshot, changes) {
  const next = structuredClone(snapshot),
    byId = new Map(next.pages.map((p) => [p.id, p]));
  if (!changes.size || changes.size > 100)
    throw Error("Измените от 1 до 100 страниц");
  for (const [id, { title, description }] of changes) {
    const p = byId.get(id);
    if (
      !p ||
      p.deleted ||
      typeof title !== "string" ||
      typeof description !== "string" ||
      [...title].length > 180 ||
      [...description].length > 500
    )
      throw Error("Проверьте страницу #" + id);
    p.seo = { ...p.seo, title, description };
  }
  return next;
}
function seoPanel() {
  if (dirty) throw Error("Сначала сохраните все изменения");
  workspacePanel("SEO · пакетное изменение");
  const pages = site.pages.filter((p) => !p.deleted),
    edits = new Map(),
    original = site,
    version = site.version;
  const bar = row("До 100 изменений · пустое поле удаляет значение"),
    term = document.createElement("input"),
    missing = document.createElement("input"),
    count = document.createElement("span"),
    box = document.createElement("div");
  missing.type = "checkbox";
  term.placeholder = "Заголовок или #ID";
  bar.append(term, missing, "Без описания", count);
  let offset = 0;
  button(bar, "←", () => {
    offset = Math.max(0, offset - 20);
    render();
  });
  button(bar, "→", () => {
    offset += 20;
    render();
  });
  const review = button(list, "Проверить изменения", async () => {
    const next = seoPlan(original, edits);
    const summary = next.pages
      .filter((p) => edits.has(p.id))
      .map(
        (p) =>
          "#" +
          p.id +
          " · " +
          p.title +
          " → " +
          (p.seo.title || "—") +
          " / " +
          (p.seo.description || "—"),
      )
      .join("\n");
    if (!confirm("Поместить изменения в редактор без публикации?\n" + summary))
      return;
    list.inert = true;
    try {
      await api("preflight", next);
      if (
        !review.isConnected ||
        !panel.open ||
        site !== original ||
        site.version !== version ||
        dirty
      )
        return;
      site = next;
      changed();
      panel.close();
      draw();
      statusText("SEO подготовлено. Сохраните всё.");
    } finally {
      list.inert = false;
    }
  });
  review.id = "reviewSeo";
  list.append(box);
  function render() {
    const q = term.value.trim().toLowerCase();
    const found = pages.filter(
      (p) =>
        (!missing.checked || !p.seo?.description?.trim()) &&
        (!q || "#" + p.id === q || p.title.toLowerCase().includes(q)),
    );
    if (offset >= found.length)
      offset = Math.max(0, Math.floor((found.length - 1) / 20) * 20);
    const totals = () =>
      (count.textContent =
        "Найдено: " + found.length + " · изменено: " + edits.size);
    totals();
    box.replaceChildren();
    for (const p of found.slice(offset, offset + 20)) {
      const r = row(
        "#" + p.id + " · " + p.title + (p.published ? "" : " · черновик"),
      );
      box.append(r);
      const values = edits.get(p.id) || {
        title: p.seo?.title || "",
        description: p.seo?.description || "",
      };
      for (const k of ["title", "description"]) {
        const input = document.createElement(
          k === "title" ? "input" : "textarea",
        );
        input.value = values[k];
        input.dataset.seoEdit = k + "-" + p.id;
        input.placeholder = k === "title" ? "SEO-заголовок" : "SEO-описание";
        input.oninput = () => {
          values[k] = input.value;
          if (
            ["title", "description"].every(
              (f) => values[f] === (p.seo?.[f] || ""),
            )
          )
            edits.delete(p.id);
          else edits.set(p.id, values);
          totals();
        };
        r.append(input);
      }
    }
  }
  term.oninput = missing.onchange = () => {
    offset = 0;
    render();
  };
  render();
}
function slugControls() {
  const rules = site.slug_rules || {
    enabled: true,
    separator: "-",
    length: 72,
    append_id: false,
  };
  const r = row("Новые страницы · адрес по заголовку");
  r.insertAdjacentHTML(
    "beforeend",
    '<label><input id="autoSlug" type="checkbox"> Включить</label><select aria-label="Разделитель" id="slugSeparator"><option>-</option><option>_</option></select><label>Основа<input id="slugLength" type="number" min="12" max="96"></label><label><input type="checkbox" id="slugId"> Добавить ID</label>',
  );
  r.insertAdjacentHTML(
    "beforeend",
    '<label><input id="rememberUrls" type="checkbox"> 301 для прежних адресов основного сайта</label>',
  );
  $("#rememberUrls").checked = !!rules.remember;
  $("#autoSlug").checked = rules.enabled;
  $("#slugSeparator").value = rules.separator;
  $("#slugLength").value = rules.length;
  $("#slugId").checked = rules.append_id;
  button(r, "Применить правила URL", () => {
    site.slug_rules = {
      remember: $("#rememberUrls").checked,
      enabled: $("#autoSlug").checked,
      separator: $("#slugSeparator").value,
      length: Number($("#slugLength").value),
      append_id: $("#slugId").checked,
    };
    changed();
    statusText("Правила изменены. Сохраните всё.");
  });
}
function proposedSlug(
  title,
  page,
  pages,
  { separator = "-", length = 72, append_id = false } = {},
) {
  const letters = "абвгдеёжзийклмнопрстуфхцчшщъыьэюяіїєґ";
  const latin =
    "a b v g d e yo zh z i y k l m n o p r s t u f kh ts ch sh shch - y - e yu ya i yi ye g".split(
      " ",
    );
  const text = Array.from(
    title.slice(0, 512).normalize("NFC").toLowerCase(),
    (c) => {
      const i = letters.indexOf(c);
      return i < 0 ? c : latin[i] === "-" ? "" : latin[i];
    },
  )
    .join("")
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "");
  const stem = text
    .replace(/[^a-z0-9]+/g, "-")
    .slice(0, length)
    .replace(/^-+|-+$/g, "")
    .replaceAll("-", separator);
  const base =
    (stem || "page") + (!stem || append_id ? separator + page.id : "");
  const taken = new Set(["admin", "account", "media", "files"]);
  for (const p of pages)
    if (p.parent === page.parent && p.id !== page.id) taken.add(p.slug);
  let result = base;
  for (let i = 2; taken.has(result); i++) result = base + separator + i;
  return result;
}
function updateNewSlug(page, key) {
  if (key === "slug") slugDrafts.delete(page);
  if (
    (key === "title" || key === "parent") &&
    site.slug_rules?.enabled !== false &&
    slugDrafts.has(page) &&
    !baseline.pages.some((p) => p.id === page.id) &&
    !formFor(page)?.hidden?.includes("slug")
  ) {
    page.slug = proposedSlug(page.title, page, site.pages, site.slug_rules);
    $("#slug").value = page.slug;
  }
}
