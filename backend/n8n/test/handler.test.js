const test = require('node:test');
const assert = require('node:assert');
const crypto = require('node:crypto');
const { handle, money } = require('../src/handler.js');
const { makeApi } = require('../src/api.js');

const products = [
  { id: 'a1', name: 'Atta', unit: 'kg', aliases: [], price_minor: 4500 },
  { id: 'd1', name: 'Doodh', unit: 'packet', aliases: ['milk'], price_minor: 3000 },
];
function fake({ role = 'customer', owners = [{ channel: 'telegram', conversation_id: '900' }], decideChanged = true, intakeResult = null } = {}) {
  const calls = [];
  const order = { id: 'o', number: 12, status: 'pending_owner', channel: 'web', conversation_id: 'w1', total_minor: 12000, currency: 'INR',
    items: [{ name: 'Atta', unit: 'kg', qty_milli: 2000, line_minor: 9000 }, { name: 'Doodh', unit: 'packet', qty_milli: 1000, line_minor: 3000 }] };
  return {
    calls,
    api: {
      context: async (p) => { calls.push(['context', p]); return { shop: 'Asha Store', role, currency: 'INR', products }; },
      createOrder: async (p) => { calls.push(['createOrder', p]); return { created: true, order, owners }; },
      decide: async (p) => { calls.push(['decide', p]); return { changed: decideChanged, order: { ...order, status: p.decision === 'confirm' ? 'confirmed' : 'rejected' } }; },
      claim: async (p) => { calls.push(['claim', p]); return { ok: p.code === 'GOODCODE' }; },
      send: async (p) => { calls.push(['send', p]); },
      intake: async (p) => { calls.push(['intake', p]); return intakeResult || { status: 'fallback', reason: 'disabled', lines: [], problems: [] }; },
    },
  };
}
const env = (text, over = {}) => ({ event_id: 'ev1', bot_id: 'b1', channel: 'web',
  message: { kind: 'text', text, conversation_id: 'w1', sender: { name: 'Ravi' }, ...over } });

test('customer order creates draft, notifies owner, replies with total', async () => {
  const f = fake();
  const r = await handle(env('2 atta, 1 doodh'), f.api);
  const create = f.calls.find((c) => c[0] === 'createOrder')[1];
  assert.deepEqual(create.items, [{ product_id: 'a1', qty_milli: 2000 }, { product_id: 'd1', qty_milli: 1000 }]);
  assert.equal(create.event_id, 'ev1');
  assert.ok(!('price_minor' in create) && !('total_minor' in create), 'parser never sends prices');
  const sent = f.calls.filter((c) => c[0] === 'send');
  assert.equal(sent.length, 1);
  assert.equal(sent[0][1].channel, 'telegram');
  assert.match(sent[0][1].text, /yes 12/);
  assert.match(r.reply.text, /Order #12 received/);
  assert.match(r.reply.text, /₹120/);
});

test('unmatched item: no order, no notification', async () => {
  const f = fake();
  const r = await handle(env('2 atta, 1 diamond'), f.api);
  assert.ok(!f.calls.some((c) => c[0] === 'createOrder' || c[0] === 'send'));
  assert.match(r.reply.text, /"diamond" is not on the list/);
});

test('menu command', async () => {
  const r = await handle(env('hi'), fake().api);
  assert.match(r.reply.text, /Atta ₹45\/kg/);
});

test('voice message gets a text-only reply and no backend call', async () => {
  const f = fake();
  const r = await handle(env(null, { kind: 'voice', text: null }), f.api);
  assert.equal(f.calls.length, 0);
  assert.match(r.reply.text, /type your order/);
});

test('owner confirms: customer is notified on their own channel', async () => {
  const f = fake({ role: 'owner' });
  const r = await handle({ ...env('yes 12'), channel: 'telegram', message: { kind: 'text', text: 'yes 12', conversation_id: '900', sender: { name: 'Asha' } } }, f.api);
  const d = f.calls.find((c) => c[0] === 'decide')[1];
  assert.equal(d.decision, 'confirm');
  assert.equal(d.conversation_id, '900');
  const s = f.calls.find((c) => c[0] === 'send')[1];
  assert.equal(s.channel, 'web');
  assert.equal(s.conversation_id, 'w1');
  assert.match(s.text, /confirmed/);
  assert.match(r.reply.text, /confirmed/);
});

test('owner reject, repeated decision changes nothing', async () => {
  const f = fake({ role: 'owner', decideChanged: false });
  const r = await handle(env('no 12', { conversation_id: '900' }), f.api);
  assert.ok(!f.calls.some((c) => c[0] === 'send'));
  assert.match(r.reply.text, /already/);
});

test('customer cannot decide: "yes 12" from a customer is an order attempt', async () => {
  const f = fake({ role: 'customer' });
  await handle(env('yes 12'), f.api);
  assert.ok(!f.calls.some((c) => c[0] === 'decide'));
});

test('owner customer-notify failure does not fail the event', async () => {
  const f = fake({ role: 'owner' });
  f.api.send = async () => { throw new Error('boom'); };
  const r = await handle(env('yes 12', { conversation_id: '900' }), f.api);
  assert.match(r.reply.text, /could not reach the customer/);
});

test('owner can test-order from their own chat', async () => {
  const f = fake({ role: 'owner', owners: [{ channel: 'web', conversation_id: 'w1' }] });
  const r = await handle(env('order 2 atta'), f.api);
  assert.ok(f.calls.some((c) => c[0] === 'createOrder'));
  assert.ok(!f.calls.some((c) => c[0] === 'send'), 'no self notification');
  assert.match(r.reply.text, /reply "yes 12"/);
});

test('pairing code', async () => {
  const f = fake();
  assert.match((await handle(env('/owner GOODCODE'), f.api)).reply.text, /Done/);
  assert.match((await handle(env('/owner BADCODE1'), f.api)).reply.text, /invalid or expired/);
});

test('a backend failure propagates so the backend retries the event', async () => {
  const f = fake();
  f.api.createOrder = async () => { throw new Error('backend /internal/orders returned 503'); };
  await assert.rejects(handle(env('2 atta'), f.api));
});

test('money formatting', () => { assert.equal(money(4550, 'INR'), '₹45.50'); assert.equal(money(4500, 'INR'), '₹45'); });

test('api signs the exact body and throws without leaking it on error', async () => {
  let seen;
  const mk = (status) => makeApi({ crypto, baseUrl: 'https://x.test/', secret: 's3cret', now: () => 1_700_000_000_000,
    http: async (o) => { seen = o; return { statusCode: status, body: '{"ok":true}' }; } });
  assert.deepEqual(await mk(200).claim({ a: 1 }), { ok: true });
  const expected = 'sha256=' + crypto.createHmac('sha256', 's3cret').update('1700000000.' + seen.body).digest('hex');
  assert.equal(seen.headers['x-orderflow-signature'], expected);
  assert.equal(seen.url, 'https://x.test/internal/owner/claim');
  await assert.rejects(mk(500).claim({ secret: 'customer text' }), (e) => !/customer text/.test(e.message));
});

test('ORDER-INTAKE-ENGINE result is used and its parse id is attached to the order', async () => {
  const f = fake({ intakeResult: { status: 'ok', parse_id: 'sp1', lines: [{ product_id: 'a1', qty_milli: 3000 }], problems: [] } });
  await handle(env('teen kilo atta chahiye'), f.api);
  const create = f.calls.find((c) => c[0] === 'createOrder')[1];
  assert.deepEqual(create.items, [{ product_id: 'a1', qty_milli: 3000 }]);
  assert.equal(create.intake_parse_id, 'sp1');
  const s = f.calls.find((c) => c[0] === 'intake')[1];
  assert.deepEqual(s.input, { type: 'text', text: 'teen kilo atta chahiye' });
});

test('ORDER-INTAKE-ENGINE "unclear" asks the customer and creates nothing', async () => {
  const f = fake({ intakeResult: { status: 'unclear', parse_id: 'sp2', lines: [], problems: [{ text: 'gold', reason: 'unknown' }] } });
  const r = await handle(env('gold'), f.api);
  assert.ok(!f.calls.some((c) => c[0] === 'createOrder'));
  assert.match(r.reply.text, /"gold" is not on the list/);
});

test('ORDER-INTAKE-ENGINE failing (route down) degrades to the rule-based parser', async () => {
  const f = fake();
  f.api.intake = async () => { throw new Error('backend /internal/intake/parse returned 502'); };
  const r = await handle(env('2 atta'), f.api);
  assert.match(r.reply.text, /Order #12 received/);
  assert.equal(f.calls.find((c) => c[0] === 'createOrder')[1].intake_parse_id, null);
});

test('wrong unit: reply offers the catalog unit (ADR 075)', async () => {
  const f = fake({ intakeResult: { status: 'unclear', reason: 'problems', parse_id: 'p1', lines: [], problems: [{ text: '2 kg milk', reason: 'unit', options: ['Doodh (packet)'] }] } });
  const r = await handle(env('2 kg milk'), f.api);
  assert.ok(!f.calls.some((c) => c[0] === 'createOrder'));
  assert.match(r.reply.text, /Doodh is sold per packet/);
  assert.match(r.reply.text, /"2 packet Doodh"/);
});

test('ambiguous item from the engine asks which one', async () => {
  const f = fake({ intakeResult: { status: 'unclear', reason: 'problems', parse_id: 'p1', lines: [], problems: [{ text: '2 soap', reason: 'ambiguous', options: ['Dove Soap', 'Lux Soap'] }] } });
  const r = await handle(env('2 soap'), f.api);
  assert.match(r.reply.text, /more than one item \(Dove Soap, Lux Soap\)/);
});
