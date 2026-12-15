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
  button(list, "Сохранить профиль", async () => {
    await staff("save", { owner, token: data.token, profile });
    panel.close();
  }).id = "saveProfile";
}
$("#myProfile").onclick = guarded(() => staffProfile());
