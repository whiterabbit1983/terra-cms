// Revisions are loaded into the editor; applying one never publishes by itself.
async function pageVersions(page, before) {
  if (!panel.open) workspacePanel("Версии страницы · #" + page.id);
  list.replaceChildren();
  const revisions = await action("page_history", { id: page.id, before });
  if (!revisions.length) row("Более ранних версий нет.");
  if (before) button(list, "К последним версиям", () => pageVersions(page));
  for (const entry of revisions) {
    const r = row(
      "№ " + entry.version + " · " + entry.author + " · " + entry.created,
    );
    if(page.published && !page.deleted && (page.resource?.type||"document")==="document")
      button(r,"Подготовить откат",async()=>{
        const state=JSON.parse(await api("editorial",{action:"read",page:page.id}));
        if(state.draft)throw Error("У документа уже есть рабочая версия");
        if(!confirm("Скопировать заголовок и текст версии №"+entry.version+" в общий черновик? Они станут доступны редакторам документа. Для публикации нужно согласование."))return;
        await api("editorial",{action:"rollback",page:page.id,base:state.live.base,revision:entry.version});
        await editorial(page.id);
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
      pageVersions(page, revisions.at(-1).version),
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
