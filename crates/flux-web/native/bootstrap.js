'use strict';
(() => {
  // The host never grants privileges to this realm. Remove APIs that can initiate work
  // outside normal resource loading, before any supplied script can run.
  const deny=(obj,key)=>{
    try { Object.defineProperty(obj,key,{value:undefined,writable:false,configurable:false}); } catch {}
  };
  for (const key of ['RTCPeerConnection','webkitRTCPeerConnection','RTCDataChannel','WebTransport',
    'Worker','SharedWorker','WebSocket','EventSource','open','showOpenFilePicker','showSaveFilePicker',
    'showDirectoryPicker','Notification','PaymentRequest','BroadcastChannel','webkit','chrome']) deny(window,key);
  for (const key of ['clipboard','mediaDevices','geolocation','serviceWorker','usb','bluetooth',
    'serial','hid','sendBeacon','share','credentials','storage']) deny(Navigator.prototype,key);
  deny(Document.prototype,'execCommand');
  for(const name of ['copy','cut','paste','drop','dragover','contextmenu','submit'])
    addEventListener(name,e=>{e.preventDefault();e.stopImmediatePropagation()},true);
  addEventListener('click',e=>{
    if(e.composedPath().some(el=>el.localName==='a'||el.localName==='area')) e.preventDefault();
  },true);
  const error=message=>parent.postMessage({flux:'error',message:String(message).slice(0,512)},'*');
  addEventListener('error',e=>error(e.message||'Page error'));
  addEventListener('unhandledrejection',e=>error(e.reason));
  addEventListener('message',e=>{
    if(e.source!==parent) return;
    const cmd=e.data;
    if(cmd?.flux==='data') {
      window.fluxData=cmd.data;
      dispatchEvent(new CustomEvent('flux:data',{detail:cmd.data}));
    } else if(cmd?.flux==='theme'){
      document.documentElement.style.colorScheme=cmd.dark?'dark':'light';
      for(const [key,value] of Object.entries(cmd.colors||{}))
        if(/^--flux-[a-z-]+$/.test(key)) document.documentElement.style.setProperty(key,value);
    } else if(cmd?.flux==='point'){
      try {
        const node=document.querySelector(cmd.selector);
        if(!node) return error('No matching element');
        node.scrollIntoView({block:'center',inline:'nearest'});
        node.animate([{outline:'3px solid Highlight'},{outline:'3px solid transparent'}],{duration:1400});
      } catch {error('Invalid selector')}
    }
  });
})();
