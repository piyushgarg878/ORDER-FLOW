import type { NextConfig } from "next";

// In http mode the browser calls /api/*, rewritten to the Rust backend so the
// session cookie is first-party (ADR 020, 024).
const backend = process.env.BACKEND_URL ?? "http://localhost:8080";

const config: NextConfig = {
  // Self-contained server output so the Docker image stays small (ADR 042).
  output: "standalone",
  async rewrites() {
    return [{ source: "/api/:path*", destination: `${backend}/:path*` }];
  },
};

export default config;
