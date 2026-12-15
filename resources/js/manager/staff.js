async function staff(action, values = {}) {
  return JSON.parse(await api("staff", { action, ...values }));
}
function staffPanel(title) {
  list.replaceChildren();
  $("#panel h2").textContent = title;
  if (!panel.open) panel.showModal();
}
async function staffProfile(owner) {
  const data = await staff("read", { owner });
  staffPanel("Профиль · " + data.owner);
  const profile = data.profile;
  for (const [key, label] of [
    ["first", "Имя"],
    ["last", "Фамилия"],
    ["title", "Должность"],
    ["display", "Отображаемое имя"],
    ["department", "Отдел"],
    ["bio", "О себе"],
  ]) {
    const input = document.createElement(key === "bio" ? "textarea" : "input");
    input.value = profile[key];
    input.dataset.profile = key;
    input.setAttribute("aria-label", label);
    input.oninput = () => (profile[key] = input.value);
    row(label).append(input);
  }
  const avatar = row("Аватар · только публичные изображения"),
    picture = new Image();
  function refresh() {
    picture.hidden = !profile.avatar;
    if (profile.avatar) picture.src = "/media/" + profile.avatar + "/thumb";
  }
  picture.alt = "Аватар";
  avatar.append(picture);
  refresh();
  button(avatar, "Выбрать", async () => {
    const select = document.createElement("select");
    select.add(new Option("—", ""));
    for (const f of await action("media")) select.add(new Option(f.name, f.id));
    select.value = profile.avatar || "";
    select.onchange = () => {
      profile.avatar = Number(select.value) || null;
      refresh();
    };
    avatar.querySelector("select")?.remove();
    avatar.append(select);
  });
  button(avatar, "Убрать", () => {
    profile.avatar = null;
    avatar.querySelector("select")?.remove();
    refresh();
  });
  button(list, "Сохранить профиль", async () => {
    await staff("save", { owner, token: data.token, profile });
    panel.close();
  }).id = "saveProfile";
}
$("#myProfile").onclick = guarded(() => staffProfile());
