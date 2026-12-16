import { createRequire } from "node:module";
const puppeteer = createRequire(import.meta.url)("puppeteer-core");
const base = process.argv[2];
if (!/^http:\/\/127\.0\.0\.1:\d+$/.test(base))
  throw Error("Use tests/browser.py");

import assert from "node:assert/strict";
import fs from "node:fs";
const b = await puppeteer.launch({
  browser: "firefox",
  executablePath: "/usr/bin/firefox",
  headless: true,
});
try {
  let p = await b.newPage();
  p.setDefaultTimeout(5000);
  p.on("pageerror", (e) => {
    console.log(e.message);
    process.exitCode = 1;
  });
  await p.goto(base + "/account");
  await p.click("details summary");
  await p.type("#signup input[name=name]", "linnea");
  await p.type("#signup [data-field=medium]", "Акварель");
  await p.click("#signup button");
  await p.waitForSelector("#signup input[readonly]");
  await p.evaluate(
    () =>
      (document.querySelector("[name=password]").value = document.querySelector(
        "#signup input[readonly]",
      ).value),
  );
  await Promise.all([p.waitForNavigation(), p.click("main>form button")]);
  assert.equal(p.url(), base + "/program");
  await p.goto(base + "/members");
  assert.match(
    await p.evaluate(() => document.body.textContent),
    /Задание недели/,
  );
  await p.goto(base + "/account");
  await p.waitForSelector("#profile");
  assert.equal(
    await p.$eval("[name=custom-medium]", (e) => e.value),
    "Акварель",
  );
  await p.type("#profile [name=display]", "<b>Лина</b>");
  await p.click("#profile button");
  await p.waitForFunction(() =>
    document.body.textContent.includes("Профиль сохранён"),
  );
  await p.reload();
  await p.waitForFunction(() =>
    document.body.textContent.includes("<b>Лина</b>"),
  );
  assert.equal(await p.$("#personal b"), null);
  await p.goto(base + "/booking");
  const chair = () => p.$eval("[name=chair]", (e) => [e.disabled, e.required]);
  assert.deepEqual(await chair(), [true, false]);
  await p.select("[name=location]", "Причал");
  assert.deepEqual(await chair(), [false, true]);
  await p.select("[name=chair]", "Да");
  await p.type("[name=artist]", "Лина");
  const input = await p.$("[data-private]");
  await input.uploadFile("sample.txt");
  await p.click("form button");
  await p.waitForFunction(
    () =>
      document.querySelector("[role=status]").textContent === "Заявка принята!",
  );
  await p.goto(base + "/account");
  await Promise.all([p.waitForNavigation(), p.click("main>form button")]);
  assert.equal(p.url(), base + "/");
  assert.equal((await p.goto(base + "/members")).status(), 401);
  await p.close();
  p = await (await b.createBrowserContext()).newPage();
  p.setDefaultTimeout(10000);
  p.on("pageerror", (e) => {
    console.log(e.message);
    process.exitCode = 1;
  });
  await p.goto(base + "/admin/v1/session");
  const status = await p.evaluate(async (password) => {
    const { csrf } = await (await fetch("/admin/v1/session")).json();
    return (
      await fetch("/admin/v1/login", {
        method: "POST",
        headers: { "X-CSRF-TOKEN": csrf, "Content-Type": "application/json" },
        body: JSON.stringify({ password }),
      })
    ).status;
  }, fs.readFileSync("storage/admin.key", "utf8").trim());
  assert.equal(status, 204);
  await p.goto(base + "/admin?workspace");
  await p.waitForSelector("#name");
  const tool = async (name) =>
    p.$eval('[data-tool="' + name + '"]', (e) => e.click());
  const press = async (text) =>
    p.evaluate(
      (s) =>
        [...document.querySelectorAll("dialog[open] button")]
          .find((b) => b.textContent === s)
          .click(),
      text,
    );
  await tool("webforms");
  await p.waitForSelector("#webSteps");
  await press("Изменить");
  assert.equal(await p.$eval("#webSteps", (e) => e.value), "trim,notice,audit");
  assert.equal(await p.$eval("#webDays", (e) => e.value), "30");
  assert.equal(await p.$eval("#webAttachment", (e) => e.checked), true);
  assert.equal(
    await p.evaluate(() =>
      [...document.querySelectorAll("dialog[open] input")].some(
        (el) => el.value === "Причал",
      ),
    ),
    true,
  );
  await p.keyboard.press("Escape");
  await tool("inbox");
  await p.waitForSelector("#exportInbox");
  await press("Прочитать");
  await p.waitForFunction(() =>
    document.querySelector("dialog[open] pre")?.textContent.includes("Лина"),
  );
  assert.match(
    await p.$eval("dialog[open] pre", (e) => e.textContent),
    /Скачать вложение · txt/,
  );
  console.log("Firefox club OK");
} finally {
  await b.close();
}
