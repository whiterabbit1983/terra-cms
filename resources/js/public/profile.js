(async () => {
  const area = document.createElement("section");
  area.id = "personal";
  document.querySelector("main>form").after(area);
  const note = document.createElement("p");
  note.setAttribute("role", "status");
  area.append(note);
  async function request(path, data) {
    const r = await fetch("/account/" + path, {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        "X-CSRF-TOKEN": "__TOKEN__",
      },
      body: JSON.stringify(data),
    });
    if (!r.ok)
      throw Error(
        r.status === 409
          ? "Изменения в другой вкладке. Обновите страницу."
          : "Проверьте поля и сеанс",
      );
    return r.json();
  }
  try {
    let data = await request("profile", { action: "read" });
    const form = document.createElement("form"),
      fields = [];
    form.id = "profile";
    area.append(form);
    function field(key, title, kind, value, custom) {
      const label = document.createElement("label"),
        el = document.createElement(kind === "textarea" ? "textarea" : "input");
      if (kind !== "textarea") el.type = kind;
      if (kind === "number") el.step = "any";
      el.name = (custom ? "custom-" : "") + key;
      if (kind === "checkbox") el.checked = value === "1";
      else el.value = value ?? "";
      label.append(title, el);
      form.append(label);
      fields.push({ key, el, custom });
    }
    for (const [k, title] of Object.entries({
      display: "Отображаемое имя",
      first: "Имя",
      last: "Фамилия",
      city: "Город",
      bio: "О себе",
    }))
      field(
        k,
        title,
        k === "bio" ? "textarea" : "text",
        data.profile[k],
        false,
      );
    for (const [k, t] of Object.entries(data.schema))
      field(k, k, t, data.profile.custom[k], true);
    const save = document.createElement("button");
    save.textContent = "Сохранить профиль";
    form.append(save, note);
    form.onsubmit = async (e) => {
      e.preventDefault();
      save.disabled = true;
      const profile = { custom: {} };
      for (const { key, el, custom } of fields)
        (custom ? profile.custom : profile)[key] =
          el.type === "checkbox" ? (el.checked ? "1" : "0") : el.value;
      try {
        data = await request("profile", {
          action: "save",
          profile,
          token: data.token,
        });
        note.textContent = "Профиль сохранён";
      } catch (e) {
        note.textContent = e.message;
      } finally {
        save.disabled = false;
      }
    };
    // extras
  } catch (e) {
    note.textContent = e.message;
  }
})();
