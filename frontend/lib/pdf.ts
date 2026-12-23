// PDF.js (Apache-2.0) loader shared by the field editor and the signing page.
// The worker is served from /pdf.worker.min.mjs (copied from pdfjs-dist by scripts/copy-pdf-worker.mjs).
import type { PDFDocumentProxy, PDFPageProxy } from "pdfjs-dist";

let lib: Promise<typeof import("pdfjs-dist")> | null = null;
export function pdfjs() {
  if (!lib) lib = import("pdfjs-dist").then(m => { m.GlobalWorkerOptions.workerSrc = "/pdf.worker.min.mjs"; return m; });
  return lib;
}

export async function loadPdf(url: string): Promise<PDFDocumentProxy> {
  const m = await pdfjs();
  const r = await fetch(url, { credentials: "include" });
  if (!r.ok) throw new Error(`Could not load the PDF (${r.status})`);
  const data = new Uint8Array(await r.arrayBuffer());
  return m.getDocument({ data, enableXfa: false }).promise;
}

/** Displayed page size in PDF points (CropBox, after /Rotate) — the basis of field fractions. */
export function displaySize(page: PDFPageProxy) { const v = page.getViewport({ scale: 1 }); return { w: v.width, h: v.height }; }

/** Renders a page into a canvas at `cssWidth` CSS pixels wide (crisp on HiDPI screens). */
export async function renderPage(page: PDFPageProxy, canvas: HTMLCanvasElement, cssWidth: number) {
  const base = page.getViewport({ scale: 1 }); const scale = cssWidth / base.width; const dpr = Math.min(window.devicePixelRatio || 1, 2);
  const vp = page.getViewport({ scale: scale * dpr });
  canvas.width = Math.floor(vp.width); canvas.height = Math.floor(vp.height);
  canvas.style.width = `${cssWidth}px`; canvas.style.height = `${(base.height * scale).toFixed(2)}px`;
  const task = page.render({ canvas, canvasContext: canvas.getContext("2d")!, viewport: vp } as any);
  await task.promise; return { width: cssWidth, height: base.height * scale };
}

export type PdfField = {
  id: string; recipient_id: string; kind: FieldKind; label: string; required: boolean; options: string[];
  group_name?: string | null; option_value?: string | null; default_value?: string | null; max_length?: number | null; font_size: number;
  page: number; x: number; y: number; w: number; h: number; value?: string | null; mask?: boolean;
};
export type FieldKind = "signature" | "initials" | "text" | "date" | "name" | "email" | "checkbox" | "radio" | "dropdown" | "number" | "phone" | "image";
/** Default field sizes in PDF points. */
export const FIELD_SIZE: Record<FieldKind, [number, number]> = { signature: [180, 46], initials: [64, 40], text: [160, 22], date: [110, 22], name: [160, 22], email: [190, 22], checkbox: [16, 16], radio: [16, 16], dropdown: [140, 22], number: [100, 22], phone: [130, 22], image: [140, 90] };
export const FIELD_LABEL: Record<FieldKind, string> = { signature: "Signature", initials: "Initials", text: "Text", date: "Date signed", name: "Full name", email: "Email", checkbox: "Checkbox", radio: "Radio button", dropdown: "Dropdown", number: "Number", phone: "Phone", image: "Image" };
export const RECIPIENT_COLORS = ["#2f6fdb", "#c2410c", "#0f766e", "#7c3aed", "#b91c1c", "#a16207", "#0369a1", "#be185d"];
export const clamp01 = (v: number) => Math.min(1, Math.max(0, v));
export const uid = () => (globalThis.crypto?.randomUUID?.() ?? `f${Date.now()}${Math.random().toString(16).slice(2)}`);

/** Reads an image file and re-encodes it as an 8-bit PNG data URL (max `maxSide` px), the only format the PDF stamper embeds. */
export async function imageToPng(file: File | Blob, maxSide = 1000): Promise<string> {
  const url = URL.createObjectURL(file);
  try {
    const img = await new Promise<HTMLImageElement>((ok, bad) => { const i = new Image(); i.onload = () => ok(i); i.onerror = () => bad(new Error("That file is not an image we can read")); i.src = url; });
    const k = Math.min(1, maxSide / Math.max(img.naturalWidth, img.naturalHeight));
    const c = document.createElement("canvas"); c.width = Math.max(1, Math.round(img.naturalWidth * k)); c.height = Math.max(1, Math.round(img.naturalHeight * k));
    c.getContext("2d")!.drawImage(img, 0, 0, c.width, c.height);
    let out = c.toDataURL("image/png");
    for (let side = maxSide; out.length > 650_000 && side > 200; side = Math.round(side * 0.75)) { const k2 = side / Math.max(c.width, c.height); const d = document.createElement("canvas"); d.width = Math.round(c.width * k2); d.height = Math.round(c.height * k2); d.getContext("2d")!.drawImage(c, 0, 0, d.width, d.height); out = d.toDataURL("image/png"); }
    return out;
  } finally { URL.revokeObjectURL(url); }
}

/** One run of text on a page, in fractions of the displayed page (origin top-left). */
export type TextRun = { str: string; x: number; y: number; w: number; h: number };
export async function pageTextRuns(page: PDFPageProxy): Promise<TextRun[]> {
  const m = await pdfjs(); const vp = page.getViewport({ scale: 1 }); const tc = await page.getTextContent();
  const out: TextRun[] = [];
  for (const it of tc.items as any[]) {
    if (!it.str || !it.str.trim()) continue;
    const t = m.Util.transform(vp.transform, it.transform); // [a,b,c,d,e,f] in display space
    const fh = Math.hypot(t[2], t[3]) || it.height || 10; const w = (it.width || 0) * (vp.scale || 1);
    out.push({ str: it.str, x: t[4] / vp.width, y: (t[5] - fh * 0.85) / vp.height, w: w / vp.width, h: (fh * 1.15) / vp.height });
  }
  return out;
}

export type Detected = { kind: FieldKind; label: string; role?: string; required: boolean; options?: string[]; x: number; y: number; w: number; h: number; source: "tag" | "label" | "line" };
const KIND_ALIASES: Record<string, FieldKind> = { signature: "signature", sign: "signature", sig: "signature", initials: "initials", initial: "initials", date: "date", datesigned: "date", name: "name", fullname: "name", email: "email", "e-mail": "email",
  text: "text", number: "number", amount: "number", phone: "phone", telephone: "phone", mobile: "phone", checkbox: "checkbox", check: "checkbox", radio: "radio", select: "dropdown", dropdown: "dropdown", image: "image", photo: "image", logo: "image" };
const kindOf = (s: string): FieldKind | null => KIND_ALIASES[s.toLowerCase().replace(/[\s_]/g, "")] ?? null;

/**
 * Finds fields on a page:
 *  1. text tags — {{Field name;type=signature;role=Client;required=false;options=A|B}} (type inferred from the name when omitted);
 *  2. labels — "Signature:", "Date", "Name:", "Email", "Phone", "Initials" followed by a blank or a line of underscores;
 *  3. bare underscore lines — become text fields.
 * `pw`/`ph` are the page's displayed size in points (for default field sizes).
 */
export function detectFields(runs: TextRun[], pw: number, ph: number): Detected[] {
  const found: Detected[] = []; const used = new Set<number>();
  const def = (k: FieldKind) => ({ w: FIELD_SIZE[k][0] / pw, h: FIELD_SIZE[k][1] / ph });
  runs.forEach((r, i) => {
    const tag = r.str.match(/\{\{\s*([^{}]+?)\s*\}\}/);
    if (!tag) return;
    used.add(i);
    const [head, ...opts] = tag[1].split(";").map(s => s.trim());
    const o: Record<string, string> = {}; for (const p of opts) { const [k, ...v] = p.split("="); if (k) o[k.trim().toLowerCase()] = v.join("=").trim(); }
    const kind = (o.type && kindOf(o.type)) || kindOf(head) || "text";
    // The tag's own box, at least the default height so it is usable.
    const share = r.str.length ? tag[0].length / r.str.length : 1; const off = r.str.length ? (tag.index || 0) / r.str.length : 0;
    const d = def(kind); const w = Math.max(r.w * share, kind === "checkbox" || kind === "radio" ? d.w : Math.min(d.w, 0.35)); const h = Math.max(r.h, d.h);
    // Pad by about one character each side: widths are estimated from character counts, and proportional fonts vary.
    const ch = r.str.length ? r.w / r.str.length : 0; const padL = ch * 0.45, padR = ch * 0.9;
    const x = Math.max(0, r.x + r.w * off - padL); const tagW = Math.max(r.w * share, 0) + padL + padR;
    found.push({ kind, label: head && !kindOf(head) ? head : FIELD_LABEL[kind], role: o.role, required: o.required ? !/^(false|no|0)$/i.test(o.required) : kind !== "checkbox",
      options: o.options ? o.options.split("|").map(s => s.trim()).filter(Boolean) : undefined, x, y: Math.max(0, r.y + r.h / 2 - h / 2), w: Math.min(Math.max(w, tagW), 1 - x), h, source: "tag" });
  });
  const LABEL = /^\s*(signature|sign here|signed|authori[sz]ed signature|initials?|date(?: signed)?|(?:full |printed )?name|e-?mail(?: address)?|phone|telephone|mobile)\b[^a-z]*$/i;
  runs.forEach((r, i) => {
    if (used.has(i)) return;
    const m = r.str.match(LABEL); const lineOnly = /^\s*_{5,}\s*$/.test(r.str);
    if (!m && !lineOnly) return;
    let kind: FieldKind = "text"; let label = "Text";
    if (m) { const word = m[1].toLowerCase(); kind = word.startsWith("sign") || word.startsWith("author") ? "signature" : word.startsWith("initial") ? "initials" : word.startsWith("date") ? "date" : word.includes("name") ? "name" : word.includes("mail") ? "email" : "phone"; label = FIELD_LABEL[kind]; }
    else { const prev = runs.find((p, j) => j !== i && Math.abs(p.y - r.y) < r.h && p.x + p.w <= r.x + 0.01 && r.x - (p.x + p.w) < 0.25 && p.str.trim()); if (prev) { const k = prev.str.replace(/[:\s]+$/, "").match(LABEL)?.[1]; if (k) return; label = prev.str.replace(/[:\s_]+$/, "").slice(0, 60) || "Text"; } }
    const d = def(kind); const under = r.str.indexOf("_");
    // Field over the underscores when present, otherwise just to the right of the label.
    const x = under >= 0 && r.str.length ? r.x + r.w * (under / r.str.length) : r.x + r.w + 4 / pw;
    const w = under >= 0 ? Math.max(r.w * ((r.str.length - under) / r.str.length), d.w * 0.6) : d.w;
    found.push({ kind, label, required: true, x, y: r.y + r.h - d.h, w: Math.min(w, 1 - x), h: d.h, source: m ? "label" : "line" });
  });
  return found.filter(f => f.x >= 0 && f.y >= 0 && f.x + f.w <= 1.0001 && f.y + f.h <= 1.0001 && f.w > 0.004 && f.h > 0.004);
}
