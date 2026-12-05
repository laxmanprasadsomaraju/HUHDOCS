# Local development & deployment

## Option A — Docker Compose (recommended)
```bash
cp .env.example .env            # edit secrets
docker compose up --build       # postgres, gotenberg, api (migrates on start), worker, web
docker compose exec api wigmore-api seed     # optional demo data
```
Web http://localhost:3000 · API http://localhost:8080/api/v1 · OpenAPI http://localhost:8080/openapi.yaml

> The compose file and Dockerfiles were written for this release but **were not executed in the build environment** (no Docker daemon available there). The native path below is what was actually run.

Optional profiles: `docker compose --profile s3 up` starts MinIO, `--profile redis` starts Valkey — neither is used by this build yet.

## Option B — native (what was run on 2026-12-03)
Prerequisites: Rust 1.85+, Node 20+ with pnpm 10, PostgreSQL 15+ (tested on 17).
```bash
createuser -P wigmore && createdb -O wigmore wigmore
cd backend
export DATABASE_URL=postgres://wigmore:wigmore@localhost:5432/wigmore
cargo run -- migrate
cargo run -- seed                 # demo org + users, password WigmoreDemo2025!
cargo run -- serve                # :8080 (also runs the job worker unless RUN_WORKER=false)

cd ../frontend
pnpm install
API_URL=http://localhost:8080 pnpm build && pnpm start   # :3000
```
Demo logins: `demo@wigmore.dev` (owner), `manager@wigmore.dev`, `rep@wigmore.dev`, `admin@wigmore.dev` (platform admin), `owner@northwind.dev` (second tenant). All use `WigmoreDemo2025!`. **Delete these users before any non-local use.**

## Tests
```bash
# Rust (needs a scratch database)
createdb -O wigmore wigmore_test
DATABASE_URL=postgres://wigmore:wigmore@localhost:5432/wigmore_test cargo test -- --test-threads=4
# Frontend unit
cd frontend && pnpm vitest run
# Browser E2E (API + web running and seeded)
pnpm exec playwright install chromium && pnpm exec playwright test
# MCP server
cd mcp-server && WIGMORE_API_URL=http://localhost:8080 WIGMORE_API_KEY=wd_live_… node test.mjs
```

## Scale dataset
`wigmore-api seed-scale <contacts> <documents> <events>` creates a separate organisation, e.g. `seed-scale 10000 100000 1000000`. Use a separate database.

## Production checklist
1. TLS at a reverse proxy; set `COOKIE_SECURE=true` and `PUBLIC_APP_URL=https://…`.
2. Random 32+ byte `CREDENTIALS_KEY` and `PAYMENT_WEBHOOK_SECRET` from a secret manager.
3. Managed PostgreSQL with encryption at rest, PITR, and `scripts/backup.sh` on a schedule to off-site storage; rehearse `scripts/restore.sh`.
4. Run `worker` as its own service; set `RUN_WORKER=false` on API replicas.
5. Gotenberg on a private network with no egress.
6. Configure SMTP delivery (not implemented — outbox only), AV scanning, and a CSP at the proxy.
7. Remove demo users; create the first platform admin via SQL (`UPDATE users SET is_platform_admin=true WHERE email=…`).

## Connecting Claude (MCP)
Create an API key in Developer Centre, then add to Claude Desktop's `claude_desktop_config.json`:
```json
{ "mcpServers": { "wigmore-doc": { "command": "node", "args": ["/path/to/wigmore-doc/mcp-server/index.mjs"],
  "env": { "WIGMORE_API_URL": "http://localhost:8080", "WIGMORE_API_KEY": "wd_live_…" } } } }
```
Claude Code: `claude mcp add wigmore-doc -e WIGMORE_API_URL=http://localhost:8080 -e WIGMORE_API_KEY=wd_live_… -- node /path/to/mcp-server/index.mjs`
