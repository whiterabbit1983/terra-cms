(() => {
  const form = document.currentScript.closest("form");
  function refresh() {
    for (const label of form.querySelectorAll("label[data-if]")) {
      const source = form.querySelector('[name="' + label.dataset.if + '"]');
      const active =
        source.type === "checkbox"
          ? source.checked
          : source.value === label.dataset.equals;
      const field = label.querySelector("input,textarea,select");
      label.hidden = !active;
      field.disabled = !active;
      field.required = active && label.dataset.needed === "true";
    }
  }
  form.addEventListener("change", refresh);
  form.addEventListener("reset", () => setTimeout(refresh));
  refresh();
})();
