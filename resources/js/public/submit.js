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
      const file = form.querySelector("[data-private]")?.files[0];
      if (file) {
        const ext = file.name
          .split(".")
          .pop()
          .toLowerCase()
          .replace(/^jpeg$/, "jpg");
        if (
          !file.size ||
          file.size > 95990 ||
          !["txt", "jpg", "png"].includes(ext)
        ) {
          status.textContent = "Проверьте размер и формат вложения";
          button.disabled = false;
          return;
        }
        const bytes = new Uint8Array(await file.arrayBuffer());
        let raw = "";
        for (let i = 0; i < bytes.length; i += 4096)
          raw += String.fromCharCode(...bytes.slice(i, i + 4096));
        body.set("_attachment", ext + ":" + btoa(raw));
      }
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
