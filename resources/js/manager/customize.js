function workspaceBuilder() {
  const profiles = (site.workspaces ??= {});
  const roles = document.createElement("select"),
    pick = document.createElement("select"),
    area = document.createElement("div");
  for (const name of [
    "admin",
    "editor",
    "viewer",
    ...Object.keys(site.policies || {}),
  ])
    roles.add(new Option(name, name));
  const names = new Map(
    [...document.querySelectorAll("#tools [data-tool]")]
      .filter((b) => b.dataset.tool !== "workspaces")
      .map((b) => [b.dataset.tool, b.textContent]),
  );
  const line = row(
    "Быстрый доступ по ролям · до 10 инструментов. Недоступные действия не появятся.",
  );
  roles.id = "workspaceRole";
  pick.id = "workspaceTool";
  line.append(roles, pick);
  list.append(area);
  let entries = [];
  function render() {
    area.replaceChildren();
    pick.replaceChildren();
    for (const [key, text] of names)
      if (!entries.includes(key)) pick.add(new Option(text, key));
    entries.forEach((key, i) => {
      const item = document.createElement("div");
      item.className = "row";
      item.textContent = names.get(key);
      area.append(item);
      button(item, "Выше", () => {
        [entries[i], entries[i - 1]] = [entries[i - 1], entries[i]];
        render();
      }).disabled = !i;
      button(item, "Убрать", () => {
        entries.splice(i, 1);
        render();
      });
    });
  }
  roles.onchange = () => {
    entries = Object.hasOwn(profiles, roles.value)
      ? [...profiles[roles.value]]
      : [];
    render();
  };
  roles.onchange();
  button(line, "Добавить", () => {
    if (entries.length >= 10) throw Error("До 10 инструментов");
    if (pick.value) entries.push(pick.value);
    render();
  });
  button(list, "Применить для роли", () => {
    if (entries.length) profiles[roles.value] = [...entries];
    else delete profiles[roles.value];
    changed();
    permissions();
    statusText("Сохраните весь сайт для применения рабочего пространства.");
  });
}

function sortableProfile(area, done) {
  let source = null;
  for (const line of area.children) {
    line.draggable = true;
    line.title = "Перетащите на другую строку";
    line.ondragstart = (e) => {
      source = line;
      e.dataTransfer.effectAllowed = "move";
      e.dataTransfer.setData("text/plain", "profile-row");
    };
    line.ondragend = () => {
      source = null;
    };
    line.ondragover = (e) => {
      if (source && source !== line) e.preventDefault();
    };
    line.ondrop = (e) => {
      if (!source || source === line) return;
      e.preventDefault();
      const rows = [...area.children],
        from = rows.indexOf(source),
        to = rows.indexOf(line);
      if (from >= 0 && to >= 0) done(from, to);
      source = null;
    };
  }
}
function formTools() {
  site.forms ??= {};
  list.innerHTML = `<p>Для какой команды настроить редактор? Сначала ищется форма действия для шаблона, затем для всей роли. Если их нет, используется общая форма шаблона или роли. Правила не складываются. Скрытые поля нельзя изменить при сохранении.</p>
 <div class="row"><label>Роль<select id="profileRole"></select></label>
 <label>Действие<select id="profileAction"><option value="">Оба действия</option><option value="create/">Создание</option><option value="update/">Редактирование</option></select></label>
 <label>Шаблон<select id="profileTemplate"><option value="">Все шаблоны</option></select></label></div>
 <div class="row"><label>Подпись заголовка<input id="titleLabel" placeholder="Заголовок" maxlength="80"></label><label>Подпись текста<input id="contentLabel" placeholder="Содержимое" maxlength="80"></label></div>
 <label>Начальный текст новых страниц<textarea id="initialContent"></textarea></label>
 <label><input id="initialMenu" type="checkbox"> Новые страницы показывать в меню</label>
 <h3>Порядок основных полей</h3><div id="coreOrder"></div>
 <h3>Скрыть и заблокировать</h3><div id="hiddenFields"></div>
 <h3>Дополнительные поля</h3><p>Поля без вкладки попадают в «Общие». Порядок внутри вкладки — от 0 до 65535. Подпись не меняет имя TV.</p><div id="tvRules"></div><div class="row" id="profileActions"></div><small id="profileNote"></small>`;
  const roles = $("#profileRole"),
    templates = $("#profileTemplate");
  roles.add(new Option("Редактор", "editor"));
  for (const [name, policy] of Object.entries(site.policies || {}))
    if (policy.grants.includes("edit")) roles.add(new Option(name, name));
  for (const template of Object.keys(site.templates))
    templates.add(new Option(template, template));
  const ref = () =>
    $("#profileAction").value +
    roles.value +
    (templates.value ? ":" + templates.value : "");
  const locks = {};
  for (const [key, text] of Object.entries(formControls)) {
    const label = document.createElement("label"),
      box = document.createElement("input");
    box.type = "checkbox";
    box.value = key;
    label.append(box, text);
    $("#hiddenFields").append(label);
    locks[key] = box;
  }
  let tvRules = [],
    orderFields = [];
  function renderOrder() {
    const area = $("#coreOrder");
    area.replaceChildren();
    orderFields.forEach((key, i) => {
      const line = document.createElement("div");
      line.className = "row";
      line.textContent = coreFields[key];
      area.append(line);
      for (const delta of [-1, 1]) {
        const direction = delta < 0 ? "Вверх" : "Вниз";
        const b = button(line, direction, () => {
          const next = i + delta;
          [orderFields[next], orderFields[i]] = [
            orderFields[i],
            orderFields[next],
          ];
          renderOrder();
        });
        b.disabled = i + delta < 0 || i + delta >= orderFields.length;
        b.setAttribute("aria-label", direction + " · " + coreFields[key]);
      }
    });
    sortableProfile(area, (from, to) => {
      orderFields.splice(to, 0, orderFields.splice(from, 1)[0]);
      renderOrder();
    });
  }
  function loadForm() {
    const form = site.forms[ref()] || {};
    orderFields = coreOrder(form);
    renderOrder();
    const editing = $("#profileAction").value === "update/";
    $("#initialContent").closest("label").hidden = editing;
    $("#initialMenu").closest("label").hidden = editing;
    $("#titleLabel").value = form.labels?.title || "";
    $("#contentLabel").value = form.labels?.content || "";
    $("#initialContent").value = form.content || "";
    $("#initialMenu").checked = !!form.menu;
    for (const [name, box] of Object.entries(locks))
      box.checked = !!form.hidden?.includes(name);
    $("#tvRules").replaceChildren();
    tvRules = [];
    for (const [name, tv] of Object.entries(site.variables || {})) {
      if (templates.value && tv.template && tv.template !== templates.value)
        continue;
      const line = document.createElement("div");
      line.className = "row";
      line.innerHTML =
        '<b></b><input placeholder="По умолчанию"><label><input type="checkbox"> Скрыть</label><label><input type="checkbox"> Обязательно</label>';
      line.querySelector("b").textContent = name;
      const [value, hidden, required] = line.querySelectorAll("input");
      value.value = form.defaults?.[name] || "";
      hidden.checked = !!form.hidden?.includes("tv:" + name);
      required.checked = !!form.required?.includes(name);
      hidden.onchange = () => {
        if (hidden.checked) required.checked = false;
      };
      required.onchange = () => {
        if (required.checked) hidden.checked = false;
      };
      const place = Object.hasOwn(form.layout || {}, name)
        ? form.layout[name]
        : {};
      const inputs = document.createElement("div");
      inputs.className = "row";
      inputs.innerHTML =
        '<input placeholder="Подпись" maxlength="80"><input placeholder="Вкладка" maxlength="48"><input type="number" placeholder="Порядок" min="0" max="65535">';
      const [label, tab, order] = inputs.children;
      label.value = place.label || "";
      tab.value = place.tab || "";
      order.value = place.order ?? "";
      line.append(inputs);
      tvRules.push({ line, name, value, hidden, required, label, tab, order });
      $("#tvRules").append(line);
    }
    const area = $("#tvRules");
    tvRules.sort((a, b) => Number(a.order.value) - Number(b.order.value));
    for (const entry of tvRules) area.append(entry.line);
    sortableProfile(area, (from, to) => {
      tvRules.splice(to, 0, tvRules.splice(from, 1)[0]);
      tvRules.forEach(({ line, order }, index) => {
        order.value = index + 1;
        area.append(line);
      });
    });
    if (!tvRules.length)
      $("#tvRules").textContent = "Нет полей TV для выбранного шаблона.";
    $("#profileNote").textContent = site.forms[ref()]
      ? "Открыта существующая форма"
      : "Отдельная форма не задана";
  }
  $("#profileAction").onchange = roles.onchange = templates.onchange = loadForm;
  loadForm();
  button($("#profileActions"), "Применить", () => {
    const form = {
      labels: {
        title: $("#titleLabel").value.trim(),
        content: $("#contentLabel").value.trim(),
      },
      menu: $("#initialMenu").checked,
      content: $("#initialContent").value,
      hidden: Object.keys(locks).filter((k) => locks[k].checked),
      core: [...orderFields],
      defaults: {},
      required: [],
      layout: {},
    };
    for (const {
      name,
      value,
      hidden,
      required,
      label,
      tab,
      order,
    } of tvRules) {
      if (!order.checkValidity())
        throw Error("Порядок: целое число от 0 до 65535");
      if (label.value.trim() || tab.value.trim() || order.value)
        form.layout[name] = {
          label: label.value.trim(),
          tab: tab.value.trim(),
          order: Number(order.value),
        };
      if (value.value) form.defaults[name] = value.value;
      if (hidden.checked) form.hidden.push("tv:" + name);
      if (required.checked) form.required.push(name);
    }
    site.forms[ref()] = form;
    changed();
    $("#profileNote").textContent =
      "Применено в редакторе. Нажмите «Сохранить всё».";
  });
  button($("#profileActions"), "Сбросить", () => {
    delete site.forms[ref()];
    changed();
    loadForm();
    $("#profileNote").textContent =
      "Для завершения сброса нажмите «Сохранить всё».";
  });
}
