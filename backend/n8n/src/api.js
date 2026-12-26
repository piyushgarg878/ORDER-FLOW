// Signed calls from n8n to the backend (ADR 022, 028, 061). `http` is
// this.helpers.httpRequest inside n8n and a stand-in in tests.

function makeApi({ http, crypto, baseUrl, secret, now }) {
  async function call(path, payload) {
    const body = JSON.stringify(payload);
    const ts = String(Math.floor((now ? now() : Date.now()) / 1000));
    const sig = 'sha256=' + crypto.createHmac('sha256', secret).update(ts + '.' + body).digest('hex');
    const res = await http({
      method: 'POST',
      url: baseUrl.replace(/\/$/, '') + path,
      headers: { 'content-type': 'application/json', 'x-orderflow-timestamp': ts, 'x-orderflow-signature': sig },
      body,
      json: false,
      returnFullResponse: true,
      ignoreHttpStatusErrors: true,
      timeout: 15000,
    });
    const status = res.statusCode;
    // Never echo the response body into errors: it may contain customer text.
    if (status < 200 || status >= 300) throw new Error('backend ' + path + ' returned ' + status);
    const text = typeof res.body === 'string' ? res.body : JSON.stringify(res.body || {});
    return text ? JSON.parse(text) : {};
  }
  return {
    intake: (p) => call('/internal/intake/parse', p),
    context: (p) => call('/internal/context', p),
    createOrder: (p) => call('/internal/orders', p),
    decide: (p) => call('/internal/orders/decide', p),
    claim: (p) => call('/internal/owner/claim', p),
    send: (p) => call('/internal/send', p),
  };
}

module.exports = { makeApi };
