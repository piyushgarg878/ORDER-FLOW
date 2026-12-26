// Order text -> proposed lines. Pure functions, no I/O (ADR 060).
// It only PROPOSES {product_id, qty_milli}; the backend prices and validates.
// An LLM parser can replace parseOrder() later without touching anything else.

const UNIT_ALIASES = {
  kg: 'kg', kgs: 'kg', kilo: 'kg', kilos: 'kg', kilogram: 'kg', kilograms: 'kg',
  g: 'g', gm: 'g', gms: 'g', gram: 'g', grams: 'g', gr: 'g',
  l: 'l', lt: 'l', ltr: 'l', ltrs: 'l', litre: 'l', litres: 'l', liter: 'l', liters: 'l',
  ml: 'ml',
  pc: 'pc', pcs: 'pc', piece: 'pc', pieces: 'pc', nos: 'pc',
  packet: 'packet', packets: 'packet', pkt: 'packet', pkts: 'packet', pack: 'packet', packs: 'packet',
  dozen: 'dozen', dz: 'dozen',
};
const NUMBER_WORDS = {
  ek: 1, one: 1, do: 2, two: 2, teen: 3, three: 3, char: 4, four: 4, paanch: 5, panch: 5, five: 5,
  chhe: 6, six: 6, saat: 7, seven: 7, aath: 8, eight: 8, nau: 9, nine: 9, das: 10, ten: 10,
  half: 0.5, aadha: 0.5, adha: 0.5, dedh: 1.5, dhai: 2.5, paav: 0.25, quarter: 0.25,
};
const FILLER = new Set((
  'please pls plz chahiye chahiya chahie de dena dedo dijiye mujhe mereko mujhko i want need order ' +
  'send bhej bhejo bhejna of ka ki ke hai the a an some also and aur n with ko hello hi hey bhai bhaiya ' +
  'sir madam ji'
).split(' '));
const MAX_QTY = 100000;

function normalize(s) {
  return String(s).toLowerCase().replace(/[₹]/g, ' ').replace(/[^a-z0-9./\s]/g, ' ').replace(/\s+/g, ' ').trim();
}

function toNumber(tok) {
  if (/^\d+(\.\d+)?$/.test(tok)) return parseFloat(tok);
  const f = /^(\d+)\/(\d+)$/.exec(tok);
  if (f && Number(f[2]) > 0) return Number(f[1]) / Number(f[2]);
  return null;
}

function canonUnit(tok, productUnits) {
  if (UNIT_ALIASES[tok]) return UNIT_ALIASES[tok];
  if (productUnits.has(tok)) return tok;
  const singular = tok.replace(/(es|s)$/, '');
  return productUnits.has(singular) ? singular : null;
}

// Split one segment into {qty, unit, qtyAfterName, nameTokens} groups.
function groupTokens(tokens, productUnits) {
  const groups = [];
  let g = null;
  const fresh = () => ({ qty: null, unit: null, qtyAfterName: false, nameTokens: [] });
  const flush = () => { if (g && (g.nameTokens.length || g.qty !== null)) groups.push(g); g = null; };
  for (const tok of tokens) {
    g = g || fresh();
    const num = toNumber(tok);
    const word = Object.prototype.hasOwnProperty.call(NUMBER_WORDS, tok) ? NUMBER_WORDS[tok] : null;
    const unit = canonUnit(tok, productUnits);
    if (num !== null) {
      if (g.qty !== null && g.nameTokens.length) { flush(); g = fresh(); }
      if (g.qty === null) { g.qty = num; g.qtyAfterName = g.nameTokens.length > 0; }
    } else if (unit && g.qty !== null && g.unit === null && (g.nameTokens.length === 0 || g.qtyAfterName)) {
      g.unit = unit;
    } else if (word !== null && g.qty === null && g.nameTokens.length === 0) {
      g.qty = word; // "dedh kilo atta"
    } else if (FILLER.has(tok)) {
      continue;
    } else {
      if (g.qty !== null && g.qtyAfterName && g.nameTokens.length) { flush(); g = fresh(); }
      g.nameTokens.push(tok);
    }
  }
  flush();
  return groups;
}

function editDistance(a, b) {
  const dp = Array.from({ length: a.length + 1 }, (_, i) => [i]);
  for (let j = 1; j <= b.length; j++) dp[0][j] = j;
  for (let i = 1; i <= a.length; i++)
    for (let j = 1; j <= b.length; j++)
      dp[i][j] = Math.min(dp[i - 1][j] + 1, dp[i][j - 1] + 1, dp[i - 1][j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1));
  return dp[a.length][b.length];
}

function tokenClose(a, b) {
  if (a === b) return true;
  if (a.length < 4 || b.length < 4) return false;
  return editDistance(a, b) <= (Math.max(a.length, b.length) >= 7 ? 2 : 1);
}

// Score a candidate name against one product name; 0 = no match.
function score(cand, name) {
  const a = cand.join(' '), b = name.join(' ');
  if (a === b) return 100;
  const bs = new Set(name), as = new Set(cand);
  if (cand.every((t) => bs.has(t))) return 80;       // "atta" -> "aashirvaad atta"
  if (name.every((t) => as.has(t))) return 70;       // "atta loose please" -> "atta"
  if (cand.every((t) => name.some((n) => tokenClose(t, n)))) return 60; // typo
  return 0;
}

function matchProduct(nameTokens, products) {
  const cand = nameTokens;
  const scored = [];
  for (const p of products) {
    const names = [p.name, ...(p.aliases || [])].map((n) => normalize(n).split(' ').filter(Boolean));
    const best = Math.max(0, ...names.map((n) => score(cand, n)));
    if (best > 0) scored.push({ p, best });
  }
  scored.sort((x, y) => y.best - x.best);
  if (!scored.length) return { none: true };
  const top = scored.filter((s) => s.best === scored[0].best);
  if (top.length > 1) return { ambiguous: top.map((s) => s.p) };
  return { product: scored[0].p };
}

function convert(qty, userUnit, productUnit) {
  if (!userUnit || userUnit === productUnit) return qty;
  const table = { 'g>kg': 0.001, 'kg>g': 1000, 'ml>l': 0.001, 'l>ml': 1000, 'dozen>pc': 12 };
  const f = table[userUnit + '>' + productUnit];
  return f === undefined ? null : qty * f;
}

/** @returns {{lines: {product: object, qty_milli: number}[], problems: {text: string, reason: string, options?: string[]}[]}} */
function parseOrder(text, products) {
  const productUnits = new Set(products.map((p) => normalize(p.unit)));
  const segments = String(text).split(/[,;\n+&]|\band\b|\baur\b/i);
  const lines = [], problems = [];
  const byProduct = new Map();
  for (const seg of segments) {
    const tokens = normalize(seg).split(' ').filter(Boolean);
    if (!tokens.length) continue;
    for (const g of groupTokens(tokens, productUnits)) {
      const label = [g.qty !== null ? String(g.qty) : '', g.unit || '', g.nameTokens.join(' ')].filter(Boolean).join(' ');
      if (!g.nameTokens.length) { problems.push({ text: label, reason: 'no_name' }); continue; }
      const m = matchProduct(g.nameTokens, products);
      if (m.none) { problems.push({ text: g.nameTokens.join(' '), reason: 'unknown' }); continue; }
      if (m.ambiguous) { problems.push({ text: g.nameTokens.join(' '), reason: 'ambiguous', options: m.ambiguous.map((p) => p.name) }); continue; }
      const raw = g.qty === null ? 1 : g.qty;
      const qty = convert(raw, g.unit, normalize(m.product.unit));
      if (qty === null) { problems.push({ text: label, reason: 'unit', options: [m.product.name + ' (' + m.product.unit + ')'] }); continue; }
      if (!(qty > 0) || qty > MAX_QTY) { problems.push({ text: label, reason: 'quantity' }); continue; }
      const milli = Math.round(qty * 1000);
      if (milli < 1) { problems.push({ text: label, reason: 'quantity' }); continue; }
      const prev = byProduct.get(m.product.id);
      if (prev) prev.qty_milli += milli;
      else { const l = { product: m.product, qty_milli: milli }; byProduct.set(m.product.id, l); lines.push(l); }
    }
  }
  return { lines, problems };
}

module.exports = { parseOrder, normalize };
