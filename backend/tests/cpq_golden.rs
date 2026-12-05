//! Golden dataset: each scenario in tests/golden/cpq_golden.json carries an expected result
//! derived by an independent Python implementation of the written CPQ policy. Every scenario
//! is its own test case in the report output (one line per scenario on failure).
use rust_decimal::Decimal;
use serde_json::Value;
use wigmore_api::cpq::{calculate, QuoteInput};

fn d(v: &Value) -> Decimal { v.as_str().unwrap().parse().unwrap() }

#[test]
fn cpq_golden_dataset() {
    let raw = include_str!("golden/cpq_golden.json");
    let data: Value = serde_json::from_str(raw).unwrap();
    let scen = data["scenarios"].as_array().unwrap();
    assert!(scen.len() >= 100, "golden dataset must hold at least 100 scenarios");
    let mut failures = vec![];
    for s in scen {
        let name = s["name"].as_str().unwrap();
        let input: QuoteInput = serde_json::from_value(s["input"].clone()).unwrap_or_else(|e| panic!("{name}: bad input {e}"));
        let exp = &s["expected"];
        let res = calculate(&input);
        if exp.get("error").is_some() { if res.is_ok() { failures.push(format!("{name}: expected an error, engine returned totals")); } continue; }
        let r = match res { Ok(r) => r, Err(e) => { failures.push(format!("{name}: engine error {e}")); continue; } };
        let checks: [(&str, Decimal); 14] = [("subtotal", r.subtotal), ("discount_total", r.discount_total), ("net_total", r.net_total), ("tax_total", r.tax_total), ("total", r.total),
            ("one_time_revenue", r.one_time_revenue), ("mrr", r.mrr), ("arr", r.arr), ("estimated_usage_mrr", r.estimated_usage_mrr), ("tcv", r.tcv), ("acv", r.acv),
            ("total_cost", r.total_cost), ("gross_margin_pct", r.gross_margin_pct), ("effective_discount_pct", r.effective_discount_pct)];
        for (k, got) in checks { let want = d(&exp[k]); if got != want { failures.push(format!("{name}: {k} engine {got} ≠ expected {want}")); } }
        if r.requires_approval != exp["requires_approval"].as_bool().unwrap() { failures.push(format!("{name}: requires_approval {}", r.requires_approval)); }
        if r.approval_reasons.len() as u64 != exp["approval_reason_count"].as_u64().unwrap() { failures.push(format!("{name}: approval reasons {:?}", r.approval_reasons)); }
        let se: Vec<Decimal> = exp["schedule_ex_tax"].as_array().unwrap().iter().map(d).collect();
        let st: Vec<Decimal> = exp["schedule_tax"].as_array().unwrap().iter().map(d).collect();
        let ge: Vec<Decimal> = r.payment_schedule.iter().map(|e| e.amount_ex_tax).collect();
        let gt: Vec<Decimal> = r.payment_schedule.iter().map(|e| e.tax).collect();
        if ge != se { failures.push(format!("{name}: schedule ex-tax {ge:?} ≠ {se:?}")); }
        if gt != st { failures.push(format!("{name}: schedule tax {gt:?} ≠ {st:?}")); }
        // Invariants that must hold for every quote.
        let sum_ex: Decimal = ge.iter().copied().sum();
        if !r.payment_schedule.is_empty() && sum_ex != r.tcv { failures.push(format!("{name}: Σ schedule ex-tax {sum_ex} ≠ TCV {}", r.tcv)); }
        if r.total != r.net_total + r.tax_total { failures.push(format!("{name}: total ≠ net + tax")); }
        if input.tax_mode == wigmore_api::cpq::TaxMode::Exclusive && r.subtotal - r.discount_total != r.net_total { failures.push(format!("{name}: subtotal − discount ≠ net (exclusive)")); }
    }
    println!("golden scenarios checked: {}", scen.len());
    assert!(failures.is_empty(), "{} golden mismatches:\n{}", failures.len(), failures.join("\n"));
}
