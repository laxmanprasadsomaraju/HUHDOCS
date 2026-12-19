// Autodetect fields on a PDF from its text layer (PDF.js). Heuristics, in order:
//  1. runs of underscores ("Name: ________") become a field on the underline, typed by the
//     label to their left;
//  2. short captions under a signature line ("Signature", "Full name", "Date" …) become a
//     field just above the caption;
//  3. each field goes to the party whose name appears as a heading above its column
//     ("CLIENT", "STUDIO"), else left half → first party, right half → second.
// Fields overlapping an existing one are skipped. Pure geometry helpers are exported for tests.
import type { PDFDocumentProxy } from "pdfjs-dist";
import type { FieldKind } from "@/lib/pdf";

export type Box = { page: number; x: number; y: number; w: number; h: number };
export type Detected = Box & { kind: FieldKind; label: string; role: string };
type Item = { str: string; x: number; y: number; w: number; h: number }; // fractions, y = top of glyph box

const RULES: [RegExp, FieldKind, string][] = [
  [/\bdate\b/i, "date", "Date"],
  [/\b(signature|signed|sign here)\b/i, "signature", "Signature"],
  [/\binitials?\b/i, "initials", "Initials"],
  [/\b(e-?mail)\b/i, "email", "Email"],
  [/\b(phone|mobile|tel(ephone)?)\b/i, "phone", "Phone"],
  [/\b(company|organi[sz]ation|business|legal|event|project)\b/i, "text", "Text"],
  [/^(full name|print(ed)? name|name|your name|signer'?s? name)\b/i, "name", "Full name"],
  [/\b(amount|rate|number|qty|quantity|fee)\b/i, "number", "Number"],
];
export function classify(label: string): { kind: FieldKind; label: string } {
  const clean = label.replace(/[:_]+/g, " ").replace(/\s+/g, " ").trim();
  for (const [re, kind, def] of RULES) if (re.test(clean)) return { kind, label: clean.length > 2 && clean.length <= 40 ? clean : def };
  return { kind: "text", label: clean && clean.length <= 40 ? clean : "Text" };
}
const CAPTION = /^(signature|sign here|full name|name|print name|date|date signed|initials?|e-?mail|phone|title|title \/ role|company|company name|organisation name|organization name|job title|[a-z]+ legal name|day rate.*)$/i;

export const overlaps = (a: Box, b: Box) => a.page === b.page && a.x < b.x + b.w && a.x + a.w > b.x && a.y < b.y + b.h && a.y + a.h > b.y;

export function assignRole(f: Box, headings: { role: string; x: number; y: number; page: number }[], roles: string[], active: string) {
  const above = headings.filter(h => h.page === f.page && h.y <= f.y + 0.001 && Math.abs(h.x - f.x) < 0.2).sort((a, b) => b.y - a.y);
  if (above[0]) return above[0].role;
  if (roles.length >= 2) return f.x + f.w / 2 < 0.5 ? roles[0] : roles[1];
  return active;
}

export async function autodetect(pdf: PDFDocumentProxy, roles: string[], active: string, existing: Box[]): Promise<Detected[]> {
  const out: Detected[] = [];
  for (let n = 1; n <= pdf.numPages; n++) {
    const page = await pdf.getPage(n); const vp = page.getViewport({ scale: 1 });
    const tc = await page.getTextContent();
    const items: Item[] = [];
    for (const it of tc.items as any[]) {
      if (!it.str || !it.str.trim()) continue;
      const [x, base] = vp.convertToViewportPoint(it.transform[4], it.transform[5]);
      const fh = Math.hypot(it.transform[2], it.transform[3]) || it.height || 10;
      items.push({ str: it.str, x: x / vp.width, y: (base - fh) / vp.height, w: (it.width || it.str.length * fh * 0.5) / vp.width, h: fh / vp.height });
    }
    const headings = items.flatMap(i => { const r = roles.find(r => r.toLowerCase() === i.str.trim().toLowerCase()); return r ? [{ role: r, x: i.x, y: i.y, page: n }] : []; });
    const push = (b: Box, cls: { kind: FieldKind; label: string }) => {
      const box = { ...b, x: Math.max(0, Math.min(1 - b.w, b.x)), y: Math.max(0, Math.min(1 - b.h, b.y)) };
      if ([...existing, ...out].some(e => overlaps(e, box))) return;
      out.push({ ...box, ...cls, role: assignRole(box, headings, roles, active) });
    };
    const ptW = (pt: number) => pt / vp.width, ptH = (pt: number) => pt / vp.height;
    for (const it of items) {
      // 1. underscores
      const m = /_{5,}/.exec(it.str);
      if (m) {
        const cw = it.w / Math.max(1, it.str.length);
        const before = it.str.slice(0, m.index).trim() || items.filter(o => o !== it && Math.abs(o.y - it.y) < 0.006 && o.x < it.x && it.x - (o.x + o.w) < 0.12).sort((a, b) => b.x - a.x)[0]?.str || "";
        const kind = classify(before);
        const h = kind.kind === "signature" ? ptH(30) : ptH(18);
        push({ page: n, x: it.x + cw * m.index, y: it.y + it.h - h + ptH(2), w: Math.max(ptW(40), cw * m[0].length), h }, kind);
        continue;
      }
      // 2. captions under a line
      const s = it.str.trim();
      if (s.length <= 30 && CAPTION.test(s)) {
        const kind = classify(s);
        const h = kind.kind === "signature" ? ptH(34) : ptH(18);
        const right = items.filter(o => o !== it && Math.abs(o.y - it.y) < 0.01 && o.x > it.x + it.w).sort((a, b) => a.x - b.x)[0];
        const w = Math.min(ptW(kind.kind === "date" ? 120 : 223), (right ? right.x : 0.95) - it.x - ptW(8));
        if (w < ptW(30)) continue;
        push({ page: n, x: it.x, y: it.y - h - ptH(3), w, h }, kind);
      }
    }
  }
  return out;
}
