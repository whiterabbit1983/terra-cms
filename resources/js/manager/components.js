function themePanel(reload){
 if(dirty)throw Error("Сохраните изменения сайта");
 list.replaceChildren();button(list,"←",reload);
 const page=document.createElement("input");page.type="number";page.min=1;page.value=tab==="pages"?key:1;page.id="themePage";
 row("ID страницы для просмотра").append(page);
 const ids=document.createElement("input");ids.id="themeIds";ids.value=page.value;
 row("ID документов для переключения через запятую").append(ids);
 const output=document.createElement("div");
 for(const [name,template] of Object.entries(site.themes||{})){
 const r=row(name+" · "+template);
 button(r,"Предпросмотр",async()=>{
 const result=JSON.parse(await api("components",{action:"preview",name,id:page.valueAsNumber,version:site.version}));
 const frame=document.createElement("iframe");frame.setAttribute("sandbox","");frame.title=name;frame.style.cssText="width:100%;height:50vh";frame.srcdoc=result.html;output.replaceChildren(frame);
 }).dataset.previewTheme=name;
 button(r,"План переключения",async()=>{
 const data={action:"activate",name,version:site.version,ids:ids.value.split(",").map(Number)};
 const result=JSON.parse(await api("components",data));
 const pre=document.createElement("pre");pre.textContent=JSON.stringify(result.changes,null,2);output.replaceChildren(pre);
 button(output,"Применить к указанным страницам, включая опубликованные",async()=>{
 if(dirty)throw Error("Сохраните изменения");
 await api("components",{...data,approval:result.approval});
 site=JSON.parse(await api("site"));acknowledge();panel.close();draw();
 }).id="applyThemePlan";
 }).dataset.activateTheme=name;
 }
 if(!Object.keys(site.themes||{}).length)row("Добавьте тему через обмен компонентами.");
 list.append(output);
}
function componentPanel(reload){
 if(dirty)throw Error("Сначала сохраните сайт");
 list.replaceChildren();button(list,"←",reload);
 const keys=new Set();
 const call=async data=>JSON.parse(await api("components",{version:site.version,...data}));
 button(list,"Экспорт выбранного",async()=>{
 const data=await call({action:"export",keys:[...keys]});
 const a=document.createElement("a");a.href=URL.createObjectURL(new Blob([JSON.stringify(data,null,2)],{type:"application/json"}));a.download="components.json";a.click();setTimeout(()=>URL.revokeObjectURL(a.href),1000);
 });
 selectFile("Импорт компонентов",async file=>{
 if(file.size>512000)throw Error("Файл слишком большой");
 const data={action:"import",bundle:JSON.parse(await file.text()),version:site.version};
 const plan=await call(data);
 list.replaceChildren();button(list,"←",reload);
 const pre=document.createElement("pre");pre.textContent=JSON.stringify(data.bundle,null,2);list.append(pre);
 if(plan.conflicts.length){row(plan.conflicts.join(", "));return}
 button(list,"Подтвердить импорт",async()=>{if(dirty)throw Error("Сохраните изменения");await call({...data,approval:plan.approval});location.reload()});
 },".json");
 for(const type of ["themes","templates","chunks","variables","models","settings","setting_specs"]){
 for(const name of Object.keys(site[type]||{})){
 const key=type+":"+name;if(Object.hasOwn(site.element_files,key))continue;
 const check=document.createElement("input");check.type="checkbox";check.setAttribute("aria-label",key);check.onchange=()=>check.checked?keys.add(key):keys.delete(key);row(key).prepend(check);
 }}
}
