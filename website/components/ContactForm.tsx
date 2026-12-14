"use client";
import { useRef, useState, type FormEvent } from "react";
import { CONTACT_EMAIL, CONTACT_EMAIL_IS_PLACEHOLDER, CONTACT_ENDPOINT } from "@/lib/site";

type Kind = "demo" | "contact";
type State =
  | { s: "idle" }
  | { s: "sending" }
  | { s: "sent" }
  | { s: "error"; why: "http" | "network"; detail: string };

export function ContactForm({ initialKind = "contact" }: { initialKind?: Kind }) {
  const [kind, setKind] = useState<Kind>(initialKind);
  const [st, setSt] = useState<State>({ s: "idle" });
  const [values, setValues] = useState({ name: "", email: "", company: "", message: "" });
  const statusRef = useRef<HTMLDivElement>(null);
  const set = (k: keyof typeof values) => (e: { target: { value: string } }) => setValues((v) => ({ ...v, [k]: e.target.value }));

  const mailto = () => {
    const subject = kind === "demo" ? "Demo request" : "Enquiry";
    const body = `Name: ${values.name}\nEmail: ${values.email}\nCompany: ${values.company}\n\n${values.message}`;
    return `mailto:${CONTACT_EMAIL}?subject=${encodeURIComponent(`Wigmore Doc — ${subject}`)}&body=${encodeURIComponent(body)}`;
  };

  async function submit(e: FormEvent) {
    e.preventDefault();
    setSt({ s: "sending" });
    const ctrl = new AbortController();
    const timer = setTimeout(() => ctrl.abort(), 15000);
    try {
      const res = await fetch(CONTACT_ENDPOINT, {
        method: "POST",
        headers: { "Content-Type": "application/json", Accept: "application/json" },
        body: JSON.stringify({ kind, name: values.name.trim(), email: values.email.trim(), company: values.company.trim(), message: values.message.trim() }),
        signal: ctrl.signal,
      });
      if (res.ok) {
        setSt({ s: "sent" });
        setValues({ name: "", email: "", company: "", message: "" });
      } else {
        let detail = `The server responded with status ${res.status}.`;
        try { const j = await res.json(); const m = j?.error?.message ?? j?.error ?? j?.message; if (typeof m === "string" && m) detail = m; } catch { /* not JSON */ }
        setSt({ s: "error", why: "http", detail });
      }
    } catch {
      setSt({ s: "error", why: "network", detail: "We could not reach our server." });
    } finally {
      clearTimeout(timer);
      requestAnimationFrame(() => statusRef.current?.focus());
    }
  }

  const sending = st.s === "sending";
  return (
    <form className="form" onSubmit={submit} noValidate={false} aria-describedby="form-note" data-testid="contact-form">
      <fieldset className="field radio-row" style={{ display: "block" }}>
        <legend>What can we help with?</legend>
        <div className="radio-row">
          <label><input type="radio" name="kind" value="demo" checked={kind === "demo"} onChange={() => setKind("demo")} /> Book a demo</label>
          <label><input type="radio" name="kind" value="contact" checked={kind === "contact"} onChange={() => setKind("contact")} /> General question</label>
        </div>
      </fieldset>
      <div className="field"><label htmlFor="cf-name">Your name</label><input id="cf-name" className="input" name="name" autoComplete="name" required value={values.name} onChange={set("name")} /></div>
      <div className="field"><label htmlFor="cf-email">Work email</label><input id="cf-email" className="input" name="email" type="email" autoComplete="email" required value={values.email} onChange={set("email")} /></div>
      <div className="field"><label htmlFor="cf-company">Company <span className="muted" style={{ fontWeight: 400 }}>(optional)</span></label><input id="cf-company" className="input" name="company" autoComplete="organization" value={values.company} onChange={set("company")} /></div>
      <div className="field">
        <label htmlFor="cf-message">{kind === "demo" ? "What would you like to see?" : "Your message"}</label>
        <textarea id="cf-message" className="textarea" name="message" required={kind === "contact"} value={values.message} onChange={set("message")} aria-describedby="cf-message-hint" />
        <div id="cf-message-hint" className="hint">{kind === "demo" ? "For example: your team size, how you quote today, and the tools you use." : "Please don’t include passwords or payment details."}</div>
      </div>
      <div className="btn-row">
        <button type="submit" className="btn primary" disabled={sending}>{sending ? "Sending…" : kind === "demo" ? "Request a demo" : "Send message"}</button>
      </div>
      <p id="form-note" className="tiny muted mb-0">We use these details only to reply to you. See the <a href="/privacy/">privacy notice</a> (draft).</p>

      <div ref={statusRef} tabIndex={-1} role={st.s === "error" ? "alert" : "status"} aria-live="polite" data-testid="form-status">
        {st.s === "sent" && (
          <div className="notice ok form-status" data-state="success"><p><strong>Thank you — your {kind === "demo" ? "demo request" : "message"} has been received.</strong> We will reply by email.</p></div>
        )}
        {st.s === "error" && (
          <div className="notice bad form-status" data-state="error">
            <p><strong>Your {kind === "demo" ? "request" : "message"} was not sent.</strong> {st.detail}</p>
            <p>Please try again, or email us at <a href={mailto()}>{CONTACT_EMAIL}</a>{CONTACT_EMAIL_IS_PLACEHOLDER && <span className="placeholder-tag">Placeholder — to be configured</span>}. Your text is still in the form.</p>
          </div>
        )}
      </div>
    </form>
  );
}
