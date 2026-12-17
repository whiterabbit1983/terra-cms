(async()=>{
 const nodes=[...document.querySelectorAll("[data-terra-gallery]:not([data-loaded])")];
 if(!nodes.length)return;
 for(const node of nodes)node.dataset.loaded="true";
 try{
  const result=await fetch("/api/gallery",{credentials:"omit",cache:"no-store"});
  if(!result.ok)throw Error();
  const ids=await result.json();
  for(const node of nodes)for(const id of ids){
   if(!/^[a-f0-9]{32}$/.test(id))continue;
   const img=document.createElement("img");
   img.alt="";img.loading="lazy";img.src="/api/gallery/"+id;
   node.append(img);
  }
 }catch{
  for(const node of nodes)node.textContent=navigator.language.startsWith("ru")?"Галерея временно недоступна":"Gallery temporarily unavailable";
 }
})();
