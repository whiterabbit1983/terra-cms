function favoriteTool(target) {
  return [...document.querySelectorAll("#tools [data-tool]")].find(
    (b) =>
      !b.hidden && b.dataset.tool === target.key && b.dataset.tool !== "clear",
  );
}
function targetName(t) {
  return t.tab === "tools" ? favoriteTool(t)?.textContent : tabLabel(t);
}
function visitTarget(t) {
  panel.close();
  if (t.tab === "tools") return favoriteTool(t)?.click();
  if (tabLabel(t) == null) return;
  tab = t.tab;
  key = t.key;
  draw();
}
async function favorites() {
  const saved = JSON.parse(
    await api("desk", { action: "read", group: "favorites" }),
  );
  workspacePanel(isEnglish ? "Favorites" : "Избранное");
  const update = async (tabs) => {
    await api("desk", { action: "save", group: "favorites", tabs });
    panel.close();
    await favorites();
  };
  const add = (t) => {
    if (saved.some((i) => i.tab === t.tab && i.key === t.key)) return;
    return update([...saved, t]);
  };
  if (tabLabel({ tab, key }) !== null && !dirty)
    button(list, isEnglish ? "Pin current" : "Добавить текущее", () =>
      add({ tab, key }),
    ).id = "pinCurrent";
  const selector = document.createElement("select");
  selector.setAttribute("aria-label", isEnglish ? "Tool" : "Инструмент");
  for (const node of document.querySelectorAll("#tools [data-tool]"))
    if (favoriteTool({ key: node.dataset.tool }))
      selector.add(new Option(node.textContent, node.dataset.tool));
  list.append(selector);
  button(list, isEnglish ? "Pin tool" : "Добавить инструмент", () =>
    add({ tab: "tools", key: selector.value }),
  ).id = "pinTool";
  for (const t of saved) {
    const label = targetName(t);
    if (!label) continue;
    const r = row("");
    button(r, label, () => visitTarget(t)).dataset.favorite = t.tab;
    button(r, "×", () => update(saved.filter((i) => i !== t))).setAttribute(
      "aria-label",
      "− " + label,
    );
  }
}
$("#favorites").onclick = guarded(favorites);
