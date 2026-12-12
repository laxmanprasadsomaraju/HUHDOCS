"use client";
import { useState } from "react";
import { Plus, BookOpen } from "lucide-react";
import { api, money } from "@/lib/api";
import { useApi, PageHead, Loading, Empty, Modal, Field, useToast, FormModal } from "@/components/ui";

export default function Products() {
  const toast = useToast(); const [q, setQ] = useState(""); const [modal, setModal] = useState<string | null>(null);
  const { data, loading, reload } = useApi<any[]>(`/products?q=${encodeURIComponent(q)}`, [q]);
  const { data: books, reload: reloadBooks } = useApi<any[]>("/price-books");
  return <div className="page">
    <PageHead title="Product Catalogue" sub="Products, services and price books feed the quote engine. Prices are never entered on quotes." actions={<><input className="input" style={{ width: 200 }} placeholder="Search SKU or name" value={q} onChange={e => setQ(e.target.value)} /><a className="btn" href="/api/v1/products/export.csv">Export CSV</a><button className="btn" onClick={() => setModal("book")}><BookOpen /> New price book</button><button className="btn primary" onClick={() => setModal("product")}><Plus /> New product</button></>} />
    <div className="split">
      {loading ? <Loading /> : (data || []).length === 0 ? <div className="panel"><Empty title="No products yet" /></div> :
        <div className="table-wrap"><table className="t"><thead><tr><th>SKU</th><th>Product</th><th>Category</th><th>Charge</th><th>Model</th><th className="r">List price</th><th className="r">Unit cost</th><th className="r">Tax</th></tr></thead>
          <tbody>{(data || []).map(p => <tr key={p.id} style={{ opacity: p.active ? 1 : .5 }}><td className="mono">{p.sku}</td><td style={{ fontWeight: 500 }}>{p.name}{p.requires_skus?.length > 0 && <div className="tiny faint">requires {p.requires_skus.join(", ")}</div>}{p.bundle_skus?.length > 0 && <div className="tiny faint">bundles {p.bundle_skus.join(", ")}</div>}</td><td>{p.category}</td>
            <td><span className="tag">{p.charge_type.replace("_", "-")}{p.charge_type === "recurring" && ` / ${p.billing_period_months === 12 ? "yr" : p.billing_period_months === 1 ? "mo" : p.billing_period_months + "mo"}`}</span></td><td className="small">{p.pricing_model}{p.tiers?.length > 0 && <div className="tiny faint">{p.tiers.length} tiers</div>}</td>
            <td className="r num">{p.pricing_model === "flat" ? money(p.list_price) : "tiered"}</td><td className="r num muted">{money(p.unit_cost)}</td><td className="r num muted">{(parseFloat(p.tax_rate) * 100).toFixed(1)}%</td></tr>)}</tbody></table></div>}
      <div className="panel"><div className="panel-head"><span className="panel-title">Price books</span></div>{(books || []).map(b => <div key={b.id} className="cmdk-item"><div className="grow"><div style={{ fontWeight: 500 }}>{b.name}</div><div className="tiny muted">{b.currency} · {b.entries} entries{b.company_name && ` · customer: ${b.company_name}`}</div></div>{b.is_default && <span className="badge b-ok plain">default</span>}</div>)}
        <div className="panel-body tiny muted">Precedence: customer-specific book → selected book → default book.</div></div>
    </div>
    {modal === "product" && <ProductModal onClose={() => setModal(null)} onDone={() => { toast("Product created"); reload(); }} />}
    {modal === "book" && <FormModal title="New price book" fields={[{ key: "name", label: "Name", required: true }, { key: "currency", label: "Currency (ISO 4217)" }]} onClose={() => setModal(null)} onSubmit={async v => { await api("/price-books", { body: v }); reloadBooks(); }} />}
  </div>;
}

function ProductModal({ onClose, onDone }: { onClose: () => void; onDone: () => void }) {
  const [p, setP] = useState<any>({ sku: "", name: "", category: "Software", charge_type: "recurring", billing_period_months: 1, pricing_model: "flat", unit_price: "", unit_cost: "", tax_rate: "0.23", tiers: [{ up_to: "10", unit_price: "" }, { up_to: null, unit_price: "" }] });
  const [err, setErr] = useState<string | null>(null); const set = (k: string, v: any) => setP({ ...p, [k]: v });
  const save = async () => { try { await api("/products", { body: { ...p, tiers: p.pricing_model === "flat" ? [] : p.tiers, requires_skus: p.requires ? p.requires.split(",").map((s: string) => s.trim()) : [] } }); onDone(); onClose(); } catch (e: any) { setErr(e.message); } };
  return <Modal title="New product" onClose={onClose} footer={<><button className="btn" onClick={onClose}>Cancel</button><button className="btn primary" onClick={save}>Create</button></>}>
    {err && <div className="error-box mb-16">{err}</div>}
    <div className="grid g2"><Field label="SKU *"><input className="input mono" value={p.sku} onChange={e => set("sku", e.target.value)} /></Field><Field label="Name *"><input className="input" value={p.name} onChange={e => set("name", e.target.value)} /></Field>
      <Field label="Category"><input className="input" value={p.category} onChange={e => set("category", e.target.value)} /></Field>
      <Field label="Charge type"><select className="select" value={p.charge_type} onChange={e => set("charge_type", e.target.value)}><option value="one_time">One-time</option><option value="recurring">Recurring</option><option value="usage">Usage-based</option></select></Field>
      {p.charge_type !== "one_time" && <Field label="Billing period"><select className="select" value={p.billing_period_months} onChange={e => set("billing_period_months", +e.target.value)}><option value={1}>Monthly</option><option value={3}>Quarterly</option><option value={12}>Annual</option></select></Field>}
      <Field label="Pricing model"><select className="select" value={p.pricing_model} onChange={e => set("pricing_model", e.target.value)}><option value="flat">Flat per unit</option><option value="tiered">Tiered (graduated)</option><option value="volume">Volume (all units at tier price)</option></select></Field>
      {p.pricing_model === "flat" && <Field label="List price (€)"><input className="input num" value={p.unit_price} onChange={e => set("unit_price", e.target.value)} /></Field>}
      <Field label="Unit cost (€)" hint="Used for margin controls"><input className="input num" value={p.unit_cost} onChange={e => set("unit_cost", e.target.value)} /></Field>
      <Field label="Tax rate" hint="e.g. 0.23 for 23% VAT"><input className="input num" value={p.tax_rate} onChange={e => set("tax_rate", e.target.value)} /></Field>
      <Field label="Requires SKUs" hint="Comma separated dependencies"><input className="input" value={p.requires || ""} onChange={e => set("requires", e.target.value)} /></Field></div>
    {p.pricing_model !== "flat" && <div><div className="label">Tiers</div>{p.tiers.map((t: any, i: number) => <div key={i} className="row mb-8"><span className="small muted" style={{ width: 60 }}>up to</span><input className="input" placeholder="∞" value={t.up_to ?? ""} onChange={e => set("tiers", p.tiers.map((x: any, j: number) => j === i ? { ...x, up_to: e.target.value || null } : x))} /><span className="small muted">€/unit</span><input className="input" value={t.unit_price} onChange={e => set("tiers", p.tiers.map((x: any, j: number) => j === i ? { ...x, unit_price: e.target.value } : x))} /></div>)}<button className="btn sm" onClick={() => set("tiers", [...p.tiers.slice(0, -1), { up_to: "", unit_price: "" }, p.tiers[p.tiers.length - 1]])}>Add tier</button></div>}
  </Modal>;
}
