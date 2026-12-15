const choices = __CHOICES__;
const isEnglish = document.documentElement.lang === "en";
function applyTheme() {
  const dark = choices.theme === "dark";
  document.documentElement.dataset.theme = dark ? "dark" : "light";
  $("#theme").textContent = isEnglish ? "Dark theme" : "Тёмная тема";
  $("#theme").setAttribute("aria-pressed", String(dark));
}
applyTheme();
$("#theme").onclick = guarded(async () => {
  await prefer("theme", choices.theme === "dark" ? "light" : "dark");
  applyTheme();
});
async function prefer(attribute, choice) {
  await api("desk", { action: "prefer", attribute, choice });
  choices[attribute] = choice;
}
$("#language").onclick = guarded(async () => {
  if (dirty)
    throw Error(
      isEnglish ? "Save changes first" : "Сначала сохраните изменения",
    );
  await prefer("language", isEnglish ? "ru" : "en");
  if (!dirty) location.assign("/admin?workspace" + location.hash);
});
