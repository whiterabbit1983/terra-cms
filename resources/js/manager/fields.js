function tvDefault(page, name, tv) {
  if (tv?.binding === "title") return page.title;
  if (tv?.binding === "slug") return page.slug;
  if (tv?.binding?.startsWith("setting:")) {
    const key = tv.binding.slice(8);
    for (let i = 0; i <= 32 && page; i++) {
      const values = site.context_settings?.[page.id] || {};
      if (Object.hasOwn(values, key)) return values[key];
      if (site.contexts?.[page.id]?.isolated) return tv.fallback;
      if (page.id === 1) break;
      page = site.pages.find((p) => p.id === page.parent);
    }
    return Object.hasOwn(site.settings, key) ? site.settings[key] : tv.fallback;
  }
  if (tv?.binding === "inherit") {
    const now = Date.now() / 1000;
    for (let i = 0; i < 32 && page.id !== 1 && !page.domain; i++) {
      page = site.pages.find((p) => p.id === page.parent);
      if (
        !page ||
        page.restricted ||
        !page.published ||
        page.deleted ||
        page.start > now ||
        (page.end && page.end <= now)
      )
        break;
      if (
        (!tv.template || tv.template === page.template) &&
        Object.hasOwn(page.fields, name)
      )
        return page.fields[name];
    }
  }
  return tv?.fallback || "";
}
function tvControl(page, name, tv, notify = changed) {
  const value = Object.hasOwn(page.fields, name)
    ? page.fields[name]
    : tvDefault(page, name, tv);
  const kind = tv?.kind === "custom" ? tv.options[0] : tv?.kind || "text";
  function set(value) {
    page.fields[name] = value;
    notify();
  }
  let control;
  if (kind === "repeater" || kind === "gallery" || kind === "blocks")
    control = repeatControl(tv, value, set);
  else if (kind === "radio") {
    control = document.createElement("div");
    control.setAttribute("role", "radiogroup");
    for (const option of tv.options) {
      const label = document.createElement("label"),
        radio = document.createElement("input");
      radio.type = "radio";
      radio.name = "tv_" + name;
      radio.value = option;
      radio.checked = value === option;
      radio.onchange = () => set(option);
      label.append(radio, option);
      control.append(label);
    }
  } else if (["resource", "select", "multiselect"].includes(kind)) {
    control = document.createElement("select");
    control.multiple = kind === "multiselect";
    if (!control.multiple) control.add(new Option("—", ""));
    if (kind === "resource") {
      for (const p of site.pages)
        if (!p.deleted)
          control.add(new Option("#" + p.id + " · " + p.title, String(p.id)));
      if (value && ![...control.options].some((o) => o.value === value))
        control.add(new Option("#" + value + " (@@unavailable@@)", value));
    } else for (const v of tv.options) control.add(new Option(v, v));
    if (control.multiple) {
      const selected = new Set(value.split("|"));
      for (const o of control.options) o.selected = selected.has(o.value);
      control.oninput = () =>
        set([...control.selectedOptions].map((o) => o.value).join("|"));
    } else {
      control.value = value;
      control.oninput = () => set(control.value);
    }
  } else {
    const input = document.createElement(
      kind === "textarea" ? "textarea" : "input",
    );
    if (["checkbox", "color", "date", "time", "number"].includes(kind))
      input.type = kind;
    if (kind === "checkbox") input.checked = value === "1";
    else input.value = value;
    input.oninput = () =>
      set(kind === "checkbox" ? (input.checked ? "1" : "0") : input.value);
    control = input;
    if (kind === "image") {
      input.placeholder = "/media/1";
      input.setAttribute("aria-label", name);
      control = document.createElement("div");
      control.append(input);
      button(control, "@@choose_image@@", async () => {
        workspacePanel("@@images_2@@ · " + name);
        const files = await action("media");
        if (!files.length) row("@@upload_an_image_to_the_media_library_first@@");
        for (const file of files) {
          const r = row(file.name),
            image = new Image();
          image.src = "/media/" + file.id + "/thumb";
          image.loading = "lazy";
          r.prepend(image);
          button(r, "@@select@@", () => {
            input.value = "/media/" + file.id;
            set(input.value);
            panel.close();
          });
        }
      });
    }
  }
  control.setAttribute("aria-label", name);
  return control;
}
