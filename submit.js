// Progressive enhancement: the same URL and validation work without JavaScript.
(() => {
  const form = document.currentScript.closest("form");
  if (!form || !window.fetch) return;
  const status = form.querySelector('[role="status"]');
  const button = form.querySelector('button[type="submit"]');
  form.addEventListener("submit", async (event) => {
    event.preventDefault();
    if (button.disabled) return;
    const body = new URLSearchParams(new FormData(form));
    button.disabled = true;
    status.textContent = "Отправка…";
    try {
      const response = await fetch(form.action, {
        method: "POST",
        body,
        headers: { Accept: "application/json" },
        mode: "same-origin",
        redirect: "error",
      });
      if (response.status === 201) {
        status.textContent = (await response.json()).message;
        form.reset();
        return;
      }
      status.textContent =
        {
          409: "Заявка уже принята или форма изменилась. Обновите страницу.",
          422: "Проверьте поля формы.",
          429: "Слишком много заявок. Попробуйте позже.",
          403: "Сессия истекла. Обновите страницу.",
        }[response.status] || "Не удалось отправить заявку.";
    } catch {
      status.textContent =
        "Не удалось подтвердить отправку. Проверьте соединение.";
    }
    button.disabled = false;
  });
})();
