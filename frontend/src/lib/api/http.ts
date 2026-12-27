import { ApiClient, ApiError, type WebChannel } from "./types";

/**
 * The backend answers with a short plain-text message. Anything else (an HTML error page from
 * Cloudflare or the proxy, an empty or very long body, any 5xx) is replaced by a friendly line,
 * so users never see markup. The 4xx text from our own backend is kept because it is written for them.
 */
export function friendlyMessage(status: number, body: string): string {
  const text = body.trim();
  const looksLikeHtml = /^<(!doctype|html|head|body)/i.test(text) || /<\/?[a-z][\s\S]*>/i.test(text);
  if (status === 502 || status === 503 || status === 504)
    return "The server is busy or restarting. Please try again in a moment.";
  if (looksLikeHtml || text.length === 0 || text.length > 200 || status >= 500)
    return "Something went wrong on our side. Please try again.";
  return text;
}

async function call<T>(method: string, path: string, body?: unknown): Promise<T> {
  const res = await fetch(`/api${path}`, {
    method,
    credentials: "same-origin",
    headers: body ? { "Content-Type": "application/json" } : undefined,
    body: body ? JSON.stringify(body) : undefined,
  });
  if (res.status === 401 && path === "/me") return null as T;
  if (!res.ok) throw new ApiError(res.status, friendlyMessage(res.status, await res.text().catch(() => "")));
  return res.status === 204 ? (undefined as T) : ((await res.json()) as T);
}

export const httpClient: ApiClient = {
  authMode: () => call<{ open: boolean }>("GET", "/auth/mode").catch(() => ({ open: false })),
  login: (email, password) => call("POST", "/auth/login", { email, password }),
  logout: () => call("POST", "/auth/logout"),
  me: () => call("GET", "/me"),
  listBotTypes: () => call("GET", "/bot-types"),
  listBots: () => call("GET", "/bots"),
  getBot: (id) => call("GET", `/bots/${id}`),
  createBot: (input) => call("POST", "/bots", input),
  startTelegramLink: (id) => call("POST", `/bots/${id}/telegram/link`),
  linkTelegramWithToken: (id, token) => call("POST", `/bots/${id}/telegram/token`, { token }),
  getWebChannel: (id) =>
    call<WebChannel>("GET", `/bots/${id}/web`).catch((e) => {
      if (e instanceof ApiError && e.status === 404) return null;
      throw e;
    }),
  createWebChannel: (id, settings) => call("POST", `/bots/${id}/web`, settings),
  updateWebChannel: (id, settings) => call("PATCH", `/bots/${id}/web`, settings),
  rotateWebKey: (id) => call("POST", `/bots/${id}/web/rotate-key`),
  listProducts: (id) => call("GET", `/bots/${id}/products`),
  createProduct: (id, p) => call("POST", `/bots/${id}/products`, p),
  updateProduct: (id, pid, patch) => call("PATCH", `/bots/${id}/products/${pid}`, patch),
  createOwnerCode: (id) => call("POST", `/bots/${id}/owner-code`),
  listOwners: (id) => call("GET", `/bots/${id}/owners`),
  listOrders: (id, q) => {
    const qs = new URLSearchParams();
    if (q?.status) qs.set("status", q.status);
    if (q?.before) qs.set("before", String(q.before));
    const s = qs.toString();
    return call("GET", `/bots/${id}/orders${s ? `?${s}` : ""}`);
  },
};
