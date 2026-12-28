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
})();
