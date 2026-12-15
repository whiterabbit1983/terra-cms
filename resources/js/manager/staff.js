async function staff(action, values = {}) {
  return JSON.parse(await api("staff", { action, ...values }));
}
function staffPanel(title) {
  list.replaceChildren();
  $("#panel h2").textContent = title;
  if (!panel.open) panel.showModal();
}
async function staffActivity() {
  const { recent, online, tasks, total } = await staff("activity");
  staffPanel("Активность редакции");
  const stamp = (ts) => new Date(ts * 1000).toLocaleString();
  button(list, "Обновить", staffActivity);
  row("Рабочие версии: " + tasks.length + " из " + total + " · сначала сбои");
  for (const t of tasks) {
    const r = row(
      "#" +
        t.page +
        " · " +
        t.state +
        " · " +
        t.author +
        " → " +
        (t.assignee || "—") +
        (t.due ? " · " + stamp(t.due) : "") +
        (t.failed ? " · Сбой" : ""),
    );
    button(r, "Открыть", () => editorial(t.page));
  }
  row("Активные сеансы за 15 минут · до 50 сотрудников");
  for (const [name, count, seen] of online)
    row(name + " · " + count + " · " + stamp(seen));
  row("Редакционные действия за 7 дней · до 100 групп");
  for (const [name, action, count, last] of recent)
    row(name + " · " + action + " × " + count + " · " + stamp(last));
}
async function staffHistory(before) {
  const events = await staff("history", { before });
  staffPanel("История прав");
  button(list, "Группы сотрудников", staffDirectory);
  for (const [, ts, actor, action, detail] of events)
    row(
      new Date(ts * 1000).toLocaleString() +
        " · " +
        actor +
        " · " +
        action +
        " · " +
        detail,
    );
  if (events.length === 50)
    button(list, "Раньше", () => staffHistory(events.at(-1)[0]));
}
async function staffDirectory() {
  const { groups, members, token, gates, rights, cover } = await staff(
    "directory",
    {
      command: { op: "list" },
    },
  );
  staffPanel("Группы сотрудников");
  button(list, "История прав", () => staffHistory()).id = "staffHistory";
  const check = row("Проверить роль на странице"),
    rolePick = document.createElement("select"),
    page = document.createElement("input"),
    result = document.createElement("output");
  for (const name of [
    "editor",
    "viewer",
    "admin",
    ...Object.keys(site.policies || {}),
  ])
    rolePick.add(new Option(name, name));
  page.type = "number";
  page.min = 1;
  page.value = 1;
  page.setAttribute("aria-label", "ID страницы");
  check.append(rolePick, page);
  button(check, "Проверить роль", async () => {
    result.textContent = "";
    const role = rolePick.value,
      id = Number(page.value);
    const data = await staff("inspect", { role, page: id });
    result.textContent =
      role +
      " #" +
      id +
      " · " +
      Object.entries({
        read: "Чтение",
        edit: "Изменение",
        publish: "Публикация",
        mandatory: "Обязательная проверка",
      })
        .map(([k, v]) => v + ": " + (data[k] ? "да" : "нет"))
        .join(" · ");
  });
  check.append(result);
  const labels = {
    media: "Медиатека",
    upload: "Загрузка",
    files: "Файлы",
    direct: "Прямая запись",
    editorial: "Редакция",
    team: "Совместная работа",
    drafts: "Автокопии",
  };
  const table = document.createElement("table");
  table.id = "staffMatrix";
  const head = table.insertRow();
  for (const name of ["Сотрудник", ...gates.map((g) => labels[g])])
    head.insertCell().textContent = name;
  for (const [name, { allowed, inherited }] of Object.entries(rights)) {
    const r = table.insertRow();
    r.insertCell().textContent = name;
    for (const g of gates) {
      const c = r.insertCell();
      c.textContent = members[name][2].blocked
        ? "Блокировка"
        : allowed[g]
          ? "✓"
          : inherited.includes(g)
            ? "Группа"
            : members[name][2].deny.includes(g)
              ? "Лично"
              : "Роль";
    }
  }
  const wrap = document.createElement("div");
  wrap.style.overflow = "auto";
  wrap.append(table);
  row(
    "✓ — доступ к функции, права на конкретные страницы и действия проверяются отдельно",
  );
  list.append(wrap);
  async function apply(op, params) {
    await staff("directory", { command: { op, token, ...params } });
    await staffDirectory();
  }
  function restrictions(label, deny, save) {
    const r = row(label),
      inputs = gates.map((g) => {
        const box = document.createElement("input"),
          l = document.createElement("label");
        box.type = "checkbox";
        box.checked = deny.includes(g);
        box.value = g;
        l.append(box, "Запретить " + labels[g]);
        r.append(l);
        return box;
      });
    button(r, "Записать запреты", () =>
      save(inputs.filter((b) => b.checked).map((b) => b.value)),
    );
  }
  for (const [path, group] of Object.entries(groups))
    restrictions(path, group.deny, (deny) => apply("policy", { path, deny }));
  const select = (team) => {
    const el = document.createElement("select");
    el.add(new Option("Без группы", ""));
    for (const path of Object.keys(groups)) el.add(new Option(path, path));
    el.value = team;
    return el;
  };
  const bar = row("Родитель"),
    parent = select("");
  bar.append(parent);
  button(bar, "Создать группу", async () => {
    const name = prompt("Имя группы");
    if (name)
      await apply("create", {
        path: [parent.value, name].filter(Boolean).join("/"),
      });
  });
  button(bar, "Удалить пустую", () => apply("remove", { path: parent.value }));
  for (const [owner, [role, team, rules]] of Object.entries(members)) {
    const r = row(owner + " · " + role),
      group = select(team);
    r.append(group);
    const set = (field, params) =>
      apply("set", { owner, patch: { field, ...params } });
    button(r, rules.blocked ? "Разблокировать" : "Заблокировать", async () => {
      if (
        confirm(
          (rules.blocked
            ? "Возобновить доступ: "
            : "Завершить сеансы и заблокировать: ") +
            owner +
            "?",
        )
      )
        await set("block", { blocked: !rules.blocked });
    });
    const cap = document.createElement("select");
    cap.add(new Option("Сеансы без лимита", "0"));
    for (let i = 1; i <= 16; i++) cap.add(new Option("Сеансы: " + i, i));
    cap.value = rules.sessions;
    r.append(cap);
    button(r, "Лимит сеансов", async () => {
      if (confirm("Завершить сеансы сверх лимита?"))
        await set("limit", { sessions: Number(cap.value) });
    });
    button(
      r,
      "Проверка автора: " + (rules.review.join(" → ") || "общая"),
      async () => {
        const roles = prompt(
          "Дополнительные роли после общего маршрута: до трёх через запятую. Пусто — убрать.",
          rules.review.join(","),
        );
        if (roles !== null)
          await set("review", {
            roles: roles.trim() ? roles.split(",").map((s) => s.trim()) : [],
          });
      },
    );
    const alternate = Object.hasOwn(cover, owner) ? cover[owner] : null;
    const substitution = row(
        "Замещение · " +
          owner +
          (alternate && alternate[1] > Date.now() / 1000
            ? " → " +
              alternate[0] +
              " до " +
              new Date(alternate[1] * 1000).toLocaleString()
            : ""),
      ),
      other = document.createElement("select"),
      endDate = document.createElement("input");
    endDate.type = "datetime-local";
    other.add(new Option("Нет", ""));
    for (const name of Object.keys(members))
      if (name !== owner) other.add(new Option(name, name));
    substitution.append(other, endDate);
    button(substitution, "Назначить до", () => {
      if (other.value && endDate.value)
        return set("cover", {
          substitute: other.value,
          until: Math.floor(new Date(endDate.value).getTime() / 1000),
        });
    });
    if (alternate)
      button(substitution, "Отменить замещение", () =>
        set("cover", { substitute: "", until: 0 }),
      );
    if (rules.deny.length) {
      const grants = row("Временное снятие личного запрета · " + owner),
        gate = document.createElement("select"),
        end = document.createElement("input");
      for (const g of rules.deny) gate.add(new Option(labels[g], g));
      end.type = "datetime-local";
      grants.append(gate, end);
      button(grants, "Разрешить до", () =>
        set("temporary", {
          gate: gate.value,
          until: Math.floor(new Date(end.value).getTime() / 1000),
        }),
      );
      if (rules.until > Date.now() / 1000)
        button(
          grants,
          "Отменить: " +
            labels[rules.unlock] +
            " до " +
            new Date(rules.until * 1000).toLocaleString(),
          () => set("temporary", { gate: "", until: 0 }),
        );
    }
    restrictions("Личные ограничения · " + owner, rules.deny, (deny) =>
      apply("personal", { owner, deny }),
    );
    button(r, "Назначить", () => apply("assign", { owner, path: group.value }));
  }
}
async function staffProfile(owner) {
  const data = await staff("read", { owner });
  staffPanel("Профиль · " + data.owner);
  const profile = data.profile;
  for (const [key, label] of [
    ["first", "Имя"],
    ["last", "Фамилия"],
    ["title", "Должность"],
    ["display", "Отображаемое имя"],
    ["department", "Отдел"],
    ["bio", "О себе"],
  ]) {
    const input = document.createElement(key === "bio" ? "textarea" : "input");
    input.value = profile[key];
    input.dataset.profile = key;
    input.setAttribute("aria-label", label);
    input.oninput = () => (profile[key] = input.value);
    row(label).append(input);
  }
  const avatar = row("Аватар · только публичные изображения"),
    picture = new Image();
  function refresh() {
    picture.hidden = !profile.avatar;
    if (profile.avatar) picture.src = "/media/" + profile.avatar + "/thumb";
  }
  picture.alt = "Аватар";
  avatar.append(picture);
  refresh();
  button(avatar, "Выбрать", async () => {
    const select = document.createElement("select");
    select.add(new Option("—", ""));
    for (const f of await action("media")) select.add(new Option(f.name, f.id));
    select.value = profile.avatar || "";
    select.onchange = () => {
      profile.avatar = Number(select.value) || null;
      refresh();
    };
    avatar.querySelector("select")?.remove();
    avatar.append(select);
  });
  button(avatar, "Убрать", () => {
    profile.avatar = null;
    avatar.querySelector("select")?.remove();
    refresh();
  });
  button(list, "Сохранить профиль", async () => {
    await staff("save", { owner, token: data.token, profile });
    panel.close();
  }).id = "saveProfile";
}
$("#myProfile").onclick = guarded(() => staffProfile());
