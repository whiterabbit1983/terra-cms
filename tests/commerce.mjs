import {createRequire} from "node:module";
import {readFileSync,mkdtempSync,rmSync} from "node:fs";
import {tmpdir} from "node:os";
import {join} from "node:path";
import {execFileSync} from "node:child_process";
import {createServer} from "node:tls";
import {connect} from "node:net";
import assert from "node:assert/strict";
const engine=process.env.TERRA_BROWSER||"chromium";
const launcher=createRequire(import.meta.url)("playwright")[engine];
let base=process.argv[2];
assert.match(base,/^http:\/\/127\.0\.0\.1:\d+$/);
// Exercise Secure __Host- cookies over actual TLS, including engines that
// decline to store them on plain HTTP loopback.
let proxy;
const peers=new Set();
if(process.argv[3]!=="preview"){
 const dir=mkdtempSync(join(tmpdir(),"terra-https-"));
 try{
  execFileSync("openssl",["req","-x509","-newkey","rsa:2048","-nodes","-days","1","-subj","/CN=localhost","-addext","subjectAltName=IP:127.0.0.1","-keyout","key","-out","cert"],{cwd:dir,stdio:"ignore"});
  const port=Number(new URL(base).port);
  proxy=createServer({key:readFileSync(join(dir,"key")),cert:readFileSync(join(dir,"cert"))},client=>{
    const server=connect(port,"127.0.0.1");
    peers.add(client);
    client.on("close",()=>{peers.delete(client);server.destroy()});
    client.on("error",()=>server.destroy());
    server.on("error",()=>client.destroy());
    client.pipe(server).pipe(client);
  });
  await new Promise((resolve,reject)=>proxy.once("error",reject).listen(0,"127.0.0.1",resolve));
  base="https://127.0.0.1:"+proxy.address().port;
 }finally{rmSync(dir,{recursive:true,force:true})}
}
const browser=await launcher.launch({executablePath:process.env["PW_"+engine.toUpperCase()] || undefined});
try{
 const page=await browser.newPage({locale:"en-US",ignoreHTTPSErrors:true});
 page.setDefaultTimeout(5000);
 const errors=[];
 page.on("pageerror",e=>errors.push(e.message));
 await page.goto(base+"/shop");
 await page.getByRole("spinbutton",{name:/Tea/}).fill("1");
 if(process.argv[3]==="preview"){
   assert.ok(await page.locator("button").isDisabled());
   assert.match(await page.locator("output").innerText(),/Preview only/);
 }else{
   const token=readFileSync(0,"utf8");
   await page.goto(base+"/office");
   await page.getByLabel("Office token").fill(token);
   await page.getByRole("button",{name:"Load"}).click();
   await page.getByRole("button",{name:"Invite member"}).click();
   await page.getByText(/Private invitation/).waitFor();
   const invitation=(await page.locator("output").innerText()).split(" ").at(-1);
   await page.goto(base+"/account");
   await page.getByLabel("Display name").fill("Customer");
   await page.getByLabel("Invitation").fill(invitation);
   await page.getByRole("button",{name:"Register"}).click();
   await page.getByText(/Save your key/).waitFor();
   const key=(await page.locator("output").innerText()).split("\n").at(-1);
   await page.getByLabel("Access key",{exact:true}).fill(key);
   await page.getByRole("button",{name:"Sign in"}).click();
   await page.getByRole("heading",{name:"Customer"}).waitFor();
   const png=await page.screenshot({clip:{x:0,y:0,width:32,height:32}});
   await page.locator("#gallery input").setInputFiles({name:"picture.png",mimeType:"image/png",buffer:png});
   page.once("dialog",dialog=>dialog.accept());
   await page.getByText("Submit for publication").click();
   await page.locator("#gallery p").filter({hasText:"pending"}).waitFor();
   await page.goto(base+"/office");
   await page.getByLabel("Office token").fill(token);
   await page.getByLabel("Section").selectOption("gallery");
   await page.getByRole("button",{name:"Load"}).click();
   await page.getByText("Preview image").click();
   await page.waitForFunction(()=>document.querySelector("article img")?.naturalWidth>0);
   await page.getByText("Publish",{exact:true}).click();
   await page.locator("article").filter({hasText:"published"}).waitFor();
   await page.goto(base+"/");
   await page.waitForFunction(()=>document.querySelector("[data-terra-gallery] img")?.naturalWidth>0);
   await page.goto(base+"/shop");
   await page.getByRole("spinbutton",{name:/Tea/}).fill("1");
   await page.getByLabel("Contact").fill("<b>Customer</b>");
   await page.getByRole("button",{name:"Send order"}).click();
   await page.getByText(/Request received:/).waitFor();
   await page.goto(base+"/");
   await page.locator("[data-terra-model] h3").filter({hasText:"<b>Event</b>"}).waitFor();
   assert.equal(await page.locator("[data-terra-model] b").count(),0);
   assert.ok(!(await page.locator("[data-terra-model]").innerText()).includes("Private text"));
   await page.goto(base+"/office");
   await page.getByLabel("Office token").fill(token);
   await page.getByLabel("Section").selectOption("models");
   await page.getByRole("button",{name:"Load"}).click();
   await page.locator("section").filter({hasText:"events"}).getByRole("button",{name:"Open"}).click();
   await page.waitForFunction(()=>[...document.querySelectorAll("article input")].some(el=>el.value==="Private text"));
   await page.getByLabel("Section").selectOption("orders");
   await page.getByRole("button",{name:"Load"}).click();
   if(process.argv[3]!=="packaged"){
    const review=page.getByRole("button",{name:"Dispute history"});
    await review.click();
    await page.locator("pre.disputes").filter({hasText:"needs_response"}).waitFor();
    await page.getByRole("button",{name:"Check disputes"}).click();
    await page.waitForFunction(()=>document.querySelector("pre.disputes")?.textContent.split("dp_sample").length===4);
   }
   const row=page.locator("article").filter({hasText:"<b>Customer</b>"});
   await row.getByRole("button",{name:"Accept"}).click();
   await row.getByText(/accepted/).waitFor();
   assert.equal(await row.locator("b").count(),0);
   await page.getByLabel("Section").selectOption("stock");
   await page.getByRole("button",{name:"Load"}).click();
   await page.getByLabel("a",{exact:true}).waitFor();
   assert.equal(await page.getByLabel("a",{exact:true}).inputValue(),"1");
   await page.goto(base+"/account");
   await page.locator("article").filter({hasText:"accepted"}).waitFor();
   assert.equal(await page.locator("article").count(),1);
   page.on("dialog",dialog=>dialog.accept());
   await page.getByLabel("Confirm access key").fill(key);
   await page.getByRole("button",{name:"Replace key"}).click();
   await page.getByText(/Save your new key/).waitFor();
   const replacement=(await page.locator("output").innerText()).split("\n").at(-1);
   assert.notEqual(key,replacement);
   await page.getByLabel("Access key",{exact:true}).fill(replacement);
   await page.getByRole("button",{name:"Sign in"}).click();
   await page.getByRole("heading",{name:"Customer"}).waitFor();
   await page.getByRole("button",{name:"Sign out"}).click();
   await page.getByRole("button",{name:"Sign in"}).waitFor();
   await page.goto(base+"/office");
   await page.getByLabel("Office token").fill(token);
   await page.getByLabel("Section").selectOption("orders");
   await page.getByRole("button",{name:"Load"}).click();
   await row.getByRole("button",{name:"Cancel and restock"}).click();
   await row.getByText(/cancelled/).waitFor();
   await row.getByRole("button",{name:"History"}).click();
   await row.locator("pre").filter({hasText:/pending.*accepted.*cancelled/s}).waitFor();
   await page.getByLabel("Section").selectOption("members");
   await page.getByRole("button",{name:"Load"}).click();
   const customer=page.locator("article").filter({hasText:"Customer"});
   await customer.getByRole("button",{name:"Suspend",exact:true}).click();
   await customer.getByText(/Suspended/).waitFor();
   assert.deepEqual(await page.evaluate(()=>fetch("/api/gallery").then(r=>r.json())),[]);
   await customer.getByRole("button",{name:"Enable",exact:true}).click();
   await customer.getByRole("button",{name:"Suspend",exact:true}).waitFor();
   await customer.getByRole("button",{name:"History"}).click();
   await customer.locator("pre").filter({hasText:"suspend"}).waitFor();
   assert.equal(await page.evaluate(()=>fetch("/api/gallery").then(r=>r.json()).then(ids=>ids.length)),1);
 }
 assert.deepEqual(errors,[]);
 console.log(engine,"shop and office OK",process.argv[3]||"operator");
}finally{await browser.close();for(const peer of peers)peer.destroy();proxy?.close()}
