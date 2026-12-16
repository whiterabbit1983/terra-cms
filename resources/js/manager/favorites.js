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
  workspacePanel(isEnglish ? "Favorites" : "@@favorites@@");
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
    button(list, isEnglish ? "Pin current" : "@@add_current@@", () =>
      add({ tab, key }),
    ).id = "pinCurrent";
  const selector = document.createElement("select");
  selector.setAttribute("aria-label", isEnglish ? "Tool" : "@@tool@@");
  for (const node of document.querySelectorAll("#tools [data-tool]"))
    if (favoriteTool({ key: node.dataset.tool }))
      selector.add(new Option(node.textContent, node.dataset.tool));
  list.append(selector);
  button(list, isEnglish ? "Pin tool" : "@@add_tool@@", () =>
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
let lastRecent = "",
  recentQueue = Promise.resolve();
function recordRecent(item) {
  if (choices.recent !== "on" || !tabLabel(item) || dirty) return;
  const signature = JSON.stringify(item);
  if (signature === lastRecent) return;
  lastRecent = signature;
  recentQueue = recentQueue
    .then(async () => {
      const items = JSON.parse(
        await api("desk", { action: "read", group: "recent" }),
      );
      const tabs = [
        item,
        ...items.filter((t) => t.tab !== item.tab || t.key !== item.key),
      ].slice(0, 16);
      await api("desk", { action: "save", group: "recent", tabs });
    })
    .catch(() => {
      lastRecent = "";
    });
}
async function recentPanel() {
  await recentQueue;
  const items = JSON.parse(
    await api("desk", { action: "read", group: "recent" }),
  );
  workspacePanel(isEnglish ? "Recent" : "@@recent@@");
  const enabled = choices.recent === "on";
  button(
    list,
    enabled
      ? isEnglish
        ? "Stop recording"
        : "@@stop_recording@@"
      : isEnglish
        ? "Start recording"
        : "@@record@@",
    async () => {
      await prefer("recent", enabled ? "off" : "on");
      if (!enabled) recordRecent({ tab, key });
      panel.close();
      await recentPanel();
    },
  ).id = "recordRecent";
  button(list, isEnglish ? "Clear history" : "@@clear_history@@", async () => {
    await api("desk", { action: "save", group: "recent", tabs: [] });
    panel.close();
    await recentPanel();
  }).id = "clearRecent";
  for (const t of items)
    if (tabLabel(t))
      button(list, tabLabel(t), () => visitTarget(t)).dataset.recent = t.tab;
}
$("#recent").onclick = guarded(recentPanel);
