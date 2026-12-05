//! Deterministic CPQ calculation engine.
//!
//! All arithmetic uses `rust_decimal::Decimal` (96-bit fixed-point). No binary floating
//! point is used anywhere in this module. The engine is a pure function: identical input
//! always yields identical output, so quotes can be re-verified at any time.
//!
//! ## Calculation policy (authoritative; mirrored in docs/CPQ_CALCULATIONS.md)
//! 1.  Unit prices keep 4 dp. Every monetary *amount* is rounded to 2 dp using
//!     banker's rounding (round-half-to-even) at the end of each step listed below.
//! 2.  Line currency conversion (if line.currency != quote currency) uses `fx_rates`
//!     (units of quote currency per 1 unit of line currency), applied to the unit price
//!     before anything else, then rounded to 4 dp.
//! 3.  List amount per billing period:
//!       flat    = unit_price × qty
//!       tiered  = graduated: each tier's price applies only to the units inside it
//!       volume  = qty × price of the single tier that contains qty
//!     usage lines use `usage_estimate` as qty for forecasting (flagged as estimate).
//! 4.  Discount precedence: (a) line discount (percent OR fixed, fixed capped at the
//!     line amount), then (b) quote discount: percent applies to each line's net;
//!     fixed is allocated pro-rata to line nets, rounding remainder to the largest line.
//!     Amounts never go below zero.
//! 5.  Tax per line: exclusive → tax = round(net × rate); inclusive → the net already
//!     contains tax: tax = net − round(net ÷ (1 + rate)), and net ex-tax = net − tax.
//! 6.  Period totals: subtotal = Σ list, discount = Σ(list − net), tax = Σ tax,
//!     total = Σ net ex-tax + tax.
//! 7.  Recurring monthly equivalent = net ex-tax ÷ billing_period_months (4 dp internal).
//!     MRR = Σ monthly equivalents of recurring lines (usage lines reported separately
//!     as `estimated_usage_mrr`). ARR = MRR × 12.
//! 8.  Contract value with annual uplift u over `term_months` T: for year y = 0..,
//!     months_y = min(12, T − 12y); recurring_value = Σ_y monthly × (1+u)^y × months_y,
//!     plus first-period proration = monthly × `proration_months`.
//! 9.  TCV = one-time net + recurring contract value (ex-tax, excludes usage estimates).
//!     ACV = TCV × 12 ÷ T when T ≥ 12, else TCV.
//! 10. Cost = Σ unit_cost × qty (one-time) + Σ unit_cost × qty ÷ period × T (recurring).
//!     Gross margin % = (TCV − cost) ÷ TCV × 100 (0 when TCV = 0), rounded to 2 dp.
//! 11. Approval is required when any line discount %, or the overall effective discount %,
//!     exceeds `policy.max_discount_pct`; when margin < `policy.min_margin_pct`; or when
//!     TCV > `policy.approval_threshold`.
use rust_decimal::{prelude::*, Decimal, RoundingStrategy};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum ChargeType { OneTime, Recurring, Usage }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum PricingModel { Flat, Tiered, Volume }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum TaxMode { Exclusive, Inclusive }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tier { pub up_to: Option<Decimal>, pub unit_price: Decimal }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Discount { #[serde(default)] pub percent: Option<Decimal>, #[serde(default)] pub fixed: Option<Decimal> }

fn one() -> Decimal { Decimal::ONE }
fn t() -> bool { true }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Line {
    pub sku: String,
    pub name: String,
    pub charge_type: ChargeType,
    #[serde(default = "default_period")] pub billing_period_months: u32,
    #[serde(default = "default_model")] pub pricing_model: PricingModel,
    #[serde(default)] pub unit_price: Decimal,
    #[serde(default)] pub tiers: Vec<Tier>,
    #[serde(default = "one")] pub quantity: Decimal,
    #[serde(default)] pub usage_estimate: Option<Decimal>,
    #[serde(default)] pub unit_cost: Decimal,
    #[serde(default)] pub tax_rate: Decimal,
    #[serde(default)] pub discount: Discount,
    #[serde(default)] pub optional: bool,
    #[serde(default = "t")] pub selected: bool,
    #[serde(default)] pub min_qty: Option<Decimal>,
    #[serde(default)] pub max_qty: Option<Decimal>,
    #[serde(default)] pub requires_skus: Vec<String>,
    /// The recipient may change this line's quantity (within min_qty..=max_qty) on the signing page.
    #[serde(default)] pub recipient_adjustable: bool,
    #[serde(default)] pub currency: Option<String>,
}
fn default_period() -> u32 { 1 }
fn default_model() -> PricingModel { PricingModel::Flat }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Policy {
    #[serde(default)] pub max_discount_pct: Option<Decimal>,
    #[serde(default)] pub min_margin_pct: Option<Decimal>,
    #[serde(default)] pub approval_threshold: Option<Decimal>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuoteInput {
    #[serde(default = "eur")] pub currency: String,
    #[serde(default = "excl")] pub tax_mode: TaxMode,
    #[serde(default = "twelve")] pub term_months: u32,
    #[serde(default)] pub annual_uplift_pct: Decimal,
    #[serde(default)] pub proration_months: Decimal,
    #[serde(default)] pub quote_discount: Discount,
    #[serde(default)] pub fx_rates: HashMap<String, Decimal>,
    /// Percentage (0–100) of the whole payment schedule collected as a deposit on signature.
    #[serde(default)] pub deposit_pct: Decimal,
    #[serde(default)] pub policy: Policy,
    pub lines: Vec<Line>,
}
fn eur() -> String { "EUR".into() }
fn excl() -> TaxMode { TaxMode::Exclusive }
fn twelve() -> u32 { 12 }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LineResult {
    pub sku: String, pub name: String, pub charge_type: ChargeType,
    pub quantity: Decimal, pub effective_unit_price: Decimal,
    pub list_amount: Decimal, pub line_discount: Decimal, pub quote_discount: Decimal,
    pub net_ex_tax: Decimal, pub tax: Decimal, pub total: Decimal,
    pub discount_pct: Decimal, pub monthly_equivalent: Decimal, pub cost: Decimal,
    pub is_estimate: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ScheduleEntry { pub label: String, pub due_month: u32, pub amount_ex_tax: Decimal, pub tax: Decimal, pub amount: Decimal }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct QuoteTotals {
    pub currency: String,
    pub lines: Vec<LineResult>,
    pub subtotal: Decimal, pub discount_total: Decimal, pub net_total: Decimal,
    pub tax_total: Decimal, pub total: Decimal,
    pub tax_breakdown: Vec<(Decimal, Decimal)>,
    pub one_time_revenue: Decimal, pub mrr: Decimal, pub arr: Decimal,
    pub estimated_usage_mrr: Decimal,
    pub tcv: Decimal, pub acv: Decimal, pub total_cost: Decimal,
    pub gross_profit: Decimal, pub gross_margin_pct: Decimal,
    pub effective_discount_pct: Decimal,
    pub requires_approval: bool, pub approval_reasons: Vec<String>,
    pub payment_schedule: Vec<ScheduleEntry>,
    pub engine_version: String,
}

pub const ENGINE_VERSION: &str = "cpq-1.1.0";

pub fn money(d: Decimal) -> Decimal { let mut r = d.round_dp_with_strategy(2, RoundingStrategy::MidpointNearestEven); r.rescale(2); r }
fn unit(d: Decimal) -> Decimal { d.round_dp_with_strategy(4, RoundingStrategy::MidpointNearestEven) }
fn hundred() -> Decimal { Decimal::from(100) }

pub fn tier_amount(model: &PricingModel, flat_price: Decimal, tiers: &[Tier], qty: Decimal) -> Result<Decimal, String> {
    match model {
        PricingModel::Flat => Ok(flat_price * qty),
        PricingModel::Volume => {
            if tiers.is_empty() { return Err("volume pricing requires tiers".into()); }
            let tier = tiers.iter().find(|t| t.up_to.map(|u| qty <= u).unwrap_or(true)).ok_or("quantity exceeds the highest tier")?;
            Ok(tier.unit_price * qty)
        }
        PricingModel::Tiered => {
            if tiers.is_empty() { return Err("tiered pricing requires tiers".into()); }
            let mut remaining = qty; let mut lower = Decimal::ZERO; let mut sum = Decimal::ZERO;
            for t in tiers {
                if remaining <= Decimal::ZERO { break; }
                let cap = t.up_to.map(|u| u - lower).unwrap_or(remaining);
                if cap < Decimal::ZERO { return Err("tiers must be ascending".into()); }
                let take = remaining.min(cap);
                sum += take * t.unit_price; remaining -= take;
                if let Some(u) = t.up_to { lower = u; }
            }
            if remaining > Decimal::ZERO { return Err("quantity exceeds the highest tier".into()); }
            Ok(sum)
        }
    }
}

pub fn calculate(input: &QuoteInput) -> Result<QuoteTotals, String> {
    if input.term_months == 0 { return Err("term_months must be at least 1".into()); }
    if input.annual_uplift_pct < Decimal::ZERO { return Err("annual_uplift_pct cannot be negative".into()); }
    if input.deposit_pct < Decimal::ZERO || input.deposit_pct > hundred() { return Err("deposit_pct must be 0–100".into()); }
    let active: Vec<&Line> = input.lines.iter().filter(|l| !l.optional || l.selected).collect();
    let skus: HashSet<&str> = active.iter().map(|l| l.sku.as_str()).collect();
    for l in &active {
        if l.quantity < Decimal::ZERO { return Err(format!("{}: quantity cannot be negative", l.sku)); }
        if let Some(m) = l.min_qty { if l.quantity < m { return Err(format!("{}: minimum quantity is {}", l.sku, m)); } }
        if let Some(m) = l.max_qty { if l.quantity > m { return Err(format!("{}: maximum quantity is {}", l.sku, m)); } }
        if l.billing_period_months == 0 { return Err(format!("{}: billing period must be ≥ 1 month", l.sku)); }
        if l.tax_rate < Decimal::ZERO || l.tax_rate > Decimal::ONE { return Err(format!("{}: tax_rate must be between 0 and 1", l.sku)); }
        for r in &l.requires_skus { if !skus.contains(r.as_str()) { return Err(format!("{} requires {}", l.sku, r)); } }
        if let Some(p) = l.discount.percent { if p < Decimal::ZERO || p > hundred() { return Err(format!("{}: discount % must be 0–100", l.sku)); } }
    }

    // Step 2–4a: list amounts and line discounts
    struct W { list: Decimal, line_disc: Decimal, net: Decimal, eff_unit: Decimal, qty: Decimal, est: bool }
    let mut work = Vec::with_capacity(active.len());
    for l in &active {
        let fx = match &l.currency { Some(c) if c != &input.currency => *input.fx_rates.get(c).ok_or(format!("missing fx rate for {c}"))?, _ => Decimal::ONE };
        let price = unit(l.unit_price * fx);
        let tiers: Vec<Tier> = l.tiers.iter().map(|t| Tier { up_to: t.up_to, unit_price: unit(t.unit_price * fx) }).collect();
        let (qty, est) = match l.charge_type { ChargeType::Usage => (l.usage_estimate.unwrap_or(l.quantity), true), _ => (l.quantity, false) };
        let list = money(tier_amount(&l.pricing_model, price, &tiers, qty)?);
        let mut ld = Decimal::ZERO;
        if let Some(p) = l.discount.percent { ld = money(list * p / hundred()); }
        if let Some(f) = l.discount.fixed { if f < Decimal::ZERO { return Err("fixed discount cannot be negative".into()); } ld = money(ld + f).min(list); }
        let eff_unit = if qty.is_zero() { Decimal::ZERO } else { unit(list / qty) };
        work.push(W { list, line_disc: ld, net: list - ld, eff_unit, qty, est });
    }
    // Step 4b: quote discount
    let mut qd = vec![Decimal::ZERO; work.len()];
    if let Some(p) = input.quote_discount.percent {
        if p < Decimal::ZERO || p > hundred() { return Err("quote discount % must be 0–100".into()); }
        for (i, w) in work.iter().enumerate() { qd[i] = money(w.net * p / hundred()); }
    }
    if let Some(f) = input.quote_discount.fixed {
        if f < Decimal::ZERO { return Err("fixed discount cannot be negative".into()); }
        let base: Decimal = work.iter().enumerate().map(|(i, w)| w.net - qd[i]).sum();
        let f = money(f).min(base);
        if base > Decimal::ZERO {
            let mut allocated = Decimal::ZERO; let mut largest = 0usize; let mut largest_v = Decimal::MIN;
            for (i, w) in work.iter().enumerate() {
                let rem = w.net - qd[i];
                let share = money(f * rem / base);
                qd[i] += share; allocated += share;
                if rem > largest_v { largest_v = rem; largest = i; }
            }
            qd[largest] += f - allocated;
        }
    }

    let mut lines = Vec::new();
    let (mut subtotal, mut disc, mut net_total, mut tax_total) = (Decimal::ZERO, Decimal::ZERO, Decimal::ZERO, Decimal::ZERO);
    let (mut one_time, mut mrr, mut usage_mrr, mut cost_total, mut recurring_value) = (Decimal::ZERO, Decimal::ZERO, Decimal::ZERO, Decimal::ZERO, Decimal::ZERO);
    let mut tax_map: Vec<(Decimal, Decimal)> = vec![];
    let mut max_line_disc_pct = Decimal::ZERO;
    let term = Decimal::from(input.term_months);
    let uplift = input.annual_uplift_pct / hundred();
    let mut schedule_recurring_monthly = Decimal::ZERO;
    let mut one_time_tax = Decimal::ZERO;
    let mut recurring_tax_rate_weighted = Decimal::ZERO;

    for (i, (l, w)) in active.iter().zip(work.iter()).enumerate() {
        let net_incl = (w.net - qd[i]).max(Decimal::ZERO);
        let (net_ex, tax) = match input.tax_mode {
            TaxMode::Exclusive => (net_incl, money(net_incl * l.tax_rate)),
            TaxMode::Inclusive => { let ex = money(net_incl / (Decimal::ONE + l.tax_rate)); (ex, net_incl - ex) }
        };
        let total = net_ex + tax;
        let discount_amt = w.line_disc + qd[i];
        let pct = if w.list.is_zero() { Decimal::ZERO } else { money(discount_amt / w.list * hundred()) };
        if w.list > Decimal::ZERO { max_line_disc_pct = max_line_disc_pct.max(money(w.line_disc / w.list * hundred())); }
        let period = Decimal::from(l.billing_period_months);
        let monthly = match l.charge_type { ChargeType::OneTime => Decimal::ZERO, _ => unit(net_ex / period) };
        let cost = match l.charge_type {
            ChargeType::OneTime => money(l.unit_cost * w.qty),
            _ => money(l.unit_cost * w.qty / period * term),
        };
        match l.charge_type {
            ChargeType::OneTime => { one_time += net_ex; one_time_tax += tax; }
            ChargeType::Recurring => {
                mrr += monthly; schedule_recurring_monthly += monthly;
                recurring_tax_rate_weighted += monthly * l.tax_rate;
                let mut months_left = input.term_months; let mut y = 0u32; let mut v = Decimal::ZERO;
                while months_left > 0 {
                    let m = months_left.min(12);
                    let factor = (Decimal::ONE + uplift).powu(y as u64);
                    v += monthly * factor * Decimal::from(m);
                    months_left -= m; y += 1;
                }
                v += monthly * input.proration_months;
                recurring_value += v;
            }
            ChargeType::Usage => { usage_mrr += monthly; }
        }
        if !w.est || l.charge_type != ChargeType::Usage { cost_total += cost; }
        subtotal += w.list; disc += discount_amt; net_total += net_ex; tax_total += tax;
        if let Some(e) = tax_map.iter_mut().find(|(r, _)| *r == l.tax_rate) { e.1 += tax; } else { tax_map.push((l.tax_rate, tax)); }
        lines.push(LineResult {
            sku: l.sku.clone(), name: l.name.clone(), charge_type: l.charge_type.clone(), quantity: w.qty,
            effective_unit_price: w.eff_unit, list_amount: w.list, line_discount: w.line_disc, quote_discount: qd[i],
            net_ex_tax: net_ex, tax, total, discount_pct: pct, monthly_equivalent: monthly, cost, is_estimate: w.est,
        });
    }
    let recurring_value = money(recurring_value);
    let tcv = money(one_time + recurring_value);
    let acv = if input.term_months >= 12 { money(tcv * Decimal::from(12) / term) } else { tcv };
    let mrr_r = money(mrr);
    let gross_profit = tcv - cost_total;
    let margin = if tcv.is_zero() { Decimal::ZERO } else { money(gross_profit / tcv * hundred()) };
    let eff_disc = if subtotal.is_zero() { Decimal::ZERO } else { money(disc / subtotal * hundred()) };

    let mut reasons = vec![];
    if let Some(m) = input.policy.max_discount_pct {
        if max_line_disc_pct > m { reasons.push(format!("line discount {}% exceeds the {}% limit", max_line_disc_pct, m)); }
        if eff_disc > m { reasons.push(format!("overall discount {}% exceeds the {}% limit", eff_disc, m)); }
    }
    if let Some(m) = input.policy.min_margin_pct { if margin < m && !tcv.is_zero() { reasons.push(format!("gross margin {}% is below the {}% minimum", margin, m)); } }
    if let Some(th) = input.policy.approval_threshold { if tcv > th { reasons.push(format!("contract value {} exceeds the approval threshold {}", tcv, th)); } }

    // Payment schedule: one-time at signature; recurring billed annually in advance per contract year.
    let mut schedule = vec![];
    if !one_time.is_zero() { schedule.push(ScheduleEntry { label: "Due on signature (one-time)".into(), due_month: 0, amount_ex_tax: one_time, tax: one_time_tax, amount: one_time + one_time_tax }); }
    if !schedule_recurring_monthly.is_zero() {
        let avg_rate = recurring_tax_rate_weighted / schedule_recurring_monthly;
        let mut months_left = input.term_months; let mut y = 0u32;
        while months_left > 0 {
            let m = months_left.min(12);
            let mut amt = schedule_recurring_monthly * (Decimal::ONE + uplift).powu(y as u64) * Decimal::from(m);
            if y == 0 { amt += schedule_recurring_monthly * input.proration_months; }
            let amt = money(amt);
            let tx = match input.tax_mode { TaxMode::Exclusive => money(amt * avg_rate), TaxMode::Inclusive => money(amt * avg_rate) };
            schedule.push(ScheduleEntry { label: format!("Year {} subscription", y + 1), due_month: y * 12, amount_ex_tax: amt, tax: tx, amount: amt + tx });
            months_left -= m; y += 1;
        }
        // Reconcile per-year rounding with the contract value so Σ schedule (ex tax) == TCV exactly.
        let sched_rec: Decimal = schedule.iter().filter(|e| e.label.starts_with("Year ")).map(|e| e.amount_ex_tax).sum();
        let diff = recurring_value - sched_rec;
        if !diff.is_zero() { if let Some(last) = schedule.last_mut() { last.amount_ex_tax += diff; last.tax = money(last.amount_ex_tax * avg_rate); last.amount = last.amount_ex_tax + last.tax; } }
    }
    if input.deposit_pct > Decimal::ZERO && !schedule.is_empty() {
        let p = input.deposit_pct / hundred();
        let total_ex: Decimal = schedule.iter().map(|e| e.amount_ex_tax).sum();
        let total_tax: Decimal = schedule.iter().map(|e| e.tax).sum();
        let (dep_ex, dep_tax) = (money(total_ex * p), money(total_tax * p));
        let (mut rem_ex, mut rem_tax) = (dep_ex, dep_tax);
        for e in schedule.iter_mut() {
            let c_ex = rem_ex.min(e.amount_ex_tax); let c_tax = rem_tax.min(e.tax);
            e.amount_ex_tax -= c_ex; e.tax -= c_tax; e.amount = e.amount_ex_tax + e.tax; rem_ex -= c_ex; rem_tax -= c_tax;
        }
        schedule.retain(|e| !(e.amount_ex_tax.is_zero() && e.tax.is_zero()));
        schedule.insert(0, ScheduleEntry { label: format!("Deposit ({}%) due on signature", input.deposit_pct.normalize()), due_month: 0, amount_ex_tax: dep_ex, tax: dep_tax, amount: dep_ex + dep_tax });
    }

    Ok(QuoteTotals {
        currency: input.currency.clone(), lines,
        subtotal, discount_total: disc, net_total, tax_total, total: net_total + tax_total,
        tax_breakdown: tax_map,
        one_time_revenue: one_time, mrr: mrr_r, arr: money(mrr * Decimal::from(12)), estimated_usage_mrr: money(usage_mrr),
        tcv, acv, total_cost: cost_total, gross_profit, gross_margin_pct: margin, effective_discount_pct: eff_disc,
        requires_approval: !reasons.is_empty(), approval_reasons: reasons, payment_schedule: schedule,
        engine_version: ENGINE_VERSION.into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    fn line(sku: &str, ct: ChargeType, price: Decimal, qty: Decimal) -> Line {
        Line { sku: sku.into(), name: sku.into(), charge_type: ct, billing_period_months: 1, pricing_model: PricingModel::Flat,
            unit_price: price, tiers: vec![], quantity: qty, usage_estimate: None, unit_cost: dec!(0), tax_rate: dec!(0),
            discount: Discount::default(), optional: false, selected: true, min_qty: None, max_qty: None, requires_skus: vec![], recipient_adjustable: false, currency: None }
    }
    fn input(lines: Vec<Line>) -> QuoteInput {
        QuoteInput { currency: "EUR".into(), tax_mode: TaxMode::Exclusive, term_months: 12, annual_uplift_pct: dec!(0), proration_months: dec!(0), deposit_pct: dec!(0),
            quote_discount: Discount::default(), fx_rates: HashMap::new(), policy: Policy::default(), lines }
    }

    #[test] fn flat_one_time() { let r = calculate(&input(vec![line("A", ChargeType::OneTime, dec!(100), dec!(3))])).unwrap(); assert_eq!(r.subtotal, dec!(300)); assert_eq!(r.total, dec!(300)); assert_eq!(r.tcv, dec!(300)); assert_eq!(r.mrr, dec!(0)); }
    #[test] fn recurring_mrr_arr_tcv() { let r = calculate(&input(vec![line("S", ChargeType::Recurring, dec!(50), dec!(10))])).unwrap(); assert_eq!(r.mrr, dec!(500)); assert_eq!(r.arr, dec!(6000)); assert_eq!(r.tcv, dec!(6000)); assert_eq!(r.acv, dec!(6000)); }
    #[test] fn annual_billing_period() { let mut l = line("S", ChargeType::Recurring, dec!(1200), dec!(1)); l.billing_period_months = 12; let r = calculate(&input(vec![l])).unwrap(); assert_eq!(r.mrr, dec!(100)); assert_eq!(r.tcv, dec!(1200)); }
    #[test] fn multi_year_uplift() { let mut i = input(vec![line("S", ChargeType::Recurring, dec!(100), dec!(1))]); i.term_months = 36; i.annual_uplift_pct = dec!(5);
        let r = calculate(&i).unwrap(); // 1200 + 1260 + 1323 = 3783
        assert_eq!(r.tcv, dec!(3783)); assert_eq!(r.acv, dec!(1261)); assert_eq!(r.payment_schedule.len(), 3); assert_eq!(r.payment_schedule[2].amount_ex_tax, dec!(1323)); }
    #[test] fn partial_year_term() { let mut i = input(vec![line("S", ChargeType::Recurring, dec!(100), dec!(1))]); i.term_months = 18; i.annual_uplift_pct = dec!(10);
        let r = calculate(&i).unwrap(); assert_eq!(r.tcv, dec!(1860)); } // 1200 + 6*110
    #[test] fn proration() { let mut i = input(vec![line("S", ChargeType::Recurring, dec!(100), dec!(1))]); i.proration_months = dec!(0.5); let r = calculate(&i).unwrap(); assert_eq!(r.tcv, dec!(1250)); }
    #[test] fn short_term_acv_equals_tcv() { let mut i = input(vec![line("S", ChargeType::Recurring, dec!(100), dec!(1))]); i.term_months = 6; let r = calculate(&i).unwrap(); assert_eq!(r.tcv, dec!(600)); assert_eq!(r.acv, dec!(600)); }
    #[test] fn tiered_graduated() { let tiers = vec![Tier{up_to:Some(dec!(10)),unit_price:dec!(10)},Tier{up_to:Some(dec!(20)),unit_price:dec!(8)},Tier{up_to:None,unit_price:dec!(5)}];
        assert_eq!(tier_amount(&PricingModel::Tiered, dec!(0), &tiers, dec!(25)).unwrap(), dec!(205)); assert_eq!(tier_amount(&PricingModel::Tiered, dec!(0), &tiers, dec!(10)).unwrap(), dec!(100)); assert_eq!(tier_amount(&PricingModel::Tiered, dec!(0), &tiers, dec!(0)).unwrap(), dec!(0)); }
    #[test] fn volume_pricing() { let tiers = vec![Tier{up_to:Some(dec!(10)),unit_price:dec!(10)},Tier{up_to:Some(dec!(20)),unit_price:dec!(8)},Tier{up_to:None,unit_price:dec!(5)}];
        assert_eq!(tier_amount(&PricingModel::Volume, dec!(0), &tiers, dec!(15)).unwrap(), dec!(120)); assert_eq!(tier_amount(&PricingModel::Volume, dec!(0), &tiers, dec!(10)).unwrap(), dec!(100)); assert_eq!(tier_amount(&PricingModel::Volume, dec!(0), &tiers, dec!(21)).unwrap(), dec!(105)); }
    #[test] fn tier_overflow_errors() { let tiers = vec![Tier{up_to:Some(dec!(10)),unit_price:dec!(1)}]; assert!(tier_amount(&PricingModel::Tiered, dec!(0), &tiers, dec!(11)).is_err()); assert!(tier_amount(&PricingModel::Volume, dec!(0), &tiers, dec!(11)).is_err()); assert!(tier_amount(&PricingModel::Volume, dec!(0), &[], dec!(1)).is_err()); }
    #[test] fn line_percent_discount() { let mut l = line("A", ChargeType::OneTime, dec!(200), dec!(1)); l.discount.percent = Some(dec!(15)); let r = calculate(&input(vec![l])).unwrap(); assert_eq!(r.discount_total, dec!(30)); assert_eq!(r.total, dec!(170)); assert_eq!(r.effective_discount_pct, dec!(15)); }
    #[test] fn line_fixed_discount_capped() { let mut l = line("A", ChargeType::OneTime, dec!(50), dec!(1)); l.discount.fixed = Some(dec!(80)); let r = calculate(&input(vec![l])).unwrap(); assert_eq!(r.total, dec!(0)); assert_eq!(r.discount_total, dec!(50)); }
    #[test] fn discount_precedence_line_then_quote() { let mut l = line("A", ChargeType::OneTime, dec!(100), dec!(1)); l.discount.percent = Some(dec!(10)); let mut i = input(vec![l]); i.quote_discount.percent = Some(dec!(10));
        let r = calculate(&i).unwrap(); assert_eq!(r.total, dec!(81)); assert_eq!(r.discount_total, dec!(19)); }
    #[test] fn quote_fixed_allocated_pro_rata() { let mut i = input(vec![line("A", ChargeType::OneTime, dec!(100), dec!(1)), line("B", ChargeType::OneTime, dec!(200), dec!(1))]); i.quote_discount.fixed = Some(dec!(30));
        let r = calculate(&i).unwrap(); assert_eq!(r.lines[0].quote_discount, dec!(10)); assert_eq!(r.lines[1].quote_discount, dec!(20)); assert_eq!(r.total, dec!(270)); }
    #[test] fn quote_fixed_remainder_to_largest() { let mut i = input(vec![line("A", ChargeType::OneTime, dec!(1), dec!(1)), line("B", ChargeType::OneTime, dec!(1), dec!(1)), line("C", ChargeType::OneTime, dec!(1), dec!(1))]); i.quote_discount.fixed = Some(dec!(1));
        let r = calculate(&i).unwrap(); let s: Decimal = r.lines.iter().map(|l| l.quote_discount).sum(); assert_eq!(s, dec!(1)); assert_eq!(r.total, dec!(2)); }
    #[test] fn tax_exclusive() { let mut l = line("A", ChargeType::OneTime, dec!(100), dec!(1)); l.tax_rate = dec!(0.23); let r = calculate(&input(vec![l])).unwrap(); assert_eq!(r.tax_total, dec!(23)); assert_eq!(r.total, dec!(123)); }
    #[test] fn tax_inclusive() { let mut l = line("A", ChargeType::OneTime, dec!(123), dec!(1)); l.tax_rate = dec!(0.23); let mut i = input(vec![l]); i.tax_mode = TaxMode::Inclusive;
        let r = calculate(&i).unwrap(); assert_eq!(r.net_total, dec!(100)); assert_eq!(r.tax_total, dec!(23)); assert_eq!(r.total, dec!(123)); assert_eq!(r.tcv, dec!(100)); }
    #[test] fn multiple_tax_rates_breakdown() { let mut a = line("A", ChargeType::OneTime, dec!(100), dec!(1)); a.tax_rate = dec!(0.23); let mut b = line("B", ChargeType::OneTime, dec!(100), dec!(1)); b.tax_rate = dec!(0.135);
        let r = calculate(&input(vec![a, b])).unwrap(); assert_eq!(r.tax_total, dec!(36.5)); assert_eq!(r.tax_breakdown.len(), 2); }
    #[test] fn bankers_rounding() { assert_eq!(money(dec!(2.345)), dec!(2.34)); assert_eq!(money(dec!(2.355)), dec!(2.36)); assert_eq!(money(dec!(-1.005)), dec!(-1.00)); }
    #[test] fn rounding_tax_half_even() { let mut l = line("A", ChargeType::OneTime, dec!(0.5), dec!(1)); l.tax_rate = dec!(0.05); let r = calculate(&input(vec![l])).unwrap(); assert_eq!(r.tax_total, dec!(0.02)); }
    #[test] fn no_float_drift() { let r = calculate(&input(vec![line("A", ChargeType::OneTime, dec!(0.1), dec!(3))])).unwrap(); assert_eq!(r.total, dec!(0.3)); }
    #[test] fn optional_unselected_excluded() { let mut o = line("O", ChargeType::OneTime, dec!(999), dec!(1)); o.optional = true; o.selected = false; let r = calculate(&input(vec![line("A", ChargeType::OneTime, dec!(10), dec!(1)), o])).unwrap(); assert_eq!(r.total, dec!(10)); assert_eq!(r.lines.len(), 1); }
    #[test] fn optional_selected_included() { let mut o = line("O", ChargeType::OneTime, dec!(5), dec!(1)); o.optional = true; let r = calculate(&input(vec![line("A", ChargeType::OneTime, dec!(10), dec!(1)), o])).unwrap(); assert_eq!(r.total, dec!(15)); }
    #[test] fn dependency_missing() { let mut l = line("ADDON", ChargeType::Recurring, dec!(10), dec!(1)); l.requires_skus = vec!["BASE".into()]; assert!(calculate(&input(vec![l])).unwrap_err().contains("requires BASE")); }
    #[test] fn dependency_satisfied() { let mut l = line("ADDON", ChargeType::Recurring, dec!(10), dec!(1)); l.requires_skus = vec!["BASE".into()]; assert!(calculate(&input(vec![l, line("BASE", ChargeType::Recurring, dec!(1), dec!(1))])).is_ok()); }
    #[test] fn dependency_on_unselected_optional_fails() { let mut base = line("BASE", ChargeType::Recurring, dec!(1), dec!(1)); base.optional = true; base.selected = false; let mut l = line("ADDON", ChargeType::Recurring, dec!(10), dec!(1)); l.requires_skus = vec!["BASE".into()]; assert!(calculate(&input(vec![l, base])).is_err()); }
    #[test] fn min_qty() { let mut l = line("A", ChargeType::OneTime, dec!(1), dec!(2)); l.min_qty = Some(dec!(5)); assert!(calculate(&input(vec![l])).is_err()); }
    #[test] fn max_qty() { let mut l = line("A", ChargeType::OneTime, dec!(1), dec!(20)); l.max_qty = Some(dec!(10)); assert!(calculate(&input(vec![l])).is_err()); }
    #[test] fn negative_qty() { assert!(calculate(&input(vec![line("A", ChargeType::OneTime, dec!(1), dec!(-1))])).is_err()); }
    #[test] fn invalid_tax_rate() { let mut l = line("A", ChargeType::OneTime, dec!(1), dec!(1)); l.tax_rate = dec!(23); assert!(calculate(&input(vec![l])).is_err()); }
    #[test] fn invalid_discount_pct() { let mut l = line("A", ChargeType::OneTime, dec!(1), dec!(1)); l.discount.percent = Some(dec!(120)); assert!(calculate(&input(vec![l])).is_err()); }
    #[test] fn zero_term_rejected() { let mut i = input(vec![]); i.term_months = 0; assert!(calculate(&i).is_err()); }
    #[test] fn empty_quote() { let r = calculate(&input(vec![])).unwrap(); assert_eq!(r.total, dec!(0)); assert_eq!(r.gross_margin_pct, dec!(0)); assert!(!r.requires_approval); }
    #[test] fn usage_is_estimate_not_in_tcv() { let mut u = line("API", ChargeType::Usage, dec!(0.01), dec!(0)); u.usage_estimate = Some(dec!(100000)); let r = calculate(&input(vec![u])).unwrap(); assert_eq!(r.estimated_usage_mrr, dec!(1000)); assert_eq!(r.tcv, dec!(0)); assert!(r.lines[0].is_estimate); }
    #[test] fn fx_conversion() { let mut l = line("A", ChargeType::OneTime, dec!(100), dec!(1)); l.currency = Some("USD".into()); let mut i = input(vec![l]); i.fx_rates.insert("USD".into(), dec!(0.92)); let r = calculate(&i).unwrap(); assert_eq!(r.total, dec!(92)); }
    #[test] fn fx_missing_rate() { let mut l = line("A", ChargeType::OneTime, dec!(100), dec!(1)); l.currency = Some("GBP".into()); assert!(calculate(&input(vec![l])).unwrap_err().contains("fx")); }
    #[test] fn margin() { let mut l = line("A", ChargeType::OneTime, dec!(100), dec!(1)); l.unit_cost = dec!(40); let r = calculate(&input(vec![l])).unwrap(); assert_eq!(r.gross_margin_pct, dec!(60)); assert_eq!(r.gross_profit, dec!(60)); }
    #[test] fn recurring_cost_over_term() { let mut l = line("S", ChargeType::Recurring, dec!(100), dec!(1)); l.unit_cost = dec!(25); let mut i = input(vec![l]); i.term_months = 24; let r = calculate(&i).unwrap(); assert_eq!(r.total_cost, dec!(600)); assert_eq!(r.gross_margin_pct, dec!(75)); }
    #[test] fn approval_discount_threshold() { let mut l = line("A", ChargeType::OneTime, dec!(100), dec!(1)); l.discount.percent = Some(dec!(25)); let mut i = input(vec![l]); i.policy.max_discount_pct = Some(dec!(20)); let r = calculate(&i).unwrap(); assert!(r.requires_approval); assert_eq!(r.approval_reasons.len(), 2); }
    #[test] fn approval_margin() { let mut l = line("A", ChargeType::OneTime, dec!(100), dec!(1)); l.unit_cost = dec!(90); let mut i = input(vec![l]); i.policy.min_margin_pct = Some(dec!(30)); assert!(calculate(&i).unwrap().requires_approval); }
    #[test] fn approval_value_threshold() { let mut i = input(vec![line("A", ChargeType::OneTime, dec!(60000), dec!(1))]); i.policy.approval_threshold = Some(dec!(50000)); assert!(calculate(&i).unwrap().requires_approval); }
    #[test] fn no_approval_within_policy() { let mut l = line("A", ChargeType::OneTime, dec!(100), dec!(1)); l.discount.percent = Some(dec!(5)); let mut i = input(vec![l]); i.policy.max_discount_pct = Some(dec!(20)); i.policy.min_margin_pct = Some(dec!(10)); assert!(!calculate(&i).unwrap().requires_approval); }
    #[test] fn schedule_one_time_and_years() { let mut i = input(vec![line("A", ChargeType::OneTime, dec!(500), dec!(1)), line("S", ChargeType::Recurring, dec!(100), dec!(1))]); i.term_months = 24;
        let r = calculate(&i).unwrap(); assert_eq!(r.payment_schedule.len(), 3); let sum: Decimal = r.payment_schedule.iter().map(|s| s.amount_ex_tax).sum(); assert_eq!(sum, r.tcv); }
    #[test] fn deterministic() { let mut i = input(vec![line("A", ChargeType::Recurring, dec!(33.33), dec!(7))]); i.term_months = 36; i.annual_uplift_pct = dec!(3.5); assert_eq!(calculate(&i).unwrap(), calculate(&i).unwrap()); }
    #[test] fn json_roundtrip_input() { let j = r#"{"currency":"EUR","lines":[{"sku":"X","name":"X","charge_type":"recurring","unit_price":"10.00","quantity":"2"}]}"#; let i: QuoteInput = serde_json::from_str(j).unwrap(); assert_eq!(calculate(&i).unwrap().mrr, dec!(20)); }
    #[test] fn money_serialises_as_string() { let r = calculate(&input(vec![line("A", ChargeType::OneTime, dec!(1.5), dec!(1))])).unwrap(); let v = serde_json::to_value(&r).unwrap(); assert!(v["total"].is_string()); }
    #[test] fn large_quantities() { let r = calculate(&input(vec![line("A", ChargeType::Recurring, dec!(0.0001), dec!(1000000000))])).unwrap(); assert_eq!(r.mrr, dec!(100000)); }
    #[test] fn effective_unit_price_tiered() { let mut l = line("A", ChargeType::OneTime, dec!(0), dec!(25)); l.pricing_model = PricingModel::Tiered; l.tiers = vec![Tier{up_to:Some(dec!(10)),unit_price:dec!(10)},Tier{up_to:None,unit_price:dec!(5)}]; let r = calculate(&input(vec![l])).unwrap(); assert_eq!(r.lines[0].effective_unit_price, dec!(7)); }
}
