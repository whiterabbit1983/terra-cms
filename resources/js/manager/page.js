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
    ["container", "Логический раздел", "checkbox"],
    ["menutitle", "Подпись в меню", "text", 128],
    ["longtitle", "Полный заголовок", "text", 256],
    ["summary", "Описание ресурса", "text", 500],
    ["introtext", "Аннотация", "textarea", 2000],
    ["title", "SEO-заголовок", "text", 180],
    ["description", "SEO-описание", "text", 500],
    ["canonical", "Основной адрес", "url", 2048],
    ["social_title", "Заголовок для соцсетей", "text", 180],
    ["social_description", "Описание для соцсетей", "textarea", 500],
    ["image_alt", "Описание изображения", "text", 420],
    ["image", "Адрес изображения", "url", 2048],
    ["omit_sitemap", "Не включать в sitemap.xml", "checkbox"],
    ["lastmod", "Карта сайта · дата изменения", "date"],
    ["hide_search", "Скрыть из поиска по сайту", "checkbox"],
    ["hide_list", "Скрыть из списков и каталогов", "checkbox"],
    ["noindex", "Не индексировать", "checkbox"],
    ["nofollow", "Не переходить по ссылкам", "checkbox"],
  ]) {
    const label = document.createElement("label"),
      input = document.createElement(type === "textarea" ? type : "input");
    if (type !== "textarea") input.type = type;
    input.id = "seo-" + k;
    if (limit) input.maxLength = limit;
    const attr = type === "checkbox" ? "checked" : "value";
    input[attr] = p.seo?.[k] || (type === "checkbox" ? false : "");
    input.oninput = () => {
      p.seo ??= {};
      p.seo[k] = input[attr];
      if (k === "container") tree();
      changed();
    };
    label.append(title, input);
    seo.append(label);
  }
  for(const [key,label,values] of [
    ["og_type","Open Graph",["website","article","profile"]],
    ["changefreq","Карта сайта · частота",["always","hourly","daily","weekly","monthly","yearly","never"]],
    ["priority","Карта сайта · приоритет",Array.from({length:11},(_,i)=>(i/10).toFixed(1))],
    ["schema_type","Schema.org",["WebPage","Article","NewsArticle","BlogPosting","AboutPage","ContactPage"]],
    ["card","Twitter Card",["summary","summary_large_image"]],
  ]){
    const l=document.createElement("label"),select=document.createElement("select");
    select.id="seo-"+key;select.add(new Option("—",""));
    for(const v of values)select.add(new Option(v,v));
    select.value=p.seo?.[key]||"";
    select.onchange=()=>{(p.seo??={})[key]=select.value;changed()};
    l.append(label,select);seo.append(l);
  }
  snippetPreview(seo,p);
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
