// Builds workflows/order-intake.json from src/*.js and the node templates
// (ADR 060). `node build.mjs` writes the file; `node build.mjs --check` fails
// if the committed file is stale (run in CI).
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const src = (f) => readFileSync(join(here, 'src', f), 'utf8');
const out = join(here, 'order-intake-workflow.json');

const bundle = ['parse.js', 'handler.js', 'api.js']
  .map((f) => `__mods['./${f}'] = (function (require, module) {\n${src(f)}\nreturn module.exports;\n})(__req, { exports: {} });`)
  .join('\n');

const prelude = `// Built from backend/n8n/src by backend/n8n/build.mjs. Edit the sources, not this node.
const crypto = require('crypto');
const __mods = {};
const __req = (n) => (n.startsWith('./') ? __mods[n] : require(n));
${bundle}
`;

const verifyCode = `// Verify the backend's HMAC signature and freshness (ADR 028). Nothing runs before this passes.
const crypto = require('crypto');
const item = $input.first();
const headers = item.json.headers;
const ts = headers['x-orderflow-timestamp'];
const sig = headers['x-orderflow-signature'] || '';
const raw = item.binary && item.binary.data
  ? Buffer.from(item.binary.data.data, 'base64').toString('utf8')
  : JSON.stringify(item.json.body);
const expected = 'sha256=' + crypto.createHmac('sha256', $env.ORDERFLOW_HMAC_SECRET).update(ts + '.' + raw).digest('hex');
const ok = sig.length === expected.length && crypto.timingSafeEqual(Buffer.from(sig), Buffer.from(expected));
const fresh = Math.abs(Date.now() / 1000 - Number(ts)) < 300;
if (!ok || !fresh) throw new Error('invalid signature');
return [{ json: { envelope: item.json.body } }];`;

const handleCode = `${prelude}
const api = __mods['./api.js'].makeApi({
  http: this.helpers.httpRequest.bind(this.helpers),
  crypto,
  baseUrl: $env.ORDERFLOW_BACKEND_URL || 'https://api.eightbytes.space',
  secret: $env.ORDERFLOW_HMAC_SECRET,
});
const result = await __mods['./handler.js'].handle($input.first().json.envelope, api);
return [{ json: result }];`;

const wf = {
  id: 'orderflowInbound01',
  name: 'ORDER-FLOW order intake',
  nodes: [
    { parameters: { httpMethod: 'POST', path: 'orderflow-inbound', responseMode: 'responseNode', options: { rawBody: true } },
      id: 'n1', name: 'Webhook', type: 'n8n-nodes-base.webhook', typeVersion: 2, position: [0, 0], webhookId: 'orderflow-inbound' },
    { parameters: { jsCode: verifyCode }, id: 'n2', name: 'Verify signature', type: 'n8n-nodes-base.code', typeVersion: 2, position: [260, 0] },
    { parameters: { jsCode: handleCode }, id: 'n3', name: 'Handle message', type: 'n8n-nodes-base.code', typeVersion: 2, position: [520, 0] },
    { parameters: { respondWith: 'json', responseBody: '={{ $json }}', options: {} },
      id: 'n4', name: 'Respond', type: 'n8n-nodes-base.respondToWebhook', typeVersion: 1.1, position: [780, 0] },
  ],
  connections: {
    Webhook: { main: [[{ node: 'Verify signature', type: 'main', index: 0 }]] },
    'Verify signature': { main: [[{ node: 'Handle message', type: 'main', index: 0 }]] },
    'Handle message': { main: [[{ node: 'Respond', type: 'main', index: 0 }]] },
  },
  settings: { executionOrder: 'v1' },
  active: false,
};

const text = JSON.stringify(wf, null, 2) + '\n';
if (process.argv.includes('--check')) {
  let cur = '';
  try { cur = readFileSync(out, 'utf8'); } catch {}
  if (cur !== text) { console.error('order-intake-workflow.json is stale: run `node build.mjs` in backend/n8n'); process.exit(1); }
  console.log('workflow up to date');
} else {
  writeFileSync(out, text);
  console.log('wrote', out);
}
