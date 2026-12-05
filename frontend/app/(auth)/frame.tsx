export function AuthFrame({ children }: { children: React.ReactNode }) {
  return <div className="auth">
    <div className="auth-art">
      <div className="row"><div className="brand-mark" style={{ background: "#e9efe9", color: "#1f3a2e" }}>W</div><span className="brand-name" style={{ color: "#fff" }}>Wigmore Doc</span></div>
      <div><h1>Proposals, quotes and contracts that close themselves.</h1><p style={{ opacity: .75, maxWidth: 420, marginTop: 16, lineHeight: 1.6 }}>Build documents, price deals with an exact CPQ engine, collect legally-evidenced e-signatures and automate what happens next — all in one workspace, hosted in the EU.</p></div>
      <div className="small" style={{ opacity: .6 }}>A Huhbyte AI product · EU data residency · Tamper-evident audit trails</div>
    </div>
    <div className="auth-form">{children}</div>
  </div>;
}
