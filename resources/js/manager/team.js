// Manager roles and public visitor memberships are deliberately independent.
function showPassword(key, message) {
  list.replaceChildren();
  const input = document.createElement("input");
  input.readOnly = true;
  input.value = key;
  row(
    message + " Скопируйте пароль сейчас: он больше не будет показан.",
  ).append(input);
  input.select();
}
function passwordTools() {
  if (__MAIL_ENABLED__)
    list.insertAdjacentHTML(
      "beforeend",
      '<a href="/account/recovery?manager&bind" target="_blank" rel="noopener">Подтвердить почту для восстановления пароля</a>',
    );
  const r = row(
    "Сохраните изменения перед сменой пароля. Все входы в панель будут завершены.",
  );
  const input = document.createElement("input");
  input.type = "password";
  input.placeholder = "Текущий пароль";
  input.autocomplete = "current-password";
  r.append(input);
  button(r, "Получить новый пароль", async () => {
    const { key } = JSON.parse(
      await api("password", { password: input.value }),
    );
    showPassword(key, "Входы завершены.");
    button(list, "Войти снова", () => location.reload());
  });
}
function resetButton(r, kind, name) {
  button(r, "Сбросить пароль", async () => {
    if (!confirm("Заменить пароль и завершить все входы: " + name + "?"))
      return;
    const { key } = JSON.parse(await api("reset", { kind, name }));
    showPassword(key, "Новый пароль: " + name + ".");
  });
}

async function sessionTools(reload) {
  const format = (ts) => new Date(ts * 1000).toLocaleString("ru");
  button(
    row("Входы за последние 12 часов. Активность обновляется раз в минуту."),
    "Обновить",
    reload,
  );
  for (const entry of JSON.parse(await api("sessions", { action: "list" }))) {
    const type = entry.kind === "manager" ? "Панель" : "Посетитель";
    const r = row(
      type +
        " · " +
        entry.name +
        " · вход " +
        format(entry.started) +
        " · активность " +
        format(entry.seen),
    );
    if (entry.current) r.append("Текущая");
    else
      button(r, "Завершить", async () => {
        if (!confirm("Завершить этот вход: " + entry.name + "?")) return;
        await api("sessions", { action: "revoke", id: entry.id });
        await reload();
      });
  }
}

async function downloadTools(reload) {
  const request = async (action, args = {}) =>
    JSON.parse(await api("downloads", { action, ...args }));
  row(
    "Скачивание доступно после входа через /account участникам хотя бы одной указанной группы. Права страницы не применяются. Изменения действуют сразу.",
  );
  const upload = row("До 1 МБ");
  upload.insertAdjacentHTML(
    "beforeend",
    '<input type="file" id="privateFile" aria-label="Файл"><input id="privateGroups" aria-label="Группы" placeholder="Группы через запятую">',
  );
  button(upload, "Загрузить", async () => {
    const file = $("#privateFile").files[0];
    const groups = groupNames($("#privateGroups").value);
    if (!groups.length || !file?.size || file.size > 1000000)
      throw Error("Укажите группы и непустой файл до 1 МБ");
    const data = await new Promise((resolve, reject) => {
      const reader = new FileReader();
      reader.onload = () => resolve(reader.result.split(",")[1]);
      reader.onerror = () => reject(reader.error);
      reader.readAsDataURL(file);
    });
    await request("upload", { name: file.name, data, groups });
    await reload();
  });
  for (const { id, name, groups, size } of await request("list")) {
    const r = row(name + " · " + Math.ceil(size / 1000) + " КБ");
    const input = document.createElement("input");
    input.value = groups.join(", ");
    input.setAttribute("aria-label", "Группы: " + name);
    r.append(input);
    button(r, "Изменить доступ", async () => {
      await request("assign", { id, groups: groupNames(input.value) });
      await reload();
    });
    button(r, "Удалить", async () => {
      if (confirm("Удалить " + name + " без возможности восстановления?")) {
        await request("delete", { id });
        await reload();
      }
    });
    const link = document.createElement("input");
    link.value = "/account/download/" + id;
    link.readOnly = true;
    link.setAttribute("aria-label", "Ссылка: " + name);
    link.onclick = () => link.select();
    link.style.width = "100%";
    r.append(link);
  }
}

function groupNames(input) {
  return [
    ...new Set(
      input
        .split(",")
        .map((g) => g.trim())
        .filter(Boolean),
    ),
  ];
}

function pageAudience(page, anchor) {
  const groups = page.audience || [];
  const ancestors = [];
  let parent = site.pages.find((p) => p.id === page.parent);
  const seen = new Set();
  while (parent && !seen.has(parent.id)) {
    seen.add(parent.id);
    if (parent.audience?.length)
      ancestors.push(parent.title + ": " + parent.audience.join(" / "));
    parent = site.pages.find((p) => p.id === parent.parent);
  }
  if (role !== "admin" && !ancestors.length && !groups.length) return;
  const block = document.createElement("section");
  block.className = "audience";
  anchor.before(block);
  const hint = document.createElement("small");
  hint.textContent = ancestors.length
    ? "Унаследованные ограничения: " + ancestors.reverse().join(" → ")
    : "Нет ограничений родителей";
  if (role === "admin") {
    block.innerHTML =
      '<div class="row"><label>Доступ посетителей<select id="accessMode"><option value="inherit">Как у родителя</option><option value="members">Только вошедшие</option><option value="groups">Указанные группы</option></select></label><label>Группы через запятую<input id="audience" placeholder="Клиенты, Партнёры"></label></div>';
    const mode = $("#accessMode"),
      input = $("#audience");
    mode.value = groups.includes("*")
      ? "members"
      : groups.length
        ? "groups"
        : "inherit";
    input.value = groups.filter((g) => g !== "*").join(", ");
    input.parentElement.hidden = mode.value !== "groups";
    mode.onchange = input.oninput = () => {
      input.parentElement.hidden = mode.value !== "groups";
      const names = groupNames(input.value);
      // An incomplete restriction must fail validation rather than publish to everyone.
      page.audience =
        mode.value === "members"
          ? ["*"]
          : mode.value === "groups"
            ? names.length
              ? names
              : [""]
            : [];
      changed();
    };
    const note = document.createElement("small");
    note.textContent =
      "Ограничение действует на всю ветку. Файлы и изображения по прямым адресам остаются публичными.";
    block.append(note, document.createElement("br"));
  } else {
    block.append(
      "Доступ посетителей: " + (groups.join(", ") || "по родителю"),
      document.createElement("br"),
    );
  }
  block.append(hint);
}

async function registrationTools(reload) {
  const request = async (action, args = {}) =>
    JSON.parse(await api("registration", { action, ...args }));
  const { enabled, items, automatic } = await request("list");
  const header = row(
    "Заявки через /account: " +
      (enabled ? "открыты" : "закрыты") +
      " · ожидают: " +
      items.length,
  );
  button(
    header,
    enabled ? "Закрыть регистрацию" : "Открыть регистрацию",
    async () => {
      await request("configure", { enabled: !enabled });
      await reload();
    },
  ).id = "registrationToggle";
  button(
    header,
    automatic ? "Включить модерацию" : "Разрешить автоматическую регистрацию",
    async () => {
      if (
        !automatic &&
        !confirm(
          "Любой новый посетитель сразу получит доступ к разделам для всех вошедших. Продолжить?",
        )
      )
        return;
      await request("mode", { automatic: !automatic });
      await reload();
    },
  ).id = "signupMode";
  if (items.length)
    row(
      "Проверьте личность заявителя до одобрения. Даже без групп посетитель получит доступ к разделам для всех вошедших.",
    );
  for (const { id, name, created } of items) {
    const r = row(name + " · " + new Date(created * 1000).toLocaleString("ru"));
    const input = document.createElement("input");
    input.placeholder = "Группы через запятую";
    r.append(input);
    button(r, "Одобрить", async () => {
      if (!confirm("Разрешить вход: " + name + "?")) return;
      await request("approve", { id, groups: groupNames(input.value) });
      await reload();
    });
    button(r, "Отклонить", async () => {
      if (!confirm("Удалить заявку: " + name + "?")) return;
      await request("reject", { id });
      await reload();
    });
  }
}

async function visitorTools(reload) {
  const request = async (action, args = {}) =>
    JSON.parse(await api("visitors", { action, ...args }));
  row(
    "Посетители входят через /account. У них нет доступа к панели. Изменения применяются сразу.",
  );
  list.insertAdjacentHTML(
    "beforeend",
    '<div id="invite" class="row"><input id="visitorName" placeholder="Имя для входа" autocomplete="off"><input id="visitorGroups" placeholder="Группы через запятую"></div>',
  );
  await registrationTools(reload);
  const config = row(
    'Личный кабинет · JSON. Пример: {"fields":{"city":"text"},"signup":["city"]}. Сохраните через «Сохранить всё»',
  );
  const source = document.createElement("textarea");
  source.id = "communityConfig";
  source.value = JSON.stringify(site.community || {}, null, 2);
  config.append(source);
  button(config, "Подготовить настройки", () => {
    const v = JSON.parse(source.value);
    if (!v || Array.isArray(v) || typeof v !== "object")
      throw Error("Нужен объект");
    site.community = v;
    changed();
  });
  const invite = $("#invite");
  button(invite, "Создать", async () => {
    const name = $("#visitorName").value.trim();
    const groups = groupNames($("#visitorGroups").value);
    const v = await request("create", { name, groups });
    await reload();
    const key = document.createElement("input");
    key.readOnly = true;
    key.value = v.key;
    key.id = "visitorKey";
    const line = row(
      "Пароль для " +
        name +
        " · скопируйте сейчас, он не будет показан повторно",
    );
    line.append(key);
    list.prepend(line);
    key.select();
  });
  for (const visitor of await request("list")) {
    const r = row(visitor.name);
    resetButton(r, "visitor", visitor.name);
    const groups = document.createElement("input");
    groups.placeholder = "Без групп";
    groups.value = visitor.groups.join(", ");
    r.append(groups);
    button(r, "Изменить группы", async () => {
      await request("assign", {
        name: visitor.name,
        groups: groupNames(groups.value),
      });
      await reload();
    });
    button(r, "Отозвать доступ", async () => {
      if (confirm("Удалить учётную запись " + visitor.name + "?")) {
        await request("revoke", { name: visitor.name });
        await reload();
      }
    });
  }
}
