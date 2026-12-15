function webformTools(reload) {
  const forms = (site.webforms ??= {});
  const header = row(
    "Публичная форма. Любой посетитель может отправить включённую форму. Не запрашивайте пароли.",
  );
  header.insertAdjacentHTML(
    "beforeend",
    '<input id="webName" placeholder="Ключ, например contact"><input id="webTitle" placeholder="Заголовок"><input id="webMessage" value="Спасибо за обращение!"><label><input id="webEnabled" type="checkbox"> Принимать заявки</label>',
  );
  const fields = document.createElement("div");
  list.append(fields);
  function add(f = {}) {
    const line = document.createElement("div");
    line.className = "row";
    line.innerHTML =
      '<input placeholder="Ключ"><input placeholder="Подпись"><select><option value="text">Строка</option><option value="email">Эл. почта</option><option value="tel">Телефон</option><option value="textarea">Текст</option><option value="checkbox">Флажок</option></select><label><input type="checkbox"> Обязательно</label>';
    fields.append(line);
    const [key, label, required] = line.querySelectorAll("input"),
      kind = line.querySelector("select");
    key.value = f.key || "";
    label.value = f.label || "";
    kind.value = f.kind || "text";
    required.checked = !!f.required;
    button(line, "↑", () => {
      if (line.previousElementSibling)
        fields.insertBefore(line, line.previousElementSibling);
    });
    button(line, "×", () => line.remove());
    line.value = () => ({
      key: key.value.trim(),
      label: label.value.trim(),
      kind: kind.value,
      required: required.checked,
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
