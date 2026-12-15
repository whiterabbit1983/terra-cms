// One independent recovery slot per open document and browser tab.
const draftTab = Array.from(crypto.getRandomValues(new Uint8Array(16)), (b) =>
  b.toString(16).padStart(2, "0"),
).join("");
const draftTimers = new Map(),
  draftWrites = new Map(),
  draftIds = new Set();
function draftFields({ title, content, fields }) {
  return { title, content, fields };
}
function writeDraft(id, copy) {
  const base = baseline.version;
  const previous = draftWrites.get(id) || Promise.resolve();
  const write = previous
    .then(async () => {
      await api(
        "drafts",
        copy
          ? { action: "store", copy, base, id, tab: draftTab }
          : { action: "delete", id, tab: draftTab },
      );
      if (draftWrites.get(id) === write && key === id)
        $("#draftState").textContent = copy
          ? "Автокопия №" + id + " · " + new Date().toLocaleTimeString("ru")
          : "";
    })
    .catch((e) => {
      $("#draftState").textContent =
        "Ошибка автокопии №" + id + ": " + e.message;
    });
  draftWrites.set(id, write);
  write.then(() => {
    if (draftWrites.get(id) === write) draftWrites.delete(id);
  });
  return write;
}
function clearDraft(id) {
  clearTimeout(draftTimers.get(id));
  draftTimers.delete(id);
  if (draftIds.delete(id)) writeDraft(id, null);
}
function scheduleDraft() {
  if (tab !== "pages" || !baseline || $("#save").hidden) return;
  const page = site.pages.find((p) => p.id === key),
    before = baseline.pages.find((p) => p.id === key);
  if (!page || !before || before.restricted || before.deleted) return;
  const id = page.id;
  clearTimeout(draftTimers.get(id));
  draftTimers.set(
    id,
    setTimeout(() => {
      draftTimers.delete(id);
      if (!site.pages.includes(page)) return;
      const copy = draftFields(page);
      if (JSON.stringify(copy) === JSON.stringify(draftFields(before))) {
        clearDraft(id);
        return;
      }
      draftIds.add(id);
      writeDraft(id, structuredClone(copy));
    }, 1200),
  );
}
function clearSavedDrafts() {
  for (const id of new Set([...draftTimers.keys(), ...draftIds]))
    clearDraft(id);
}
async function draftTools(reload) {
  row(
    "Автокопии существующих страниц: заголовок, текст и поля за 7 дней. Вкладки сохраняются отдельно. Восстановление не публикует изменения.",
  );
  const items = JSON.parse(await api("drafts", { action: "list" }));
  if (!items.length) row("Автокопий пока нет.");
  for (const entry of items) {
    const { tab: slot, id, updated, base, title } = entry;
    const r = row(
      "#" +
        id +
        " · " +
        title +
        " · " +
        new Date(updated * 1000).toLocaleString("ru") +
        " · версия " +
        base,
    );
    const page = site.pages.find(
      (p) => p.id === id && !p.deleted && !p.restricted,
    );
    if (page)
      button(r, "Сравнить", async () => {
        const copy = JSON.parse(
          await api("drafts", { action: "read", id, tab: slot }),
        );
        compareRevision(page, copy, base, reload);
      });
    button(r, "Удалить", async () => {
      if (!confirm("Удалить эту автокопию?")) return;
      if (slot === draftTab) {
        clearDraft(id);
        await draftWrites.get(id);
      } else await api("drafts", { action: "delete", id, tab: slot });
      await reload();
    });
  }
}
