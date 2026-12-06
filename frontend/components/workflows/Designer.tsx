"use client";
// Visual workflow designer on React Flow (@xyflow/react, MIT).
// The canvas is a direct view of the executable definition: each node is a step, edges are
// `next` / `on_true` / `on_false`. Saving produces {start, steps[]} which the Rust executor runs
// (with versioning, retries, idempotency, cancellation and test mode).
import "@xyflow/react/dist/style.css";
import { useCallback, useMemo, useState } from "react";
import { ReactFlow, Background, Controls, MiniMap, Handle, Position, addEdge, useNodesState, useEdgesState, type Connection, type Edge, type Node, type NodeProps } from "@xyflow/react";
import { api } from "@/lib/api";
import { Field, Modal, Status, useToast } from "@/components/ui";

export const CONFIG: Record<string, string[]> = { send_email: ["to", "subject", "body"], create_task: ["title"], generate_document: ["template_id", "title"], send_document: ["document_id", "recipient_email", "recipient_name"], request_approval: ["subject_type", "subject_id"], send_reminder: ["document_id"], send_webhook: ["url"], update_crm: ["provider", "contact_email"], generate_invoice: ["quote_id"], create_renewal: ["contract_id"], delay: ["seconds"], condition: ["field", "op", "value"], ai_action: ["document_id", "task"] };
export const LABEL: Record<string, string> = { condition: "Condition / branch", delay: "Delay", generate_document: "Generate document", send_document: "Request signature", request_approval: "Approval", send_reminder: "Signing reminder", update_crm: "Update CRM", send_email: "Send email", send_webhook: "Call webhook", create_task: "Create task", generate_invoice: "Payment / invoice", create_renewal: "Create renewal", ai_action: "AI action (authorised)" };
const GROUP: Record<string, string> = { condition: "Logic", delay: "Logic", request_approval: "People", create_task: "People", send_email: "Messages", send_reminder: "Messages", send_webhook: "Integrations", update_crm: "Integrations", generate_document: "Documents", send_document: "Documents", generate_invoice: "Payments", create_renewal: "Contracts", ai_action: "AI" };

type StepData = { type: string; config: Record<string, any>; status?: string };

function StepNode({ data, selected }: NodeProps<Node<StepData>>) {
  const cond = data.type === "condition";
  return <div className={`wf-node ${selected ? "sel" : ""} ${data.status ? "run-" + data.status : ""}`} data-testid={`wf-node-${data.type}`}>
    <Handle type="target" position={Position.Top} />
    <div className="wf-k">{GROUP[data.type] || "Step"}</div><div className="wf-t">{LABEL[data.type] || data.type}</div>
    <div className="wf-s">{Object.entries(data.config || {}).filter(([, v]) => v !== "" && v != null).slice(0, 2).map(([k, v]) => `${k}: ${String(v).slice(0, 24)}`).join(" · ") || "Not configured"}</div>
    {cond ? <><Handle type="source" id="true" position={Position.Bottom} style={{ left: "30%", background: "#1a7f37" }} /><Handle type="source" id="false" position={Position.Bottom} style={{ left: "70%", background: "#cf222e" }} /><div className="wf-branches"><span>true</span><span>false</span></div></>
      : <Handle type="source" id="next" position={Position.Bottom} />}
  </div>;
}
function TriggerNode({ data }: NodeProps<Node<{ trigger: string }>>) {
  return <div className="wf-node trigger" data-testid="wf-trigger"><div className="wf-k">Trigger</div><div className="wf-t">{data.trigger}</div><Handle type="source" id="next" position={Position.Bottom} /></div>;
}
const nodeTypes = { step: StepNode, trigger: TriggerNode };

export function toGraph(wf: any): { nodes: Node[]; edges: Edge[] } {
  const steps: any[] = wf.definition?.steps || [];
  const start = wf.definition?.start || steps[0]?.id;
  const nodes: Node[] = [{ id: "__trigger", type: "trigger", position: { x: 220, y: 0 }, data: { trigger: wf.trigger }, deletable: false }];
  steps.forEach((s, i) => nodes.push({ id: s.id, type: "step", position: s.position || { x: 220, y: 120 + i * 120 }, data: { type: s.type, config: s.config || {} } }));
  const edges: Edge[] = [];
  if (start) edges.push({ id: `__trigger-${start}`, source: "__trigger", sourceHandle: "next", target: start });
  for (const s of steps) {
    if (s.next) edges.push({ id: `${s.id}-next-${s.next}`, source: s.id, sourceHandle: "next", target: s.next });
    if (s.on_true) edges.push({ id: `${s.id}-true-${s.on_true}`, source: s.id, sourceHandle: "true", target: s.on_true, label: "true", style: { stroke: "#1a7f37" } });
    if (s.on_false) edges.push({ id: `${s.id}-false-${s.on_false}`, source: s.id, sourceHandle: "false", target: s.on_false, label: "false", style: { stroke: "#cf222e" } });
  }
  return { nodes, edges };
}

/** Graph → executable definition; returns validation errors the user can fix before saving. */
export function toDefinition(nodes: Node[], edges: Edge[]): { definition: any; errors: string[] } {
  const errors: string[] = [];
  const steps = nodes.filter(n => n.type === "step");
  const out = (id: string, h: string) => edges.filter(e => e.source === id && (e.sourceHandle || "next") === h).map(e => e.target);
  const startT = out("__trigger", "next");
  if (steps.length === 0) errors.push("Add at least one step.");
  if (startT.length !== 1 && steps.length) errors.push("Connect the trigger to exactly one first step.");
  const def = { start: startT[0], steps: steps.map(n => {
    const d = n.data as StepData; const s: any = { id: n.id, type: d.type, config: d.config || {}, position: { x: Math.round(n.position.x), y: Math.round(n.position.y) } };
    for (const h of d.type === "condition" ? ["true", "false"] : ["next"]) {
      const t = out(n.id, h); if (t.length > 1) errors.push(`${LABEL[d.type]} has more than one "${h}" connection.`);
      if (t[0]) s[h === "next" ? "next" : h === "true" ? "on_true" : "on_false"] = t[0];
    }
    if (d.type === "condition" && (!s.on_true && !s.on_false)) errors.push("A condition needs at least one branch.");
    for (const k of CONFIG[d.type] || []) if (["to", "url", "field", "seconds", "title"].includes(k) && !String(d.config?.[k] ?? "").trim()) errors.push(`${LABEL[d.type]}: "${k}" is required.`);
    if (d.type === "ai_action") s.config = { ...s.config, authorised: true };
    return s; }) };
  const reach = new Set<string>(); const stack = [...startT];
  while (stack.length) { const x = stack.pop()!; if (reach.has(x)) continue; reach.add(x); edges.filter(e => e.source === x).forEach(e => stack.push(e.target)); }
  steps.filter(n => !reach.has(n.id)).forEach(n => errors.push(`${LABEL[(n.data as StepData).type]} is not connected to the flow.`));
  return { definition: def, errors };
}

export function Designer({ wf, cat, onClose, onSaved }: { wf: any; cat: any; onClose: () => void; onSaved: () => void }) {
  const toast = useToast(); const g = useMemo(() => toGraph(wf), [wf.id]);
  const [nodes, setNodes, onNodesChange] = useNodesState(g.nodes); const [edges, setEdges, onEdgesChange] = useEdgesState(g.edges);
  const [name, setName] = useState(wf.name); const [trigger, setTrigger] = useState(wf.trigger); const [active, setActive] = useState(wf.active ?? true);
  const [sel, setSel] = useState<string | null>(null); const [errors, setErrors] = useState<string[]>([]); const [test, setTest] = useState<any>(null); const [busy, setBusy] = useState(false);
  const onConnect = useCallback((c: Connection) => setEdges(es => addEdge({ ...c, id: `${c.source}-${c.sourceHandle}-${c.target}`, label: c.sourceHandle === "true" || c.sourceHandle === "false" ? c.sourceHandle : undefined, style: c.sourceHandle === "true" ? { stroke: "#1a7f37" } : c.sourceHandle === "false" ? { stroke: "#cf222e" } : undefined }, es.filter(e => !(e.source === c.source && (e.sourceHandle || "next") === (c.sourceHandle || "next"))))), []);
  const add = (type: string, pos?: { x: number; y: number }) => { const id = `s${Date.now().toString(36)}`; setNodes(ns => ns.some(n => n.id === id) ? ns : [...ns, { id, type: "step", position: pos || { x: 220 + (ns.length % 3) * 40, y: 120 * ns.length }, data: { type, config: type === "condition" ? { op: "eq" } : {} } }]); setSel(id); };
  const node = nodes.find(n => n.id === sel && n.type === "step"); const nd = node?.data as StepData | undefined;
  const setCfg = (k: string, v: any) => setNodes(ns => ns.map(n => n.id === sel ? { ...n, data: { ...(n.data as any), config: { ...(n.data as any).config, [k]: v } } } : n));
  const save = async () => {
    const { definition, errors } = toDefinition(nodes, edges); setErrors(errors); if (errors.length) return;
    setBusy(true);
    try { if (wf.id) await api(`/workflows/${wf.id}`, { method: "PUT", body: { name, definition, active } }); else await api("/workflows", { body: { name, trigger, definition, active } }); onSaved(); }
    catch (e: any) { setErrors([e.message]); } finally { setBusy(false); } };
  const runTest = async () => {
    if (!wf.id) { setErrors(["Save the workflow before running a test."]); return; }
    const { definition, errors } = toDefinition(nodes, edges); setErrors(errors); if (errors.length) return;
    await api(`/workflows/${wf.id}`, { method: "PUT", body: { name, definition, active } });
    const r: any = await api(`/workflows/${wf.id}/test`, { body: { payload: { document_id: "00000000-0000-0000-0000-000000000000", amount: 1200 } } }); setTest(r);
    const st = new Map<string, string>((r.run?.log || []).map((l: any) => [l.step, l.status]));
    setNodes(ns => ns.map(n => n.type === "step" ? { ...n, data: { ...(n.data as any), status: st.get(n.id) } } : n));
  };
  return <Modal title={wf.id ? `Edit workflow · v${wf.version}` : "New workflow"} wide onClose={onClose} footer={<><span className="small muted grow">Drag steps from the palette, connect handles, click a step to configure it. Test runs simulate external side effects.</span><button className="btn" onClick={runTest}>Test run</button><button className="btn primary" disabled={busy} onClick={save}>Save{wf.id ? ` as v${(wf.version || 0) + 1}` : ""}</button></>}>
    <div className="row gap-8 mb-8"><input className="input" style={{ width: 280 }} value={name} onChange={e => setName(e.target.value)} aria-label="Workflow name" />
      <select className="select" style={{ width: 220 }} value={trigger} disabled={!!wf.id} onChange={e => { setTrigger(e.target.value); setNodes(ns => ns.map(n => n.id === "__trigger" ? { ...n, data: { trigger: e.target.value } } : n)); }} aria-label="Trigger">{cat.triggers.map((t: string) => <option key={t}>{t}</option>)}</select>
      <label className="small row gap-4"><input type="checkbox" checked={active} onChange={e => setActive(e.target.checked)} /> Active</label></div>
    {errors.length > 0 && <div className="error-box mb-8" data-testid="wf-errors">{errors.map((e, i) => <div key={i}>{e}</div>)}</div>}
    <div className="wf-layout">
      <aside className="wf-palette" aria-label="Step palette">{Array.from(new Set(cat.actions.map((a: string) => GROUP[a] || "Other"))).map((grp: any) => <div key={grp}><div className="rail-group">{grp}</div>
        {cat.actions.filter((a: string) => (GROUP[a] || "Other") === grp).map((a: string) => <button key={a} className="wf-pal" draggable onDragStart={e => e.dataTransfer.setData("application/x-wf-step", a)} onClick={() => add(a)}>{LABEL[a] || a}</button>)}</div>)}</aside>
      <div className="wf-canvas" onDragOver={e => e.preventDefault()} onDrop={e => { const t = e.dataTransfer.getData("application/x-wf-step"); if (!t) return; const r = (e.currentTarget as HTMLElement).getBoundingClientRect(); add(t, { x: e.clientX - r.left - 90, y: e.clientY - r.top - 30 }); }}>
        <ReactFlow nodes={nodes} edges={edges} onNodesChange={onNodesChange} onEdgesChange={onEdgesChange} onConnect={onConnect} nodeTypes={nodeTypes} onNodeClick={(_, n) => setSel(n.id)} onPaneClick={() => setSel(null)} fitView deleteKeyCode={["Backspace", "Delete"]}>
          <Background gap={16} /><Controls /><MiniMap pannable zoomable />
        </ReactFlow></div>
      <aside className="wf-props">{nd ? <><div className="panel-title mb-8">{LABEL[nd.type]}</div>
        {(CONFIG[nd.type] || []).map(k => k === "op" ? <Field key={k} label="Operator"><select className="select" value={nd.config.op || "eq"} onChange={e => setCfg("op", e.target.value)}>{["eq", "neq", "gt", "lt", "contains", "exists"].map(o => <option key={o}>{o}</option>)}</select></Field>
          : <Field key={k} label={k}><input className="input" value={nd.config[k] ?? ""} onChange={e => setCfg(k, k === "seconds" ? Number(e.target.value) || "" : e.target.value)} placeholder={k === "field" ? "payload.amount" : k === "to" ? "{{payload.email}}" : ""} /></Field>)}
        {nd.type === "ai_action" && <div className="tiny muted">AI actions require admin authorisation and never change prices or approved terms.</div>}
        <button className="btn sm danger mt-8" onClick={() => { setNodes(ns => ns.filter(n => n.id !== sel)); setEdges(es => es.filter(e => e.source !== sel && e.target !== sel)); setSel(null); }}>Delete step</button></>
        : <div className="small muted">Select a step to configure it.</div>}
        {test && <div className="mt-16" data-testid="wf-test-log"><div className="panel-title mb-8">Test run <Status s={test.run?.status} /></div>{(test.run?.log || []).map((l: any, i: number) => <div key={i} className="tiny" style={{ borderBottom: "1px solid var(--line)", padding: "4px 0" }}><strong>{l.step}</strong> · {l.type} · {l.status}{l.error ? <div style={{ color: "var(--bad)" }}>{l.error}</div> : <div className="mono faint" style={{ wordBreak: "break-all" }}>{JSON.stringify(l.output).slice(0, 140)}</div>}</div>)}</div>}
      </aside>
    </div>
  </Modal>;
}
