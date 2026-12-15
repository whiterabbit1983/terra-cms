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
          "widths",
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
            if (blocks && key === "photo") {
              if (fields.type === "image") {
                delete fields.widths;
                set(JSON.stringify(rows));
              }
              paint();
            }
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
      if (blocks && fields.type === "image") {
        button(
          card,
          fields.widths ? "Оригинал вместо WebP" : "Адаптивные варианты WebP",
          async () => {
            if (fields.widths) delete fields.widths;
            else {
              const file = (await action("media")).find(
                (f) => "/media/" + f.id === fields.photo,
              );
              if (!file?.webp?.length)
                throw Error("Выберите изображение с WebP");
              fields.widths = file.webp.join(",");
            }
            update();
          },
        ).className = "responsiveImage";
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
