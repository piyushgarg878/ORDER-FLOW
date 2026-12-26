// Manual end-to-end smoke test of the real chain with test data only:
//   web chat -> backend inbox -> dispatcher -> [stand-in for n8n running the BUILT Code nodes]
//   -> signed backend API -> reply and owner notification back through the web channel.
// Usage: BACKEND=http://127.0.0.1:8080 HMAC=<N8N_HMAC_SECRET of that backend> node smoke.mjs
// Start the backend with AUTH_MODE=open, N8N_WEBHOOK_URL=http://127.0.0.1:5679/hook and a throwaway database.
import http from 'node:http';
import crypto from 'node:crypto';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const BACKEND = process.env.BACKEND || 'http://127.0.0.1:8080';
const HMAC = process.env.HMAC;
if (!HMAC) throw new Error('set HMAC');
const wf = JSON.parse(readFileSync(join(dirname(fileURLToPath(import.meta.url)), 'order-intake-workflow.json'), 'utf8'));
const code = (name) => wf.nodes.find((n) => n.name === name).parameters.jsCode;
const AsyncFunction = Object.getPrototypeOf(async function () {}).constructor;

// Runs the committed workflow's Code nodes the way n8n does (same globals).
async function runWorkflow(headers, rawBody) {
  const env = { ORDERFLOW_HMAC_SECRET: HMAC, ORDERFLOW_BACKEND_URL: BACKEND };
  const item = { json: { headers, body: JSON.parse(rawBody) }, binary: { data: { data: Buffer.from(rawBody).toString('base64') } } };
  const verify = new AsyncFunction('$input', '$env', 'require', code('Verify signature'));
  const v = await verify({ first: () => item }, env, require_);
  const helpers = {
    async httpRequest(o) {
      const r = await fetch(o.url, { method: o.method, headers: o.headers, body: o.body });
      return { statusCode: r.status, body: await r.text() };
    },
  };
  const handle = new AsyncFunction('$input', '$env', 'require', code('Handle message'));
  const out = await handle.call({ helpers }, { first: () => v[0] }, env, require_);
  return out[0].json;
}
import { createRequire } from 'node:module';
const require_ = createRequire(import.meta.url);

const n8n = http.createServer((req, res) => {
  let b = '';
  req.on('data', (c) => (b += c));
  req.on('end', async () => {
    try {
      const out = await runWorkflow(req.headers, b);
      res.writeHead(200, { 'content-type': 'application/json' }).end(JSON.stringify(out));
    } catch (e) {
      console.error('workflow error:', e.message);
      res.writeHead(500).end();
    }
  });
}).listen(5679);

const j = async (method, path, body, cookie, extra = {}) => {
  const r = await fetch(BACKEND + path, { method, headers: { 'content-type': 'application/json', ...(cookie ? { cookie } : {}), ...extra }, body: body ? JSON.stringify(body) : undefined });
  const text = await r.text();
  if (!r.ok) throw new Error(`${method} ${path} -> ${r.status} ${text}`);
  return text ? JSON.parse(text) : {};
};
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const check = (cond, msg) => { if (!cond) throw new Error('FAIL: ' + msg); console.log('ok  -', msg); };

try {
  const login = await fetch(BACKEND + '/auth/login', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ email: 'smoke@example.test', password: 'smoke-test-pass' }) });
  const cookie = login.headers.get('set-cookie').split(';')[0];
  const bot = await j('POST', '/bots', { name: 'Smoke Store', botType: 'order_flow' }, cookie);
  const web = await j('POST', `/bots/${bot.id}/web`, { title: 'Smoke', greeting: 'hi', color: '#2563eb', allowedOrigins: [] }, cookie);
  const key = web.publicKey;
  const atta = await j('POST', `/bots/${bot.id}/products`, { name: 'Atta', unit: 'kg', priceMinor: 4500 }, cookie);
  await j('POST', `/bots/${bot.id}/products`, { name: 'Doodh', aliases: ['milk'], unit: 'packet', priceMinor: 3000 }, cookie);

  const session = async () => { const s = await j('POST', `/web/v1/${key}/session`); return { auth: { authorization: 'Bearer ' + s.token }, last: 0, all: [] }; };
  const say = async (s, text) => { await j('POST', `/web/v1/${key}/messages`, { text }, null, s.auth); };
  const wait = async (s, pattern, n = 1) => {
    for (let i = 0; i < 60; i++) {
      const r = await j('GET', `/web/v1/${key}/messages?after=${s.last}`, null, null, s.auth);
      for (const m of r.messages) { s.last = m.id; if (m.direction === 'out') s.all.push(m.text); }
      const hits = s.all.filter((t) => pattern.test(t));
      if (hits.length >= n) return hits[n - 1];
      await sleep(300);
    }
    throw new Error('timeout waiting for ' + pattern);
  };

  const owner = await session(), cust = await session();
  const { code: pair } = await j('POST', `/bots/${bot.id}/owner-code`, {}, cookie);
  await say(owner, '/owner WRONGCODE');
  check(/invalid or expired/.test(await wait(owner, /invalid/)), 'wrong pairing code rejected');
  await say(owner, '/owner ' + pair);
  check(/Done/.test(await wait(owner, /Done/)), 'owner paired with a one-time code');
  await say(owner, '/owner ' + pair);
  check(/invalid or expired/.test(await wait(owner, /invalid or expired/, 2)), 'code is single use');

  await say(cust, 'hi');
  check(/Atta ₹45\/kg/.test(await wait(cust, /Welcome/)), 'customer sees the menu');
  await say(cust, '2 kg atta, 1 milk');
  const reply = await wait(cust, /Order #1 received/);
  check(/₹120/.test(reply), 'customer gets the order with total ₹120 from catalog prices');
  const note = await wait(owner, /New order #1/);
  check(/yes 1/.test(note) && /Web chat/.test(note), 'owner is notified with confirm instructions');

  await say(cust, '2 atta, 1 diamond');
  check(/"diamond" is not on the list/.test(await wait(cust, /not on the list/)), 'unknown item is refused, no partial order');

  await say(cust, 'yes 1');
  await sleep(1500);
  const o1 = await j('GET', `/bots/${bot.id}/products`, null, cookie);
  check(Array.isArray(o1) && o1.length === 2, 'catalog API lists products');
  check(!cust.all.some((t) => /confirmed/.test(t)), 'a customer cannot confirm an order');

  await say(owner, 'yes 1');
  check(/confirmed/.test(await wait(cust, /is confirmed/)), 'customer is told the order is confirmed');
  await say(owner, 'no 1');
  check(/already confirmed/.test(await wait(owner, /already confirmed/)), 'second decision changes nothing');

  void atta;
  console.log('\nALL OK');
} catch (e) {
  console.error(String(e.message || e));
  process.exitCode = 1;
} finally {
  n8n.close();
}
