async function jobTools(reload) {
  const request = async (data) => JSON.parse(await api("jobs", data));
  const kinds = {
    clear: "Очистка кеша",
    prune: "Удаление просроченных сессий и автокопий",
    bindings: "Проверка файлов элементов",
  };
  const states = {
    queued: "Ожидает",
    running: "В работе",
    done: "Готово",
    failed: "Ошибка",
    cancelled: "Отменена",
  };
  const periods = {
    0: "Однократно",
    3600: "Каждый час",
    86400: "Каждые сутки",
    604800: "Каждую неделю",
  };
  const form = row("Время местное. Оставьте дату пустой для запуска сейчас.");
  form.insertAdjacentHTML(
    "beforeend",
    '<select id="jobKind"></select><input type="datetime-local" id="jobStart"><select id="jobPeriod"></select>',
  );
  for (const [k, v] of Object.entries(kinds))
    $("#jobKind").add(new Option(v, k));
  for (const [k, v] of Object.entries(periods))
    $("#jobPeriod").add(new Option(v, k));
  button(form, "Поставить в очередь", async () => {
    const when = $("#jobStart").value;
    await request({
      action: "schedule",
      kind: $("#jobKind").value,
      due: when ? Math.floor(new Date(when).getTime() / 1000) : 0,
      period: Number($("#jobPeriod").value),
    });
    await reload();
  });
  button(form, "Обновить", reload);
  for(const entry of JSON.parse(await api("deliveries",{action:"summary"})))row("Доставка · "+states[entry.state]+" · "+entry.count);
  const notices = JSON.parse(await api("deliveries", { action: "list" }));
  if (notices.length) row("Доставка · до 100 записей");
  for (const d of notices) {
    const r = row(
      (d.recipient==="@form-mail"?"Почта формы":d.recipient+" · версия "+d.version) +
        (d.state==="queued"?" · "+new Date(d.due*1000).toLocaleString():"") +
        " · " +
        states[d.state] +
        " · попыток: " +
        d.attempts,
    );
    if (d.state === "failed")
      for (const action of ["retry", "discard"]) {
        button(r, action === "retry" ? "Повторить" : "Удалить", async () => {
          if (
            action === "discard" &&
            !confirm("Удалить недоставленное уведомление?")
          )
            return;
          await api("deliveries", { action, id: d.id });
          await reload();
        });
      }
  }
  for (const job of await request({ action: "list" })) {
    const r = row(
      [
        kinds[job.kind],
        states[job.state],
        periods[job.period],
        new Date(
          (job.state === "queued" ? job.due : job.updated) * 1000,
        ).toLocaleString("ru"),
        job.message,
      ]
        .filter(Boolean)
        .join(" · "),
    );
    for (const action of job.state === "failed"
      ? ["retry", "cancel"]
      : job.state === "queued"
        ? ["cancel"]
        : []) {
      button(r, action === "retry" ? "Повторить" : "Отменить", async () => {
        await request({ action, id: job.id });
        await reload();
      });
    }
  }
}
async function diagnosticsTools(reload) {
  const request = async (data) => JSON.parse(await api("diagnostics", data));
  const entries = await request({ action: "list" });
  const header = row("Повторы одной ошибки в одной версии объединяются.");
  const input = document.createElement("input");
  input.type = "search";
  input.placeholder = "Поиск по ошибке, версии или #ID";
  header.append(input);
  button(header, "Обновить", reload);
  const areas = {
    jobs: "Задачи",
    render: "Страница",
    preview: "Предпросмотр",
    storage: "Хранилище",
    elements: "Файловые элементы",
    packages: "Расширения",
  };
  const format = (ts) => new Date(ts * 1000).toLocaleString("ru");
  for (const event of entries) {
    const r = row(
      (areas[event.area] || event.area) +
        (event.page ? " #" + event.page : "") +
        " · версия " +
        event.revision +
        " · " +
        event.message +
        " · ×" +
        event.hits +
        " · " +
        format(event.last),
    );
    r.title = "Впервые: " + format(event.first);
    button(r, "Закрыть ошибку", async () => {
      await request({ action: "resolve", id: event.id, hits: event.hits });
      await reload();
    });
  }
  input.oninput = () => {
    for (const r of list.children)
      if (r !== header)
        r.hidden = !r.textContent
          .toLowerCase()
          .includes(input.value.toLowerCase().trim());
  };
  if (!entries.length) row("Нет зарегистрированных ошибок.");
}
function dashboardRoles() {
  const panel = row("Сводки сотрудников · только доступные им страницы");
  const select = document.createElement("select");
  select.id = "dashboardRole";
  for (const name of ["editor", "viewer", ...Object.keys(site.policies || {})])
    select.add(new Option(name, name));
  panel.append(select);
  site.dashboards ??= {};
  const choices = new Map();
  for (const [key, title] of [
    ["content", "Страницы"],
    ["schedule", "Ближайшие события"],
  ]) {
    const label = document.createElement("label"),
      box = document.createElement("input");
    box.type = "checkbox";
    box.value = key;
    label.append(box, title);
    panel.append(label);
    choices.set(key, box);
  }
  select.onchange = () => {
    for (const [key, box] of choices)
      box.checked = site.dashboards[select.value]?.includes(key) || false;
  };
  select.onchange();
  button(panel, "Применить для роли", () => {
    const selected = [...choices]
      .filter(([, box]) => box.checked)
      .map(([k]) => k);
    if (selected.length) site.dashboards[select.value] = selected;
    else delete site.dashboards[select.value];
    changed();
    statusText("Сохраните всё, чтобы изменить сводку роли.");
  });
}
async function dashboard(reload) {
  const stats = await action("dashboard");
  const head = row(
    "Сохранённая версия №" +
      stats.version +
      " · " +
      new Date(stats.now * 1000).toLocaleString("ru"),
  );
  button(head, "Обновить", reload);
  if (role === "admin")
    button(head, "Настроить роли", () => {
      list.replaceChildren();
      dashboardRoles();
      button(list, "Назад", reload);
    });
  const toggles = row("Виджеты"),
    grid = document.createElement("div");
  grid.id = "summaryGrid";
  list.append(grid);
  let hidden = new Set();
  try {
    hidden = new Set(
      JSON.parse(localStorage.getItem("terra.hiddenWidgets") || "[]"),
    );
  } catch {}
  function widget(key, title, lines) {
    if (stats.widgets && !stats.widgets.includes(key)) return;
    const card = document.createElement("section"),
      heading = document.createElement("strong");
    heading.textContent = title;
    card.append(heading);
    grid.append(card);
    for (const text of lines) {
      const line = document.createElement("div");
      line.textContent = text;
      card.append(line);
    }
    const label = document.createElement("label"),
      box = document.createElement("input");
    box.type = "checkbox";
    card.hidden = hidden.has(key);
    box.checked = !card.hidden;
    label.append(box, title);
    toggles.append(label);
    box.onchange = () => {
      card.hidden = !box.checked;
      if (card.hidden) hidden.add(key);
      else hidden.delete(key);
      try {
        localStorage.setItem(
          "terra.hiddenWidgets",
          JSON.stringify([...hidden]),
        );
      } catch {}
    };
  }
  const { active, published, total } = stats.content;
  const schedule = (stats.content.schedule || []).map(
    ([ts, start, id, title]) => ({
      ts,
      text: (start ? "Начало" : "Конец") + " · #" + id + " " + title,
    }),
  );
  widget("content", "Страницы", [
    "Вне корзины: " + active,
    "С отметкой публикации: " + published,
    "Черновики: " + (active - published),
    "В корзине: " + (total - active),
  ]);
  widget(
    "schedule",
    "Ближайшие события",
    schedule.length
      ? schedule
          .sort((a, b) => a.ts - b.ts)
          .slice(0, 5)
          .map(
            (e) => new Date(e.ts * 1000).toLocaleString("ru") + " · " + e.text,
          )
      : ["Нет запланированных публикаций"],
  );
  if (stats.widgets) return;
  for (const card of stats.extensions || [])
    widget("extension:" + card.name, "Расширение · " + card.name, card.lines);
  widget("users", "Учётные записи", [
    "Сотрудники: " + stats.accounts,
    "Посетители: " + stats.visitors,
    "Заявки: " + stats.pending,
  ]);
  widget("assets", "Файлы и пакеты", [
    "Изображения: " + stats.images,
    "Закрытые файлы: " + stats.downloads,
    "Активные пакеты: " + stats.enabled + " из " + stats.packages,
  ]);
  widget("traffic", "Страницы с запуска", [
    "Запросы: " + stats.requests,
    "Из кеша: " + stats.hits,
    "Не найдено: " + stats.missing,
    "Ошибки сервера: " + stats.errors,
    "В кеше: " +
      stats.cache_pages +
      " · " +
      Math.ceil(stats.cache_bytes / 1024) +
      " КБ",
  ]);
  widget(
    "history",
    "Последние версии",
    stats.history.map(
      (h) => "№" + h.version + " · " + h.author + " · " + h.created,
    ),
  );
}
