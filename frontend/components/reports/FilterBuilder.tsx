"use client";
// Nested AND/OR filter groups for the report builder. Produces the JSON tree the backend
// compiles with whitelisted fields and bound values (backend/src/reportexpr.rs).
export type Cond = { field: string; op: string; value?: any };
export type Group = { op: "and" | "or"; not?: boolean; conditions: (Cond | Group)[] };
const OPS = [["eq", "is"], ["neq", "is not"], ["contains", "contains"], ["starts_with", "starts with"], ["in", "is one of"], ["gt", ">"], ["gte", "≥"], ["lt", "<"], ["lte", "≤"], ["is_empty", "is empty"], ["not_empty", "is not empty"]];
const isGroup = (x: any): x is Group => Array.isArray(x?.conditions);

export function FilterBuilder({ value, fields, onChange, depth = 0 }: { value: Group; fields: string[]; onChange: (g: Group) => void; depth?: number }) {
  const set = (i: number, c: Cond | Group | null) => onChange({ ...value, conditions: c === null ? value.conditions.filter((_, j) => j !== i) : value.conditions.map((x, j) => j === i ? c : x) });
  return <div className="fgroup" style={{ marginLeft: depth ? 14 : 0 }} data-testid={`filter-group-${depth}`}>
    <div className="row gap-4 mb-8"><span className="tiny muted">Match</span>
      <select className="select xs" aria-label="Group operator" value={value.op} onChange={e => onChange({ ...value, op: e.target.value as any })}><option value="and">all (AND)</option><option value="or">any (OR)</option></select>
      <label className="tiny row gap-4"><input type="checkbox" checked={!!value.not} onChange={e => onChange({ ...value, not: e.target.checked })} /> NOT</label></div>
    {value.conditions.map((c, i) => isGroup(c) ? <div key={i} className="row" style={{ alignItems: "flex-start" }}><FilterBuilder value={c} fields={fields} depth={depth + 1} onChange={g => set(i, g)} /><button className="btn xs ghost" aria-label="Remove group" onClick={() => set(i, null)}>✕</button></div> :
      <div key={i} className="row gap-4 mb-8">
        <select className="select xs" aria-label="Filter field" value={c.field} onChange={e => set(i, { ...c, field: e.target.value })}>{fields.map(f => <option key={f}>{f}</option>)}</select>
        <select className="select xs" aria-label="Filter operator" value={c.op} onChange={e => set(i, { ...c, op: e.target.value })}>{OPS.map(([k, l]) => <option key={k} value={k}>{l}</option>)}</select>
        {!["is_empty", "not_empty"].includes(c.op) && <input className="input xs" aria-label="Filter value" value={c.value ?? ""} onChange={e => set(i, { ...c, value: e.target.value })} placeholder={c.op === "in" ? "a, b, c" : "value"} style={{ width: 150 }} />}
        <button className="btn xs ghost" aria-label="Remove condition" onClick={() => set(i, null)}>✕</button></div>)}
    <div className="row gap-4"><button className="btn xs" onClick={() => onChange({ ...value, conditions: [...value.conditions, { field: fields[0], op: "eq", value: "" }] })}>+ Condition</button>
      {depth < 3 && <button className="btn xs" onClick={() => onChange({ ...value, conditions: [...value.conditions, { op: value.op === "and" ? "or" : "and", conditions: [{ field: fields[0], op: "eq", value: "" }] }] })}>+ Group</button>}</div>
  </div>;
}
/** Remove empty-value conditions so a half-filled builder still runs. */
export function cleanFilter(g: Group): Group | null {
  const c = g.conditions.map(x => isGroup(x) ? cleanFilter(x) : (["is_empty", "not_empty"].includes(x.op) || String(x.value ?? "").trim() ? (x.op === "in" ? { ...x, value: String(x.value).split(",").map(s => s.trim()).filter(Boolean) } : x) : null)).filter(Boolean) as any[];
  return c.length ? { ...g, conditions: c } : null;
}
