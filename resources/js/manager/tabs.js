let opened = [];
function tabLabel(item) {
  if (item.tab === "pages") {
    const p = site.pages.find(
      (p) => p.id === item.key && !p.deleted && !p.restricted,
    );
    return p ? "#" + p.id + " " + p.title : null;
  }
  if (
    role !== "admin" ||
    !["templates", "chunks", "snippets", "plugins", "settings"].includes(
      item.tab,
    ) ||
    !Object.hasOwn(site[item.tab], item.key)
  )
    return null;
  return item.tab + ":" + item.key;
}
function drawTabs() {
  const strip = $("#openTabs");
  strip.replaceChildren();
  button(strip, "Запомнить", async () => {
    if (dirty) throw Error("Сначала сохраните изменения");
    await api("desk", { action: "save", tabs: opened });
    statusText("Набор вкладок сохранён");
  }).id = "rememberTabs";
  button(strip, "Мои вкладки", async () => {
    const tabs = JSON.parse(await api("desk", { action: "read" }));
    opened = tabs.filter((t) => tabLabel(t) !== null);
    drawTabs();
  }).id = "recallTabs";
  const current = { tab, key };
  recordRecent(current);
  opened = opened.filter((item) => tabLabel(item) !== null);
  if (
    tabLabel(current) !== null &&
    !opened.some((t) => t.tab === tab && t.key === key)
  ) {
    opened.push(current);
    if (opened.length > 16) opened.shift();
  }
  for (const kind of ["pages", "elements"]) {
    const entries = opened.filter(
      (t) => (t.tab === "pages") === (kind === "pages"),
    );
    if (!entries.length) continue;
    const group = document.createElement("div");
    group.className = "tabGroup";
    group.setAttribute("role", "group");
    group.setAttribute(
      "aria-label",
      kind === "pages" ? "Страницы" : "Элементы",
    );
    strip.append(group);
    for (const item of entries) {
      const text = tabLabel(item),
        active = item.tab === tab && item.key === key;
      const link = button(group, text, () => {
        tab = item.tab;
        key = item.key;
        draw();
      });
      link.title = text;
      link.setAttribute("aria-pressed", String(active));
      link.dataset.open = item.tab + ":" + item.key;
      if (!active)
        button(group, "×", () => {
          opened = opened.filter((t) => t !== item);
          drawTabs();
        }).setAttribute("aria-label", "Закрыть вкладку " + text);
    }
  }
}
