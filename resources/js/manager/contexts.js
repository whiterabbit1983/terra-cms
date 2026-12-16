function routeTools(reload) {
  button(list,"Проверить и изменить SEO",seoPanel).id="seoBatch";
  button(list,"Повторы SEO",()=>discoveryPanel("duplicates")).id="seoDuplicates";
  button(list,"Без входящих ссылок",()=>discoveryPanel("orphans")).id="seoOrphans";
  slugControls();
  const panel = row("Индексация · sitemap.xml и robots.txt");
  panel.insertAdjacentHTML(
    "beforeend",
    '<select id="crawlRoot"></select><input id="crawlOrigin" placeholder="https://example.org"><textarea id="crawlRules" aria-label="robots.txt"></textarea>',
  );
  const root = $("#crawlRoot");
  for (const p of site.pages)
    if (p.id === 1 || p.domain)
      root.add(new Option(p.domain || "Основной сайт", p.id));
  root.onchange = () => {
    const c = site.crawlers?.[root.value];
    $("#crawlOrigin").value = c?.origin || "";
    $("#crawlRules").value = c?.robots ?? "User-agent: *\nDisallow: /admin";
  };
  root.onchange();
  button(panel, "Применить индексацию", () => {
    site.crawlers ??= {};
    const origin = $("#crawlOrigin").value.trim().replace(/\/$/, "");
    if (origin)
      site.crawlers[root.value] = { origin, robots: $("#crawlRules").value };
    else delete site.crawlers[root.value];
    changed();
    reload();
  });
  row(
    "Пустой адрес отключает генерацию. Строка Sitemap добавляется автоматически. После применения сохраните всё.",
  );
  site.redirects ??= {};
  site.error_pages ??= {};
  row(
    "Действующие страницы имеют приоритет. Цель должна быть опубликована и доступна на том же домене. Для применения нажмите «Сохранить всё».",
  );
  function target(r, id) {
    const select = document.createElement("select");
    select.add(new Option("Не выбрана", ""));
    for (const p of site.pages)
      if (!p.deleted && p.resource?.type !== "weblink")
        select.add(new Option("#" + p.id + " · " + p.title, p.id));
    select.value = id || "";
    r.append(select);
    return select;
  }
  for (const code of [403, 404, 500]) {
    const select = target(row("Ошибка " + code), site.error_pages[code]);
    select.onchange = () => {
      if (select.value) site.error_pages[code] = Number(select.value);
      else delete site.error_pages[code];
      changed();
    };
  }
  const r = row("Старый путь");
  r.insertAdjacentHTML(
    "beforeend",
    '<input id="oldPath" placeholder="/old/page.html"><select id="redirectCode"><option>301</option><option>302</option><option>307</option><option>308</option></select>',
  );
  const dest = target(r);
  dest.id = "redirectDest";
  button(r, "Применить", () => {
    const path = $("#oldPath").value.trim();
    if (!path.startsWith("/") || !dest.value)
      throw Error("Укажите путь и страницу");
    site.redirects[path] = {
      status: Number($("#redirectCode").value),
      target: Number(dest.value),
    };
    changed();
    reload();
  });
  for (const [path, rule] of Object.entries(site.redirects)) {
    const line = row(rule.status + " · " + path + " → #" + rule.target);
    button(line, "Изменить", () => {
      $("#oldPath").value = path;
      $("#redirectCode").value = rule.status;
      dest.value = rule.target;
    });
    button(line, "Удалить", () => {
      delete site.redirects[path];
      changed();
      reload();
    });
  }
}

function dictionaryTools(locale = "ru") {
  list.replaceChildren();
  site.dictionaries ??= {};
  row(
    "Язык страницы → базовый язык → ru. Вызов: [[%nav.home]]. Для применения нажмите «Сохранить всё».",
  );
  const line = row("Язык");
  line.insertAdjacentHTML(
    "beforeend",
    '<input id="locale" placeholder="en-gb" maxlength="16"><input id="word" placeholder="nav.home" maxlength="100"><textarea id="translation" placeholder="Перевод"></textarea>',
  );
  $("#locale").value = locale;
  const entries = Object.entries(site.dictionaries);
  button(line, "Применить", () => {
    const lang = $("#locale").value.trim().toLowerCase().replaceAll("_", "-"),
      key = $("#word").value.trim();
    if (
      !/^[a-z0-9]+(-[a-z0-9]+)*$/.test(lang) ||
      !/^[a-zA-Z0-9_.-]+$/.test(key)
    )
      throw Error("Проверьте код языка и ключ");
    const dict = Object.hasOwn(site.dictionaries, lang)
      ? site.dictionaries[lang]
      : {};
    site.dictionaries = {
      ...site.dictionaries,
      [lang]: { ...dict, [key]: $("#translation").value },
    };
    changed();
    dictionaryTools(lang);
  });
  const filter = row("Языки");
  for (const [lang] of entries)
    button(filter, lang, () => dictionaryTools(lang)).classList.toggle(
      "active",
      lang === locale,
    );
  const keys = new Set(entries.flatMap(([, dict]) => Object.keys(dict)));
  for (const key of [...keys].sort()) {
    const dict = Object.hasOwn(site.dictionaries, locale)
      ? site.dictionaries[locale]
      : {};
    const own = Object.hasOwn(dict, key);
    const r = row(key + " · " + (own ? dict[key] : "нет перевода"));
    button(r, own ? "Изменить" : "Перевести", () => {
      $("#locale").value = locale;
      $("#word").value = key;
      $("#translation").value = own ? dict[key] : "";
      $("#translation").focus();
    });
    if (own)
      button(r, "Удалить", () => {
        delete dict[key];
        if (!Object.keys(dict).length) delete site.dictionaries[locale];
        changed();
        dictionaryTools(locale);
      });
  }
}

function siteContexts(reload) {
  site.contexts ??= {};
  row(
    "Корни контекстов — главная или страницы первого уровня с доменом. Для нового контекста создаётся черновик. Сохраните всё для применения.",
  );
  const form = row("Контекст");
  form.insertAdjacentHTML(
    "beforeend",
    '<select id="contextRoot"><option value="">Новая страница</option></select><input id="contextName" placeholder="Название"><input id="contextHost" placeholder="example.org"><input id="contextLang" placeholder="Язык"><label><input id="isolated" type="checkbox">Только свои настройки</label><label><input id="disabledContext" type="checkbox">Отключён</label>',
  );
  const root = $("#contextRoot");
  for (const p of site.pages)
    if (
      (p.id === 1 || p.parent === 1) &&
      p.resource?.type !== "weblink" &&
      (!p.deleted || site.contexts[p.id])
    )
      root.add(new Option("#" + p.id + " " + p.title, p.id));
  root.onchange = () => {
    const page = site.pages.find((p) => p.id === Number(root.value)),
      ctx = site.contexts[root.value];
    $("#contextName").value = ctx?.name || page?.title || "";
    $("#contextHost").value = page?.domain || "";
    $("#contextLang").value = page?.lang || "";
    $("#isolated").checked = ctx?.isolated ?? !page;
    $("#disabledContext").checked = !!ctx?.disabled;
  };
  root.onchange();
  button(form, "Применить", () => {
    const name = $("#contextName").value.trim(),
      domain = $("#contextHost").value.trim().toLowerCase();
    if (!name || (!domain && root.value !== "1"))
      throw Error("Укажите название и домен");
    if (
      domain &&
      site.pages.some((p) => p.id !== Number(root.value) && p.domain === domain)
    )
      throw Error("Домен уже занят");
    let page = site.pages.find((p) => p.id === Number(root.value));
    if (!page) {
      const id = Math.max(...site.pages.map((p) => p.id)) + 1;
      page = {
        id,
        parent: 1,
        slug: "context-" + id,
        title: name,
        content: "",
        template: site.pages.find((p) => p.id === 1).template,
        fields: {},
        published: false,
        menu: false,
        audience: [],
      };
      site.pages.push(page);
    }
    page.domain = domain;
    page.lang = $("#contextLang").value.trim();
    site.contexts[page.id] = {
      name,
      isolated: $("#isolated").checked,
      disabled: $("#disabledContext").checked,
    };
    changed();
    draw();
    reload();
  }).id = "applyContext";
  for (const [id, c] of Object.entries(site.contexts)) {
    const p = site.pages.find((p) => p.id === Number(id));
    const r = row(
      c.name +
        " · " +
        (p?.domain || "Основной сайт") +
        (c.disabled ? " · отключён" : ""),
    );
    button(r, "Изменить", () => {
      root.value = id;
      root.onchange();
    });
    if (p) {
      button(r, "Настройки", () => contextTools(p));
      button(r, "К странице", () => {
        panel.close();
        key = p.id;
        tab = "pages";
        draw();
      });
    }
    button(r, "Снять профиль", () => {
      if (
        !confirm(
          "Домен и страницы сохранятся. Отключение и изоляция настроек будут сняты. Продолжить?",
        )
      )
        return;
      delete site.contexts[id];
      changed();
      reload();
    });
  }
}
function translationTools(p) {
  workspacePanel("Переводы · " + p.title);
  const pages = site.pages.filter((x) => !x.deleted && !x.restricted),
    byId = new Map(pages.map((x) => [x.id, x]));
  function lang(x) {
    while (x && !x.lang && !x.domain && x.id !== 1) x = byId.get(x.parent);
    return (x?.lang || "ru").toLowerCase().replaceAll("_", "-");
  }
  const group = p.fields.translation;
  const members = group
    ? pages.filter((x) => x.fields.translation === group)
    : [p];
  const used = new Set(members.map(lang));
  const options = pages.filter((x) => !used.has(lang(x)));
  const missing = [...new Set(options.map(lang))];
  row(
    "Язык: " +
      lang(p) +
      " · отсутствуют: " +
      (missing.join(", ") || "нет") +
      ". Сохраните весь сайт после изменений.",
  );
  function link(x) {
    const id = group || "tr-" + crypto.randomUUID();
    p.fields.translation = id;
    x.fields.translation = id;
    changed();
    panel.close();
    draw();
    translationTools(p);
  }
  for (const x of members) {
    const line = row(
      lang(x) +
        " · #" +
        x.id +
        " " +
        x.title +
        (x.published ? "" : " · черновик"),
    );
    if (x !== p)
      button(line, "Открыть", () => {
        panel.close();
        key = x.id;
        draw();
      });
    if (group)
      button(line, "Отвязать", () => {
        delete x.fields.translation;
        changed();
        panel.close();
        draw();
        translationTools(p);
      });
  }
  for (const create of [false, true]) {
    const line = row(create ? "Родитель нового перевода" : "Готовый перевод");
    const select = document.createElement("select");
    select.id = create ? "translationParent" : "translationTarget";
    line.append(select);
    for (const x of options)
      if (create || !x.fields.translation)
        select.add(new Option(lang(x) + " · #" + x.id + " " + x.title, x.id));
    button(line, create ? "Создать черновик" : "Связать", () => {
      const target = byId.get(+select.value);
      if (!target) return;
      if (!create) return link(target);
      if (
        !confirm(
          "Скопировать текст и поля в другую ветку? Проверьте унаследованные права перед публикацией.",
        )
      )
        return;
      const id = Math.max(...site.pages.map((x) => x.id)) + 1;
      const copy = {
        ...structuredClone(p),
        id,
        parent: target.id,
        slug: "translation-" + id,
        lang: "",
        domain: "",
        published: false,
        start: 0,
        end: 0,
        menu: false,
        seo: {},
      };
      site.pages.push(copy);
      link(copy);
    }).disabled =
      !select.length ||
      (create && (p.resource?.type || "document") !== "document");
  }
}
function preferenceTools(reload) {
  const specs = (site.setting_specs ??= {});
  const header = row(
    "Публичные значения [[++ключ]]. Не храните здесь пароли или ключи доступа.",
  );
  header.insertAdjacentHTML(
    "beforeend",
    '<input id="prefKey" placeholder="Ключ"><input id="prefGroup" placeholder="Группа"><input id="prefLabel" placeholder="Подпись"><select id="prefKind"><option value="text">Строка</option><option value="textarea">Текст</option><option value="number">Число</option><option value="checkbox">Флажок</option><option value="date">Дата</option><option value="color">Цвет</option><option value="image">Изображение</option></select><label><input id="prefRequired" type="checkbox"> Обязательно</label>',
  );
  button(header, "Настроить", () => {
    const k = $("#prefKey").value.trim();
    if (!/^[a-zA-Z0-9_-]+$/.test(k) || k in Object.prototype)
      throw Error("Проверьте ключ");
    specs[k] = {
      group: $("#prefGroup").value.trim() || "Общие",
      label: $("#prefLabel").value.trim() || k,
      kind: $("#prefKind").value,
      required: $("#prefRequired").checked,
    };
    site.settings[k] ??= specs[k].kind === "checkbox" ? "0" : "";
    changed();
    reload();
  }).id = "applyPref";
  let last = "";
  for (const [key, s] of Object.entries(specs).sort((a, b) =>
    a[1].group.localeCompare(b[1].group, "ru"),
  )) {
    if (last !== s.group) {
      last = s.group;
      const h = document.createElement("h3");
      h.textContent = last;
      list.append(h);
    }
    const line = row(
      s.label + (s.required ? " *" : "") + " · [[++" + key + "]]",
    );
    if (s.kind === "image") {
      const input = document.createElement("input");
      input.value = site.settings[key] || "";
      input.placeholder = "/media/1";
      input.oninput = () => {
        site.settings[key] = input.value;
        changed();
      };
      line.append(input);
      button(line, "Выбрать", async () => {
        const files = await action("media");
        list.replaceChildren();
        button(row("Изображения"), "Назад", reload);
        for (const f of files)
          button(row(f.name), "Выбрать", () => {
            site.settings[key] = "/media/" + f.id;
            changed();
            reload();
          });
      });
    } else
      line.append(
        tvControl({ fields: site.settings }, key, {
          kind: s.kind,
          options: [],
        }),
      );
    button(line, "Свойства", () => {
      $("#prefKey").value = key;
      $("#prefGroup").value = s.group;
      $("#prefLabel").value = s.label;
      $("#prefRequired").checked = s.required;
      $("#prefKind").value = s.kind;
      $("#prefKey").focus();
    });
    button(line, "Снять тип", () => {
      delete specs[key];
      changed();
      reload();
    });
  }
}
function contextTools(page) {
  if (!panel.open) workspacePanel("Настройки ветки · #" + page.id);
  list.replaceChildren();
  row(
    "Значения действуют с этой страницы и ниже. Пустое значение заменяет родительское. Для применения нажмите «Сохранить всё».",
  );
  const settings = site.context_settings || {};
  const values = new Map(Object.entries(settings[page.id] || {}));
  const inherited = new Map(
    Object.entries(site.settings || {}).map(([k, v]) => [
      k,
      { v, source: "Сайт" },
    ]),
  );
  let parent = site.pages.find((p) => p.id === page.parent);
  const chain = [];
  while (parent && !chain.includes(parent)) {
    chain.unshift(parent);
    parent = site.pages.find((p) => p.id === parent.parent);
  }
  for (const p of chain) {
    if (site.contexts?.[p.id]?.isolated) inherited.clear();
    for (const [k, v] of Object.entries(settings[p.id] || {}))
      inherited.set(k, { v, source: "#" + p.id });
  }
  if (site.contexts?.[page.id]?.isolated) inherited.clear();
  const line = row("Ключ и значение");
  line.insertAdjacentHTML(
    "beforeend",
    '<input id="contextKey" placeholder="site_name"><input id="contextValue" placeholder="Значение">',
  );
  function update() {
    site.context_settings ??= {};
    if (values.size)
      site.context_settings[page.id] = Object.fromEntries(values);
    else delete site.context_settings[page.id];
    changed();
    contextTools(page);
  }
  button(line, "Применить", () => {
    const k = $("#contextKey").value.trim();
    if (!/^[A-Za-z0-9_-]+$/.test(k))
      throw Error("Укажите ключ латиницей без пробелов");
    values.set(k, $("#contextValue").value);
    update();
  });
  for (const k of new Set([...values.keys(), ...inherited.keys()])) {
    const own = values.has(k);
    const v = own ? values.get(k) : inherited.get(k).v;
    const r = row(
      "[[++" +
        k +
        "]] · " +
        (own ? "здесь" : inherited.get(k).source) +
        " · " +
        v,
    );
    button(r, own ? "Изменить" : "Переопределить", () => {
      $("#contextKey").value = k;
      $("#contextValue").value = v;
    });
    if (own)
      button(r, "Наследовать", () => {
        values.delete(k);
        update();
      });
  }
}
