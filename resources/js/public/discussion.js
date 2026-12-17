"use strict";
for(const section of document.querySelectorAll("[data-terra-discussion]:not([data-loaded])")){
 section.dataset.loaded="true";
 const url="/api/comments/"+section.dataset.terraDiscussion,ru=navigator.language.startsWith("ru");
 const box=document.createElement("textarea"),button=document.createElement("button"),notice=document.createElement("output"),list=document.createElement("div");
 box.maxLength=2000;box.setAttribute("aria-label",ru?"Комментарий":"Comment");
 button.type="button";button.textContent=ru?"На модерацию":"Submit for review";
 section.append(list,box,button,notice);
 fetch(url).then(r=>r.json()).then(rows=>{for(const entry of rows){
   const p=document.createElement("p");p.textContent=entry.display+": "+entry.body;list.append(p);
 }}).catch(()=>{notice.textContent=ru?"Комментарии недоступны":"Comments unavailable"});
 button.onclick=async()=>{
  button.disabled=true;
  try{
   const r=await fetch(url,{method:"POST",headers:{"Content-Type":"application/json"},body:JSON.stringify({body:box.value})});
   if(!r.ok)throw Error(String(r.status));
   notice.textContent=ru?"Отправлено на проверку":"Sent for review";box.value="";
  }catch(e){notice.textContent=ru?"Проверьте вход и текст: "+e.message:"Check login and message: "+e.message}
  finally{button.disabled=false}
 };
}
