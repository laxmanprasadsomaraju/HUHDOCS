"use client";
import { Suspense, useState } from "react";
import { useRouter, useSearchParams } from "next/navigation";
import { api } from "@/lib/api";
import { PageHead, useToast } from "@/components/ui";
import { QuoteBuilder, QuoteReq } from "@/components/QuoteBuilder";
import { GuidedSelling } from "@/components/GuidedSelling";

function NewQuote() {
  const router = useRouter(); const sp = useSearchParams(); const toast = useToast();
  const [q, setQ] = useState<QuoteReq>({ company_id: sp.get("company_id") || undefined, term_months: 12, annual_uplift_pct: "0", tax_mode: "exclusive", quote_discount: {}, items: [] });
  const save = async () => { try { const r: any = await api("/quotes", { body: q }); toast(`Quote ${r.number} created`); router.push(`/quotes/${r.id}`); } catch (e: any) { toast(e.message, true); } };
  return <div className="page"><PageHead title="New quote" sub="Configure products; the server engine prices every change." actions={<button className="btn primary" disabled={!q.items.length} onClick={save}>Save quote</button>} /><GuidedSelling companyId={q.company_id} onApply={items => { setQ({ ...q, items }); toast("Lines added — review below"); }} /><QuoteBuilder value={q} onChange={setQ} /></div>;
}
export default function Page() { return <Suspense><NewQuote /></Suspense>; }
