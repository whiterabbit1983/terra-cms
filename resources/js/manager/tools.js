const panel = $("#panel"),
  list = $("#list");
async function action(action, args = {}) {
  return JSON.parse(await api("action", { action, ...args }));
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
