import { ApiClient, ApiError } from "./types";

async function call<T>(method: string, path: string, body?: unknown): Promise<T> {
  const res = await fetch(`/api${path}`, {
    method,
    credentials: "same-origin",
    headers: body ? { "Content-Type": "application/json" } : undefined,
    body: body ? JSON.stringify(body) : undefined,
  });
  if (res.status === 401 && path === "/me") return null as T;
  if (!res.ok) throw new ApiError(res.status, (await res.text()) || res.statusText);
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
};
