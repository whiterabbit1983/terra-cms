const panel = $("#panel"),
  list = $("#list");
async function action(action, args = {}) {
  return JSON.parse(await api("action", { action, ...args }));
}
function repeatControl(tv, value, set, depth = 0) {
  const box = document.createElement("div");
  box.className = "repeat";
  let rows;
  const gallery = tv.kind === "gallery",
    blocks = tv.kind === "blocks";
  const types = {
    heading: "Заголовок",
    paragraph: "Абзац",
    quote: "Цитата",
    image: "Иллюстрация",
  };
  const field =
    blocks && Object.keys(site.variables).find((k) => site.variables[k] === tv);
  function saveSet(items) {
    if (items.some((r) => r.type === "@shared"))
      throw Error("Сначала замените ссылки копиями");
    const name = prompt(
      "Название для всех сотрудников. Не добавляйте закрытые данные.",
    )?.trim();
    if (!name || name in Object.prototype) return;
    const library = (site.block_library ??= {});
    if (
      Object.hasOwn(library, name) &&
      !confirm("Заменить набор «" + name + "»?")
    )
      return;
    library[name] = { field, data: JSON.stringify(items) };
    changed();
    statusText("Набор добавлен. Сохраните весь сайт.");
  }
  const sections = new Map();
  if (blocks)
    for (const option of tv.options) {
      const [name, spec] = option.split("=");
      if (spec) {
        types[name] = name;
        sections.set(
          name,
          spec.split(",").map((x) => x.split(":")),
        );
      }
    }
  const columns = (
    blocks
      ? [
          "type",
          "text:textarea",
          "photo:image",
          "alt",
          "left",
          "right",
          "third",
          "children",
          "name",
          "padding",
          "width",
          "align",
          "background",
          "phone",
          "tablet",
          "desktop",
        ]
      : gallery
        ? ["photo:image", "alt", "caption"]
        : tv.options
  ).map((option) => option.split(":"));
  try {
    rows = JSON.parse(value || "[]");
    if (
      !Array.isArray(rows) ||
      rows.some(
        (r) =>
          !r ||
          typeof r !== "object" ||
          Array.isArray(r) ||
          Object.values(r).some((v) => typeof v !== "string"),
      ) ||
      columns.some(([, kind]) => ["repeater", "gallery"].includes(kind))
    )
      throw Error();
  } catch {
    const raw = document.createElement("textarea");
    raw.value = value;
    raw.oninput = () => set(raw.value);
    box.append("Исправьте JSON или сбросьте значение.", raw);
    return box;
  }
  function update() {
    set(JSON.stringify(rows));
    paint();
  }
  function paint() {
    box.replaceChildren();
    const search = document.createElement("input");
    search.type = "search";
    search.placeholder = "Поиск по строкам";
    search.oninput = () => {
      const q = search.value.toLowerCase();
      box
        .querySelectorAll(":scope > fieldset")
        .forEach(
          (el, i) =>
            (el.hidden =
              !Object.values(rows[i]).some((v) =>
                v.toLowerCase().includes(q),
              ) && !!q),
        );
    };
    box.append(search);
    button(box, "Экспорт JSON", () => {
      const a = document.createElement("a");
      a.href = URL.createObjectURL(
        new Blob([JSON.stringify(rows, null, 2)], { type: "application/json" }),
      );
      a.download = "rows.json";
      a.click();
      setTimeout(() => URL.revokeObjectURL(a.href), 30000);
    });
    const file = document.createElement("input");
    file.type = "file";
    file.accept = ".json";
    file.onchange = guarded(async () => {
      const f = file.files[0];
      if (!f) return;
      if (f.size > 256000) throw Error("Файл слишком большой");
      const data = JSON.parse(await f.text());
      if (
        !Array.isArray(data) ||
        data.length + rows.length > 100 ||
        data.some(
          (r) =>
            !r ||
            Array.isArray(r) ||
            typeof r !== "object" ||
            Object.entries(r).some(
              ([k, v]) =>
                typeof v !== "string" ||
                ![...columns, ...(sections.get(r.type) || [])].some(
                  ([name]) => name === k,
                ),
            ),
        )
      )
        throw Error("Проверьте размер и столбцы");
      if (confirm("Добавить строк: " + data.length + "?")) {
        rows.push(...data);
        update();
      }
    });
    button(box, "Импорт JSON", () => file.click());
    const selected = new Set();
    let dragged = null;
    rows.forEach((fields, i) => {
      const card = document.createElement("fieldset");
      const title = document.createElement("legend");
      title.textContent =
        (blocks ? types[fields.type] : "Строка") + " " + (i + 1);
      card.append(title);
      if (blocks) {
        title.draggable = true;
        title.style.cursor = "grab";
        title.title = "Перетащите блок за заголовок";
        title.ondragstart = (e) => {
          dragged = i;
          e.dataTransfer.setData("text/plain", "block:" + i);
          e.dataTransfer.effectAllowed = "move";
          e.stopPropagation();
        };
        title.ondragend = () => {
          dragged = null;
        };
        card.ondragover = (e) => {
          if (dragged !== null) {
            e.preventDefault();
            e.stopPropagation();
          }
        };
        card.ondrop = (e) => {
          if (dragged === null) return;
          e.preventDefault();
          e.stopPropagation();
          const source = dragged;
          dragged = null;
          if (source === i) return;
          rows.splice(i, 0, rows.splice(source, 1)[0]);
          update();
        };
      }
      if ((gallery || blocks) && /^\/media\/\d+$/.test(fields.photo)) {
        const img = new Image();
        img.width = 120;
        img.loading = "lazy";
        img.src = fields.photo + "/thumb";
        card.append(img);
      }
      let preview;
      const group = blocks && ["@section", "@container"].includes(fields.type);
      const layout = group || (blocks && fields.type === "columns");
      if (group) {
        const settings = document.createElement("div");
        settings.className = "row";
        card.append(settings);
        function option(key, value) {
          if (value) fields[key] = value;
          else delete fields[key];
          set(JSON.stringify(rows));
        }
        for (const [key, label, values] of [
          [
            "padding",
            "Отступы",
            { small: "Малые", medium: "Средние", large: "Большие" },
          ],
          ["width", "Ширина", { article: "Статья", wide: "Широкая" }],
          [
            "align",
            "Выравнивание",
            { left: "Слева", center: "По центру", right: "Справа" },
          ],
        ]) {
          const select = document.createElement("select");
          select.setAttribute("aria-label", label);
          select.dataset.style = key;
          select.add(new Option(label + " · авто", ""));
          for (const [v, name] of Object.entries(values))
            select.add(new Option(name, v));
          select.value = fields[key] || "";
          select.onchange = () => option(key, select.value);
          settings.append(select);
        }
        const color = document.createElement("input");
        color.type = "color";
        color.value = fields.background || "#ffffff";
        color.setAttribute("aria-label", "Фон");
        color.oninput = () => option("background", color.value);
        settings.append("Фон", color);
        for (const [device, label] of [
          ["phone", "Телефон"],
          ["tablet", "Планшет"],
          ["desktop", "Компьютер"],
        ]) {
          const wrap = document.createElement("label"),
            show = document.createElement("input");
          show.type = "checkbox";
          show.dataset.device = device;
          show.checked = fields[device] !== "hide";
          show.onchange = () => option(device, show.checked ? "" : "hide");
          wrap.append(show, label);
          settings.append(wrap);
        }
        button(settings, "Без фона", () => {
          color.value = "#ffffff";
          option("background", "");
        });
      }
      if (layout) {
        title.textContent =
          (group
            ? fields.type === "@section"
              ? "Секция "
              : "Контейнер "
            : "Колонки ") +
          (i + 1);
        if (depth < 2) {
          for (const k of group ? ["children"] : ["left", "right", "third"]) {
            if (!Object.hasOwn(fields, k)) continue;
            const section = document.createElement("details");
            const summary = document.createElement("summary");
            summary.textContent = {
              children: "Содержимое",
              left: "Первая колонка",
              right: "Вторая колонка",
              third: "Третья колонка",
            }[k];
            section.append(
              summary,
              repeatControl(
                tv,
                fields[k],
                (value) => {
                  fields[k] = value;
                  set(JSON.stringify(rows));
                },
                depth + 1,
              ),
            );
            card.append(section);
          }
        } else card.append("Превышена глубина вложения.");
      }
      const shared = blocks && fields.type === "@shared";
      if (shared) {
        title.textContent = "Связанный набор · " + fields.name;
        const entry = site.block_library?.[fields.name];
        if (entry?.field === field)
          button(card, "Заменить копией", () => {
            rows.splice(i, 1, ...JSON.parse(entry.data));
            update();
          });
        else card.append("Набор не найден");
      }
      const custom = layout || shared ? [] : sections.get(fields.type);
      if (blocks && !custom && fields.type !== "image") {
        preview = document.createElement(
          fields.type === "heading"
            ? "h2"
            : fields.type === "quote"
              ? "blockquote"
              : "p",
        );
        preview.style.whiteSpace = "pre-wrap";
        preview.textContent = fields.text || "";
        card.append(preview);
      }
      for (const [key, kind = "text"] of custom || columns) {
        if (
          blocks &&
          !custom &&
          !(fields.type === "image" ? ["photo", "alt"] : ["text"]).includes(key)
        )
          continue;
        const label = document.createElement("label");
        label.append(
          gallery || (blocks && !custom)
            ? {
                text: "Текст",
                photo: "Изображение",
                alt: "Альтернативный текст",
                caption: "Подпись",
              }[key]
            : key,
          tvControl({ fields }, key, { kind, options: [] }, () => {
            set(JSON.stringify(rows));
            if (preview) preview.textContent = fields.text || "";
            if (blocks && key === "photo") paint();
            if (
              gallery &&
              key === "photo" &&
              card.querySelector("img") &&
              /^\/media\/\d+$/.test(fields.photo)
            )
              card.querySelector("img").src = fields.photo + "/thumb";
          }),
        );
        card.append(label);
      }
      const actions = document.createElement("div");
      actions.className = "row";
      button(actions, "↑", () => {
        rows.splice(i - 1, 0, ...rows.splice(i, 1));
        update();
      }).disabled = i === 0;
      button(actions, "↓", () => {
        rows.splice(i + 1, 0, ...rows.splice(i, 1));
        update();
      }).disabled = i === rows.length - 1;
      button(actions, "Копировать", () => {
        rows.splice(i + 1, 0, structuredClone(fields));
        update();
      }).disabled = rows.length >= 100;
      button(actions, "Убрать", () => {
        if (confirm("Убрать строку " + (i + 1) + "?")) {
          rows.splice(i, 1);
          update();
        }
      });
      if (field && role === "admin") {
        const pick = document.createElement("input"),
          wrap = document.createElement("label");
        pick.type = "checkbox";
        pick.className = "selectBlock";
        pick.onchange = () =>
          pick.checked ? selected.add(i) : selected.delete(i);
        wrap.append(pick, "В набор");
        actions.append(wrap);
        button(actions, "В библиотеку", () => saveSet([fields])).className =
          "saveBlock";
      }
      card.append(actions);
      box.append(card);
    });
    if (gallery) {
      button(box, "Добавить изображения", async () => {
        workspacePanel("Выберите изображения");
        const selected = new Set();
        const files = await action("media");
        if (!files.length) {
          row("Сначала загрузите изображения в медиатеку.");
          return;
        }
        button(list, "Добавить выбранные", () => {
          if (rows.length + selected.size > 100)
            throw Error("До 100 изображений");
          for (const photo of selected)
            rows.push({ photo, caption: "", alt: "" });
          update();
          panel.close();
        });
        for (const file of files) {
          const url = "/media/" + file.id;
          const line = row(file.name),
            img = new Image(),
            check = document.createElement("input");
          check.type = "checkbox";
          check.setAttribute("aria-label", file.name);
          check.onchange = () =>
            check.checked ? selected.add(url) : selected.delete(url);
          img.src = url + "/thumb";
          img.loading = "lazy";
          img.onclick = () => check.click();
          line.prepend(check, img);
        }
      }).disabled = rows.length >= 100;
      return;
    }
    if (blocks) {
      if (field && depth === 0) {
        const preview = document.createElement("iframe");
        preview.title = "Блоки в макете";
        preview.setAttribute("sandbox", "");
        preview.hidden = true;
        preview.style.cssText = "height:380px;width:100%;background:white";
        const refresh = button(box, "Блоки в макете", async () => {
          refresh.disabled = true;
          try {
            const html = await api("preview", { site, id: key });
            if (!refresh.isConnected) return;
            preview.srcdoc = html;
            if (!preview.isConnected) refresh.after(preview);
            preview.hidden = false;
            refresh.textContent = "Обновить макет";
          } finally {
            refresh.disabled = false;
          }
        });
        refresh.className = "previewBlocks";
      }
      if (field) {
        if (role === "admin" && rows.length) {
          button(box, "Сохранить набор", () => saveSet(rows));
          button(box, "Сохранить отмеченные", () => {
            if (!selected.size) throw Error("Отметьте блоки для библиотеки");
            saveSet(rows.filter((_, i) => selected.has(i)));
          }).className = "saveSelected";
        }
        button(box, "Библиотека секций", () => {
          workspacePanel("Секции · " + field);
          const sets = Object.entries(site.block_library || {}).filter(
            ([, v]) => v.field === field,
          );
          if (!sets.length) row("Нет сохранённых наборов для этого поля");
          for (const [name, v] of sets) {
            const data = JSON.parse(v.data),
              line = row(name + " · " + data.length);
            if (depth === 0)
              button(line, "Связать", () => {
                if (rows.length >= 100) throw Error("До 100 блоков");
                rows.push({ type: "@shared", name });
                panel.close();
                update();
              }).className = "linkBlock";
            button(line, "Вставить копию", () => {
              if (rows.length + data.length > 100) throw Error("До 100 блоков");
              rows.push(...data);
              panel.close();
              update();
            }).className = "insertBlock";
            if (role === "admin")
              button(line, "Удалить", () => {
                if (confirm("Удалить набор? Вставленные копии останутся.")) {
                  delete site.block_library[name];
                  line.remove();
                  changed();
                }
              });
          }
        }).className = "openBlocks";
      }
      for (const [type, label] of Object.entries(types)) {
        button(box, "+ " + label, () => {
          rows.push(
            sections.has(type)
              ? { type }
              : type === "image"
                ? { type, photo: "", alt: "" }
                : { type, text: "" },
          );
          update();
        }).dataset.block = type;
      }
      if (depth < 2)
        for (const [type, label] of [
          ["@section", "Секция"],
          ["@container", "Контейнер"],
        ]) {
          button(box, "+ " + label, () => {
            rows.push({ type, children: "[]" });
            update();
          }).dataset.block = type;
        }
      if (depth < 2)
        for (const n of [2, 3]) {
          button(box, "+ " + n + " колонки", () => {
            rows.push({
              type: "columns",
              left: "[]",
              right: "[]",
              ...(n === 3 ? { third: "[]" } : {}),
            });
            update();
          }).dataset.block = "columns" + n;
        }
      if (rows.length >= 100)
        box
          .querySelectorAll("[data-block]")
          .forEach((b) => (b.disabled = true));
      return;
    }
    button(box, "Добавить строку", () => {
      rows.push({});
      update();
    }).disabled = rows.length >= 100;
  }
  paint();
  return box;
}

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
        control.add(new Option("#" + value + " (недоступна)", value));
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
      button(control, "Выбрать изображение", async () => {
        workspacePanel("Изображения · " + name);
        const files = await action("media");
        if (!files.length) row("Сначала загрузите изображение в медиатеку");
        for (const file of files) {
          const r = row(file.name),
            image = new Image();
          image.src = "/media/" + file.id + "/thumb";
          image.loading = "lazy";
          r.prepend(image);
          button(r, "Выбрать", () => {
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

function permissions() {
  const admin = role === "admin",
    viewer =
      !admin &&
      role !== "editor" &&
      !site.policies?.[role]?.grants.includes("edit");
  for (const b of document.querySelectorAll("nav button"))
    b.hidden = !admin && b.dataset.tab !== "pages";
  for (const b of document.querySelectorAll("[data-tool]")) {
    b.hidden =
      b.dataset.tool === "notices"
        ? false
        : b.dataset.tool === "dashboard"
          ? !admin && !Object.hasOwn(site.dashboards || {}, role)
          : b.dataset.tool === "files"
            ? !Object.keys(fileSources).length
            : b.dataset.tool === "password"
              ? __OWNER__
              : ["drafts", "calendar"].includes(b.dataset.tool)
                ? viewer
                : !admin &&
                  !["media", "trash", "sources"].includes(b.dataset.tool);
    b.onclick = guarded(() => openTool(b.dataset.tool, b.textContent));
  }
  const quick = $("#quickTools");
  quick.replaceChildren();
  for (const name of Object.hasOwn(site.workspaces || {}, role)
    ? site.workspaces[role]
    : []) {
    const original = document.querySelector(
      '#tools [data-tool="' + name + '"]',
    );
    if (original && !original.hidden)
      button(quick, original.textContent, () => original.click());
  }
  quick.hidden = !quick.children.length;
  $("#editor").inert = viewer;
  $("#add").hidden = $("#save").hidden = viewer;
}
function guarded(fn) {
  return async (...args) => {
    try {
      await fn(...args);
    } catch (e) {
      alert(e.message);
    }
  };
}
function button(parent, label, fn) {
  const b = document.createElement("button");
  b.textContent = label;
  b.onclick = guarded(fn);
  parent.append(b);
  return b;
}
function row(name) {
  const div = document.createElement("div");
  div.className = "row";
  const label = document.createElement("span");
  label.className = "spacer";
  label.textContent = name;
  div.append(label);
  list.append(div);
  return div;
}
function openPage(id) {
  panel.close();
  tab = "pages";
  key = id;
  $("#filter").value = "";
  changed();
  draw();
}
async function openTool(tool, title) {
  if (tool === "clear") {
    await action("clear");
    statusText("Кеш очищен");
    return;
  }
  list.replaceChildren();
  $("#panel h2").textContent = title;
  if (!panel.open) panel.showModal();
  const reload = () => openTool(tool, title);
  if (tool === "downloads") return downloadTools(reload);
  if (tool === "password") return passwordTools();
  if (tool === "sessions") return sessionTools(reload);
  if (tool === "audit") return auditPanel();
  if (tool === "sources") return sourceTools();
  if (tool === "drafts") return draftTools(reload);
  if (tool === "calendar") return editorialCalendar();
  if (tool === "diagnostics") return diagnosticsTools(reload);
  if (tool === "jobs") return jobTools(reload);
  if (tool === "dashboard") return dashboard(reload);
  if (tool === "replace") return replacePanel();
  if (tool === "branches") return branchPanel();
  if (tool === "notices") return noticePanel();
  if (tool === "preflight") return preflightPanel();
  if (tool === "links") return linksPanel();
  if (tool === "impact") return impactPanel();
  if (tool === "unused") return unusedPanel();
  if (tool === "csv") return csvPanel();
  if (tool === "contexts") return siteContexts(reload);
  if (tool === "routes") return routeTools(reload);
  if (tool === "dictionary") return dictionaryTools();
  if (tool === "categories") return categoryTools(reload);
  if (tool === "sections") {
    const sections = await action("sections");
    if (!sections.length) row("Включённых расширений с разделами нет.");
    for (const name of sections) {
      const line = row(name);
      button(line, "Открыть", () => renderSection(name, reload));
      const link = document.createElement("a");
      link.textContent = "Отдельная страница";
      link.href = "/admin?sections#" + name;
      link.target = "_blank";
      link.rel = "noopener";
      line.append(link);
    }
    return;
  }
  if (tool === "comments") return commentTools();
  if (tool === "inbox") return inboxTools();
  if (tool === "catalogFilter") {
    const header = row(
      "Выберите до четырёх списков и одно число. Скопируйте тег в шаблон.",
    );
    const parent = document.createElement("select"),
      chunk = document.createElement("select");
    for (const p of site.pages)
      if (!p.deleted && !p.restricted) parent.add(new Option(p.title, p.id));
    for (const key of Object.keys(site.chunks)) chunk.add(new Option(key, key));
    header.append(parent, chunk);
    const options = [];
    for (const [key, tv] of Object.entries(site.variables)) {
      if (!["select", "radio", "multiselect", "number"].includes(tv.kind))
        continue;
      const check = document.createElement("input");
      check.type = "checkbox";
      row(key + " · " + tv.kind).prepend(check);
      options.push({ key, check, kind: tv.kind });
    }
    const result = document.createElement("textarea");
    result.readOnly = true;
    button(row("Тег выборки"), "Сформировать", () => {
      result.value = "";
      const fields = options.filter((o) => o.check.checked),
        numbers = fields.filter((o) => o.kind === "number").length;
      if (
        !fields.length ||
        numbers > 1 ||
        fields.length - numbers > 4 ||
        !chunk.value
      )
        throw Error("Проверьте чанк и набор полей");
      result.value =
        "[[Catalog? &parent=`" +
        parent.value +
        "` &tpl=`" +
        chunk.value +
        "` &filters=`" +
        fields.map((o) => o.key).join(",") +
        "` &paginate=`1`]]";
      result.select();
    });
    list.append(result);
    return;
  }
  if (tool === "models") {
    const models = (site.models ??= {});
    const line = row(
      "Типы документов · обязательные поля проверяются при публикации",
    );
    line.insertAdjacentHTML(
      "beforeend",
      '<input id="modelKey" placeholder="Ключ"><input id="modelLabel" placeholder="Название"><select id="modelTemplate"></select><input id="modelFields" placeholder="Ключи TV через запятую"><input id="modelHandler" placeholder="Пакет обработчика (необязательно)">',
    );
    for (const t of Object.keys(site.templates))
      $("#modelTemplate").add(new Option(t, t));
    button(line, "Применить", () => {
      const k = $("#modelKey").value.trim();
      if (!/^[a-zA-Z0-9_-]+$/.test(k) || k in Object.prototype)
        throw Error("Проверьте ключ");
      models[k] = {
        label: $("#modelLabel").value.trim(),
        handler: $("#modelHandler").value.trim(),
        template: $("#modelTemplate").value,
        required: $("#modelFields")
          .value.split(",")
          .map((v) => v.trim())
          .filter(Boolean),
      };
      changed();
      reload();
    }).id = "applyModel";
    for (const [k, m] of Object.entries(models)) {
      const item = row(
        k +
          " · " +
          m.label +
          " · " +
          m.template +
          " · " +
          m.required.join(", "),
      );
      button(item, "Изменить", () => {
        $("#modelKey").value = k;
        $("#modelLabel").value = m.label;
        $("#modelHandler").value = m.handler || "";
        $("#modelTemplate").value = m.template;
        $("#modelFields").value = m.required.join(",");
      });
      button(item, "Удалить", () => {
        if (site.pages.some((x) => x.model === k))
          throw Error("Тип используется");
        delete models[k];
        changed();
        reload();
      });
    }
    return;
  }
  if (tool === "preferences") return preferenceTools(reload);
  if (tool === "webforms") return webformTools(reload);
  if (tool === "transfer") return configTransfer();
  if (tool === "workspaces") return workspaceBuilder();
  if (tool === "forms") return formTools();
  if (tool === "visitors") return visitorTools(reload);
  if (["access", "packages", "files", "import"].includes(tool))
    return extraTool(tool, reload);
  if (tool === "variables") {
    site.variables ??= {};
    list.innerHTML =
      '<div class="row"><input id="tvName" placeholder="Имя TV"><select id="tvKind"><option value="text">Строка</option><option value="number">Число</option><option value="textarea">Текст</option><option value="select">Список</option><option value="image">Изображение</option><option value="resource">Страница</option><option value="checkbox">Флажок</option><option value="radio">Переключатели</option><option value="multiselect">Несколько вариантов</option><option value="color">Цвет</option><option value="date">Дата</option><option value="time">Время</option><option value="repeater">Группа строк</option><option value="gallery">Галерея</option><option value="blocks">Блоки страницы</option></select><select id="tvTemplate"><option value="">Все шаблоны</option></select><select id="tvBinding" aria-label="Источник TV"><option value="">По умолчанию</option><option value="inherit">Наследовать от родителя</option><option value="title">Заголовок страницы</option><option value="slug">Псевдоним страницы</option><option value="setting">Настройка контекста</option></select><select id="tvOutput" aria-label="Формат вывода"></select><input hidden id="tvSetting" placeholder="Ключ настройки"><input id="tvDefault" placeholder="По умолчанию"><input id="tvOptions" placeholder="Варианты через |"></div>';
    row(
      "Варианты и множественные значения разделяйте |. Флажок: 1 или 0. Страница: ID. Дата: ГГГГ-ММ-ДД. Время: ЧЧ:ММ. Цвет: #RRGGBB.",
    );
    row(
      "Группа строк: в вариантах задайте столбцы, например title|price:number|photo:image. В шаблоне: [[Rows? &field=`cards` &tpl=`Card`]]. В чанке: [[+idx]] · [[+title]].",
    );
    $("#tvKind").add(new Option("Расширение", "custom"));
    row(
      "Для расширения укажите вид поля и пакет через |, например text|Stamp. Виды: text, textarea, number, date.",
    );
    $("#tvKind").onchange = () => {
      const output = $("#tvOutput"),
        text = { upper: "Заглавные", lower: "Строчные" };
      const options = {
        text,
        textarea: text,
        select: text,
        radio: text,
        date: { dmy: "ДД.ММ.ГГГГ", mdy: "ММ/ДД/ГГГГ" },
        image: { thumbnail: "Адрес миниатюры" },
        resource: { title: "Заголовок страницы" },
        checkbox: { yesno: "Да / Нет" },
        multiselect: { commas: "Через запятую" },
      };
      output.replaceChildren(new Option("Обычный вывод", ""));
      for (const [k, v] of Object.entries(options[$("#tvKind").value] || {}))
        output.add(new Option(v, k));
    };
    $("#tvKind").onchange();
    $("#tvBinding").onchange = () => {
      $("#tvSetting").hidden = $("#tvBinding").value !== "setting";
    };
    for (const k of Object.keys(site.templates))
      $("#tvTemplate").add(new Option(k, k));
    button(list.firstChild, "Применить", () => {
      const k = $("#tvName").value.trim();
      if (!/^[a-zA-Z0-9_-]+$/.test(k) || k in Object.prototype)
        throw Error("Некорректное имя");
      let binding = $("#tvBinding").value;
      if (
        ["title", "slug", "setting"].includes(binding) &&
        !["text", "textarea"].includes($("#tvKind").value)
      )
        throw Error("Этот источник доступен для строки или текста");
      if (binding === "setting") {
        const name = $("#tvSetting").value.trim();
        if (!/^[a-zA-Z0-9_-]{1,96}$/.test(name))
          throw Error("Проверьте ключ настройки");
        binding += ":" + name;
      }
      site.variables[k] = {
        template: $("#tvTemplate").value,
        kind: $("#tvKind").value,
        ...(binding ? { binding } : {}),
        ...($("#tvOutput").value ? { output: $("#tvOutput").value } : {}),
        fallback: $("#tvDefault").value,
        options:
          $("#tvKind").value === "gallery"
            ? []
            : $("#tvOptions")
                .value.split("|")
                .map((x) => x.trim())
                .filter(Boolean),
      };
      changed();
      draw();
      reload();
    });
    row(
      "Блоки страницы: задайте секции через | в вариантах, например Promo=title,body:textarea|Price=cost:number. Сначала создайте одноимённые чанки.",
    );
    for (const [k, tv] of Object.entries(site.variables)) {
      const r = row(
        k + " · " + tv.kind + " · " + (tv.template || "Все шаблоны"),
      );
      button(r, "Изменить", () => {
        $("#tvName").value = k;
        $("#tvKind").value = tv.kind;
        $("#tvKind").onchange();
        $("#tvOutput").value = tv.output || "";
        $("#tvTemplate").value = tv.template;
        const [binding, setting = ""] = (tv.binding || "").split(":");
        $("#tvBinding").value = binding;
        $("#tvSetting").value = setting;
        $("#tvBinding").onchange();
        $("#tvDefault").value = tv.fallback;
        $("#tvOptions").value = tv.options.join("|");
      });
      button(r, "Убрать", () => {
        delete site.variables[k];
        changed();
        draw();
        reload();
      });
    }
  } else if (tool === "trash") {
    for (const p of site.pages.filter((x) => x.deleted)) {
      const r = row(p.title + " · #" + p.id);
      if (role === "viewer") continue;
      button(r, "Вернуть", () => {
        if (site.pages.some((x) => x.id === p.parent && x.deleted))
          throw Error("Сначала восстановите родителя");
        p.deleted = false;
        openPage(p.id);
      });
      if (role === "admin")
        button(r, "Удалить", () => {
          if (site.pages.some((x) => x.parent === p.id))
            throw Error("Сначала удалите дочерние страницы");
          if (confirm("Удалить из корзины?")) {
            site.pages = site.pages.filter((x) => x.id !== p.id);
            delete site.context_settings?.[p.id];
            delete site.object_denials?.[p.id];
            changed();
            reload();
          }
        });
    }
  } else if (tool === "history") {
    for (const rev of await action("history")) {
      const r = row(
        "№ " + rev.version + " · " + rev.author + " · " + rev.created + " UTC",
      );
      button(r, "Загрузить", async () => {
        if (
          !confirm(
            "Заменить содержимое редактора? Для применения нажмите «Сохранить всё».",
          )
        )
          return;
        const old = await action("revision", { version: rev.version });
        old.version = site.version;
        old.groups ??= {};
        old.policies ??= {};
        site = old;
        openPage(1);
      });
    }
  } else if (tool === "users") {
    list.innerHTML =
      '<div class="row"><input placeholder="Имя пользователя" required><select><option value="editor">Редакторы</option><option value="viewer">Наблюдатели</option><option value="admin">Администраторы</option></select></div>';
    for (const k of Object.keys(site.policies || {}))
      $("#list select").add(new Option(k, k));
    button(list.firstChild, "Добавить", async () => {
      const result = await action("create", {
        name: $("#list input").value.trim(),
        role: $("#list select").value,
      });
      await reload();
      const field = document.createElement("input");
      field.readOnly = true;
      field.value = result.key;
      row("Пароль для входа (показывается один раз)").append(field);
      field.select();
    });
    for (const u of await action("users")) {
      const r = row(u.name + " · " + u.role);
      resetButton(r, "manager", u.name);
      button(r, "Отозвать доступ", async () => {
        if (confirm("Удалить пользователя?")) {
          await action("revoke", { name: u.name });
          await reload();
        }
      });
    }
  } else if (tool === "media") {
    if (role === "admin") {
      const presets = (site.crop_presets ??= {});
      const editor = row(
        "Сохраните сайт. Для изображений с заданным фокусом пресеты обновятся в фоне.",
      );
      editor.insertAdjacentHTML(
        "beforeend",
        '<input id="presetName" placeholder="Ключ: banner"><input id="presetW" type="number" value="800" aria-label="Ширина"><input id="presetH" type="number" value="400" aria-label="Высота">',
      );
      button(editor, "Применить размер", () => {
        const name = $("#presetName").value;
        if (
          !/^[a-z0-9-]{1,32}$/.test(name) ||
          ["square", "wide"].includes(name) ||
          name in Object.prototype
        )
          throw Error("Проверьте ключ");
        presets[name] = [+$("#presetW").value, +$("#presetH").value];
        changed();
        reload();
      });
      for (const [name, size] of Object.entries(presets)) {
        button(row(name + " · " + size.join("×")), "Удалить пресет", () => {
          delete presets[name];
          changed();
          reload();
        });
      }
    }
    if (role !== "viewer") {
      const input = document.createElement("input");
      input.type = "file";
      input.accept = "image/png,image/jpeg,image/gif,image/webp";
      input.multiple = true;
      const zone = row(
        "Выберите или перетащите PNG, JPG, GIF, WebP · до 1 МБ каждый",
      );
      zone.append(input);
      const upload = guarded(async (files) => {
        if (input.disabled || !files.length) return;
        input.disabled = true;
        const failures = [];
        for (const file of Array.from(files)) {
          try {
            if (file.size > 1000000) throw Error("Максимум 1 МБ");
            const data = await new Promise((ok, fail) => {
              const reader = new FileReader();
              reader.onload = () => ok(reader.result.split(",")[1]);
              reader.onerror = () => fail(reader.error);
              reader.readAsDataURL(file);
            });
            await action("upload", { name: file.name, data });
          } catch (e) {
            failures.push(file.name + ": " + e.message);
          }
        }
        if (zone.isConnected) await reload();
        if (failures.length) throw Error(failures.join("\n"));
      });
      input.onchange = () => upload(input.files);
      zone.ondragover = (e) => e.preventDefault();
      zone.ondrop = (e) => {
        e.preventDefault();
        upload(e.dataTransfer.files);
      };
    }
    const selection = new Set();
    if (role === "admin") {
      const bar = row("Группа · до 50 изображений");
      const batch = () => {
        if (!selection.size || selection.size > 50)
          throw Error("Отметьте от 1 до 50 изображений");
        return [...selection];
      };
      button(bar, "Описание alt", async () => {
        const files = batch(),
          alt = prompt(
            "Новый общий alt для следующих вставок (" + files.length + ")",
          );
        if (alt === null) return;
        if (!(await action("describe", { ids: files.map((f) => f.id), alt })))
          throw Error("Состав медиатеки изменился");
        await reload();
      });
      button(bar, "Обновить кадры", async () => {
        const files = batch(),
          errors = [];
        if (
          !confirm(
            "Пересоздать варианты по сохранённому фокусу или центру для " +
              files.length +
              " файлов? Каждый файл сохраняется отдельно.",
          )
        )
          return;
        panel.inert = true;
        try {
          for (const f of files) {
            try {
              await action("crop", {
                id: f.id,
                x: f.x < 0 ? 50 : f.x,
                y: f.y < 0 ? 50 : f.y,
              });
            } catch {
              errors.push(f.name);
            }
          }
        } finally {
          panel.inert = false;
        }
        await reload();
        if (errors.length) throw Error("Не обработаны: " + errors.join(", "));
      });
    }
    for (const file of await action("media")) {
      const r = row(
        file.name +
          " · " +
          Math.ceil(file.size / 1024) +
          " КБ" +
          (file.alt ? " · " + file.alt : ""),
      );
      if (role === "admin") {
        const pick = document.createElement("input");
        pick.type = "checkbox";
        pick.setAttribute("aria-label", "Выбрать " + file.name);
        pick.onchange = () =>
          pick.checked ? selection.add(file) : selection.delete(file);
        r.prepend(pick);
      }
      const img = new Image(),
        url = "/media/" + file.id;
      img.src = url + "/thumb";
      img.loading = "lazy";
      r.prepend(img);
      button(r, "Адрес", () => prompt("Путь к файлу", url));
      if (file.webp?.length)
        button(r, "Адаптивный HTML", () => {
          const srcset = file.webp
            .map((w) => url + "/webp/" + w + " " + w + "w")
            .join(", ");
          prompt(
            "Код для шаблона или чанка. Заполните alt и уточните sizes.",
            '<picture><source type="image/webp" srcset="' +
              srcset +
              '" sizes="100vw"><img loading="lazy" src="' +
              url +
              '" alt=""></picture>',
          );
        });
      if (file.x >= 0)
        for (const [kind, title] of [
          ["wide", "Широкий"],
          ["square", "Квадрат"],
          ...Object.keys(baseline.crop_presets || {}).map((name) => [
            name,
            name,
          ]),
        ]) {
          const preview = new Image();
          preview.src = url + "/crop/" + kind;
          preview.loading = "lazy";
          r.append(preview);
          button(r, title, () => prompt(title, preview.getAttribute("src")));
        }
      if (role === "admin")
        button(r, "Кадрировать", () => {
          list.replaceChildren();
          const header = row(
            "Щёлкните на главном объекте. Квадрат до 256×256 и широкий кадр до 960×540 заменят прежние варианты. Оригинал сохранится.",
          );
          const photo = new Image();
          photo.src = url;
          photo.id = "focusImage";
          photo.style =
            "max-width:100%;max-height:45vh;cursor:crosshair;display:block";
          const point = document.createElement("p");
          list.append(photo, point);
          let x = file.x < 0 ? 50 : file.x,
            y = file.y < 0 ? 50 : file.y;
          function show() {
            point.textContent = "Фокус: " + x + "% слева, " + y + "% сверху";
          }
          show();
          photo.onclick = (e) => {
            const box = photo.getBoundingClientRect();
            x = Math.round(((e.clientX - box.left) * 100) / box.width);
            y = Math.round(((e.clientY - box.top) * 100) / box.height);
            show();
          };
          button(header, "Сохранить варианты", async () => {
            await action("crop", { id: file.id, x, y });
            await reload();
          }).id = "saveCrop";
          button(header, "Отмена", reload);
        });
      if (
        tab === "pages" &&
        role !== "viewer" &&
        (!$("#resourceKind") || $("#resourceKind").value === "document")
      )
        button(r, "Вставить", () => {
          const p = site.pages.find((x) => x.id === key);
          const insert = new Image();
          insert.setAttribute("src", url);
          insert.alt = file.alt || "";
          p.content +=
            "\n\n" + insert.outerHTML.replaceAll("[", "&#91;") + "\n";
          openPage(key);
        });
      if (role === "admin")
        button(r, "Удалить", async () => {
          if (
            confirm("Удалить файл сразу? История не восстанавливает файлы.")
          ) {
            await action("delete", { id: file.id });
            await reload();
          }
        });
    }
  }
  if (!list.children.length) list.textContent = "Пока пусто";
}

function pageTools(p) {
  const source = $("#content"),
    label = source.parentElement;
  const kind = p.resource?.type || "document";
  const resourceRow = document.createElement("div");
  resourceRow.className = "row";
  resourceRow.innerHTML =
    '<label>Тип ресурса<select id="resourceKind"><option value="document">Документ</option><option value="weblink">Ссылка</option><option value="symlink">Зеркало</option><option value="static">Из файла</option></select></label>';
  label.before(resourceRow);
  if (
    kind === "document" &&
    role !== "viewer" &&
    !p.restricted &&
    ["html", "default"].includes(p.format || "default")
  )
    button(resourceRow, "Править в макете", () => editCanvas(p)).id =
      "editCanvas";
  if (
    !p.deleted &&
    !p.restricted &&
    role !== "viewer" &&
    baseline?.pages.some((item) => item.id === p.id)
  ) {
    button(resourceRow, "Блокировка", () => leasePanel(p.id)).id = "lease";
    watchEditors(resourceRow, p.id);
  }
  if (
    kind === "document" &&
    p.published &&
    !p.deleted &&
    !p.restricted &&
    role !== "viewer"
  )
    button(resourceRow, "Рабочая версия", () => editorial(p.id)).id =
      "editorial";
  button(resourceRow, "Дочерние страницы", () => childrenTable(p)).id =
    "openChildren";
  if (role === "admin" && kind === "document")
    button(resourceRow, "Подсказки расширений", async () => {
      const title = p.title,
        content = p.content;
      const groups = await action("suggestions", { title, content });
      if (
        tab !== "pages" ||
        key !== p.id ||
        !site.pages.includes(p) ||
        p.title !== title ||
        p.content !== content
      )
        return;
      workspacePanel("Предложения для документа");
      if (!groups.some((g) => g.items.length))
        row("Нет предложений от активных расширений.");
      for (const g of groups)
        for (const item of g.items) {
          const label = item.field === "title" ? "Заголовок" : "SEO-описание";
          const r = row(
            g.name + " · " + item.label + " · " + label + ": " + item.value,
          );
          button(r, "Применить", () => {
            if (item.field === "title") p.title = item.value;
            else (p.seo ??= {}).description = item.value;
            panel.close();
            changed();
            draw();
          });
        }
    }).id = "editorSuggestions";
  const type = $("#resourceKind");
  type.value = kind;
  if (kind === "document" && Object.keys(site.models || {}).length) {
    const select = document.createElement("select");
    select.id = "documentModel";
    select.add(new Option("Обычный документ", ""));
    for (const [k, m] of Object.entries(site.models))
      select.add(new Option(m.label, k));
    select.value = p.model || "";
    select.disabled =
      role !== "admin" && baseline.pages.some((x) => x.id === p.id);
    select.onchange = () => {
      p.model = select.value;
      if (p.model) switchTemplate(p, site.models[p.model].template);
      changed();
      draw();
    };
    resourceRow.append(select);
    if (p.model) {
      $("#template").disabled = true;
      const fields = site.models[p.model].required;
      if (fields.length)
        resourceRow.append("Обязательно: " + fields.join(", "));
    }
  }
  if (role === "admin" && kind !== "weblink") {
    const label = document.createElement("label");
    label.innerHTML =
      '<span>Кеш, с · 0 — выкл.</span><input id="cacheSeconds" type="number" min="0" max="86400" placeholder="По умолчанию">';
    resourceRow.append(label);
    const input = label.querySelector("input");
    input.value = p.cache_seconds ?? "";
    input.oninput = () => {
      if (input.value === "") delete p.cache_seconds;
      else p.cache_seconds = Number(input.value);
      changed();
    };
  }
  if (role === "admin" && p.id !== 1 && kind !== "weblink") {
    const label = document.createElement("label");
    label.innerHTML =
      '<span>Формат страницы</span><select id="pageFormat"><option value="default">HTML без расширения</option><option value="html">HTML · .html</option><option value="txt">Текст · .txt</option><option value="xml">XML · .xml</option><option value="json">JSON · .json</option></select>';
    resourceRow.append(label);
    const format = $("#pageFormat");
    format.value = p.format || "default";
    const custom = document.createElement("div");
    custom.className = "row";
    custom.innerHTML =
      '<input id="customSuffix" aria-label="Расширение" placeholder=".feed"><input id="customMime" aria-label="MIME" placeholder="application/rss+xml">';
    resourceRow.append(custom);
    const refresh = () => {
      custom.hidden = !["txt", "xml", "json"].includes(p.format);
      $("#customSuffix").value = p.suffix || "";
      $("#customMime").value = p.mime || "";
    };
    refresh();
    $("#customSuffix").oninput = (e) => {
      p.suffix = e.target.value.trim();
      changed();
    };
    $("#customMime").oninput = (e) => {
      p.mime = e.target.value.trim();
      changed();
    };
    format.onchange = () => {
      p.format = format.value;
      delete p.mime;
      delete p.suffix;
      refresh();
      changed();
    };
  }
  type.onchange = () => {
    if (type.value === "weblink" && role === "admin") {
      p.format = "default";
      delete p.mime;
      delete p.suffix;
    }
    delete p.model;
    p.mirror_local = false;
    p.redirect_status = 302;
    p.resource =
      type.value === "document"
        ? { type: "document" }
        : { type: type.value, target: "" };
    changed();
    draw();
  };
  if (kind !== "document") {
    const targetLabel = document.createElement("label");
    targetLabel.textContent = {
      weblink: "Адрес или ID страницы",
      symlink: "Исходная страница",
      static: "Путь к файлу",
    }[kind];
    const dest = document.createElement(
      kind === "symlink" ? "select" : "input",
    );
    dest.id = "resourceTarget";
    targetLabel.append(dest);
    resourceRow.append(targetLabel);
    if (kind === "static") {
      dest.placeholder = "local/pages/article.md";
      if (Object.keys(fileSources).length)
        button(resourceRow, "Выбрать файл", () => openTool("files", "Файлы"));
    } else {
      const list =
        kind === "symlink" ? dest : document.createElement("datalist");
      if (kind === "weblink") {
        const status = document.createElement("label");
        status.innerHTML =
          '<span>Статус HTTP</span><select id="redirectStatus"><option value="302">302 · временно</option><option value="301">301 · навсегда</option><option value="307">307 · временно, сохранить метод</option><option value="308">308 · навсегда, сохранить метод</option></select>';
        resourceRow.append(status);
        const codes = $("#redirectStatus");
        codes.value = String(p.redirect_status || 302);
        codes.onchange = () => {
          p.redirect_status = Number(codes.value);
          changed();
        };
        dest.placeholder = "https://example.org или ID";
        list.id = "resourceOptions";
        dest.setAttribute("list", list.id);
        resourceRow.append(list);
      } else list.add(new Option("Выбрать страницу", ""));
      for (const q of site.pages) {
        if (
          q.id === p.id ||
          q.deleted ||
          q.restricted ||
          (kind === "symlink" && q.resource?.type === "weblink")
        )
          continue;
        list.append(new Option("#" + q.id + " · " + q.title, String(q.id)));
      }
    }
    dest.value = p.resource.target || "";
    dest.oninput = () => {
      p.resource.target = dest.value.trim();
      changed();
    };
    label.hidden = true;
    if (kind === "symlink") {
      const choice = document.createElement("label");
      choice.innerHTML =
        '<span>Оформление зеркала</span><select id="mirrorMode"><option value="source">Как у источника</option><option value="local">Свой заголовок, шаблон и поля</option></select>';
      resourceRow.append(choice);
      const mode = $("#mirrorMode");
      mode.value = p.mirror_local ? "local" : "source";
      mode.onchange = () => {
        p.mirror_local = mode.value === "local";
        changed();
        draw();
      };
    }
    $("#template").parentElement.hidden = kind !== "static" && !p.mirror_local;
  }
  const meta = document.createElement("div");
  meta.className = "row";
  meta.innerHTML =
    '<label>Контекст · язык<input placeholder="Наследовать (ru)"></label><label>Публикация с<input type="datetime-local"></label><label>Снять с публикации<input type="datetime-local"></label>';
  label.before(meta);
  const [lang, start, end] = meta.querySelectorAll("input");
  if (role === "admin") {
    const field = document.createElement("label");
    field.textContent = "Домен";
    const input = document.createElement("input");
    input.placeholder = "example.org";
    input.value = p.domain || "";
    input.oninput = () => {
      p.domain = input.value.trim().toLowerCase();
      changed();
    };
    field.append(input);
    meta.append(field);
  }
  lang.id = "lang";
  pageAudience(p, meta);
  const seo = document.createElement("details");
  seo.id = "seoFields";
  seo.innerHTML =
    "<summary>Поиск и соцсети · SEO</summary><small>Для вывода замените title в шаблоне на [[Seo]].</small>";
  for (const [k, title, type, limit] of [
    ["title", "Заголовок", "text", 180],
    ["description", "Описание", "text", 500],
    ["canonical", "Основной адрес", "url", 2048],
    ["image", "Адрес изображения", "url", 2048],
    ["noindex", "Не индексировать", "checkbox"],
    ["nofollow", "Не переходить по ссылкам", "checkbox"],
  ]) {
    const label = document.createElement("label"),
      input = document.createElement("input");
    input.type = type;
    input.id = "seo-" + k;
    if (limit) input.maxLength = limit;
    const attr = type === "checkbox" ? "checked" : "value";
    input[attr] = p.seo?.[k] || (type === "checkbox" ? false : "");
    input.oninput = () => {
      p.seo ??= {};
      p.seo[k] = input[attr];
      changed();
    };
    label.append(title, input);
    seo.append(label);
  }
  meta.after(seo);
  lang.value = p.lang || "";
  lang.oninput = () => {
    p.lang = lang.value.trim();
    changed();
  };
  for (const [el, k] of [
    [start, "start"],
    [end, "end"],
  ]) {
    if (p[k]) {
      const date = new Date(p[k] * 1000);
      el.value = new Date(date - date.getTimezoneOffset() * 60000)
        .toISOString()
        .slice(0, 16);
    }
    el.onchange = () => {
      p[k] = el.value ? Math.floor(new Date(el.value).getTime() / 1000) : 0;
      changed();
    };
  }
  const tools = document.createElement("div");
  tools.className = "row";
  label.before(tools);
  const rich = document.createElement("div");
  rich.id = "rich";
  rich.contentEditable = true;
  rich.hidden = true;
  label.after(rich);
  rich.oninput = () => {
    source.value = p.content = rich.innerHTML;
    changed();
  };
  rich.ondrop = (e) => e.preventDefault();
  rich.onpaste = (e) => {
    e.preventDefault();
    document.execCommand(
      "insertText",
      false,
      e.clipboardData.getData("text/plain"),
    );
  };
  const toggle = button(tools, "Визуальный редактор", async () => {
    if (rich.hidden) {
      rich.innerHTML = await action("format", { content: p.content });
      if (!rich.isConnected) return;
      rich.hidden = false;
      label.hidden = true;
      toggle.textContent = "Исходный код";
      rich.focus();
    } else {
      rich.hidden = true;
      label.hidden = false;
      toggle.textContent = "Визуальный редактор";
    }
    toolbar.hidden = rich.hidden;
  });
  const toolbar = document.createElement("span");
  toolbar.hidden = true;
  tools.append(toolbar);
  toolbar.setAttribute("role", "toolbar");
  toolbar.setAttribute("aria-label", "Форматирование");
  function selection() {
    const s = window.getSelection();
    if (
      !s.rangeCount ||
      !rich.contains(s.getRangeAt(0).commonAncestorContainer)
    )
      throw Error("Установите курсор внутри текста");
    return s.getRangeAt(0).cloneRange();
  }
  function apply(range, cmd, value = null) {
    if (
      !rich.isConnected ||
      rich.hidden ||
      !rich.contains(range.commonAncestorContainer)
    )
      return;
    rich.focus();
    const s = window.getSelection();
    s.removeAllRanges();
    s.addRange(range);
    document.execCommand(cmd, false, value);
    rich.oninput();
  }
  for (const [text, cmd, arg] of [
    ["Ж", "bold"],
    ["К", "italic"],
    ["• Список", "insertUnorderedList"],
    ["1. Список", "insertOrderedList"],
    ["Абзац", "formatBlock", "p"],
    ["Заголовок", "formatBlock", "h2"],
    ["Подзаголовок", "formatBlock", "h3"],
    ["Цитата", "formatBlock", "blockquote"],
    ["Код", "formatBlock", "pre"],
    ["Ссылка", "createLink"],
    ["Убрать ссылку", "unlink"],
    ["Очистить стиль", "removeFormat"],
    ["Отменить", "undo"],
    ["Повторить", "redo"],
    ["Изображение", "image"],
  ]) {
    const control = button(toolbar, text, async () => {
      const range = selection();
      if (cmd === "createLink") {
        if (range.collapsed) throw Error("Выделите текст ссылки");
        const url = prompt("Адрес: https://… или /путь")?.trim();
        if (!url) return;
        if (!/^(https?:\/\/|\/(?!\/)|#)/i.test(url) || /[\s\\]/.test(url))
          throw Error("Проверьте адрес");
        return apply(range, cmd, url);
      }
      if (cmd !== "image") return apply(range, cmd, arg);
      const files = await action("media");
      workspacePanel("Вставка изображения");
      if (!files.length) row("Сначала загрузите изображение в медиатеку.");
      for (const file of files) {
        const line = row(file.name),
          image = new Image(),
          alt = document.createElement("input");
        image.src = "/media/" + file.id + "/thumb";
        image.loading = "lazy";
        line.prepend(image);
        alt.placeholder = "Альтернативный текст";
        line.append(alt);
        button(line, "Вставить", () => {
          const img = new Image();
          img.setAttribute("src", "/media/" + file.id);
          img.alt = alt.value;
          panel.close();
          apply(range, "insertHTML", img.outerHTML);
        }).className = "insertRichImage";
      }
    });
    control.dataset.rich = cmd;
    control.onmousedown = (e) => e.preventDefault();
  }
  const media = button(tools, "Медиа", () => openTool("media", "Медиатека"));
  media.hidden = toggle.hidden = kind !== "document";
  if (role === "admin" && baseline.pages.some((x) => x.id === p.id)) {
    button(tools, "Версии страницы", () => pageVersions(p)).id = "pageVersions";
  }
  if (role === "admin")
    button(tools, "Права ветки", () => {
      workspacePanel("Запреты · " + p.title);
      row(
        "Отметьте запрещённые действия. Запреты наследуются потомками и не расширяют права. Без чтения изменения невозможны.",
      );
      const table = document.createElement("table");
      list.append(table);
      const header = table.insertRow();
      for (const text of [
        "Роль",
        "Чтение",
        "Изменение",
        "Создание",
        "Публикация",
        "Корзина",
      ])
        header.insertCell().textContent = text;
      const values = [];
      for (const name of [
        "editor",
        "viewer",
        ...Object.keys(site.policies || {}),
      ]) {
        const line = table.insertRow();
        line.insertCell().textContent = name;
        for (const perm of ["read", "edit", "create", "publish", "trash"]) {
          const cb = document.createElement("input");
          cb.type = "checkbox";
          cb.checked = !!site.object_denials?.[p.id]?.[name]?.includes(perm);
          cb.setAttribute("aria-label", name + " " + perm);
          line.insertCell().append(cb);
          values.push({ name, perm, cb });
        }
      }
      button(list, "Применить", () => {
        const rules = Object.create(null);
        for (const { name, perm, cb } of values)
          if (cb.checked) (rules[name] ??= []).push(perm);
        site.object_denials ??= {};
        if (Object.keys(rules).length) site.object_denials[p.id] = rules;
        else delete site.object_denials[p.id];
        changed();
        panel.close();
      });
    }).id = "objectMatrix";
  if (role === "admin")
    button(tools, "Настройки ветки", () => contextTools(p)).id =
      "contextSettings";
  if (role === "admin")
    button(tools, "Переводы", () => translationTools(p)).id =
      "translationLinks";
  button(tools, "Копировать", () => {
    const id = Math.max(...site.pages.map((x) => x.id)) + 1;
    site.pages.push({
      ...structuredClone(p),
      id,
      parent: p.parent || 1,
      title: p.title + " — копия",
      slug: "page-" + id,
      domain: "",
      format: role === "admin" ? p.format : "default",
      cache_seconds: role === "admin" ? p.cache_seconds : undefined,
      published: false,
      audience: role === "admin" ? [...(p.audience || [])] : [],
    });
    newPageDefaults(site.pages.at(-1), true);
    openPage(id);
  });
  if (p.id !== 1)
    for (const step of [-1, 1]) {
      button(tools, step < 0 ? "↑" : "↓", () => {
        const siblings = site.pages.filter(
          (x) => x.parent === p.parent && !x.deleted,
        );
        const other = siblings[siblings.indexOf(p) + step];
        if (!other) return;
        const a = site.pages.indexOf(p),
          b = site.pages.indexOf(other);
        [site.pages[a], site.pages[b]] = [other, p];
        changed();
        tree();
      });
    }
}
