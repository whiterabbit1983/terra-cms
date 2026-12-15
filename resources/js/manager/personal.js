const choices = __CHOICES__;
const isEnglish = document.documentElement.lang === "en";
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
