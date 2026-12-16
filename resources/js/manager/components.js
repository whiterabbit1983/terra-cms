function cardGrid(name) {
  const search = document.createElement("input"),
    grid = document.createElement("div");
  grid.className = "componentGrid";
  search.type = "search";
  search.id = name + "Filter";
  search.placeholder = isEnglish ? "Filter cards" : "@@search_cards@@";
  search.oninput = () => {
    const query = search.value.trim().toLowerCase();
    const exact = [...grid.children].find(
      (card) => card.dataset.themeCard?.toLowerCase() === query,
    );
    for (const card of grid.children)
      card.hidden = exact
        ? card !== exact
        : !card.textContent.toLowerCase().includes(query);
  };
  list.append(search, grid);
  return grid;
}
async function themePanel(reload) {
  if (dirty) throw Error("@@save_site_changes@@");
  list.replaceChildren();
  button(list, "←", reload);
  const page = document.createElement("input");
  page.type = "number";
  page.min = 1;
  page.value = tab === "pages" ? key : 1;
  page.id = "themePage";
  row("ID @@of_page_to_preview@@").append(page);
  const ids = document.createElement("input");
  ids.id = "themeIds";
  ids.value = page.value;
  row("ID @@of_documents_to_switch_separated_by_commas@@").append(ids);
  const output = document.createElement("div");
  for (const [name, template] of Object.entries(site.themes || {})) {
    const r = row(name + " · " + template);
    button(r, "@@preview@@", async () => {
      const result = JSON.parse(
        await api("components", {
          action: "preview",
          name,
          id: page.valueAsNumber,
          version: site.version,
        }),
      );
      const frame = document.createElement("iframe");
      frame.setAttribute("sandbox", "");
      frame.title = name;
      frame.style.cssText = "width:100%;height:50vh";
      frame.srcdoc = result.html;
      output.replaceChildren(frame);
    }).dataset.previewTheme = name;
    button(r, "@@switch_plan@@", async () => {
      const data = {
        action: "activate",
        name,
        version: site.version,
        ids: ids.value.split(",").map(Number),
      };
      const result = JSON.parse(await api("components", data));
      const pre = document.createElement("pre");
      pre.textContent = JSON.stringify(result.changes, null, 2);
      output.replaceChildren(pre);
      button(
        output,
        "@@apply_to_specified_pages@@, @@including_published_pages@@",
        async () => {
          if (dirty) throw Error("@@save_changes@@");
          await api("components", { ...data, approval: result.approval });
          site = JSON.parse(await api("site"));
          acknowledge();
          panel.close();
          draw();
        },
      ).id = "applyThemePlan";
    }).dataset.activateTheme = name;
  }
  if (!Object.keys(site.themes || {}).length)
    row("@@add_a_theme_via_component_exchange@@.");
  list.append(output);
  const kits = JSON.parse(
    await api("components", { action: "gallery", version: site.version }),
  );
  if (!output.isConnected) return;
  row(isEnglish ? "Theme catalog" : "@@theme_catalog@@");
  const grid = cardGrid("themes");
  for (const kit of kits) {
    const name = Object.keys(kit.themes)[0],
      card = document.createElement("section"),
      sample = document.createElement("div"),
      caption = document.createElement("p");
    card.dataset.themeCard = name;
    sample.textContent = name;
    sample.className = "themeSample";
    caption.textContent = kit.description;
    grid.append(card);
    card.append(sample, caption);
    if (Object.hasOwn(site.themes || {}, name)) {
      card.append(isEnglish ? "Installed" : "@@installed@@");
      continue;
    }
    button(card, isEnglish ? "Review" : "@@contents_and_installation@@", async () => {
      const data = { action: "import", bundle: kit, version: site.version };
      const plan = JSON.parse(await api("components", data));
      if (!card.isConnected) return;
      const review = document.createElement("pre");
      review.textContent = JSON.stringify(kit, null, 2);
      output.replaceChildren(review);
      if (plan.conflicts.length) output.append(plan.conflicts.join(", "));
      else
        button(
          output,
          isEnglish ? "Install theme" : "@@install_theme@@",
          async () => {
            if (dirty) throw Error("@@save_changes@@");
            await api("components", { ...data, approval: plan.approval });
            site = JSON.parse(await api("site"));
            acknowledge();
            draw();
            await themePanel(reload);
          },
        ).id = "installTheme";
      output.scrollIntoView();
    }).dataset.reviewTheme = name;
  }
}
function componentPanel(reload) {
  if (dirty) throw Error("@@save_the_site_first@@");
  list.replaceChildren();
  button(list, "←", reload);
  const keys = new Set();
  const call = async (data) =>
    JSON.parse(await api("components", { version: site.version, ...data }));
  button(list, "@@export_selection@@", async () => {
    const data = await call({ action: "export", keys: [...keys] });
    const a = document.createElement("a");
    a.href = URL.createObjectURL(
      new Blob([JSON.stringify(data, null, 2)], { type: "application/json" }),
    );
    a.download = "components.json";
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 1000);
  });
  selectFile(
    "@@import_components@@",
    async (file) => {
      if (file.size > 512000) throw Error("@@file_too_large@@");
      const data = {
        action: "import",
        bundle: JSON.parse(await file.text()),
        version: site.version,
      };
      const plan = await call(data);
      list.replaceChildren();
      button(list, "←", reload);
      const pre = document.createElement("pre");
      pre.textContent = JSON.stringify(data.bundle, null, 2);
      list.append(pre);
      if (plan.conflicts.length) {
        row(plan.conflicts.join(", "));
        return;
      }
      button(list, "@@confirm_import@@", async () => {
        if (dirty) throw Error("@@save_changes@@");
        await call({ ...data, approval: plan.approval });
        location.reload();
      });
    },
    ".json",
  );
  for (const type of [
    "themes",
    "templates",
    "chunks",
    "variables",
    "models",
    "settings",
    "setting_specs",
  ]) {
    for (const name of Object.keys(site[type] || {})) {
      const key = type + ":" + name;
      if (Object.hasOwn(site.element_files, key)) continue;
      const check = document.createElement("input");
      check.type = "checkbox";
      check.setAttribute("aria-label", key);
      check.onchange = () => (check.checked ? keys.add(key) : keys.delete(key));
      row(key).prepend(check);
    }
  }
}
