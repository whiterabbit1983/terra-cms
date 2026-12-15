async function library(action, data = {}) {
  return JSON.parse(await api("media", { action, ...data }));
}
function mediaMatch(file, text, path, tag, kind) {
  const terms = text.trim().toLowerCase().split(/\s+/);
  const all = [
    file.name,
    file.folder,
    file.alt,
    file.caption,
    file.credit,
    "#" + file.id,
    ...file.tags,
  ]
    .join(" ")
    .toLowerCase();
  return (
    terms.every((t) => all.includes(t)) &&
    (path === "/" ||
      file.folder === path ||
      (path && file.folder.startsWith(path + "/"))) &&
    (!tag || file.tags.includes(tag)) &&
    (!kind || file.mime === kind)
  );
}
function mediaFilters(files, folders, selection) {
  const bar = row("Фильтры"),
    input = document.createElement("input"),
    count = document.createElement("output");
  input.type = "search";
  input.placeholder = "Название, #ID, alt или тег";
  input.id = "mediaQuery";
  bar.append(input);
  function filter(label, values) {
    const s = document.createElement("select");
    s.setAttribute("aria-label", label);
    s.add(new Option(label, ""));
    for (const v of values) s.add(new Option(v, v));
    bar.append(s);
    return s;
  }
  const source = filter("Корень", folders);
  source.add(new Option("Все папки", "/"), 0);
  source.value = "/";
  const tag = filter(
    "Все теги",
    Array.from(new Set(files.flatMap((f) => f.tags))).sort(),
  );
  const kind = filter(
    "Все форматы",
    Array.from(new Set(files.map((f) => f.mime))),
  );
  bar.append(count);
  const rows = [];
  bar.oninput = () => {
    let n = 0;
    for (const [file, r] of rows) {
      r.hidden = !mediaMatch(
        file,
        input.value,
        source.value,
        tag.value,
        kind.value,
      );
      if (!r.hidden) n++;
      else if (selection.delete(file))
        r.querySelector("input[type=checkbox]").checked = false;
    }
    count.textContent = n + " / " + files.length;
  };
  count.textContent = files.length + " / " + files.length;
  return rows;
}
async function mediaPanel(reload) {
  const folders = await library("folders");
  const locationBar = row("Папки медиатеки"),
    folder = document.createElement("select");
  folder.id = "libraryFolder";
  folder.add(new Option("Корень", ""));
  for (const path of folders) folder.add(new Option(path, path));
  locationBar.append(folder);
  if (role === "admin") {
    button(locationBar, "Новая папка", async () => {
      const name = prompt("Имя вложенной папки");
      if (!name) return;
      await library("create", {
        path: [folder.value, name].filter(Boolean).join("/"),
      });
      await reload();
    }).id = "newMediaFolder";
    button(locationBar, "Удалить пустую", async () => {
      if (!folder.value || !confirm("Удалить " + folder.value + "?")) return;
      await library("remove", { path: folder.value });
      await reload();
    });
  }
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
      if (files.length > 100) throw Error("До 100 файлов в очереди");
      input.disabled = true;
      const queue = Array.from(files),
        progress = document.createElement("progress"),
        status = document.createElement("output"),
        report = document.createElement("ol");
      progress.id = "uploadProgress";
      progress.max = queue.length;
      progress.value = 0;
      status.setAttribute("aria-live", "polite");
      zone.append(progress, status, report);
      let stop = false;
      button(zone, "Остановить после файла", () => {
        stop = true;
      }).id = "stopUpload";
      const items = queue.map((file) => {
        const el = document.createElement("li");
        el.textContent = file.name + " · ожидает";
        report.append(el);
        return el;
      });
      for (const [i, file] of queue.entries()) {
        if (stop || !zone.isConnected || !panel.open) break;
        items[i].textContent = file.name + " · загрузка";
        status.textContent = i + 1 + " / " + queue.length;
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
          items[i].textContent = file.name + " · ошибка: " + e.message;
          progress.value++;
          continue;
        }
        items[i].textContent = file.name + " · готово";
        progress.value++;
      }
      if (zone.isConnected && panel.open) {
        await reload();
        if ($("#mediaQuery")) {
          const result = document.createElement("details"),
            title = document.createElement("summary");
          title.textContent =
            "Обработано: " + progress.value + " / " + queue.length;
          result.id = "uploadReport";
          result.append(title, report);
          list.prepend(result);
        }
      }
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
    button(bar, "Переместить в выбранную папку", async () => {
      await library("move", {
        folder: folder.value,
        ids: batch().map((f) => f.id),
      });
      await reload();
    }).id = "moveMedia";
    button(bar, "Теги и категории", async () => {
      const files = batch(),
        text = prompt(
          "Заменить теги через запятую. Категории: цвет:красный. Пустая строка удалит все теги.",
          files.length === 1 ? files[0].tags.join(", ") : "",
        );
      if (text === null) return;
      await library("tags", {
        ids: files.map((f) => f.id),
        tags: text
          .split(",")
          .map((t) => t.trim())
          .filter(Boolean),
      });
      await reload();
    }).id = "mediaTags";
    button(bar, "Метаданные", () => {
      const files = batch(),
        args = { ids: files.map((f) => f.id) };
      list.replaceChildren();
      row(
        "Изменить отмеченные поля для " +
          files.length +
          " изображений. Пустое значение очищает поле.",
      );
      const fields = [];
      for (const [key, title] of [
        ["alt", "Альтернативный текст"],
        ["caption", "Подпись"],
        ["credit", "Автор / источник"],
      ]) {
        const r = row(title),
          check = document.createElement("input"),
          value = document.createElement("input");
        check.type = "checkbox";
        check.setAttribute("aria-label", "Изменить " + title);
        value.setAttribute("aria-label", title);
        if (files.length === 1) value.value = files[0][key];
        value.oninput = () => (check.checked = true);
        r.prepend(check);
        r.append(value);
        fields.push({ key, check, value });
      }
      button(list, "Применить", async () => {
        const patch = { ...args };
        for (const { key, check, value } of fields)
          if (check.checked) patch[key] = value.value;
        if (Object.keys(patch).length === 1) throw Error("Отметьте поля");
        await library("metadata", patch);
        await reload();
      }).id = "applyMetadata";
      button(list, "Назад", reload);
    }).id = "editMetadata";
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
  const files = await action("media"),
    rows = mediaFilters(files, folders, selection);
  for (const file of files) {
    const r = row(
      (file.folder ? file.folder + "/" : "") +
        file.name +
        " · " +
        Math.ceil(file.size / 1024) +
        " КБ" +
        (file.alt ? " · " + file.alt : "") +
        [file.caption, file.credit]
          .filter(Boolean)
          .map((s) => " · " + s)
          .join("") +
        file.tags.map((t) => " #" + t).join(""),
    );
    rows.push([file, r]);
    r.dataset.imageId = file.id;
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
        ...Object.keys(baseline.crop_presets || {}).map((name) => [name, name]),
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
        p.content += "\n\n" + insert.outerHTML.replaceAll("[", "&#91;") + "\n";
        openPage(key);
      });
    if (role === "admin")
      button(r, "Удалить", async () => {
        if (confirm("Удалить файл сразу? История не восстанавливает файлы.")) {
          await action("delete", { id: file.id });
          await reload();
        }
      });
  }
}
