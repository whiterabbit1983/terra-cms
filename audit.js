async function auditPanel() {
  list.innerHTML = `
 <form id="auditFilters">
 <div class="row"><input name="text" type="search" placeholder="Поиск: #ID, имя или путь" aria-label="Поиск"><input name="actor" placeholder="Точное имя исполнителя" aria-label="Исполнитель">
 <select name="category" aria-label="Раздел">
 <option value="">Все разделы</option><option value="resource">Ресурсы</option><option value="element">Элементы</option><option value="access">Права и формы</option><option value="manager">Панель</option><option value="visitor">Посетители</option><option value="package">Расширения</option><option value="download">Закрытые файлы</option><option value="file">Файлы</option><option value="media">Медиатека</option><option value="system">Система</option></select></div>
 <div class="row"><select name="outcome" aria-label="Результат"><option value="">Все результаты</option><option value="done">Успешно</option><option value="failed">Ошибка</option><option value="pending">Ожидание</option></select><button type="button" id="exportAudit">Выгрузить JSON</button><label>С<input type="date" name="from"></label><label>По<input type="date" name="until"></label><button class="primary">Найти</button></div>
 </form><p><small>Время местное. Для элементов: + создание, ~ изменение, − удаление.</small></p><div id="auditRows"></div>`;
  const form = $("#auditFilters"),
    rows = $("#auditRows");
  const labels = {
    "resource.create": "Создание страницы",
    "resource.update": "Редактирование",
    "resource.publish": "Публикация",
    "resource.unpublish": "Снятие с публикации",
    "resource.trash": "В корзину",
    "resource.restore": "Восстановление",
    "resource.purge": "Удаление страницы",
    "resource.move": "Адрес или перемещение",
    "resource.reorder": "Порядок страниц",
    "manager.disconnect": "Завершение сессии",
    "manager.reset": "Сброс пароля сотрудника",
    "manager.change": "Смена пароля сотрудника",
    "visitor.registration": "Приём заявок",
    "visitor.approve": "Одобрение заявки",
    "visitor.reject": "Отклонение заявки",
    "visitor.reset": "Сброс пароля посетителя",
    "visitor.change": "Смена пароля посетителя",
    "manager.login": "Вход",
    "manager.logout": "Выход",
    "manager.create": "Создание пользователя",
    "manager.revoke": "Отзыв доступа",
    "visitor.create": "Создание посетителя",
    "visitor.groups": "Группы посетителя",
    "visitor.revoke": "Удаление посетителя",
    "media.crop": "Кадрирование",
    "media.upload": "Загрузка изображения",
    "media.delete": "Удаление изображения",
    "download.upload": "Загрузка закрытого файла",
    "download.groups": "Доступ к закрытому файлу",
    "download.delete": "Удаление закрытого файла",
    "file.mkdir": "Новая папка",
    "file.move": "Перемещение файла",
    "file.delete": "Удаление файла",
    "file.upload": "Загрузка файла",
    "package.rollback": "Откат пакета",
    "package.install": "Установка пакета",
    "package.enable": "Включение пакета",
    "package.disable": "Отключение пакета",
    "package.remove": "Удаление пакета",
    "access.group": "Группа ресурсов",
    "access.audience": "Ограничение раздела",
    "access.dashboard": "Сводка роли",
    "access.form": "Форма",
    "access.policy": "Политика",
    "element.template": "Шаблон",
    "element.chunk": "Чанк",
    "element.plugin": "Плагин",
    "element.snippet": "Сниппет",
    "access.category": "Права категории",
    "element.redirect": "Перенаправление",
    "element.error_page": "Страница ошибки",
    "element.dictionary": "Словарь",
    "element.write": "Запись файла элемента",
    "element.file": "Привязка файла",
    "system.schedule": "Планирование задачи",
    "system.cancel": "Отмена задачи",
    "system.retry": "Повтор задачи",
    "system.mfa_on": "Двойная проверка включена",
    "system.mfa_off": "Двойная проверка отключена",
    "system.mfa_backup": "Вход с резервным кодом",
    "system.verify": "Подтверждение почты",
    "system.recover": "Восстановление пароля",
    "system.resolve": "Закрытие ошибки",
    "element.webform": "Публичная форма",
    "element.crawler": "Карта сайта",
    "element.site": "Контекст",
    "element.context": "Настройки ветки",
    "element.folder": "Дерево категорий",
    "element.category": "Категория",
    "element.setting": "Настройка",
    "element.variable": "Поле TV",
    "system.clear": "Сброс кеша",
  };
  let generation = 0;
  function timestamp(value, upper) {
    if (!value) return null;
    const date = new Date(value + "T00:00:00");
    if (upper) date.setDate(date.getDate() + 1);
    return Math.floor(date.getTime() / 1000);
  }
  async function load(filters, previous = null) {
    const request = ++generation;
    const result = JSON.parse(await api("audit", filters));
    if (!rows.isConnected || request !== generation) return;
    if (previous) previous.remove();
    else rows.replaceChildren();
    if (!result.events.length) rows.append("События не найдены");
    for (const entry of result.events) {
      const event = document.createElement("div");
      event.className = "auditEvent";
      const heading = document.createElement("small");
      heading.textContent = [
        new Date(entry.ts * 1000).toLocaleString("ru"),
        entry.actor,
        entry.version ? "версия " + entry.version : "",
        entry.outcome === "failed"
          ? "ошибка"
          : entry.outcome === "pending"
            ? "не подтверждено"
            : "",
      ]
        .filter(Boolean)
        .join(" · ");
      const detail = document.createElement("div");
      detail.textContent =
        (labels[entry.action] || entry.action) + " · " + entry.target;
      detail.title = entry.action;
      event.append(heading, detail);
      rows.append(event);
    }
    if (result.more) {
      const more = button(rows, "Показать ещё", () =>
        load({ ...filters, before: result.events.at(-1).id }, more),
      );
    }
  }
  function filters() {
    const data = Object.fromEntries(new FormData(form));
    data.from = timestamp(data.from, false);
    data.until = timestamp(data.until, true);
    return data;
  }
  form.onsubmit = guarded(async (e) => {
    e.preventDefault();
    await load(filters());
  });
  $("#exportAudit").onclick = guarded(async () => {
    const query = filters(),
      events = [];
    for (;;) {
      const result = JSON.parse(await api("audit", query));
      events.push(...result.events);
      if (!result.more) break;
      if (events.length >= 5000)
        throw Error("Больше 5000 событий. Сузьте период или фильтры.");
      query.before = events.at(-1).id;
    }
    const a = document.createElement("a");
    a.href = URL.createObjectURL(
      new Blob([JSON.stringify(events, null, 2)], { type: "application/json" }),
    );
    a.download = "terra-audit.json";
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 30000);
  });
  await load({});
}
