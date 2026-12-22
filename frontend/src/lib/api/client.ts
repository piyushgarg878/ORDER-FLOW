import { httpClient } from "./http";
import { mockClient } from "./mock";
import type { ApiClient } from "./types";

// NEXT_PUBLIC_API_MODE=http switches to the Rust backend (ADR 024).
export const api: ApiClient = process.env.NEXT_PUBLIC_API_MODE === "http" ? httpClient : mockClient;
