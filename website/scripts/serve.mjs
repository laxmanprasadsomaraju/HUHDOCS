// Minimal static file server for the ./out export (no dependencies). Used by the Playwright
// tests and for local previews:  node scripts/serve.mjs [port] [dir]
import { createServer } from "node:http";
import { createReadStream, statSync } from "node:fs";
import { extname, join, normalize, resolve } from "node:path";

const port = Number(process.argv[2] || process.env.PORT || 4100);
const root = resolve(process.argv[3] || "out");
const TYPES = { ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".css": "text/css", ".json": "application/json", ".txt": "text/plain; charset=utf-8", ".xml": "application/xml", ".svg": "image/svg+xml", ".png": "image/png", ".webp": "image/webp", ".ico": "image/x-icon", ".woff2": "font/woff2" };
const isFile = (p) => { try { return statSync(p).isFile(); } catch { return false; } };

createServer((req, res) => {
  const url = new URL(req.url || "/", "http://x");
  let p = normalize(decodeURIComponent(url.pathname)).replace(/^(\.\.[/\\])+/, "");
  let file = join(root, p);
  if (!file.startsWith(root)) { res.writeHead(403).end(); return; }
  if (p.endsWith("/")) file = join(file, "index.html");
  else if (!isFile(file) && isFile(join(file, "index.html"))) { res.writeHead(308, { Location: `${p}/${url.search}` }).end(); return; }
  let status = 200;
  if (!isFile(file)) { status = 404; file = join(root, "404.html"); }
  res.writeHead(status, { "Content-Type": TYPES[extname(file)] || "application/octet-stream", "Cache-Control": "no-cache" });
  const s = createReadStream(file); s.on("error", () => res.end()); s.pipe(res);
}).listen(port, "127.0.0.1", () => console.log(`serving ${root} on http://127.0.0.1:${port}`));
