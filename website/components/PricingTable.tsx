"use client";
import { useState } from "react";
import { addedFeatures, featureLabel, money, pricing } from "@/lib/pricing";
import { TRIAL_URL } from "@/lib/site";

type Billing = "yearly" | "monthly";

export function PricingTable() {
  const [billing, setBilling] = useState<Billing>("yearly");
  const t = pricing.trial;
  return (
    <div>
      <div className="billing-toggle" role="group" aria-label="Billing period">
        <button type="button" aria-pressed={billing === "yearly"} onClick={() => setBilling("yearly")} data-testid="billing-yearly">Billed yearly</button>
        <button type="button" aria-pressed={billing === "monthly"} onClick={() => setBilling("monthly")} data-testid="billing-monthly">Billed monthly</button>
      </div>
      <div className="plans">
        {pricing.plans.map((p, i) => {
          const amount = billing === "yearly" ? p.annual_per_user_month : p.monthly_per_user;
          const isTrial = p.id === t.plan;
          const added = addedFeatures(i);
          return (
            <article key={p.id} className={`plan${p.highlight ? " highlight" : ""}`} aria-labelledby={`plan-${p.id}`} data-testid={`plan-${p.id}`}>
              {p.highlight || isTrial ? <span className="badge b-ok plain plan-tag">{[p.highlight ? "Recommended" : "", isTrial ? `${t.days}-day free trial` : ""].filter(Boolean).join(" · ")}</span> : <span className="plan-tag plan-tag-spacer" aria-hidden="true" />}
              <h3 id={`plan-${p.id}`}>{p.name}</h3>
              <p className="for">{p.for}</p>
              <div className="price">
                <span className="amount" data-testid={`price-${p.id}`}>{money(amount)}</span>
                <span className="unit">per user / month</span>
              </div>
              <p className="price-note" aria-live="polite">
                {billing === "yearly"
                  ? <>Billed yearly: {money(p.annual_per_user_month * 12)} per user per year. Monthly billing: {money(p.monthly_per_user)}.</>
                  : <>Billed monthly. Yearly billing: {money(p.annual_per_user_month)} per user per month.</>}
              </p>
              <p className="small mb-0"><strong>{i === 0 ? "Includes" : `Everything in ${pricing.plans[i - 1].name}, plus`}</strong></p>
              <ul className="checks mt-8">{added.map((f) => <li key={f}>{featureLabel(f)}</li>)}</ul>
              <div className="plan-cta">
                {isTrial
                  ? <a className="btn primary" style={{ width: "100%" }} href={TRIAL_URL} data-testid="trial-cta">Start {t.days}-day free trial</a>
                  : <a className="btn" style={{ width: "100%" }} href="/demo/">Talk to us</a>}
              </div>
            </article>
          );
        })}
      </div>
      <p className="small muted mt-16">Prices in {pricing.currency}, per user per month, excluding VAT. Minimum {pricing.seat_minimum} {pricing.seat_minimum === 1 ? "seat" : "seats"}.</p>
    </div>
  );
}
