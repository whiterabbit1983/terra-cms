// Revisions are loaded into the editor; applying one never publishes by itself.
function compareStored(page, left, right, a, b) {
  list.replaceChildren();
  button(list, "← Все версии", () => pageVersions(page));
  row("Сравнение №" + a + " → №" + b + " · только чтение");
  const keys = new Set([...Object.keys(left), ...Object.keys(right)]);
  let count = 0;
  for (const key of keys) {
    if (JSON.stringify(left[key]) === JSON.stringify(right[key])) continue;
    count++;
    row(key);
    if (key === "content") {
      const lines = document.createElement("section");
      list.append(lines);
      showChanges(lines, left.content, right.content);
    }
    for (const [n, version] of [
      [a, left],
      [b, right],
    ]) {
      const pre = document.createElement("pre"),
        value = version[key];
      pre.textContent =
        "№" +
        n +
        " · " +
        (value === undefined
          ? "(отсутствует)"
          : typeof value === "string"
            ? value
            : JSON.stringify(value, null, 2));
      list.append(pre);
    }
  }
  if (!count) row("Различий нет");
}
async function pageVersions(page, before, first = null) {
  if (!panel.open) workspacePanel("Версии страницы · #" + page.id);
  list.replaceChildren();
  const revisions = await action("page_history", { id: page.id, before });
  if (!revisions.length) row("Более ранних версий нет.");
  if (first !== null)
    button(list, "Снять выбор №" + first, () => pageVersions(page, before));
  if (before)
    button(list, "К последним версиям", () =>
      pageVersions(page, undefined, first),
    );
  for (const entry of revisions) {
    const r = row(
      "№ " + entry.version + " · " + entry.author + " · " + entry.created,
    );
    if (
      page.published &&
      !page.deleted &&
      (page.resource?.type || "document") === "document"
    )
      button(r, "Подготовить откат", async () => {
        const state = JSON.parse(
          await api("editorial", { action: "read", page: page.id }),
        );
        if (state.draft) throw Error("У документа уже есть рабочая версия");
        if (
          !confirm(
            "Скопировать заголовок и текст версии №" +
              entry.version +
              " в общий черновик? Они станут доступны редакторам документа. Для публикации нужно согласование.",
          )
        )
          return;
        await api("editorial", {
          action: "rollback",
          page: page.id,
          base: state.live.base,
          revision: entry.version,
        });
        await editorial(page.id);
      });
    if (first === null)
      button(r, "Выбрать №" + entry.version, () =>
        pageVersions(page, before, entry.version),
      );
    else if (first !== entry.version)
      button(r, "Сопоставить с №" + entry.version, async () => {
        const [a, b] = await Promise.all(
          [first, entry.version].map((version) =>
            action("page_revision", { id: page.id, version }),
          ),
        );
        if (r.isConnected) compareStored(page, a, b, first, entry.version);
      });
    button(r, "Сравнить", async () => {
      const old = await action("page_revision", {
        id: page.id,
        version: entry.version,
      });
      compareRevision(page, old, entry.version);
    });
  }
  if (revisions.length === 25)
    button(list, "Раньше →", () =>
      pageVersions(page, revisions.at(-1).version, first),
    );
}

function compareRevision(page, old, version, back = null) {
  list.replaceChildren();
  button(
    list,
    back ? "← Автокопии" : "← Все версии",
    back || (() => pageVersions(page)),
  );
  row(
    (back ? "Автокопия на основе версии №" : "Версия №") +
      version +
      " и открытая страница. Отметьте поля для восстановления. Доступ, адрес, родитель и публикация сохраняются.",
  );
  const labels = {
    title: "Заголовок",
    content: "Содержимое",
    fields: "Дополнительные поля",
    template: "Шаблон",
    resource: "Тип и источник",
    menu: "В меню",
    lang: "Язык",
  };
  const changes = [];
  for (const [key, label] of Object.entries(labels)) {
    if (!Object.hasOwn(old, key)) continue;
    if (JSON.stringify(old[key]) === JSON.stringify(page[key])) continue;
    const r = row(label),
      check = document.createElement("input");
    check.type = "checkbox";
    check.checked = true;
    check.setAttribute("aria-label", label);
    r.prepend(check);
    changes.push({ key, check });
    for (const [title, value] of [
      ["Было", old[key]],
      ["Сейчас", page[key]],
    ]) {
      const text = document.createElement("pre");
      text.textContent =
        title +
        ": " +
        (typeof value === "string" ? value : JSON.stringify(value, null, 2));
      list.append(text);
    }
  }
  if (!changes.length) {
    row("В восстанавливаемых полях нет отличий.");
    return;
  }
  button(list, "Вернуть выбранное в редактор", () => {
    if (!changes.some((c) => c.check.checked)) throw Error("Выберите поля");
    const patch = Object.fromEntries(
      changes.filter((c) => c.check.checked).map((c) => [c.key, old[c.key]]),
    );
    if (patch.template && !Object.hasOwn(site.templates, patch.template))
      throw Error(
        "Старого шаблона больше нет. Снимите отметку с поля «Шаблон».",
      );
    Object.assign(page, patch);
    openPage(page.id);
    statusText(
      "Загружены поля версии №" + version + ". Проверьте и сохраните страницу.",
    );
  }).id = "applyRevision";
  list.children[1].after($("#applyRevision"));
  panel.scrollTop = 0;
}
