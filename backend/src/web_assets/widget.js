/* ORDER-FLOW web chat widget (ADR 056). No dependencies. Embed:
   <script src="https://API_HOST/web/v1/widget.js" data-key="wk_..." async></script> */
(function () {
  var script = document.currentScript;
  if (!script) return;
  var key = script.getAttribute('data-key');
  if (!key || window['__orderflowChat_' + key]) return;
  window['__orderflowChat_' + key] = true;
  var page = script.getAttribute('data-mode') === 'page';
  var api = new URL(script.src).origin + '/web/v1/' + encodeURIComponent(key);
  var store = 'orderflow_chat_' + key;
  var token = null, lastId = 0, open = page, timer = null, awaiting = false, cfg = null;

  try { token = localStorage.getItem(store); } catch (e) {}

  function call(method, path, body) {
    var h = { 'Content-Type': 'application/json' };
    if (token) h.Authorization = 'Bearer ' + token;
    return fetch(api + path, { method: method, headers: h, body: body ? JSON.stringify(body) : undefined })
      .then(function (r) {
        return r.text().then(function (t) {
          var data = null;
          try { data = JSON.parse(t); } catch (e) {}
          if (!r.ok) { var err = new Error(t || 'error'); err.status = r.status; err.text = data ? '' : t; throw err; }
          return data;
        });
      });
  }

  // ---- UI (Shadow DOM so the host site's CSS cannot touch it) ----
  var host = document.createElement('div');
  var root = host.attachShadow({ mode: 'open' });
  var color = '#2563eb';
  var css = document.createElement('style');
  root.appendChild(css);
  function paint() {
    css.textContent =
      ':host{all:initial}*{box-sizing:border-box;font-family:system-ui,-apple-system,Segoe UI,sans-serif}' +
      '.btn{position:fixed;right:20px;bottom:20px;width:56px;height:56px;border-radius:50%;border:0;background:' + color + ';color:#fff;font-size:26px;cursor:pointer;box-shadow:0 4px 14px rgba(0,0,0,.25);z-index:2147483000}' +
      '.panel{position:fixed;right:20px;bottom:88px;width:360px;max-width:calc(100vw - 24px);height:520px;max-height:calc(100vh - 110px);background:#fff;border-radius:14px;box-shadow:0 8px 30px rgba(0,0,0,.25);display:flex;flex-direction:column;overflow:hidden;z-index:2147483000}' +
      '.page .panel{position:static;width:100%;max-width:640px;height:100vh;max-height:none;margin:0 auto;border-radius:0}' +
      '.hd{background:' + color + ';color:#fff;padding:14px 16px;font-weight:600;display:flex;justify-content:space-between;align-items:center}' +
      '.hd button{background:none;border:0;color:#fff;font-size:20px;cursor:pointer}' +
      '.log{flex:1;overflow-y:auto;padding:12px;display:flex;flex-direction:column;gap:8px;background:#f4f4f5}' +
      '.m{max-width:80%;padding:8px 12px;border-radius:14px;font-size:14px;line-height:1.4;white-space:pre-wrap;word-wrap:break-word}' +
      '.in{align-self:flex-end;background:' + color + ';color:#fff;border-bottom-right-radius:4px}' +
      '.out{align-self:flex-start;background:#fff;color:#111;border-bottom-left-radius:4px}' +
      '.note{align-self:center;font-size:12px;color:#666;text-align:center}' +
      'form{display:flex;gap:8px;padding:10px;border-top:1px solid #e4e4e7;background:#fff}' +
      'input{flex:1;border:1px solid #d4d4d8;border-radius:20px;padding:9px 14px;font-size:14px;outline:none}' +
      'form button{border:0;border-radius:20px;background:' + color + ';color:#fff;padding:0 16px;font-size:14px;cursor:pointer}' +
      'form button:disabled{opacity:.5;cursor:default}';
  }
  paint();
  var wrap = document.createElement('div');
  if (page) wrap.className = 'page';
  root.appendChild(wrap);
  var btn = document.createElement('button');
  btn.className = 'btn'; btn.textContent = '\uD83D\uDCAC'; btn.setAttribute('aria-label', 'Open chat');
  var panel = document.createElement('div'); panel.className = 'panel';
  var hd = document.createElement('div'); hd.className = 'hd';
  var title = document.createElement('span'); title.textContent = 'Chat';
  var close = document.createElement('button'); close.textContent = '\u00D7'; close.setAttribute('aria-label', 'Close chat');
  hd.appendChild(title); if (!page) hd.appendChild(close);
  var log = document.createElement('div'); log.className = 'log'; log.setAttribute('role', 'log'); log.setAttribute('aria-live', 'polite');
  var form = document.createElement('form');
  var input = document.createElement('input'); input.maxLength = 1000; input.placeholder = 'Type a message'; input.setAttribute('aria-label', 'Message');
  var send = document.createElement('button'); send.type = 'submit'; send.textContent = 'Send';
  form.appendChild(input); form.appendChild(send);
  panel.appendChild(hd); panel.appendChild(log); panel.appendChild(form);
  if (!page) wrap.appendChild(btn);
  wrap.appendChild(panel);
  panel.style.display = open ? 'flex' : 'none';

  var statusEl = null;
  function bubble(cls, text) {
    var d = document.createElement('div'); d.className = 'm ' + cls; d.textContent = text;
    log.appendChild(d); log.scrollTop = log.scrollHeight; return d;
  }
  function note(text) {
    if (!statusEl) { statusEl = document.createElement('div'); statusEl.className = 'note'; }
    statusEl.textContent = text; log.appendChild(statusEl); log.scrollTop = log.scrollHeight;
  }
  function clearNote() { if (statusEl && statusEl.parentNode) statusEl.parentNode.removeChild(statusEl); }

  // ---- behaviour ----
  function schedule() {
    clearTimeout(timer);
    if (!token || !open || document.hidden) return;
    timer = setTimeout(poll, awaiting ? 2000 : 8000);
  }
  function reset() {
    token = null; lastId = 0; awaiting = false;
    try { localStorage.removeItem(store); } catch (e) {}
    log.textContent = ''; statusEl = null;
    if (cfg) bubble('out', cfg.greeting);
  }
  function poll() {
    call('GET', '/messages?after=' + lastId).then(function (r) {
      clearNote();
      r.messages.forEach(function (m) {
        if (m.id <= lastId) return;
        lastId = m.id; bubble(m.direction, m.text);
        if (m.direction === 'out') awaiting = false;
      });
      if (awaiting && r.state === 'delayed') note('Taking longer than usual\u2026');
      if (r.state === 'failed') { awaiting = false; note('We could not process your message. Please try again.'); }
      schedule();
    }).catch(function (e) {
      if (e.status === 401) { reset(); return; }
      if (e.status === 429) { note('Please slow down a little.'); }
      timer = setTimeout(poll, 10000);
    });
  }
  function ensureSession() {
    if (token) return Promise.resolve();
    return call('POST', '/session').then(function (r) {
      token = r.token;
      try { localStorage.setItem(store, token); } catch (e) {}
    });
  }
  form.addEventListener('submit', function (ev) {
    ev.preventDefault();
    var text = input.value.trim();
    if (!text) return;
    send.disabled = true; clearNote();
    ensureSession().then(function () { return call('POST', '/messages', { text: text }); })
      .then(function () { input.value = ''; awaiting = true; poll(); })
      .catch(function (e) {
        if (e.status === 401) { reset(); note('Your chat expired. Please send your message again.'); }
        else if (e.status === 429) note(e.text && e.text.length < 120 ? e.text : 'Please wait a moment before sending more.');
        else if (e.status === 403) note('Chat is not available on this site.');
        else note('Could not send. Check your connection and try again.');
      })
      .then(function () { send.disabled = false; input.focus(); });
  });
  function setOpen(v) {
    open = v; panel.style.display = v ? 'flex' : 'none';
    if (v) { input.focus(); if (token) poll(); }
  }
  btn.addEventListener('click', function () { setOpen(!open); });
  close.addEventListener('click', function () { setOpen(false); });
  document.addEventListener('visibilitychange', function () { if (!document.hidden && open && token) poll(); });

  // Load config first; if the shop or origin is not allowed, stay invisible.
  fetch(api + '/config').then(function (r) { if (!r.ok) throw 0; return r.json(); }).then(function (c) {
    cfg = c; color = /^#[0-9a-fA-F]{6}$/.test(c.color) ? c.color : color; paint();
    title.textContent = c.title;
    bubble('out', c.greeting);
    document.body.appendChild(host);
    if (token && open) poll();
  }).catch(function () {});
})();
