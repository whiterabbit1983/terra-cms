const fileSources = __FILE_SOURCES__;
async function extraTool(tool, reload) {
  if (tool === "access") return accessTools(reload);
  if (tool === "files")
    return browse(
      Object.hasOwn(fileSources, "local")
        ? "local"
        : Object.keys(fileSources)[0],
      "",
    );
  if (tool === "packages") return packageTools(reload);
  if (tool === "import") {
    row(
      "Выберите снимок сайта или результат конвертации MODX. Данные в редакторе будут заменены. Сохранение выполняется отдельно.",
    );
    selectFile(
      "Загрузить JSON",
      async (file) => {
        const incoming = JSON.parse(await file.text());
        if (
          !incoming.pages?.some((p) => p.id === 1) ||
          !incoming.templates ||
          !incoming.chunks
        )
          throw Error("Некорректный снимок");
        incoming.version = site.version;
        for (const field of [
          "settings",
          "variables",
          "plugins",
          "snippets",
          "groups",
          "policies",
        ])
          incoming[field] ??= {};
        const response = await api("preview", { site: incoming, id: 1 });
        if (
          response === undefined ||
          !confirm("Заменить содержимое редактора?")
        )
          return;
        site = incoming;
        openPage(1);
      },
      ".json",
    );
    button(list, "Выгрузить снимок", () => {
      const a = document.createElement("a");
      a.href = URL.createObjectURL(
        new Blob([JSON.stringify(site, null, 2)], { type: "application/json" }),
      );
      a.download = "site-" + site.version + ".json";
      a.click();
      setTimeout(() => URL.revokeObjectURL(a.href), 1000);
    });
  }
}
function selectFile(label, fn, accept = "") {
  const input = document.createElement("input");
  input.type = "file";
  input.accept = accept;
  input.onchange = guarded(async () => {
    if (input.files[0]) await fn(input.files[0]);
  });
  row(label).append(input);
}

function configTransfer() {
  if (dirty) throw Error("Сначала сохраните изменения сайта.");
  const call = async (data) => JSON.parse(await api("v1/transfer", data));
  row(
    "Переносите только доверенные файлы. Сверьте исходники и публичные настройки перед применением.",
  );
  button(list, "Выгрузить JSON", async () => {
    const bundle = await call({ action: "export" });
    const link = document.createElement("a");
    link.href = URL.createObjectURL(
      new Blob([JSON.stringify(bundle)], { type: "application/json" }),
    );
    link.download = "terra-config.json";
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 30000);
  });
  const preview = document.createElement("div");
  selectFile(
    "Проверить JSON",
    async (file) => {
      preview.replaceChildren();
      if (file.size > 15 * 1024 * 1024) throw Error("Файл больше 15 МБ");
      const request = {
        action: "merge",
        version: site.version,
        bundle: JSON.parse(await file.text()),
      };
      const { plan, approval } = await call(request);
      const pre = document.createElement("pre");
      pre.textContent = plan.join("\n") || "Нет изменений";
      preview.append(pre);
      if (plan.length)
        button(preview, "Применить изменения", async () => {
          if (
            dirty ||
            !confirm(
              "Добавить (+) и заменить (~) перечисленные объекты? Изменения вступят в силу сразу.",
            )
          )
            return;
          await call({ ...request, approval });
          location.reload();
        });
    },
    ".json",
  );
  list.append(preview);
}

function accessTools(reload) {
  site.groups ??= {};
  site.policies ??= {};
  row(
    "Группы ресурсов включают выбранные страницы и их потомков. Вне группы видна структура сайта, но не текст и поля страниц.",
  );
  const group = row("Группа ресурсов");
  const groupName = document.createElement("input");
  groupName.placeholder = "news";
  group.append(groupName);
  const roots = document.createElement("select");
  roots.multiple = true;
  roots.size = 5;
  for (const p of site.pages)
    roots.add(new Option("#" + p.id + " " + p.title, p.id));
  group.append(roots);
  function validateKey(key) {
    if (!/^[A-Za-z0-9_-]+$/.test(key) || key in Object.prototype)
      throw Error("Укажите уникальное имя латиницей");
  }
  function refresh() {
    changed();
    reload();
  }
  button(group, "Применить", () => {
    const k = groupName.value.trim();
    validateKey(k);
    site.groups[k] = Array.from(roots.selectedOptions, (x) => Number(x.value));
    refresh();
  });
  for (const [name, ids] of Object.entries(site.groups)) {
    const r = row(name + " · #" + ids.join(", #"));
    button(r, "Изменить", () => {
      groupName.value = name;
      for (const opt of roots.options) opt.selected = ids.includes(+opt.value);
    });
    button(r, "Убрать", () => {
      delete site.groups[name];
      refresh();
    });
  }
  const policy = row("Политика");
  const policyName = document.createElement("input");
  policyName.placeholder = "writers";
  policy.append(policyName);
  const groups = document.createElement("select");
  groups.multiple = true;
  groups.size = 4;
  groups.add(new Option("Все ресурсы", "*"));
  for (const name of Object.keys(site.groups))
    groups.add(new Option(name, name));
  policy.append(groups);
  const scope = document.createElement("label"),
    contexts = document.createElement("select");
  contexts.multiple = true;
  contexts.id = "policyContexts";
  for (const p of site.pages)
    if (p.id === 1 || p.domain)
      contexts.add(
        new Option(
          "#" + p.id + " · " + (p.domain || "Основной сайт"),
          String(p.id),
        ),
      );
  scope.append("Контексты (пусто — все)", contexts);
  policy.append(scope);
  const flags = {};
  for (const [grant, text] of Object.entries({
    read_all: "Чтение всех страниц выбранных контекстов",
    edit: "Редактирование",
    create: "Создание",
    publish: "Публикация и адрес",
    trash: "Корзина",
    upload: "Загрузка в медиатеку",
  })) {
    const label = document.createElement("label");
    const box = document.createElement("input");
    flags[grant] = box;
    box.type = "checkbox";
    label.append(box, text);
    policy.append(label);
  }
  button(policy, "Применить", () => {
    const k = policyName.value.trim();
    validateKey(k);
    if (["root", "admin", "editor", "viewer"].includes(k))
      throw Error("Зарезервированная роль");
    site.policies[k] = {
      groups: Array.from(groups.selectedOptions, (x) => x.value),
      contexts: Array.from(contexts.selectedOptions, (x) => Number(x.value)),
      grants: Object.keys(flags).filter((g) => flags[g].checked),
    };
    refresh();
  });
  for (const [name, rights] of Object.entries(site.policies)) {
    const r = row(
      name +
        " · " +
        rights.groups.join(", ") +
        " · " +
        rights.grants.join(", ") +
        (rights.contexts?.length
          ? " · Контексты: " + rights.contexts.join(", ")
          : ""),
    );
    button(r, "Изменить", () => {
      policyName.value = name;
      for (const opt of contexts.options)
        opt.selected = rights.contexts?.includes(Number(opt.value)) || false;
      for (const opt of groups.options)
        opt.selected = rights.groups.includes(opt.value);
      for (const k of Object.keys(flags))
        flags[k].checked = rights.grants.includes(k);
    });
    button(r, "Убрать", () => {
      delete site.policies[name];
      refresh();
    });
  }
  row("Сохраните сайт, затем назначьте политику при создании пользователя.");
}

async function packageTools(reload) {
  button(list, "Темы сайта", () => themePanel(reload)).id = "websiteThemes";
  button(list, "Обмен компонентами", () => componentPanel(reload));
  const request = async (action, args = {}) =>
    JSON.parse(await api("packages", { action, ...args }));
  row(
    "Устанавливайте только проверенные пакеты. Обычная установка отключает пакет. Совместное обновление сразу активирует выбранные версии.",
  );
  selectFile(
    "Пакет",
    async (file) => {
      const pkg = JSON.parse(await file.text());
      if (
        !confirm(
          "Установить или заменить " + pkg.name + " " + pkg.version + "?",
        )
      )
        return;
      await request("install", { package: pkg });
      await reload();
    },
    ".json",
  );
  const requires = (pkg) =>
    Object.entries(pkg.requires || {})
      .map(([name, range]) => name + " " + range)
      .join(", ");
  button(list, "Каталог расширений и обновления", async () => {
    const entries = await request("catalog");
    list.replaceChildren();
    button(list, "← Установленные", reload);
    if (!entries.length)
      row(
        "Каталог пуст. Настройте TERRA_PACKAGE_CATALOG или TERRA_REPOSITORY_URL на сервере.",
      );
    const upgrades = new Set();
    if (entries.some((p) => p.newer))
      button(list, "Проверить совместное обновление", async () => {
        const digests = [...upgrades];
        if (!digests.length)
          throw Error("Отметьте версии включённых пакетов и их зависимостей.");
        const { plan, approval } = await request("upgrade", { digests });
        const report = plan
          .map(
            (p) =>
              p.name +
              " " +
              p.from +
              " → " +
              p.to +
              " · " +
              (p.repository || "локальный") +
              "\n" +
              p.digest,
          )
          .join("\n");
        if (!confirm("Обновить и сразу активировать код?\n" + report)) return;
        await request("upgrade", { digests, approval });
        await reload();
      });
    const grid = cardGrid("extensions");
    for (const pkg of entries) {
      const r = row(
        pkg.name +
          " " +
          pkg.version +
          (pkg.signed
            ? " · подпись проверена · " + pkg.repository
            : " · локальный файл") +
          " · " +
          pkg.events.join(", ") +
          (pkg.current ? " · установлена " + pkg.current : "") +
          (requires(pkg) ? " · требует " + requires(pkg) : ""),
      );
      button(
        r,
        pkg.newer ? "Обновить" : pkg.current ? "Заменить" : "Установить",
        async () => {
          if (
            !confirm(
              "Установить " +
                pkg.name +
                " " +
                pkg.version +
                "? Пакет будет выключен. SHA-256 (Base64): " +
                pkg.digest,
            )
          )
            return;
          await request("select", { digest: pkg.digest });
          await reload();
        },
      );
      grid.append(r);
      if (pkg.newer) {
        const cb = document.createElement("input");
        cb.type = "checkbox";
        cb.setAttribute(
          "aria-label",
          "Включить в план " + pkg.name + " " + pkg.version,
        );
        cb.onchange = () =>
          cb.checked ? upgrades.add(pkg.digest) : upgrades.delete(pkg.digest);
        r.prepend(cb);
      }
      if (!pkg.current && Object.keys(pkg.requires || {}).length)
        button(r, "С зависимостями", async () => {
          const { plan, approval } = await request("resolve", {
            digest: pkg.digest,
          });
          const lines = plan.map(
            (p) =>
              p.name +
              " " +
              p.version +
              (p.existing ? " (уже активен)" : " · " + p.digest),
          );
          if (
            !confirm(
              "Установить по плану? Новые пакеты будут выключены. Включайте по порядку.\n" +
                lines.join("\n"),
            )
          )
            return;
          await request("resolve", { digest: pkg.digest, approval });
          await reload();
        });
    }
  });
  const installed = await request("list"),
    selected = new Set();
  if (installed.some((p) => p.previous && p.enabled))
    button(list, "Проверить совместный откат", async () => {
      const names = [...selected];
      if (!names.length) throw Error("Отметьте пакеты для отката.");
      const { plan, approval } = await request("rollback_group", { names });
      if (
        !confirm(
          "Вернуть и активировать предыдущие версии?\n" +
            plan
              .map(
                (p) => p.name + " " + p.from + " → " + p.to + " · " + p.digest,
              )
              .join("\n"),
        )
      )
        return;
      await request("rollback_group", { names, approval });
      await reload();
    });
  for (const pkg of installed) {
    const r = row(
      pkg.name +
        " " +
        pkg.version +
        " · " +
        pkg.events.join(", ") +
        " · приоритет " +
        pkg.priority +
        (requires(pkg) ? " · требует " + requires(pkg) : ""),
    );
    button(r, pkg.enabled ? "Отключить" : "Включить", async () => {
      await request("enable", { name: pkg.name, enabled: !pkg.enabled });
      await reload();
    });
    if (pkg.bundle)
      for (const update of pkg.previous ? [false, true] : [false])
        button(
          r,
          update ? "Обновить элементы" : "Установить элементы",
          async () => {
            if (dirty) throw Error("Сохраните изменения сайта");
            const data = { name: pkg.name, version: site.version, update };
            const review = JSON.parse(await api("packages/provision", data));
            list.replaceChildren();
            const options = row(
              "Проверьте код. Элементы сохранятся независимо от пакета.",
            );
            const pre = document.createElement("pre");
            pre.style.whiteSpace = "pre-wrap";
            const summary = document.createElement("ol");
            for (const label of review.items) {
              const li = document.createElement("li");
              li.textContent = label;
              summary.append(li);
            }
            const details = document.createElement("details"),
              caption = document.createElement("summary");
            caption.textContent = "Исходный код и значения";
            pre.textContent = JSON.stringify(
              update
                ? { before: review.previous, after: review.bundle }
                : review.bundle,
              null,
              2,
            );
            details.append(caption, pre);
            list.append(summary, details);
            if (review.conflicts.length) {
              row("Конфликты: " + review.conflicts.join(", "));
              button(options, "Назад", reload);
              return;
            }
            button(options, "Подтвердить установку", async () => {
              if (dirty) throw Error("Сохраните изменения сайта");
              await api("packages/provision", {
                ...data,
                approval: review.approval,
              });
              location.reload();
            });
            button(options, "Отмена", reload);
          },
        );
    if (pkg.previous && pkg.enabled) {
      const cb = document.createElement("input");
      cb.type = "checkbox";
      cb.setAttribute("aria-label", "Совместный откат " + pkg.name);
      cb.onchange = () =>
        cb.checked ? selected.add(pkg.name) : selected.delete(pkg.name);
      r.prepend(cb);
    }
    if (pkg.previous)
      button(r, "Откатить на " + pkg.previous, async () => {
        if (
          !confirm(
            "Заменить пакет предыдущей версией? После отката включите его вручную.",
          )
        )
          return;
        await request("rollback", { name: pkg.name });
        await reload();
      });
    button(r, "Удалить", async () => {
      const dependents = installed.filter((p) =>
        Object.hasOwn(p.requires, pkg.name),
      );
      if (dependents.length)
        throw Error(
          "Зависимые пакеты: " + dependents.map((p) => p.name).join(", "),
        );
      if (
        confirm(
          "Удалить пакет, его данные и предыдущую версию? Элементы сайта и страницы останутся.",
        )
      ) {
        await request("remove", { name: pkg.name });
        await reload();
      }
    });
  }
}

async function browse(source, path) {
  const request = async (action, p = path, args = {}) =>
    JSON.parse(await api("files", { source, path: p, action, ...args }));
  const data = await request("list");
  list.replaceChildren();
  const r = row(source + " /" + path);
  const join = (name) => (path ? path + "/" : "") + name;
  const refresh = () => browse(source, path);
  if (path)
    button(r, "↑", () =>
      browse(source, path.split("/").slice(0, -1).join("/")),
    );
  const chooser = document.createElement("select");
  chooser.setAttribute("aria-label", "Источник файлов");
  for (const [name, writable] of Object.entries(fileSources))
    chooser.add(new Option(name + (writable ? "" : " · чтение"), name));
  chooser.value = source;
  chooser.onchange = guarded(() => browse(chooser.value, ""));
  r.prepend(chooser);
  const search = document.createElement("input");
  search.type = "search";
  search.placeholder = "Поиск в папке";
  r.append(search);
  search.oninput = () => {
    for (const entry of list.querySelectorAll("[data-file-name]"))
      entry.hidden = !entry.dataset.fileName
        .toLowerCase()
        .includes(search.value.trim().toLowerCase());
  };
  if (fileSources[source]) {
    if (!data.bucket)
      button(r, "＋ Папка", async () => {
        const name = prompt("Имя папки");
        if (name) {
          await request("mkdir", join(name));
          await refresh();
        }
      });
    selectFile("Загрузить до 1 МБ", async (file) => {
      if (file.size > 1000000) throw Error("Файл больше 1 МБ");
      const result = await new Promise((ok, fail) => {
        const reader = new FileReader();
        reader.onload = () => ok(reader.result);
        reader.onerror = () => fail(reader.error);
        reader.readAsDataURL(file);
      });
      const dest = data.bucket
        ? prompt("Путь объекта от корня, включая папки", join(file.name))
        : join(file.name);
      if (!dest) return;
      await request("upload", dest, { data: result.split(",")[1] });
      await refresh();
    });
  }
  for (const item of data.items) {
    const full = join(item.name);
    const r = row((item.folder ? "▸ " : "") + item.name);
    r.dataset.fileName = item.name;
    if (item.folder) button(r, "Открыть", () => browse(source, full));
    else
      button(r, "Адрес", () =>
        prompt("Путь к файлу", "/files/" + source + "/" + full),
      );
    if (
      !item.folder &&
      $("#resourceKind")?.value === "static" &&
      /\.(md|txt|html?)$/i.test(full)
    ) {
      button(r, "Выбрать", () => {
        const target = $("#resourceTarget");
        target.value = source + "/" + full;
        target.dispatchEvent(new Event("input"));
        panel.close();
      });
    }
    if (fileSources[source] && (!data.bucket || !item.folder)) {
      button(r, "Переместить", async () => {
        const dest = prompt("Новый путь от корня", full);
        if (dest && dest !== full) {
          await request("move", full, { dest });
          await refresh();
        }
      });
      button(r, "Удалить", async () => {
        if (confirm("Удалить без восстановления?")) {
          await request("delete", full);
          await refresh();
        }
      });
    }
  }
}
