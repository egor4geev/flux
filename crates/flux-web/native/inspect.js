// Runs inside the opaque preview frame. Everything emitted here is untrusted data.
(() => {
  'use strict';
  delete window.fluxFetch;
  const post=parent.postMessage.bind(parent);
  const clip=(s,n)=>String(s).slice(0,n);
  const send=(kind,message)=>post({flux:'diagnostic',kind,message:clip(message,384)},'*');
  for(const name of ['error','warn']){
    const log=console[name].bind(console);
    console[name]=(...args)=>{
      try {send(name,args.slice(0,6).map(x=>typeof x==='object'?'[object]':clip(x,192)).join(' '))}catch{}
      log(...args);
    };
  }
  addEventListener('error',e=>send('exception',e.message||'Resource failed'),true);
  addEventListener('unhandledrejection',e=>send('exception',e.reason||'Unhandled rejection'));
  const box=el=>{
    const r=el.getBoundingClientRect();
    return {x:r.x,y:r.y,width:r.width,height:r.height};
  };
  function selectors(el){
    const css=[], xpath=[];
    for(let n=el;n&&css.length<20;n=n.parentElement){
      const tag=n.localName;
      let index=1;
      for(let prev=n.previousElementSibling;prev;prev=prev.previousElementSibling)
        if(prev.localName===tag) index++;
      css.unshift(CSS.escape(tag)+':nth-of-type('+index+')');
      xpath.unshift(tag+'['+index+']');
    }
    const id=el.id&&'#'+CSS.escape(el.id);
    return {css:clip(id&&document.querySelector(id)===el?id:css.join(' > '),512),
      xpath:clip('/'+xpath.join('/'),512)};
  }
  function inspect(el){
    if(!el)return {error:'No matching element'};
    const computed=getComputedStyle(el),styles={};
    for(const k of ['display','position','color','backgroundColor','fontFamily','fontSize',
        'fontWeight','lineHeight','padding','margin','border','borderRadius','gap','alignItems','justifyContent'])
      styles[k]=clip(computed[k],72);
    const data={...selectors(el),boundingBox:box(el),viewport:{width:innerWidth,height:innerHeight,
      scrollX,scrollY,devicePixelRatio},styles};
    // Bound the walk, skip text entry, attributes with values, and executable content.
    let budget=24;
    function copy(node,depth){
      if(budget<=0 || depth>5)return;
      budget--;
      if(node.nodeType===3)return document.createTextNode(clip(node.nodeValue,160));
      if(node.nodeType!==1||node.matches('script,style,textarea,template,noscript,[contenteditable]'))return;
      const clean=document.createElementNS(node.namespaceURI,node.localName);
      for(const key of ['id','class','role','type','aria-label','title','name','alt','data-testid'])
        if(node.hasAttribute(key))clean.setAttribute(key,clip(node.getAttribute(key),100));
      for(let c=node.firstChild;c&&budget>0;c=c.nextSibling){
        const child=copy(c,depth+1);
        if(child)clean.appendChild(child);
      }
      return clean;
    }
    data.outerHTML=clip(copy(el,0)?.outerHTML||'[redacted]',1024);
    return data;
  }
  addEventListener('message',e=>{
    if(e.source!==parent||e.data?.flux!=='inspect')return;
    const {id,selector,x,y}=e.data;
    let result;
    try{
      const node=typeof selector==='string'?document.querySelector(selector):
        document.elementFromPoint(Math.min(innerWidth-1,x*innerWidth),Math.min(innerHeight-1,y*innerHeight));
      result=inspect(node);
    }catch{result={error:'Invalid selector or unavailable element'}}
    let payload=JSON.stringify(result);
    const size=()=>new TextEncoder().encode(JSON.stringify({flux:'inspection',id,payload})).length;
    if(size()>3850){result.outerHTML=clip(result.outerHTML||'',200);payload=JSON.stringify(result)}
    if(size()>3850){delete result.styles;payload=JSON.stringify(result)}
    if(size()>3850)payload='{"error":"Element too large"}';
    post({flux:'inspection',id,payload},'*');
  });
})();
