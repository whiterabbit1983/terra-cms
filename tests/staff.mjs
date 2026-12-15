import { createRequire } from "node:module";
const puppeteer = createRequire(import.meta.url)("puppeteer-core");
const base = process.argv[2];
if (!/^http:\/\/127\.0\.0\.1:\d+$/.test(base))
  throw Error("Use tests/browser.py");
import fs from "node:fs";
import assert from "node:assert/strict";
const b = await puppeteer.launch({
  browser: "firefox",
  executablePath: "/usr/bin/firefox",
  headless: true,
});
try {
  const p = await b.newPage();
  p.setDefaultTimeout(5000);
  p.on("pageerror", (e) => {
    console.log(e.message);
    process.exitCode = 1;
  });
  await p.goto(base + "/admin");
  await p.type("input", fs.readFileSync("storage/admin.key", "utf8").trim());
  await p.click("button");
  await p.waitForSelector("#name");
  const click = async (selector) => {
    await p.waitForSelector(selector);
    await p.$eval(selector, (el) => el.click());
  };
  p.on("dialog", async (d) => {
    if (d.type() === "prompt" && d.message() === "Имя группы")
      return d.accept("Desk");
    console.error(d.message());
    process.exitCode = 1;
    await d.dismiss();
  });
  const button = async (text) =>
    p.evaluate((label) => {
      const b = [...document.querySelectorAll("#list button")].find(
        (b) => b.textContent === label,
      );
      if (!b) throw Error(label);
      b.click();
    }, text);
  const close = () => click("#panel .actions button");
  await click("#myProfile");
  await p.waitForSelector("[data-profile=first]");
  await p.type("[data-profile=first]", "Ada");
  await click("#saveProfile");
  await p.waitForFunction(() => !document.querySelector("#panel").open);
  await click("#myProfile");
  await p.waitForSelector("#saveProfile");
  assert.equal(await p.$eval("[data-profile=first]", (e) => e.value), "Ada");
  await close();
  await click('[data-tool="users"]');
  await p.waitForSelector("#staffDirectory");
  await p.type("#list input", "writer");
  await button("Добавить");
  await p.waitForSelector("#list input[readonly]");
  await click("#staffDirectory");
  await p.waitForSelector("#staffMatrix");
  await button("Проверить роль");
  await p.waitForFunction(() =>
    document.querySelector("#list output")?.textContent.includes("editor #1"),
  );
  await button("Создать группу");
  await p.waitForFunction(() =>
    document.querySelector("#list option[value=Desk]"),
  );
  await p.evaluate(() => {
    const row = [...document.querySelectorAll("#list .row")].find((r) =>
      r.textContent.includes("writer · editor"),
    );
    row.dataset.previous = "1";
    row.querySelector("select").value = "Desk";
  });
  await button("Назначить");
  await p.waitForFunction(() =>
    [...document.querySelectorAll("#list .row")].some(
      (r) =>
        r.textContent.includes("writer · editor") &&
        r.querySelector("select").value === "Desk" &&
        !r.dataset.previous,
    ),
  );
  await p.waitForFunction(
    async () =>
      (await staff("directory", { command: { op: "list" } })).members
        .writer[1] === "Desk",
  );
  await p.evaluate(() => {
    const r = [...document.querySelectorAll("#list .row")].find(
      (r) => r.firstChild.textContent === "Desk",
    );
    r.querySelector('input[value="upload"]').click();
    r.querySelector("button").click();
  });
  await p.waitForFunction(() =>
    document.querySelector("#staffMatrix")?.textContent.includes("Группа"),
  );
  await click("#staffHistory");
  await p.waitForFunction(() =>
    document.querySelector("#list").textContent.includes("staff.policy"),
  );
  await close();
  await click('[data-tool="users"]');
  await click("#staffActivity");
  await p.waitForFunction(() =>
    document.querySelector("#list").textContent.includes("Рабочие версии: 0"),
  );
  console.log("Firefox staff OK");
} finally {
  await b.close();
}
