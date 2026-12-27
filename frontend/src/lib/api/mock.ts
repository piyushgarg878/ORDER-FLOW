import { ApiClient, ApiError, Bot, BotType, LinkStep, Order, OwnerChat, Product, User, WebChannel, WebSettings } from "./types";

// In-memory/localStorage mock so the UI runs without the backend. Never used in
// production: no real auth happens here.

const KEY = "orderflow.mock.v1";

interface Store {
  user: User | null;
  bots: (Bot & { linkStartedAt?: number })[];
  web?: Record<string, WebChannel>;
  products?: Record<string, Product[]>;
  owners?: Record<string, OwnerChat[]>;
  orders?: Record<string, Order[]>;
}

const BOT_TYPES: BotType[] = [
  {
    key: "order_flow",
    name: "Order Flow bot",
    description: "Takes customer orders (text or voice), checks stock, confirms, and alerts the owner.",
    channels: ["telegram"],
    status: "available",
  },
  {
    key: "support",
    name: "Support bot",
    description: "Answers common customer questions and escalates to a human.",
    channels: ["telegram"],
    status: "coming_soon",
  },
  {
    key: "broadcast",
    name: "Broadcast bot",
    description: "Sends offers and reminders to opted-in customers.",
    channels: ["telegram"],
    status: "coming_soon",
  },
];

function load(): Store {
  if (typeof window === "undefined") return { user: null, bots: [] };
  try {
    return JSON.parse(localStorage.getItem(KEY) ?? "") as Store;
  } catch {
    return { user: null, bots: [] };
  }
}
const save = (s: Store) => localStorage.setItem(KEY, JSON.stringify(s));
const delay = <T,>(v: T) => new Promise<T>((r) => setTimeout(() => r(v), 250));

/** Simulated progress: advances with time since the link was started. */
function withProgress(b: Store["bots"][number]): Bot {
  if (b.status !== "linking" || !b.linkStartedAt) return b;
  const s = (Date.now() - b.linkStartedAt) / 1000;
  const step: LinkStep = s < 6 ? "waiting" : s < 9 ? "created" : s < 12 ? "webhook_set" : "live";
  if (step === "live") {
    return { ...b, status: "active", linkStep: "live", telegramUsername: `${b.name.toLowerCase().replace(/\W+/g, "_")}_bot` };
  }
  return { ...b, linkStep: step };
}

function mockWeb(key: string, settings: WebSettings): WebChannel {
  const base = "https://api.example.com";
  return {
    publicKey: key,
    chatUrl: `${base}/web/v1/${key}/chat`,
    embedSnippet: `<script src="${base}/web/v1/widget.js" data-key="${key}" async></script>`,
    settings,
  };
}
function webOrThrow(s: Store, id: string) {
  const w = s.web?.[id];
  if (!w) throw new ApiError(404, "Web chat is not set up for this bot");
  return w;
}

export const mockClient: ApiClient = {
  async authMode() {
    return { open: false };
  },
  async login(email, password) {
    if (password.length < 8) throw new ApiError(401, "Invalid email or password");
    const s = load();
    s.user = { id: "u_demo", email };
    save(s);
    return delay(s.user);
  },
  async logout() {
    const s = load();
    s.user = null;
    save(s);
  },
  async me() {
    return load().user;
  },
  listBotTypes: () => delay(BOT_TYPES),
  async listBots() {
    return delay(load().bots.map(withProgress));
  },
  async getBot(id) {
    const b = load().bots.find((x) => x.id === id);
    if (!b) throw new ApiError(404, "Bot not found");
    return withProgress(b);
  },
  async createBot({ name, botType }) {
    const t = BOT_TYPES.find((x) => x.key === botType);
    if (!t || t.status !== "available") throw new ApiError(400, "Bot type not available");
    const s = load();
    const bot = { id: `b_${Date.now()}`, name, botType, status: "draft" as const, createdAt: new Date().toISOString() };
    s.bots.unshift(bot);
    save(s);
    return delay(bot);
  },
  async startTelegramLink(id) {
    const s = load();
    const b = s.bots.find((x) => x.id === id);
    if (!b) throw new ApiError(404, "Bot not found");
    b.status = "linking";
    b.linkStep = "waiting";
    b.linkStartedAt = Date.now();
    save(s);
    return delay({
      deepLink: "https://t.me/OrderFlowManagerBot?start=demo-one-time-code",
      expiresAt: new Date(Date.now() + 15 * 60_000).toISOString(),
    });
  },
  async linkTelegramWithToken(id, token) {
    if (!/^\d+:[\w-]{20,}$/.test(token)) throw new ApiError(400, "That does not look like a BotFather token");
    const s = load();
    const b = s.bots.find((x) => x.id === id);
    if (!b) throw new ApiError(404, "Bot not found");
    b.status = "active";
    b.linkStep = "live";
    save(s);
    return delay(b);
  },
  async getWebChannel(id) {
    return delay(load().web?.[id] ?? null);
  },
  async createWebChannel(id, settings) {
    const s = load();
    s.web = { ...s.web, [id]: mockWeb(`wk_${Math.random().toString(36).slice(2, 26)}`, settings) };
    const b = s.bots.find((x) => x.id === id);
    if (b && b.status === "draft") b.status = "active"; // the real backend activates a bot once a channel is linked
    save(s);
    return delay(s.web[id]);
  },
  async updateWebChannel(id, settings) {
    const s = load();
    const w = webOrThrow(s, id);
    s.web![id] = mockWeb(w.publicKey, settings);
    save(s);
    return delay(s.web![id]);
  },
  async listProducts(id) {
    return delay(load().products?.[id] ?? []);
  },
  async createProduct(id, p) {
    const s = load();
    const list = (s.products ??= {})[id] ??= [];
    if (list.some((x) => x.name.toLowerCase() === p.name.toLowerCase())) throw new ApiError(409, "A product with that name already exists");
    const prod: Product = { id: `p_${Date.now()}`, ...p, active: true };
    list.push(prod);
    save(s);
    return delay(prod);
  },
  async updateProduct(id, pid, patch) {
    const s = load();
    const prod = s.products?.[id]?.find((x) => x.id === pid);
    if (!prod) throw new ApiError(404, "Product not found");
    Object.assign(prod, patch);
    save(s);
    return delay(prod);
  },
  async createOwnerCode() {
    return delay({ code: "K7M2QX4P", expiresInMinutes: 15 });
  },
  async listOwners(id) {
    return delay(load().owners?.[id] ?? []);
  },
  async listOrders(id, q) {
    const all = (load().orders?.[id] ?? []).slice().sort((a, b) => b.number - a.number);
    const counts = { pending_owner: 0, confirmed: 0, rejected: 0 };
    for (const o of all) counts[o.status]++;
    const rows = all.filter((o) => (!q?.status || o.status === q.status) && (!q?.before || o.number < q.before));
    return delay({ orders: rows.slice(0, 30), hasMore: rows.length > 30, counts });
  },
  async rotateWebKey(id) {
    const s = load();
    const w = webOrThrow(s, id);
    s.web![id] = mockWeb(`wk_${Math.random().toString(36).slice(2, 26)}`, w.settings);
    save(s);
    return delay(s.web![id]);
  },
};
