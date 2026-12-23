"use client";
import { useEffect, useRef, useState } from "react";
import { Plus, Star, Trash2, Upload } from "lucide-react";
import { api } from "@/lib/api";
import { useApi, PageHead, Loading, Field, useToast, FormModal } from "@/components/ui";

const PALETTES: [string, Record<string, string>][] = [
  ["Forest", { primary_color: "#1f3a2e", accent_color: "#c8a24a", text_color: "#1b1d1c", background_color: "#f4f2ee" }],
  ["Ocean", { primary_color: "#0f4c81", accent_color: "#f2a900", text_color: "#14213d", background_color: "#eef3f8" }],
  ["Plum", { primary_color: "#5b2a86", accent_color: "#f25f5c", text_color: "#231942", background_color: "#f5f0fa" }],
  ["Charcoal", { primary_color: "#222831", accent_color: "#00adb5", text_color: "#222831", background_color: "#f2f2f2" }],
  ["Terracotta", { primary_color: "#b5523b", accent_color: "#2a9d8f", text_color: "#2b2118", background_color: "#faf3ee" }],
  ["Mint", { primary_color: "#0b7a75", accent_color: "#ff8c42", text_color: "#19323c", background_color: "#eef8f6" }],
];
const SOCIAL = [["website", "Website"], ["linkedin", "LinkedIn"], ["x", "X"], ["facebook", "Facebook"], ["instagram", "Instagram"], ["youtube", "YouTube"]];
const SAMPLE = { blocks: [
  { id: "h", type: "heading", props: { text: "Your brand, every email", level: 1 } },
  { id: "t", type: "text", props: { content: { type: "doc", content: [{ type: "paragraph", content: [{ type: "text", text: "Hi {{first_name}}, this preview uses your logo, colours, fonts, button style and footer. Campaigns, signing requests and reminders all follow your default kit." }] }] } } },
  { id: "b", type: "button", props: { label: "Primary button", url: "https://example.com" } },
  { id: "b2", type: "button", props: { label: "Accent button", url: "https://example.com", style: "accent" } },
  { id: "s", type: "social", props: { align: "center" } }] };

export default function Brand() {
  const toast = useToast();
  const { data: kits, reload } = useApi<any[]>("/brand-kits");
  const { data: th } = useApi<any>("/email-themes");
  const [sel, setSel] = useState<string | null>(null); const [k, setK] = useState<any>(null); const [newKit, setNewKit] = useState(false);
  const [html, setHtml] = useState(""); const [saving, setSaving] = useState("");
  const dirty = useRef<any>({}); const timer = useRef<any>(null);
  useEffect(() => { if (kits && !sel) setSel(kits.find(x => x.is_default)?.id || kits[0]?.id); }, [kits, sel]);
  useEffect(() => { if (sel && kits) setK(kits.find(x => x.id === sel) || null); }, [sel, kits]);
  const refreshPreview = async (kit: any) => { try { const r = await api("/email-campaigns/preview", { body: { design: SAMPLE, theme: kit.email_theme, brand_kit_id: kit.id, subject: "Preview", preheader: "" } }); setHtml(r.html); } catch {} };
  useEffect(() => { if (k?.id) refreshPreview(k); }, [k?.id]); // eslint-disable-line react-hooks/exhaustive-deps
  const save = async () => {
    const body = dirty.current; dirty.current = {}; if (!k || !Object.keys(body).length) return;
    setSaving("Saving…");
    try { const v = await api(`/brand-kits/${k.id}`, { method: "PUT", body }); setSaving("Saved"); refreshPreview(v); reload(); }
    catch (e: any) { setSaving(""); toast(e.message, true); }
  };
  const set = (p: any) => { setK((cur: any) => ({ ...cur, ...p })); dirty.current = { ...dirty.current, ...p }; clearTimeout(timer.current); timer.current = setTimeout(save, 600); };
  const upload = async (f: File) => { const fd = new FormData(); fd.append("file", f); try { const v = await api(`/brand-kits/${k.id}/logo`, { body: fd }); setK(v); refreshPreview(v); reload(); toast("Logo uploaded"); } catch (e: any) { toast(e.message, true); } };
  if (!kits || !k) return <div className="page"><PageHead title="Brand kit" /><Loading /></div>;
  const color = (key: string, label: string) => <div className="brand-swatch"><input type="color" aria-label={`${label} picker`} value={k[key]} onChange={e => set({ [key]: e.target.value })} />
    <Field label={label}><input className="input sm" data-testid={`kit-${key}`} value={k[key]} onChange={e => { const v = e.target.value; setK((c: any) => ({ ...c, [key]: v })); if (/^#[0-9a-fA-F]{6}$/.test(v)) set({ [key]: v }); }} /></Field></div>;
  return <div className="page wide">
    <PageHead title="Brand kit" sub="Logo, colours, fonts and footer for every email, signing page and PDF. Your default kit brands everything; extra kits suit sub-brands."
      actions={<><span className="tiny faint" data-testid="kit-save">{saving}</span><button className="btn" onClick={() => setNewKit(true)}><Plus size={14} /> New kit</button></>} />
    <div className="toolbar">
      <div className="seg">{kits.map(x => <button key={x.id} className={x.id === k.id ? "on" : ""} onClick={() => setSel(x.id)}>{x.name}{x.is_default ? " ★" : ""}</button>)}</div>
      {!k.is_default && <><button className="btn sm" onClick={async () => { await api(`/brand-kits/${k.id}/default`, { body: {} }); toast("Default kit updated"); reload(); }}><Star size={13} /> Make default</button>
        <button className="btn sm ghost danger" onClick={async () => { if (!confirm(`Delete ${k.name}?`)) return; await api(`/brand-kits/${k.id}`, { method: "DELETE" }); setSel(null); reload(); }}><Trash2 size={13} /> Delete</button></>}
    </div>
    <div className="grid-2" style={{ alignItems: "start" }}>
      <div className="col">
        <div className="panel panel-body col">
          <div className="panel-title">Identity</div>
          <Field label="Brand name"><input className="input" value={k.name} onChange={e => set({ name: e.target.value })} /></Field>
          <Field label="Logo" hint="PNG, JPEG or GIF up to 1 MB (email apps do not show SVG). Or paste an https address.">
            <div className="row" style={{ gap: 8, flexWrap: "wrap" }}>
              {k.logo_url && <img src={k.logo_url} alt="Current logo" style={{ maxHeight: 40, maxWidth: 160, border: "1px solid var(--line)", borderRadius: 6, padding: 4, background: "#fff" }} />}
              <label className="btn sm"><Upload size={13} /> Upload<input type="file" hidden accept="image/png,image/jpeg,image/gif" data-testid="kit-logo-file" onChange={e => { const f = e.target.files?.[0]; e.target.value = ""; if (f) upload(f); }} /></label>
              <input className="input sm" style={{ flex: 1, minWidth: 180 }} placeholder="https://…/logo.png" value={k.logo_url || ""} onChange={e => { const v = e.target.value; setK((c: any) => ({ ...c, logo_url: v })); if (!v || v.startsWith("https://")) set({ logo_url: v }); }} />
            </div></Field>
          <Field label={`Logo width ${k.logo_width}px`}><input type="range" min={60} max={300} step={10} value={k.logo_width} onChange={e => set({ logo_width: Number(e.target.value) })} /></Field>
        </div>
        <div className="panel panel-body col">
          <div className="row between"><div className="panel-title">Colours</div>
            <div className="row" style={{ gap: 4, flexWrap: "wrap" }}>{PALETTES.map(([n, p]) => <button key={n} type="button" className="chip" title={`Use the ${n} palette`} onClick={() => set(p)}><span style={{ width: 10, height: 10, borderRadius: 3, background: p.primary_color }} /><span style={{ width: 10, height: 10, borderRadius: 3, background: p.accent_color }} />{n}</button>)}</div></div>
          <div className="brand-swatches">{color("primary_color", "Primary")}{color("accent_color", "Accent")}{color("text_color", "Text")}{color("background_color", "Email background")}</div>
        </div>
        <div className="panel panel-body col">
          <div className="panel-title">Type & buttons</div>
          <Field label="Body font"><select className="select" value={k.font_family} onChange={e => set({ font_family: e.target.value })}>{(th?.fonts || [k.font_family]).map((f: string) => <option key={f} value={f}>{f.split(",")[0].replace(/'/g, "")}</option>)}</select></Field>
          <Field label="Heading font"><select className="select" value={k.heading_font} onChange={e => set({ heading_font: e.target.value })}>{(th?.fonts || [k.heading_font]).map((f: string) => <option key={f} value={f}>{f.split(",")[0].replace(/'/g, "")}</option>)}</select></Field>
          <Field label={`Button corners ${k.button_radius}px`}><input type="range" min={0} max={30} value={k.button_radius} onChange={e => set({ button_radius: Number(e.target.value) })} /></Field>
          <Field label="Default email theme"><div className="theme-grid">{(th?.themes || []).map((t: any) => <button type="button" key={t.id} className={`theme-card${k.email_theme === t.id ? " on" : ""}`} onClick={() => { set({ email_theme: t.id }); }}><strong>{t.name}</strong><span className="tiny muted">{t.description}</span></button>)}</div></Field>
        </div>
        <div className="panel panel-body col">
          <div className="panel-title">Footer</div>
          <Field label="Postal address" hint="Required in marketing emails (CAN-SPAM, ePrivacy guidance)."><textarea className="textarea" rows={3} data-testid="kit-address" value={k.company_address} onChange={e => set({ company_address: e.target.value })} /></Field>
          <Field label="Footer text"><textarea className="textarea" rows={2} value={k.footer_text} placeholder="You're receiving this because you're a customer of …" onChange={e => set({ footer_text: e.target.value })} /></Field>
          <div className="grid-2">{SOCIAL.map(([key, label]) => <Field key={key} label={label}><input className="input sm" placeholder="https://" value={k.social?.[key] || ""} onChange={e => { const social = { ...(k.social || {}), [key]: e.target.value }; setK((c: any) => ({ ...c, social })); if (!e.target.value || e.target.value.startsWith("https://")) set({ social }); }} /></Field>)}</div>
        </div>
      </div>
      <div className="panel panel-body" style={{ position: "sticky", top: 12 }}>
        <div className="row between mb-8"><div className="panel-title">Preview</div><span className="tiny faint">{th?.themes?.find((t: any) => t.id === k.email_theme)?.name} theme</span></div>
        <div className="eb-frame-wrap"><iframe title="Brand preview" data-testid="kit-preview" sandbox="" srcDoc={html} style={{ height: 640 }} /></div>
      </div>
    </div>
    {newKit && <FormModal title="New brand kit" fields={[{ key: "name", label: "Name", required: true }]} onClose={() => setNewKit(false)} onSubmit={async v => { const n = await api("/brand-kits", { body: { name: v.name } }); await reload(); setSel(n.id); }} />}
  </div>;
}
