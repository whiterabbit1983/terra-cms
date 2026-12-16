const choices = __CHOICES__;
const isEnglish = document.documentElement.lang === "en";
document.addEventListener("keydown", (event) => {
  if (
    event.defaultPrevented ||
    event.isComposing ||
    document.querySelector("dialog[open]") ||
    !site ||
    $("main").inert
  )
    return;
  if (event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey) {
    const target = {
      Digit1: "#filter",
      Digit2: "#openTabs [aria-pressed=true]",
      Digit3:
        "#editor :is(input:not([type=hidden]),textarea,select):not(:disabled)",
    }[event.code];
    if (!target) return;
    event.preventDefault();
    if (event.code === "Digit1" && $("aside").hidden) {
      if (compact.matches) mobileOpen = true;
      else choices.sidebar = "open";
      displaySidebar();
    }
    $(target)?.focus();
    return;
  }
  if (
    event.altKey ||
    event.metaKey ||
    event.ctrlKey ||
    event.shiftKey ||
    !event.target.matches("#tree button,#openTabs [data-open],nav [data-tab]")
  )
    return;
  const group = event.target.closest("#tree,#openTabs,nav");
  const items = [
    ...group.querySelectorAll(
      group.id === "openTabs" ? "[data-open]" : "button",
    ),
  ].filter((el) => !el.disabled && el.getClientRects().length);
  const i = items.indexOf(event.target);
  const index = {
    Home: 0,
    End: items.length - 1,
    ArrowDown: i + 1,
    ArrowRight: i + 1,
    ArrowUp: i - 1,
    ArrowLeft: i - 1,
  }[event.key];
  if (index === undefined || i < 0) return;
  event.preventDefault();
  items[(index + items.length) % items.length].focus();
});
$("aside").id = "navigation";
const compact = matchMedia("(max-width: 850px)");
let mobileOpen = false;
compact.onchange = () => {
  mobileOpen = false;
  displaySidebar();
};
$("aside").addEventListener("click", (event) => {
  if (
    compact.matches &&
    event.target.closest("#tree button, nav [data-tab],#add")
  ) {
    mobileOpen = false;
    displaySidebar();
    $("#sidebar").focus();
  }
});
function displaySidebar() {
  const show = compact.matches ? mobileOpen : choices.sidebar !== "closed";
  $("aside").hidden = !show;
  $("#sidebar").setAttribute("aria-expanded", String(show));
  $("#sidebar").textContent = show
    ? isEnglish
      ? "Hide sidebar"
      : "@@hide_sidebar@@"
    : isEnglish
      ? "Show sidebar"
      : "@@show_sidebar@@";
}
displaySidebar();
$("#sidebar").onclick = guarded(async () => {
  if (compact.matches) mobileOpen = !mobileOpen;
  else await prefer("sidebar", $("aside").hidden ? "open" : "closed");
  displaySidebar();
});
const layout = $("#layout");
for (const [i, v] of ["left", "wide", "right", "right-wide"].entries())
  layout.add(
    new Option(
      (isEnglish
        ? ["Left", "Wide left", "Right", "Wide right"]
        : ["@@left@@", "@@wide_left@@", "@@right@@", "@@wide_right@@"])[i],
      v,
    ),
  );
function positionPanels() {
  layout.value = choices.layout || "left";
  document.documentElement.dataset.layout = layout.value;
}
positionPanels();
layout.onchange = guarded(async () => {
  try {
    await prefer("layout", layout.value);
  } finally {
    positionPanels();
  }
});
function applyTheme() {
  const dark = choices.theme === "dark";
  document.documentElement.dataset.theme = dark ? "dark" : "light";
  $("#theme").textContent = isEnglish ? "Dark theme" : "@@dark_theme@@";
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
      isEnglish ? "Save changes first" : "@@save_changes_first@@",
    );
  await prefer("language", isEnglish ? "ru" : "en");
  if (!dirty) location.assign("/admin?workspace" + location.hash);
});
