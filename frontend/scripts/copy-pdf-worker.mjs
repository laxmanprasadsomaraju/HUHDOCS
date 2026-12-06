// Copies the PDF.js worker into public/ so it is served same-origin (no CDN, CSP-friendly).
import fs from "node:fs"; import path from "node:path"; import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const src = path.join(path.dirname(require.resolve("pdfjs-dist/package.json")), "build", "pdf.worker.min.mjs");
fs.mkdirSync("public", { recursive: true }); fs.copyFileSync(src, path.join("public", "pdf.worker.min.mjs"));
console.log("copied", src);
