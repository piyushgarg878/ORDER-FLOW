import { ApiClient, ApiError, Bot, BotType, LinkStep, User } from "./types";

// In-memory/localStorage mock so the UI runs without the backend. Never used in
// production: no real auth happens here.

const KEY = "orderflow.mock.v1";

interface Store {
  user: User | null;
  bots: (Bot & { linkStartedAt?: number })[];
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
};
