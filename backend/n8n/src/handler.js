// Message handling logic (ADR 060, 061). Channel-agnostic: the only things it
// knows about a channel are the strings `channel` and `conversation_id`, which
// it passes back to the backend. All I/O goes through the injected `api`.
// api = { context, createOrder, decide, claim, send }  (see api.js)

const { parseOrder } = require('./parse.js');

const MAX_TEXT = 500;
const CHANNEL_LABEL = { telegram: 'Telegram', web: 'Web chat' };

function money(minor, currency) {
  const sym = currency === 'INR' ? '₹' : currency + ' ';
  const v = minor / 100;
  return sym + (minor % 100 === 0 ? String(v) : v.toFixed(2));
}
function qtyText(milli, unit) {
  const q = String(Math.round(milli) / 1000);
  return q + ' ' + unit;
}
function lineText(l, currency) {
  return qtyText(l.qty_milli, l.unit) + ' ' + l.name + ' - ' + money(l.line_minor, currency);
}

function menuText(ctx) {
  const rows = ctx.products.slice(0, 30).map((p) => '- ' + p.name + ' ' + money(p.price_minor, ctx.currency) + '/' + p.unit);
  const more = ctx.products.length > 30 ? '\n...and ' + (ctx.products.length - 30) + ' more' : '';
  if (!rows.length) return 'Welcome to ' + ctx.shop + '! The shop has not added products yet. Please check back soon.';
  return 'Welcome to ' + ctx.shop + '! Send your order like "2 atta, 1 doodh".\n\nAvailable:\n' + rows.join('\n') + more;
}

const UNIT_WORD = { l: 'litre', ml: 'ml', kg: 'kg', g: 'gram', pc: 'piece', packet: 'packet', dozen: 'dozen' };

function problemText(p) {
  if (p.reason === 'ambiguous') return '"' + p.text + '" matches more than one item (' + p.options.join(', ') + ')';
  if (p.reason === 'unit') {
    const m = /^(.*) \((.*)\)$/.exec(p.options[0]) || [null, p.options[0], ''];
    const word = UNIT_WORD[m[2]] || m[2];
    return '"' + p.text + '": ' + m[1] + ' is sold per ' + word + ', not in the unit you asked. Please ask in ' + word + ', for example "2 ' + m[2] + ' ' + m[1] + '"';
  }
  if (p.reason === 'quantity') return '"' + p.text + '": quantity looks wrong';
  if (p.reason === 'no_name') return '"' + p.text + '": which item?';
  return '"' + p.text + '" is not on the list';
}

const YES = /^\/?(yes|y|confirm|ok|accept|haan|han)\s+#?(\d+)$/;
const NO = /^\/?(no|n|reject|cancel|decline|nahi|nahin)\s+#?(\d+)$/;

async function handle(envelope, api) {
  const m = envelope.message;
  const channel = envelope.channel;
  const conv = m.conversation_id;
  const who = (m.sender && (m.sender.name || m.sender.username)) || null;
  const reply = (text) => ({ reply: { text } });

  if (m.kind !== 'text' || !m.text) {
    return reply('Please type your order as a text message, for example "2 atta, 1 doodh". Voice orders are coming soon.');
  }
  const text = m.text.trim();
  if (text.length > MAX_TEXT) return reply('That message is too long. Please send a shorter order (under ' + MAX_TEXT + ' characters).');
  const lower = text.toLowerCase();

  // Pairing works for anyone holding a valid code, before the role lookup.
  const claim = /^\/owner\s+([a-z0-9]{6,12})$/i.exec(text);
  if (claim) {
    const r = await api.claim({ bot_id: envelope.bot_id, channel, conversation_id: conv, name: who, code: claim[1] });
    return reply(r.ok
      ? 'Done. This chat will now receive new orders and can confirm them. Reply "yes 12" or "no 12" to decide order 12.'
      : 'That code is invalid or expired. Create a new one in the dashboard.');
  }

  const ctx = await api.context({ bot_id: envelope.bot_id, channel, conversation_id: conv });

  if (ctx.role === 'owner') {
    const y = YES.exec(lower), n = NO.exec(lower);
    if (y || n) {
      const number = Number((y || n)[2]);
      const r = await api.decide({ bot_id: envelope.bot_id, number, decision: y ? 'confirm' : 'reject', channel, conversation_id: conv });
      const o = r.order;
      if (!r.changed) return reply('Order #' + o.number + ' was already ' + (o.status === 'confirmed' ? 'confirmed' : 'rejected') + '. No change made.');
      const note = y
        ? 'Your order #' + o.number + ' is confirmed. Total ' + money(o.total_minor, o.currency) + '. Thank you!'
        : 'Sorry, ' + ctx.shop + ' could not accept order #' + o.number + '. Please contact the shop or send a new order.';
      let notified = true;
      try { await api.send({ bot_id: envelope.bot_id, channel: o.channel, conversation_id: o.conversation_id, text: note }); } catch (e) { notified = false; }
      return reply('Order #' + o.number + (y ? ' confirmed.' : ' rejected.') + (notified ? ' The customer was told.' : ' I could not reach the customer, please contact them.'));
    }
    const ordered = /^\/?order\s+(.+)$/is.exec(text);
    if (!ordered) {
      return reply('Owner commands: "yes 12" to confirm order 12, "no 12" to reject it. To test an order yourself, send "order 2 atta".');
    }
    return placeOrder(ordered[1], envelope, ctx, api, who, channel, conv);
  }

  if (/^\/?(start|menu|help|hi|hello|hey|namaste)$/.test(lower)) return reply(menuText(ctx));
  return placeOrder(text, envelope, ctx, api, who, channel, conv);
}

async function placeOrder(text, envelope, ctx, api, who, channel, conv) {
  const reply = (t) => ({ reply: { text: t } });
  if (!ctx.products.length) return reply(menuText(ctx));
  // ORDER-INTAKE-ENGINE (LLM reader, ADR 065 to 070) first. Any failure or a "fallback" status
  // degrades to the rule-based parser, so ordering keeps working without the model.
  let lines, problems, parseId = null;
  let sr = null;
  try {
    sr = await api.intake({
      bot_id: envelope.bot_id, event_id: String(envelope.event_id), channel, conversation_id: conv,
      customer_name: who, input: { type: 'text', text },
    });
  } catch (e) { sr = null; }
  if (sr && (sr.status === 'ok' || sr.status === 'unclear')) {
    lines = sr.lines; problems = sr.problems; parseId = sr.parse_id;
  } else {
    const rules = parseOrder(text, ctx.products);
    lines = rules.lines.map((l) => ({ product_id: l.product.id, qty_milli: l.qty_milli }));
    problems = rules.problems;
  }
  if (problems.length || !lines.length) {
    const head = problems.length
      ? 'I could not place that order yet:\n' + problems.map((p) => '- ' + problemText(p)).join('\n')
      : 'I could not find any items in that message.';
    return reply(head + '\n\nPlease send the whole order again, for example "2 atta, 1 doodh". Send "menu" to see what is available.');
  }
  const r = await api.createOrder({
    bot_id: envelope.bot_id,
    event_id: String(envelope.event_id),
    channel,
    conversation_id: conv,
    customer_name: who,
    intake_parse_id: parseId,
    items: lines.map((l) => ({ product_id: l.product_id, qty_milli: l.qty_milli })),
  });
  const o = r.order;
  const body = o.items.map((l) => '- ' + lineText(l, o.currency)).join('\n');
  // A retried event gets the same order back; re-notifying owners may duplicate
  // a message but can never lose one (at-least-once, ADR 028).
  const note = 'New order #' + o.number + ' from ' + (who || 'a customer') + ' (' + (CHANNEL_LABEL[channel] || channel) + ')\n' +
    body + '\nTotal ' + money(o.total_minor, o.currency) + '\n\nReply "yes ' + o.number + '" to confirm or "no ' + o.number + '" to reject.';
  for (const ow of r.owners) {
    if (ow.channel === channel && ow.conversation_id === conv) continue; // owner testing from their own chat
    await api.send({ bot_id: envelope.bot_id, channel: ow.channel, conversation_id: ow.conversation_id, text: note });
  }
  const waiting = r.owners.length ? 'Waiting for the shop to confirm.' : 'The shop will review it soon.';
  const self = r.owners.some((ow) => ow.channel === channel && ow.conversation_id === conv)
    ? '\n\n' + 'You are an owner of this shop: reply "yes ' + o.number + '" to confirm it.' : '';
  return reply('Order #' + o.number + ' received:\n' + body + '\nTotal ' + money(o.total_minor, o.currency) + '\n' + waiting + self);
}

module.exports = { handle, money };
