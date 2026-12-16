async function commentTools(offset = 0, published = false) {
  const entries = JSON.parse(
    await api("comments", { action: "list", offset, public: published }),
  );
  list.replaceChildren();
  const header = row(published ? "Опубликованы" : "Ожидают проверки");
  button(header, published ? "Ожидающие" : "Опубликованные", () =>
    commentTools(0, !published),
  );
  if (offset)
    button(header, "Назад", () => commentTools(offset - 25, published));
  if (entries.length === 25)
    button(header, "Далее", () => commentTools(offset + 25, published));
  if (!entries.length) row("Нет комментариев");
  for (const e of entries) {
    const line = row(
      "#" +
        e.page +
        " · " +
        e.author +
        " · " +
        new Date(e.created * 1000).toLocaleString(),
    );
    const body = document.createElement("p");
    body.textContent = e.body;
    body.style.whiteSpace = "pre-wrap";
    line.append(body);
    async function apply(action) {
      await api("comments", { action, id: e.id });
      await commentTools(offset, published);
    }
    if (!published) button(line, "Опубликовать", () => apply("approve"));
    button(line, "Удалить", () => {
      if (confirm("Удалить комментарий?")) return apply("delete");
    });
  }
}
async function inboxTools(offset = 0, form = "", unread = false) {
  const result = JSON.parse(
    await api("inbox", { action: "list", offset, form, unread }),
  );
  list.replaceChildren();
  const search = row("Заявки · " + (offset + 1));
  search.insertAdjacentHTML(
    "beforeend",
    '<input placeholder="Ключ формы"><label><input type="checkbox"> Новые</label>',
  );
  const [name, fresh] = search.querySelectorAll("input");
  name.value = form;
  fresh.checked = unread;
  button(search, "Найти", () =>
    inboxTools(0, name.value.trim(), fresh.checked),
  );
  button(search, "JSON · текущая страница", async () => {
    const data = JSON.parse(
      await api("inbox", { action: "export", offset, form, unread }),
    );
    const link = document.createElement("a");
    link.download = "inbox-" + offset + ".json";
    link.href = URL.createObjectURL(
      new Blob([JSON.stringify(data, null, 2)], { type: "application/json" }),
    );
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 30000);
  }).id = "exportInbox";
  if (offset)
    button(search, "Назад", () => inboxTools(offset - 25, form, unread));
  if (result.more)
    button(search, "Далее", () => inboxTools(offset + 25, form, unread));
  if (!result.entries.length) row("Нет заявок");
  for (const e of result.entries) {
    const line = row(
      (e.state === "new" ? "● " : "") +
        e.form +
        " · " +
        new Date(e.created * 1000).toLocaleString() +
        " · " +
        e.id,
    );
    button(line, "Прочитать", async () => {
      const data = JSON.parse(await api("inbox", { action: "read", id: e.id }));
      const text = document.createElement("pre");
      text.style.whiteSpace = "pre-wrap";
      text.style.overflowWrap = "anywhere";
      text.textContent = Object.entries(data.values)
        .map(([k, v]) => k + ": " + v)
        .join("\n");
      line.querySelector("span").textContent = line
        .querySelector("span")
        .textContent.replace(/^● /, "");
      line.querySelector("pre")?.remove();
      line.append(text);
      if (data.attachment) {
        const [ext, encoded] = data.attachment.split(":");
        button(text, "Скачать вложение · " + ext, () => {
          const link = document.createElement("a");
          link.download = e.id + "." + ext;
          link.href = URL.createObjectURL(
            new Blob([Uint8Array.from(atob(encoded), (c) => c.charCodeAt(0))], {
              type: "application/octet-stream",
            }),
          );
          link.click();
          setTimeout(() => URL.revokeObjectURL(link.href), 30000);
        });
      }
    });
    button(line, "Удалить", async () => {
      if (confirm("Удалить заявку без возможности восстановления?")) {
        await api("inbox", { action: "delete", id: e.id });
        await inboxTools(offset, form, unread);
      }
    });
  }
}
function webformTools(reload) {
  const forms = (site.webforms ??= {});
  const header = row(
    "Публичная форма. Любой посетитель может отправить включённую форму. Не запрашивайте пароли.",
  );
  header.insertAdjacentHTML(
    "beforeend",
    '<input id="webName" placeholder="Ключ, например contact"><input id="webTitle" placeholder="Заголовок"><input id="webMessage" value="Спасибо за обращение!"><label><input id="webEnabled" type="checkbox"> Принимать заявки</label><label><input id="webAttachment" type="checkbox"> Вложение до 96 КБ</label><input type="number" id="webDays" min="1" max="36500" placeholder="Дней хранения (пусто: бессрочно)"><input id="webSteps" placeholder="trim,verified,notice,audit,email" title="Пусто: email. Отключить: -">',
  );
  const fields = document.createElement("div");
  list.append(fields);
  function add(f = {}) {
    const line = document.createElement("div");
    line.className = "row";
    line.innerHTML =
      '<input placeholder="Ключ"><input placeholder="Подпись"><select><option value="text">Строка</option><option value="email">Эл. почта</option><option value="tel">Телефон</option><option value="textarea">Текст</option><option value="select">Список</option><option value="number">Число</option><option value="time">Время</option><option value="date">Дата</option><option value="checkbox">Флажок</option></select><label><input type="checkbox"> Обязательно</label>';
    fields.append(line);
    const [key, label, required] = line.querySelectorAll("input"),
      kind = line.querySelector("select");
    key.value = f.key || "";
    label.value = f.label || "";
    kind.value = f.kind || "text";
    required.checked = !!f.required;
    const choices = document.createElement("textarea");
    choices.placeholder = "По одному варианту на строку";
    choices.value = (f.options || []).join("\n");
    line.append(choices);
    kind.onchange = () => (choices.hidden = kind.value !== "select");
    kind.onchange();
    button(line, "↑", () => {
      if (line.previousElementSibling)
        fields.insertBefore(line, line.previousElementSibling);
    });
    button(line, "×", () => line.remove());
    const dependency = document.createElement("input"),
      expected = document.createElement("input");
    dependency.placeholder = "Зависит от ключа";
    expected.placeholder = "Равно";
    dependency.value = f.when?.[0] || "";
    expected.value = f.when?.[1] || "";
    line.append(dependency, expected);
    line.value = () => ({
      ...(dependency.value ? { when: [dependency.value, expected.value] } : {}),
      key: key.value.trim(),
      label: label.value.trim(),
      kind: kind.value,
      required: required.checked,
      ...(kind.value === "select"
        ? { options: choices.value.split(/\r?\n/) }
        : {}),
    });
  }
  add({
    key: "email",
    label: "Электронная почта",
    kind: "email",
    required: true,
  });
  const options = row("До 16 полей. Ключи: латинские буквы, цифры, дефис.");
  button(options, "Добавить поле", () => add());
  button(options, "Применить", () => {
    const key = $("#webName").value.trim();
    if (!/^[a-zA-Z0-9-]{1,48}$/.test(key) || key in Object.prototype)
      throw Error("Проверьте ключ формы");
    forms[key] = {
      title: $("#webTitle").value.trim(),
      message: $("#webMessage").value.trim(),
      enabled: $("#webEnabled").checked,
      attachment: $("#webAttachment").checked,
      ...($("#webSteps").value.trim()
        ? {
            handlers:
              $("#webSteps").value.trim() === "-"
                ? []
                : $("#webSteps")
                    .value.split(",")
                    .map((k) => k.trim()),
          }
        : {}),
      ...($("#webDays").value
        ? { retention_days: $("#webDays").valueAsNumber }
        : {}),
      fields: [...fields.children].map((r) => r.value()),
    };
    changed();
    reload();
  }).id = "applyWebForm";
  for (const [name, form] of Object.entries(forms)) {
    const r = row(
      form.title +
        " · [[Form? &name=`" +
        name +
        "`]] · " +
        (form.enabled ? "приём открыт" : "отключена"),
    );
    button(r, "Изменить", () => {
      $("#webName").value = name;
      $("#webTitle").value = form.title;
      $("#webMessage").value = form.message;
      $("#webEnabled").checked = form.enabled;
      $("#webAttachment").checked = !!form.attachment;
      $("#webSteps").value = form.handlers
        ? form.handlers.join(",") || "-"
        : "";
      $("#webDays").value = form.retention_days || "";
      fields.replaceChildren();
      form.fields.forEach(add);
    });
    button(r, "Удалить", () => {
      if (confirm("Удалить определение формы? Заявки останутся.")) {
        delete forms[name];
        changed();
        reload();
      }
    });
  }
}
