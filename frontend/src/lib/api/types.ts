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
}
