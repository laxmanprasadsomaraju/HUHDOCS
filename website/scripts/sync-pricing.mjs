// Copies the single source of commercial configuration (config/pricing.json at the repo root)
// into lib/generated/pricing.json so components import it at build time. Prices are never
// hard-coded in the website. Override the source with PRICING_CONFIG=/abs/path/pricing.json
// (used when building in a copy of the folder outside the repo).
import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const src = process.env.PRICING_CONFIG ? resolve(process.env.PRICING_CONFIG) : resolve(here, "../../config/pricing.json");
let cfg;
try { cfg = JSON.parse(readFileSync(src, "utf8")); }
catch (e) { console.error(`[sync-pricing] cannot read ${src}: ${e.message}`); process.exit(1); }

const fail = (m) => { console.error(`[sync-pricing] ${src}: ${m}`); process.exit(1); };
if (typeof cfg.currency !== "string") fail("currency missing");
if (!Array.isArray(cfg.plans) || cfg.plans.length === 0) fail("plans missing");
for (const p of cfg.plans) {
  for (const k of ["id", "name", "for"]) if (typeof p[k] !== "string") fail(`plan ${p.id}: ${k} missing`);
  for (const k of ["annual_per_user_month", "monthly_per_user"]) if (typeof p[k] !== "number") fail(`plan ${p.id}: ${k} must be a number`);
  if (!Array.isArray(p.features)) fail(`plan ${p.id}: features missing`);
}
if (!cfg.trial || typeof cfg.trial.days !== "number") fail("trial missing");
if (!cfg.fair_use) fail("fair_use missing");
if (!cfg.founding_offer) fail("founding_offer missing");

const out = resolve(here, "../lib/generated/pricing.json");
mkdirSync(dirname(out), { recursive: true });
writeFileSync(out, JSON.stringify(cfg, null, 2) + "\n");
console.log(`[sync-pricing] ${src} -> lib/generated/pricing.json (${cfg.plans.map((p) => p.id).join(", ")})`);
