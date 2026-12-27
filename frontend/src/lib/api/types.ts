// Draft of the REST contract (ADR 019, 023). The Rust backend will publish the
// real OpenAPI spec; keep these in step until generated types replace them.

export type BotTypeKey = "order_flow" | (string & {});
export type BotStatus = "draft" | "linking" | "active" | "paused" | "error";
/** Progress of the Telegram link flow (ADR 021). */
export type LinkStep = "waiting" | "created" | "webhook_set" | "live";

export interface User {
  id: string;
  email: string;
}

export interface BotType {
  key: BotTypeKey;
  name: string;
  description: string;
  channels: string[];
  status: "available" | "coming_soon";
}

export interface Bot {
  id: string;
  name: string;
  botType: BotTypeKey;
  status: BotStatus;
  linkStep?: LinkStep;
  telegramUsername?: string;
  createdAt: string;
}

export interface LinkSession {
  /** https://t.me/<manager_bot>?start=<one-time code> */
  deepLink: string;
  expiresAt: string;
}

export interface WebSettings {
  allowedOrigins: string[];
  title: string;
  greeting: string;
  /** "#rrggbb" or empty for the default colour. */
  color: string;
}

/** Web chat channel of a bot (ADR 052, 053). */
export interface WebChannel {
  publicKey: string;
  chatUrl: string;
  embedSnippet: string;
  settings: WebSettings;
}

/** Catalog item. Prices are integer minor units (paise), as the backend stores them (ADR 061). */
export interface Product {
  id: string;
  name: string;
  aliases: string[];
  unit: string;
  priceMinor: number;
  active: boolean;
}

export interface NewProduct {
  name: string;
  aliases: string[];
  unit: string;
  priceMinor: number;
}

export type OrderStatus = "pending_owner" | "confirmed" | "rejected";

/** Snapshot of one catalog line at order time. Quantities are thousandths of a unit. */
export interface OrderLine {
  product_id: string;
  name: string;
  unit: string;
  qty_milli: number;
  price_minor: number;
  line_minor: number;
}

export interface Order {
  id: string;
  number: number;
  channel: "telegram" | "web" | (string & {});
  customerName: string | null;
  items: OrderLine[];
  totalMinor: number;
  currency: string;
  status: OrderStatus;
  createdAt: string;
  decidedAt: string | null;
}

export interface OrdersPage {
  orders: Order[];
  hasMore: boolean;
  counts: Record<OrderStatus, number>;
}

/** A chat that receives orders and may confirm them (ADR 062). Chat ids are not exposed. */
export interface OwnerChat {
  channel: string;
  name: string | null;
  createdAt: string;
}

export interface OwnerCode {
  code: string;
  expiresInMinutes: number;
}

export class ApiError extends Error {
  constructor(public status: number, message: string) {
    super(message);
  }
}

export interface ApiClient {
  /** True while the backend runs the temporary open sign-in mode (ADR 043). */
  authMode(): Promise<{ open: boolean }>;
  login(email: string, password: string): Promise<User>;
  logout(): Promise<void>;
  me(): Promise<User | null>;
  listBotTypes(): Promise<BotType[]>;
  listBots(): Promise<Bot[]>;
  getBot(id: string): Promise<Bot>;
  createBot(input: { name: string; botType: BotTypeKey }): Promise<Bot>;
  startTelegramLink(botId: string): Promise<LinkSession>;
  /** Fallback: user pastes a BotFather token (ADR 021). */
  linkTelegramWithToken(botId: string, token: string): Promise<Bot>;
  /** Null when web chat is not set up for this bot yet (404). */
  getWebChannel(botId: string): Promise<WebChannel | null>;
  createWebChannel(botId: string, settings: WebSettings): Promise<WebChannel>;
  updateWebChannel(botId: string, settings: WebSettings): Promise<WebChannel>;
  rotateWebKey(botId: string): Promise<WebChannel>;
  listProducts(botId: string): Promise<Product[]>;
  createProduct(botId: string, p: NewProduct): Promise<Product>;
  updateProduct(botId: string, id: string, patch: { priceMinor?: number; active?: boolean }): Promise<Product>;
  createOwnerCode(botId: string): Promise<OwnerCode>;
  listOwners(botId: string): Promise<OwnerChat[]>;
  listOrders(botId: string, q?: { status?: OrderStatus; before?: number }): Promise<OrdersPage>;
}
