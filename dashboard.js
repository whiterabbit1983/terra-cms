async function dashboard(reload) {
  const stats = await action("dashboard");
  const head = row(
    "Сохранённая версия №" +
      stats.version +
      " · " +
      new Date(stats.now * 1000).toLocaleString("ru"),
  );
  button(head, "Обновить", reload);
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
  const schedule = stats.content.schedule.map(([ts, start, id, title]) => ({
    ts,
    text: (start ? "Начало" : "Конец") + " · #" + id + " " + title,
  }));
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
