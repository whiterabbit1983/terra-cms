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
 const click=async selector=>{await p.waitForSelector(selector);await p.$eval(selector,el=>el.click())};
 await click('[data-tool="media"]');
 await p.waitForSelector("#mediaQuery");
 await p.evaluate(()=>{
 const input=document.querySelector("#list input[type=file]");
 const canvas=document.createElement("canvas");canvas.width=120;canvas.height=80;
 const ctx=canvas.getContext("2d");ctx.fillStyle="red";ctx.fillRect(0,0,60,80);ctx.fillStyle="blue";ctx.fillRect(60,0,60,80);
 const data=Uint8Array.from(atob(canvas.toDataURL().split(",")[1]),c=>c.charCodeAt(0));
  const transfer=new DataTransfer();
 for(const name of ["one","broken","two"])transfer.items.add(new File([name==="broken"?"bad":data],name+".png",{type:"image/png"}));
 input.files=transfer.files;input.dispatchEvent(new Event("change"));
 });
 await p.waitForSelector("#uploadReport");
 assert.equal(await p.$$eval("[data-image-id]",rows=>rows.length),2);
 assert.match(await p.$eval("#uploadReport",el=>el.textContent),/broken.png · ошибка/);
 await p.type("#mediaQuery","one");
 assert.equal(await p.$$eval("[data-image-id]:not([hidden])",rows=>rows.length),1);
await click("[data-copy-image]");
await p.waitForSelector("#copyW");
const pixel=()=>p.$eval("#copyPreview",c=>Array.from(c.getContext("2d").getImageData(1,1,1,1).data));
assert.deepEqual(await pixel(),[255,0,0,255]);await click("#flipX");assert.deepEqual(await pixel(),[0,0,255,255]);
await click("#resetTransform");await click("#rotateCopy");assert.equal(await p.$eval("#copyPreview",c=>c.width),80);
await click("#flipY");assert.deepEqual(await pixel(),[0,0,255,255]);await click("#resetTransform");
const size=await p.evaluate(()=>{const w=document.querySelector("#copyW");w.value=60;w.dispatchEvent(new Event("input"));return document.querySelector("#copyPreview").width});
assert.equal(size,60);
await p.select("#copyFormat","jpeg");
await p.evaluate(()=>{document.querySelector("#copyQuality").value=75;document.querySelector("#copyLimit").value=40;});
await click("#saveCopy");await p.waitForFunction(()=>document.querySelectorAll("[data-image-id]").length===3);
assert.deepEqual(await p.evaluate(async()=>{
const file=(await action("media"))[0];
const bitmap=await createImageBitmap(await(await fetch("/media/"+file.id)).blob());
return [file.mime,bitmap.width,bitmap.height];
}),["image/jpeg",30,40]);
 console.log("Firefox library OK");
}finally{await b.close()}
