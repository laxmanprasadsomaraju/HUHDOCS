# CPQ calculations — engine `cpq-1.1.0`

Authoritative source: `backend/src/cpq.rs` (module header, reproduced below). Every quote stores the engine version that produced it. AI features never write prices or totals.

## Policy

```text
## Calculation policy (authoritative; mirrored in docs/CPQ_CALCULATIONS.md)
1.  Unit prices keep 4 dp. Every monetary *amount* is rounded to 2 dp using
    banker's rounding (round-half-to-even) at the end of each step listed below.
2.  Line currency conversion (if line.currency != quote currency) uses `fx_rates`
    (units of quote currency per 1 unit of line currency), applied to the unit price
    before anything else, then rounded to 4 dp.
3.  List amount per billing period:
      flat    = unit_price × qty
      tiered  = graduated: each tier's price applies only to the units inside it
      volume  = qty × price of the single tier that contains qty
    usage lines use `usage_estimate` as qty for forecasting (flagged as estimate).
4.  Discount precedence: (a) line discount (percent OR fixed, fixed capped at the
    line amount), then (b) quote discount: percent applies to each line's net;
    fixed is allocated pro-rata to line nets, rounding remainder to the largest line.
    Amounts never go below zero.
5.  Tax per line: exclusive → tax = round(net × rate); inclusive → the net already
    contains tax: tax = net − round(net ÷ (1 + rate)), and net ex-tax = net − tax.
6.  Period totals: subtotal = Σ list, discount = Σ(list − net), tax = Σ tax,
    total = Σ net ex-tax + tax.
7.  Recurring monthly equivalent = net ex-tax ÷ billing_period_months (4 dp internal).
    MRR = Σ monthly equivalents of recurring lines (usage lines reported separately
    as `estimated_usage_mrr`). ARR = MRR × 12.
8.  Contract value with annual uplift u over `term_months` T: for year y = 0..,
    months_y = min(12, T − 12y); recurring_value = Σ_y monthly × (1+u)^y × months_y,
    plus first-period proration = monthly × `proration_months`.
9.  TCV = one-time net + recurring contract value (ex-tax, excludes usage estimates).
    ACV = TCV × 12 ÷ T when T ≥ 12, else TCV.
10. Cost = Σ unit_cost × qty (one-time) + Σ unit_cost × qty ÷ period × T (recurring).
    Gross margin % = (TCV − cost) ÷ TCV × 100 (0 when TCV = 0), rounded to 2 dp.
11. Approval is required when any line discount %, or the overall effective discount %,
    exceeds `policy.max_discount_pct`; when margin < `policy.min_margin_pct`; or when
    TCV > `policy.approval_threshold`.
```

## Additions in cpq-1.1.0 (2026-12-03)
12. **Schedule reconciliation.** Each contract year in the payment schedule is rounded on its own; the last recurring entry absorbs the rounding difference so that Σ schedule (ex tax) = TCV exactly. Its tax is recomputed at the weighted recurring tax rate.
13. **Deposits.** `deposit_pct` (0–100) of the whole schedule is collected on signature: deposit ex-tax = round(Σ ex-tax × p), deposit tax = round(Σ tax × p). The deposit is credited against schedule entries in due order; fully consumed entries are removed. Σ schedule is unchanged.

Quotes store their full engine input (unit prices, tiers, FX rates) and output, so an approved quote does not change when catalogue prices change later; a new quote or version re-reads the catalogue.

## Golden dataset
`backend/tests/golden/cpq_golden.json` holds **130 scenarios** (46 hand-written business cases and 84 seeded random combinations, seed 20261203). The expected results come from `generate_cpq_golden.py`, a separate Python `decimal` implementation of the rules above that shares no code with `cpq.rs`. `tests/cpq_golden.rs` checks 14 totals, approval flags, schedule ex-tax and tax per entry, and three invariants for every scenario. **Run 2026-12-03 13:12 GMT: 130/130 matched** (3 scenarios correctly expect an error).

## Worked example (from automated test Scenario F, run 2026-12-03)
The scenario test (`backend/tests/scenarios.rs`) produces a quote whose tax total rounds to **848.12** on a total of **4535.62**, and a multi-year payment schedule whose first entry is **2707.83** and second **17832.12**. These figures are asserted by the test; they are not hand-calculated here.

## Tests
48 unit tests in `cpq.rs` cover: flat, tiered (graduated) and volume pricing, tier overflow, line % and fixed discounts (capped), line-then-quote precedence, pro-rata fixed allocation with remainder, exclusive/inclusive and multi-rate tax, banker's rounding, float-drift absence, optional/required selection, dependencies, min/max/negative quantity, invalid inputs, FX conversion and missing rates, proration, multi-year uplift, short-term ACV, usage estimates excluded from TCV, cost and margin, approval triggers, payment schedules, determinism and large quantities. Bundles: the quote API auto-includes bundle component lines at zero price before calculation. Run with `cargo test cpq`.
