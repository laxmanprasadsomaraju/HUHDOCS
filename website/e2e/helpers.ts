import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { ROUTES } from "../lib/routes";

export const APP_URL = (process.env.NEXT_PUBLIC_APP_URL || "http://localhost:3000").replace(/\/+$/, "");
export const HELP = readdirSync(join(__dirname, "../content/help")).filter((f) => f.endsWith(".md")).map((f) => `/help/${f.replace(/\.md$/, "")}/`);
export const ALL_PATHS = [...ROUTES.map((r) => r.path), ...HELP];
export { ROUTES };

export type Pricing = { currency: string; trial: { plan: string; days: number; card_required: boolean }; plans: { id: string; name: string; annual_per_user_month: number; monthly_per_user: number }[]; fair_use: { documents_sent_per_seat_month: number; storage_gb_per_seat: number; ai_requests_per_seat_month: Record<string, number>; api_requests_per_minute: Record<string, number> } };
/** The same file the build imported (synced from config/pricing.json by the prebuild step). */
export const PRICING: Pricing = JSON.parse(readFileSync(join(__dirname, "../lib/generated/pricing.json"), "utf8"));
export const sym = (c: string) => ({ EUR: "€", GBP: "£", USD: "$" } as Record<string, string>)[c] ?? c;
export const fmtMoney = (n: number) => `${sym(PRICING.currency)}${Number.isInteger(n) ? n : n.toFixed(2)}`;
