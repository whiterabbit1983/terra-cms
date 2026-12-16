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
