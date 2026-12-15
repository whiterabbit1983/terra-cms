function workspacePanel(title) {
  list.replaceChildren();
  $("#panel h2").textContent = title;
  panel.showModal();
}
let presenceTimer;
function watchEditors(parent, page) {
  clearTimeout(presenceTimer);
  const label = document.createElement("span");
  label.id = "otherEditors";
  parent.append(label);
  async function poll() {
    if (!label.isConnected || key !== page || tab !== "pages") return;
    if (!document.hidden) {
      try {
        const { editors, lease } = JSON.parse(
          await api("team", { action: "present", page }),
        );
        label.textContent = [
          editors.length ? "Также открыли: " + editors.join(", ") : "",
          lease ? "Блокировка: " + lease.owner : "",
        ]
          .filter(Boolean)
          .join(" · ");
      } catch {
        label.textContent = "";
      }
    }
    if (label.isConnected) presenceTimer = setTimeout(poll, 25000);
  }
  presenceTimer = setTimeout(poll, 350);
}
async function leasePanel(page, action = "status") {
  const { lease, editors } = JSON.parse(await api("team", { page, action }));
  workspacePanel("Блокировка · #" + page);
  if (editors.length) row("Также открыли: " + editors.join(", "));
  row(
    lease
      ? "Редактирует: " + lease.owner + " · осталось " + lease.seconds + " с"
      : "Документ свободен",
  );
  if (!lease || lease.mine)
    button(list, lease ? "Продлить" : "Занять на 5 минут", () =>
      leasePanel(page, "lock"),
    );
  if (lease && (lease.mine || role === "admin"))
    button(list, "Освободить", () => leasePanel(page, "unlock"));
  button(list, "Обновить", () => leasePanel(page));
}
async function noticePanel() {
  const items = JSON.parse(await api("notices", { action: "list" }));
  list.replaceChildren();
  const top = row("Непрочитанных: " + items.filter((n) => !n.seen).length);
  button(top, "Обновить", noticePanel);
  if (role === "admin")
    button(top, "Отправить", async () => {
      const recipient = prompt("Имя сотрудника");
      if (!recipient) return;
      const message = prompt("Сообщение до 2000 байт");
      if (!message) return;
      await api("notices", { action: "send", recipient, message });
      await noticePanel();
    });
  for (const n of items) {
    const item = row(
      (n.seen ? "" : "● ") +
        n.actor +
        " · " +
        new Date(n.ts * 1000).toLocaleString() +
        " · " +
        n.message,
    );
    if (n.page) button(item, "#" + n.page, () => editorial(n.page));
    if (!n.seen)
      button(item, "Прочитано", async () => {
        await api("notices", { action: "read", id: n.id });
        await noticePanel();
      });
  }
}
async function editorialCalendar(date = new Date()) {
  const y = date.getFullYear(),
    m = date.getMonth();
  const first = new Date(y, m, 1),
    next = new Date(y, m + 1, 1);
  const target = document.createElement("div");
  list.replaceChildren(target);
  const entries = JSON.parse(
    await api("editorial", {
      action: "calendar",
      page: 0,
      from: first.getTime() / 1000,
      until: next.getTime() / 1000,
    }),
  );
  if (!target.isConnected) return;
  const top = row(
    first.toLocaleDateString("ru", { month: "long", year: "numeric" }),
  );
  if (y > 1970 || m > 0)
    button(top, "←", () => editorialCalendar(new Date(y, m - 1, 1)));
  button(top, "Сегодня", () => editorialCalendar());
  button(top, "→", () => editorialCalendar(next));
  row(
    "Сохранённые даты по местному времени. Видимость также зависит от прав и родительских страниц.",
  );
  const pages = new Map(site.pages.map((p) => [p.id, p]));
  let day = "";
  for (const [ts, id, kind] of entries) {
    const p = pages.get(id);
    if (!p || p.restricted) continue;
    const date = new Date(ts * 1000),
      label = date.toLocaleDateString("ru", {
        day: "numeric",
        month: "long",
        weekday: "long",
      });
    if (day !== label) {
      day = label;
      row(day);
    }
    const entry = row(
      date.toLocaleTimeString() +
        " · " +
        { start: "Начало", end: "Окончание", revision: "Рабочая версия" }[
          kind
        ] +
        " · #" +
        id +
        " " +
        p.title,
    );
    button(entry, "Открыть", () => openPage(id));
  }
  if (!day) row("На этот месяц публикации не запланированы");
}
async function editorial(id) {
  const call = async (action, options = {}) =>
    JSON.parse(await api("editorial", { action, page: id, ...options }));
  const {
    draft,
    live,
    stale,
    publisher,
    actor,
    allowed,
    date,
    mandatory,
    eligible,
    changed_route,cover,
  } = await call("read");
  const token = draft?.token || "";
  workspacePanel("Рабочая версия · #" + id);
  if (mandatory) row("Для вашей роли согласование обязательно.");
  row(
    "Общий черновик редакторов. Сохранение не меняет сайт. Заголовок, текст, поля и SEO публикуются вместе.",
  );
  if (draft)
    row(
      "Автор: " +
        draft.author +
        " · " +
        new Date(draft.ts * 1000).toLocaleString(),
    );
  if (stale)
    row(
      "Документ изменён. Скопируйте нужный текст перед удалением устаревшей версии.",
    );
  const title = document.createElement("input"),
    content = document.createElement("textarea");
  title.value = (draft || live).title;
  content.value = (draft || live).content;
  title.setAttribute("aria-label", "Рабочий заголовок");
  content.setAttribute("aria-label", "Рабочий текст");
  content.rows = 14;
  list.append(title, content);
  const fields = document.createElement("textarea"),
    seo = document.createElement("textarea");
  for (const [input, name, label] of [
    [fields, "fields", "Поля и TV"],
    [seo, "seo", "SEO"],
  ]) {
    row(label + " · JSON");
    input.setAttribute("aria-label", label);
    input.rows = 5;
    input.value = JSON.stringify(draft?.[name] ?? live[name], null, 2);
    input.defaultValue = input.value;
    list.append(input);
  }
  const modified = () =>
    title.value !== draft.title ||
    content.value !== draft.content ||
    fields.value !== fields.defaultValue ||
    seo.value !== seo.defaultValue;
  const controls = row("");
  if (draft) {
    row(
      "Статус: " +
        { draft: "Черновик", review: "На проверке", approved: "Согласован" }[
          draft.state
        ] +
        (draft.reviewer ? " · " + draft.reviewer : ""),
    );
    if (changed_route)
      row(
        "Маршрут изменён. Верните документ на доработку и отправьте повторно.",
      );
    if (draft.route.length)
      row(
        "Маршрут: " +
          draft.route.join(" → ") +
          " · согласовали: " +
          (draft.approvers.join(", ") || "пока никто"),
      );
    if (draft.origin)
      row(
        "Откат к тексту версии №" +
          draft.origin +
          " · согласуйте и назначьте дату",
      );
    if(cover)row("Замещает: "+cover);
    const team = row("Ответственный: " + (draft.assignee || "не назначен"));
    const annotate = async (action, options) => {
      if (modified()) throw Error("Сначала сохраните текст");
      await call(action, { token, ...options });
      await editorial(id);
    };
    if (publisher && allowed.includes("assign"))
      button(team, "Назначить", async () => {
        const assignee = prompt(
          "Имя сотрудника или пустая строка для снятия назначения",
          draft.assignee,
        );
        if (assignee !== null) await annotate("assign", { assignee });
      });
    for (const n of draft.notes)
      row(
        n.author +
          " · " +
          new Date(n.ts * 1000).toLocaleString() +
          " — " +
          n.text,
      );
    if (allowed.includes("note"))
      button(team, "Комментарий", async () => {
        const message = prompt("Внутренний комментарий (до 2000 байт)");
        if (message) await annotate("note", { message });
      });
    const transition = (label, action) =>
      allowed.includes(action) &&
      button(controls, label, async () => {
        if (modified()) throw Error("Сначала сохраните текст");
        if (
          action === "publish" &&
          (dirty || !confirm("Опубликовать согласованную версию?"))
        )
          throw Error("Публикация отменена. Сохраните изменения в редакторе.");
        await call(action, { token });
        if (action !== "publish") return editorial(id);
        const saved = JSON.parse(await api("site"));
        if (dirty)
          throw Error(
            "Версия опубликована. Сохраните локальные правки отдельно перед обновлением.",
          );
        site = saved;
        acknowledge();
        permissions();
        if (
          !site.pages.some((p) => p.id === key && !p.deleted && !p.restricted)
        )
          key = 1;
        panel.close();
        draw();
        statusText(
          "Рабочая версия опубликована · версия сайта " + site.version,
        );
      });
    if (date) {
      row(
        (date[1] ? "Публикация заблокирована · " : "Назначено · ") +
          new Date(date[0] * 1000).toLocaleString(),
      );
      if (actor === "root")
        button(controls, "Снять задание", () => annotate("cancel", {}));
    } else if (!stale) {
      if (
        actor === "root" &&
        draft.state === "approved" &&
        allowed.includes("publish")
      ) {
        const when = document.createElement("input");
        when.type = "datetime-local";
        when.setAttribute("aria-label", "Дата публикации");
        list.append(when);
        button(list, "Запланировать публикацию", async () => {
          const due = new Date(when.value).getTime() / 1000;
          if (!due || due <= Date.now() / 1000)
            throw Error("Укажите будущую дату");
          if (
            confirm(
              "Заменить текст " + new Date(due * 1000).toLocaleString() + "?",
            )
          )
            await annotate("schedule", { due });
        });
      }
      if (draft.state === "draft") transition("На проверку", "submit");
      else transition("На доработку", "return");
      if (publisher && draft.state === "review" && eligible)
        transition("Согласовать", "approve");
      if (publisher && draft.state === "approved")
        transition("Опубликовать", "publish");
    }
  }
  fields.readOnly =
    seo.readOnly =
    title.readOnly =
    content.readOnly =
      !allowed.includes("save") ||
      stale ||
      !!(draft && draft.state !== "draft");
  if (!title.readOnly)
    button(controls, "Сохранить черновик", async () => {
      await call("save", {
        token,
        base: live.base,
        title: title.value,
        content: content.value,
        fields: JSON.parse(fields.value),
        seo: JSON.parse(seo.value),
      });
      await editorial(id);
    });
  if (draft && !date && allowed.includes("discard"))
    button(controls, "Удалить черновик", async () => {
      if (confirm("Удалить общую рабочую версию?")) {
        await call("discard", { token });
        panel.close();
      }
    });
}
