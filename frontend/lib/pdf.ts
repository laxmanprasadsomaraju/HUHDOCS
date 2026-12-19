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
  page: number; x: number; y: number; w: number; h: number; value?: string | null;
};
export type FieldKind = "signature" | "initials" | "text" | "date" | "name" | "email" | "checkbox" | "radio" | "dropdown" | "number" | "phone" | "multiple" | "image" | "stamp" | "file";
/** Default field sizes in PDF points. */
export const FIELD_SIZE: Record<FieldKind, [number, number]> = { signature: [180, 46], initials: [64, 40], text: [160, 22], date: [110, 22], name: [160, 22], email: [190, 22], checkbox: [16, 16], radio: [16, 16], dropdown: [140, 22],
  number: [90, 22], phone: [130, 22], multiple: [170, 22], image: [120, 80], stamp: [100, 70], file: [170, 22] };
export const FIELD_LABEL: Record<FieldKind, string> = { signature: "Signature", initials: "Initials", text: "Text", date: "Date signed", name: "Full name", email: "Email", checkbox: "Checkbox", radio: "Radio button", dropdown: "Dropdown",
  number: "Number", phone: "Phone", multiple: "Multiple choice", image: "Image", stamp: "Stamp", file: "File" };
/** Kinds that need a list of options. */
export const OPTION_KINDS: FieldKind[] = ["dropdown", "multiple"];

/** Converts any browser-readable image file to an 8-bit PNG data URL no larger than `max` px (the PDF stamper accepts PNG). */
export async function imageToPng(file: File, max = 800): Promise<string> {
  const url = URL.createObjectURL(file);
  try {
    const img = await new Promise<HTMLImageElement>((ok, bad) => { const i = new Image(); i.onload = () => ok(i); i.onerror = () => bad(new Error("That file isn't an image we can read")); i.src = url; });
    const k = Math.min(1, max / Math.max(img.naturalWidth, img.naturalHeight)); const c = document.createElement("canvas");
    c.width = Math.max(1, Math.round(img.naturalWidth * k)); c.height = Math.max(1, Math.round(img.naturalHeight * k));
    c.getContext("2d")!.drawImage(img, 0, 0, c.width, c.height); return c.toDataURL("image/png");
  } finally { URL.revokeObjectURL(url); }
}
export const RECIPIENT_COLORS = ["#2f6fdb", "#c2410c", "#0f766e", "#7c3aed", "#b91c1c", "#a16207", "#0369a1", "#be185d"];
export const clamp01 = (v: number) => Math.min(1, Math.max(0, v));
export const uid = () => (globalThis.crypto?.randomUUID?.() ?? `f${Date.now()}${Math.random().toString(16).slice(2)}`);
