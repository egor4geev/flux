// Only injected into offline boards, never into a local development server.
// All transport and permission decisions stay in Flux. There is no browser
// fallback and no implicit credentials, request headers, or redirect handling.
(() => {
  'use strict';
  const ask = window.fluxFetch;
  window.fetch = async (input, init = {}) => {
    const req = new Request(input, init);
    const url = new URL(req.url);
    if (url.protocol !== 'https:' || url.username || url.password || url.hash ||
        req.method !== 'GET' || req.body || req.credentials === 'include' ||
        req.mode === 'no-cors' || req.headers.keys().next().done === false) {
      parent.postMessage({flux: 'fetch_blocked', reason: 'policy'}, '*');
      throw new TypeError('Boards allow public HTTPS GET only, without headers or credentials');
    }
    req.signal.throwIfAborted();
    const text = await ask(url.href);
    req.signal.throwIfAborted();
    // The bridge returns limited UTF-8 data, never the server's own headers.
    return new Response(text, {headers: {'Content-Type':'text/plain; charset=utf-8'}});
  };
})();
