if (role === "admin") {
  $("#resourceGrid").hidden = false;
  $("#resourceGrid").onclick = guarded(resourceGrid);
}
function resourceGrid() {
  if (role !== "admin" || dirty) throw Error("Сначала сохраните изменения");
  workspacePanel("Таблица ресурсов");
  list.innerHTML =
    '<details><summary>Колонки</summary><div id="gridCols" class="row"></div></details><div class="row" id="gridFilters"><input type="search" id="gridQuery" placeholder="ID, название или псевдоним"></div><div style="overflow:auto"><table id="gridTable"></table></div>';
  const columns = { ...gridColumns };
  for (const name of Object.keys(site.variables))
    columns["tv:" + name] = "TV · " + name;
  const visible = new Set(["id", "title", "slug", "template", "published"]),
    selected = new Set();
  const query = $("#gridQuery"),
    table = $("#gridTable"),
    footer = row(""),
    actions = row("Действия");
  let start = 0,
    rows = [];
  const prev = button(footer, "Назад", () => {
      start -= 25;
      show();
    }),
    next = button(footer, "Далее", () => {
      start += 25;
      show();
    });
  const batch = button(actions, "Групповые действия", () => {
    panel.close();
    bulkPanel([...selected]);
  });
  button(footer, "Снять выбор", () => {
    selected.clear();
    show();
  });
  for (const [k, name] of Object.entries(columns)) {
    const label = document.createElement("label"),
      box = document.createElement("input");
    box.type = "checkbox";
    box.value = k;
    box.checked = visible.has(k);
    box.disabled = ["id", "title"].includes(k);
    box.onchange = () => {
      if (box.checked) visible.add(k);
      else visible.delete(k);
      show();
    };
    label.append(box, name);
    $("#gridCols").append(label);
  }
  function refresh() {
    matches.replaceChildren();
    start = 0;
    rows = gridOrder(
      gridRows(site.pages, query.value),
      rules.map(readRule),
      site.variables,
    );
    show();
  }
  function count() {
    invalidate();
    footer.firstChild.textContent =
      "Найдено: " +
      rows.length +
      " · выбрано: " +
      selected.size +
      " · " +
      (rows.length ? start + 1 : 0) +
      "–" +
      Math.min(rows.length, start + 25);
    batch.disabled = !selected.size || selected.has(1);
  }
  function show() {
    prev.disabled = start === 0;
    next.disabled = start + 25 >= rows.length;
    table.replaceChildren();
    const head = table.createTHead().insertRow(),
      body = table.createTBody();
    for (const label of ["Выбор", ...[...visible].map((k) => columns[k])]) {
      const th = document.createElement("th");
      th.textContent = label;
      head.append(th);
    }
    for (const p of rows.slice(start, start + 25)) {
      const line = body.insertRow(),
        cb = document.createElement("input");
      cb.type = "checkbox";
      cb.checked = selected.has(p.id);
      cb.setAttribute("aria-label", "Выбрать #" + p.id);
      cb.onchange = () => {
        if (cb.checked) selected.add(p.id);
        else selected.delete(p.id);
        count();
      };
      line.insertCell().append(cb);
      for (const k of visible) {
        const cell = line.insertCell();
        if (k === "title")
          button(cell, p.title, () => {
            panel.close();
            tab = "pages";
            key = p.id;
            $("#filter").value = "";
            draw();
          });
        else {
          const value = gridValue(p, k);
          cell.textContent =
            value.length > 256
              ? Array.from(value).slice(0, 256).join("") + "…"
              : value;
        }
      }
    }
    count();
  }
  query.oninput = refresh;
  const rules = [0, 1].map(() => {
    const el = document.createElement("div");
    el.className = "row";
    el.innerHTML =
      '<select aria-label="Поле"></select><select aria-label="Сравнение"><option value="has">Содержит</option><option value="eq">Равно</option></select><input placeholder="Значение"><select aria-label="Порядок"><option value="">Не сортировать</option><option value="asc">↑</option><option value="desc">↓</option></select>';
    const field = el.firstChild;
    field.add(new Option("Без условия", ""));
    for (const [k, name] of Object.entries(columns))
      field.add(new Option(name, k));
    $("#gridFilters").before(el);
    el.oninput = refresh;
    return el.children;
  });
  function readRule([key, mode, term, sort]) {
    return {
      key: key.value,
      term: term.value,
      mode: mode.value,
      sort: sort.value,
    };
  }
  const views = row("Личные виды"),
    slot = document.createElement("select");
  for (let i = 1; i <= 3; i++) slot.add(new Option("Вид " + i, "grid" + i));
  views.append(slot);
  button(views, "Сохранить вид", async () => {
    const encoded = encodeURIComponent(
      JSON.stringify({
        visible: [...visible],
        rules: rules.map(readRule),
        query: query.value,
      }),
    );
    if (encoded.length > 8192) throw Error("Слишком длинные условия");
    await prefer(slot.value, encoded);
    views.firstChild.textContent = "Вид сохранён";
  }).id = "saveGrid";
  button(views, "Открыть вид", () => {
    const data = choices[slot.value];
    if (!data) throw Error("Пустой вид");
    const v = gridDecode(data, columns);
    visible.clear();
    for (const k of v.visible) visible.add(k);
    for (const box of $("#gridCols").querySelectorAll("input"))
      box.checked = visible.has(box.value);
    query.value = v.query;
    rules.forEach((els, i) =>
      ["key", "mode", "term", "sort"].forEach(
        (k, j) => (els[j].value = v.rules[i][k]),
      ),
    );
    selected.clear();
    refresh();
  }).id = "loadGrid";
  button(views, "Удалить вид", async () => {
    await prefer(slot.value, "");
    views.firstChild.textContent = "Вид удалён";
  });
  const controls = document.createElement("details");
  controls.innerHTML =
    '<summary>Проверить и применить изменения</summary><div id="gridPlan"></div>';
  list.append(controls);
  const review = $("#gridPlan");
  function operation(title) {
    const el = document.createElement("div");
    el.className = "row";
    el.append(title);
    controls.insertBefore(el, review);
    return el;
  }
  function pick(parent, options) {
    const select = document.createElement("select");
    for (const [v, label] of options) select.add(new Option(label, v));
    parent.append(select);
    return select;
  }
  let generation = 0;
  function invalidate() {
    generation++;
    review.replaceChildren();
  }
  controls.oninput = invalidate;
  async function preview(change) {
    invalidate();
    if (dirty || !selected.size || selected.size > 256)
      throw Error("Выберите 1–256 страниц в сохранённой версии");
    const seq = generation,
      base = site,
      request = { version: site.version, ids: [...selected], change };
    const valid = () =>
      seq === generation &&
      review.isConnected &&
      panel.open &&
      base === site &&
      !dirty;
    const data = JSON.parse(await api("v1/grid", request));
    if (!valid()) return;
    const pre = document.createElement("pre");
    pre.style.cssText = "max-height:40vh;overflow:auto;white-space:pre-wrap";
    pre.textContent = JSON.stringify(data.changes, null, 2);
    review.append(pre);
    const confirm = button(
      review,
      "Применить сразу · " + data.changes.length,
      async () => {
        if (!valid()) throw Error("Повторите проверку");
        invalidate();
        const saved = JSON.parse(
          await api("v1/grid", { ...request, approval: data.approval }),
        );
        if (dirty || base !== site || !panel.open || !review.isConnected)
          throw Error("Сохранено. Обновите рабочее пространство");
        site = saved;
        acknowledge();
        panel.close();
        permissions();
        draw();
        statusText("Изменения сохранены");
      },
    );
    confirm.id = "applyGrid";
    confirm.scrollIntoView({ block: "nearest" });
  }
  const tplRow = operation("Шаблон"),
    tpl = pick(
      tplRow,
      Object.keys(site.templates).map((n) => [n, n]),
    );
  button(tplRow, "Проверить шаблон", () =>
    preview({ action: "template", name: tpl.value }),
  ).id = "checkTemplate";
  const moveRow = operation("Родитель"),
    destination = document.createElement("input");
  destination.type = "number";
  destination.min = 1;
  destination.placeholder = "ID раздела";
  moveRow.append(destination);
  button(moveRow, "Проверить перемещение", () =>
    preview({ action: "move", parent: destination.valueAsNumber }),
  ).id = "checkMove";
  const suffix = document.createElement("input");
  suffix.placeholder = "Суффикс корней";
  suffix.value = "-copy";
  moveRow.append(suffix);
  const rewrite = gridInput(
    moveRow,
    "Переназначить ссылки Markdown",
    "checkbox",
  );
  const unique = gridInput(moveRow, "Подбирать свободные адреса", "checkbox");
  const children = gridInput(
    moveRow,
    "Потомки: все (*), нет (-) или ID через запятую",
  );
  children.value = "*";
  const preserve = gridInput(
    moveRow,
    "Сохранить публикацию и расписание",
    "checkbox",
  );
  button(moveRow, "Проверить копирование", () =>
    preview({
      action: "copy",
      parent: destination.valueAsNumber,
      suffix: suffix.value,
      preserve: preserve.checked,
      unique: unique.checked,
      rewrite: rewrite.checked,
      descendants:
        children.value.trim() === "*"
          ? undefined
          : children.value.trim() === "-"
            ? []
            : children.value.split(",").map((s) => Number(s.trim())),
    }),
  ).id = "checkCopy";
  function gridInput(parent, label, type = "text") {
    const el = document.createElement("input"),
      wrap = document.createElement("label");
    el.type = type;
    wrap.append(label, el);
    parent.append(wrap);
    return el;
  }
  const schedule = operation("Расписание · местное время, пусто = сброс"),
    from = gridInput(schedule, "С", "datetime-local"),
    until = gridInput(schedule, "До", "datetime-local");
  function stamp(el) {
    if (!el.checkValidity()) throw Error("Проверьте дату");
    return el.value ? Math.floor(new Date(el.value).getTime() / 1000) : 0;
  }
  button(schedule, "Проверить даты", () =>
    preview({ action: "schedule", start: stamp(from), end: stamp(until) }),
  ).id = "checkDates";
  const vis = operation("SEO и видимость");
  const flags = Object.entries({
    menu: "Меню",
    noindex: "Noindex",
    hide_list: "Скрыть из списков",
    hide_search: "Скрыть из поиска",
    omit_sitemap: "Скрыть из sitemap",
  }).map(([k, label]) => {
    const el = pick(vis, [
      ["", label + " · оставить"],
      ["yes", label + " · да"],
      ["no", label + " · нет"],
    ]);
    return [k, el];
  });
  const seoText = ["title", "description"].map((k) => [
    k,
    gridInput(vis, "Изменить SEO " + k, "checkbox"),
    gridInput(vis, "Значение"),
  ]);
  button(vis, "Проверить видимость", () => {
    const change = { action: "visibility" };
    for (const [k, el] of flags) if (el.value) change[k] = el.value === "yes";
    for (const [k, cb, input] of seoText)
      if (cb.checked) change[k] = input.value;
    return preview(change);
  }).id = "checkVisibility";
  const tvRow = operation("Локальные поля · до 16"),
    patches = new Map();
  button(tvRow, "Добавить TV", () => {
    if (patches.size >= 16) throw Error("До 16 полей");
    invalidate();
    const line = operation("TV"),
      name = pick(
        line,
        Object.keys(site.variables).map((k) => [k, k]),
      ),
      val = gridInput(line, "Значение"),
      reset = gridInput(line, "Сброс", "checkbox");
    reset.onchange = () => (val.disabled = reset.checked);
    patches.set(line, () => [name.value, reset.checked ? null : val.value]);
    button(line, "Убрать", () => {
      invalidate();
      patches.delete(line);
      line.remove();
    });
  }).id = "addGridTV";
  button(tvRow, "Проверить поля", () =>
    preview({
      action: "fields",
      values: [...patches.values()].map((read) => read()),
    }),
  ).id = "checkFields";
  const substitute = operation(
    "Замена в исходном тексте документов, включая разметку",
  );
  const needle = document.createElement("textarea"),
    replacement = document.createElement("textarea");
  needle.placeholder = "Найти";
  replacement.placeholder = "Заменить на";
  substitute.append(needle, replacement);
  button(substitute, "Проверить замену", () =>
    preview({
      action: "replace",
      find: needle.value,
      replace: replacement.value,
    }),
  ).id = "checkReplace";
  const matches = document.createElement("div");
  list.append(matches);
  function compare(ref) {
    matches.replaceChildren();
    const pairs = gridSimilar(rows, ref);
    matches.append("Пар (до 100): " + pairs.length);
    for (const [a, b, score] of pairs) {
      const line = document.createElement("p");
      line.append(
        score === 1
          ? "Совпадение · "
          : "Похожесть " + Math.floor(score * 100) + "% · ",
      );
      for (const p of [a, b])
        button(line, "#" + p.id + " " + p.title, () => {
          panel.close();
          tab = "pages";
          key = p.id;
          $("#filter").value = "";
          draw();
        });
      matches.append(line);
    }
  }
  button(actions, "Дубли в выдаче", () => compare(null)).id = "gridDuplicates";
  button(actions, "Похожие на выбранную", () => {
    if (selected.size !== 1) throw Error("Выберите одну страницу");
    compare(site.pages.find((p) => selected.has(p.id)));
  }).id = "gridSimilar";
  button(actions, "CSV · вся выдача", () => {
    const blob = new Blob([gridCSV(rows, [...visible])], {
      type: "text/csv;charset=utf-8",
    });
    const link = document.createElement("a");
    link.href = URL.createObjectURL(blob);
    link.download = "resources-" + site.version + ".csv";
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 30000);
  }).id = "gridCSV";
  const undo = operation(
    "Вернуть выбранные страницы к версии " +
      (site.version - 1) +
      " · новые в корзину",
  );
  button(undo, "Проверить возврат", () => preview({ action: "undo" })).id =
    "checkUndo";
  refresh();
}
