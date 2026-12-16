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
        drawSections();
        note.textContent = "Профиль сохранён";
      } catch (e) {
        note.textContent = e.message;
      } finally {
        save.disabled = false;
      }
    };
    const mail = document.createElement("p");
    mail.id = "verifiedEmail";
    mail.textContent = data.verified_email
      ? "Подтверждённая почта: " + data.verified_email
      : "Почта не подтверждена";
    area.prepend(mail);
    if (data.mail_enabled) {
      const check = document.createElement("form");
      check.id = "verifyMail";
      check.innerHTML =
        '<label>Почта<input type="email" required></label><label>Текущий пароль<input type="password" autocomplete="current-password" required></label><button>Отправить код</button><p role="status"></p>';
      area.append(check);
      const [email, secret, submit] = check.elements;
      let verify = false;
      check.onsubmit = async (e) => {
        e.preventDefault();
        submit.disabled = true;
        try {
          await request("recovery", {
            kind: "visitor",
            name: data.name,
            email: email.value,
            action: verify ? "verify" : "bind",
            [verify ? "code" : "password"]: secret.value,
          });
          if (verify) {
            location.assign("/account");
            return;
          }
          verify = true;
          secret.value = "";
          secret.type = "text";
          secret.autocomplete = "one-time-code";
          email.readOnly = true;
          secret.parentElement.firstChild.textContent = "Код из письма";
          submit.textContent = "Подтвердить";
          secret.focus();
        } catch (e) {
          check.querySelector("p").textContent = e.message;
        } finally {
          submit.disabled = false;
        }
      };
    }
    const logins = document.createElement("details");
    logins.innerHTML = "<summary>Мои сеансы</summary><section></section>";
    area.append(logins);
    async function sessions(action = "list", id) {
      try {
        const rows = await request("sessions", { action, id });
        const list = logins.querySelector("section");
        list.replaceChildren();
        function control(title, action, id) {
          const b = document.createElement("button");
          b.textContent = title;
          b.onclick = () => sessions(action, id);
          list.append(b);
        }
        for (const row of rows) {
          const p = document.createElement("p");
          p.textContent =
            (row.current ? "Этот сеанс · " : "") +
            new Date(row.start * 1000).toLocaleString() +
            " · активность " +
            new Date(row.seen * 1000).toLocaleString();
          list.append(p);
          if (!row.current) control("Завершить", "revoke", row.id);
        }
        control("Завершить остальные", "others");
      } catch (e) {
        note.textContent = e.message;
      }
    }
    logins.ontoggle = () => {
      if (logins.open) sessions();
    };
    const sections = document.createElement("section");
    area.prepend(sections);
    function drawSections() {
      sections.replaceChildren();
      for (const [title, body] of Object.entries(data.sections)) {
        const d = document.createElement("details"),
          s = document.createElement("summary"),
          p = document.createElement("p");
        s.textContent = title;
        p.textContent = body;
        p.style.whiteSpace = "pre-wrap";
        d.append(s, p);
        sections.append(d);
      }
    }
    drawSections();
    // extras
  } catch (e) {
    note.textContent = e.message;
  }
})();
