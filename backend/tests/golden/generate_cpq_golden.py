#!/usr/bin/env python3
"""Independent reference implementation of the Wigmore Doc CPQ policy
(docs/CPQ_CALCULATIONS.md, rules 1-13), written in Python `decimal` with
ROUND_HALF_EVEN. It shares no code with backend/src/cpq.rs. It generates
cpq_golden.json: >=100 scenarios with inputs and independently derived expected
results, which backend/tests/cpq_golden.rs feeds to the Rust engine.

Run:  python3 backend/tests/golden/generate_cpq_golden.py
"""
import json, random
from decimal import Decimal as D, ROUND_HALF_EVEN, getcontext

getcontext().prec = 50
H = D(100)

def money(x): return D(x).quantize(D("0.01"), rounding=ROUND_HALF_EVEN)
def unit(x): return D(x).quantize(D("0.0001"), rounding=ROUND_HALF_EVEN)

def tier_amount(model, price, tiers, qty):
    if model == "flat": return price * qty
    if model == "volume":
        for t in tiers:
            if t["up_to"] is None or qty <= D(t["up_to"]): return qty * t["p"]
        raise ValueError("no tier")
    # graduated
    amt, prev = D(0), D(0)
    for t in tiers:
        cap = None if t["up_to"] is None else D(t["up_to"])
        top = qty if cap is None else min(qty, cap)
        if top > prev: amt += (top - prev) * t["p"]
        if cap is None or qty <= cap: return amt
        prev = cap
    raise ValueError("no tier")

def calc(q):
    T = q.get("term_months", 12); u = D(q.get("annual_uplift_pct", "0")) / H
    pr = D(q.get("proration_months", "0")); mode = q.get("tax_mode", "exclusive")
    cur = q.get("currency", "EUR"); fx = {k: D(v) for k, v in q.get("fx_rates", {}).items()}
    lines = [l for l in q["lines"] if not l.get("optional") or l.get("selected", True)]
    skus = {l["sku"] for l in lines}
    for l in lines:
        for r in l.get("requires_skus", []):
            if r not in skus: return {"error": f"{l['sku']} requires {r}"}
        qty = D(l.get("quantity", "1"))
        if l.get("min_qty") is not None and qty < D(l["min_qty"]): return {"error": "min"}
        if l.get("max_qty") is not None and qty > D(l["max_qty"]): return {"error": "max"}
    W = []
    for l in lines:
        rate = fx[l["currency"]] if l.get("currency") and l["currency"] != cur else D(1)
        price = unit(D(l.get("unit_price", "0")) * rate)
        tiers = [{"up_to": t["up_to"], "p": unit(D(t["unit_price"]) * rate)} for t in l.get("tiers", [])]
        ct = l["charge_type"]
        qty = D(l["usage_estimate"]) if ct == "usage" and l.get("usage_estimate") is not None else D(l.get("quantity", "1"))
        lst = money(tier_amount(l.get("pricing_model", "flat"), price, tiers, qty))
        ld = D(0); dsc = l.get("discount", {})
        if dsc.get("percent") is not None: ld = money(lst * D(dsc["percent"]) / H)
        if dsc.get("fixed") is not None: ld = min(money(ld + D(dsc["fixed"])), lst)
        W.append(dict(l=l, list=lst, ld=ld, net=lst - ld, qty=qty))
    qd = [D(0)] * len(W); qdisc = q.get("quote_discount", {})
    if qdisc.get("percent") is not None:
        qd = [money(w["net"] * D(qdisc["percent"]) / H) for w in W]
    if qdisc.get("fixed") is not None:
        base = sum((w["net"] - qd[i] for i, w in enumerate(W)), D(0))
        f = min(money(D(qdisc["fixed"])), base)
        if base > 0:
            alloc = D(0); big, bigv = 0, None
            for i, w in enumerate(W):
                rem = w["net"] - qd[i]; share = money(f * rem / base)
                qd[i] += share; alloc += share
                if bigv is None or rem > bigv: big, bigv = i, rem
            qd[big] += f - alloc
    sub = disc = net_t = tax_t = one = one_tax = mrr = umrr = cost = rv = wrate = D(0); maxld = D(0)
    for i, w in enumerate(W):
        l = w["l"]; tr = D(l.get("tax_rate", "0")); ni = max(w["net"] - qd[i], D(0))
        if mode == "exclusive": nex, tax = ni, money(ni * tr)
        else: nex = money(ni / (1 + tr)); tax = ni - nex
        if w["list"] > 0: maxld = max(maxld, money(w["ld"] / w["list"] * H))
        per = D(l.get("billing_period_months", 1)); ct = l["charge_type"]
        monthly = D(0) if ct == "one_time" else unit(nex / per)
        uc = D(l.get("unit_cost", "0"))
        c = money(uc * w["qty"]) if ct == "one_time" else money(uc * w["qty"] / per * T)
        if ct == "one_time": one += nex; one_tax += tax
        elif ct == "recurring":
            mrr += monthly; wrate += monthly * tr
            left, y, v = T, 0, D(0)
            while left > 0:
                m = min(12, left); v += monthly * (1 + u) ** y * m; left -= m; y += 1
            rv += v + monthly * pr
        else: umrr += monthly
        if ct != "usage": cost += c
        sub += w["list"]; disc += w["ld"] + qd[i]; net_t += nex; tax_t += tax
    rv = money(rv); tcv = money(one + rv); acv = money(tcv * 12 / T) if T >= 12 else tcv
    margin = D(0) if tcv == 0 else money((tcv - cost) / tcv * H)
    eff = D(0) if sub == 0 else money(disc / sub * H)
    pol = q.get("policy", {}); reasons = 0
    if pol.get("max_discount_pct") is not None:
        m = D(pol["max_discount_pct"]); reasons += (maxld > m) + (eff > m)
    if pol.get("min_margin_pct") is not None and margin < D(pol["min_margin_pct"]) and tcv != 0: reasons += 1
    if pol.get("approval_threshold") is not None and tcv > D(pol["approval_threshold"]): reasons += 1
    sched = []
    if one != 0: sched.append([one, one_tax])
    if mrr != 0:
        avg = wrate / mrr; left, y, yrs = T, 0, []
        while left > 0:
            m = min(12, left); a = mrr * (1 + u) ** y * m
            if y == 0: a += mrr * pr
            a = money(a); yrs.append([a, money(a * avg)]); left -= m; y += 1
        diff = rv - sum(a for a, _ in yrs)
        if diff != 0: yrs[-1][0] += diff; yrs[-1][1] = money(yrs[-1][0] * avg)
        sched += yrs
    dp = D(q.get("deposit_pct", "0"))
    if dp > 0 and sched:
        te = sum(e[0] for e in sched); tt = sum(e[1] for e in sched)
        de, dt = money(te * dp / H), money(tt * dp / H); re_, rt = de, dt
        for e in sched:
            ce, ctx = min(re_, e[0]), min(rt, e[1]); e[0] -= ce; e[1] -= ctx; re_ -= ce; rt -= ctx
        sched = [[de, dt]] + [e for e in sched if not (e[0] == 0 and e[1] == 0)]
    s = lambda d: str(money(d))
    return {"subtotal": s(sub), "discount_total": s(disc), "net_total": s(net_t), "tax_total": s(tax_t), "total": s(net_t + tax_t),
            "one_time_revenue": s(one), "mrr": s(mrr), "arr": s(mrr * 12), "estimated_usage_mrr": s(umrr), "tcv": s(tcv), "acv": s(acv),
            "total_cost": s(cost), "gross_margin_pct": s(margin), "effective_discount_pct": s(eff), "requires_approval": reasons > 0,
            "approval_reason_count": reasons, "schedule_ex_tax": [s(e[0]) for e in sched], "schedule_tax": [s(e[1]) for e in sched]}

def L(sku, ct, price, qty="1", **kw):
    d = {"sku": sku, "name": sku, "charge_type": ct, "unit_price": str(price), "quantity": str(qty)}; d.update(kw); return d

scen = []
def add(name, q, area): scen.append({"name": name, "area": area, "input": q, "expected": calc(q)})

# Hand-written scenarios, one per policy rule / business case.
add("one-time flat", {"lines": [L("SETUP", "one_time", "1500.00")]}, "one-time")
add("recurring monthly 12m", {"lines": [L("SEAT", "recurring", "49.00", "10")]}, "recurring")
add("annual billing period", {"lines": [L("PLAT", "recurring", "1200.00", "1", billing_period_months=12)]}, "recurring")
add("quarterly billing period odd cents", {"lines": [L("Q", "recurring", "100.01", "1", billing_period_months=3)], "term_months": 24}, "recurring")
add("graduated tiers", {"lines": [L("API", "recurring", "0", "250", pricing_model="tiered", tiers=[{"up_to": "100", "unit_price": "1.00"}, {"up_to": "200", "unit_price": "0.80"}, {"up_to": None, "unit_price": "0.50"}])]}, "tiered")
add("volume tiers", {"lines": [L("API", "recurring", "0", "250", pricing_model="volume", tiers=[{"up_to": "100", "unit_price": "1.00"}, {"up_to": "200", "unit_price": "0.80"}, {"up_to": None, "unit_price": "0.50"}])]}, "volume")
add("volume tier boundary", {"lines": [L("API", "recurring", "0", "100", pricing_model="volume", tiers=[{"up_to": "100", "unit_price": "1.00"}, {"up_to": None, "unit_price": "0.50"}])]}, "volume")
add("line % discount", {"lines": [L("SEAT", "recurring", "49.00", "10", discount={"percent": "15"})]}, "discounts")
add("line fixed discount capped", {"lines": [L("SETUP", "one_time", "100.00", discount={"fixed": "250.00"})]}, "discounts")
add("line % and fixed", {"lines": [L("SETUP", "one_time", "1000.00", discount={"percent": "10", "fixed": "50"})]}, "discounts")
add("quote % after line %", {"lines": [L("A", "one_time", "1000"), L("B", "recurring", "200", "3", discount={"percent": "5"})], "quote_discount": {"percent": "10"}}, "discounts")
add("quote fixed pro-rata with remainder", {"lines": [L("A", "one_time", "333.33"), L("B", "one_time", "333.33"), L("C", "one_time", "333.34")], "quote_discount": {"fixed": "100.00"}}, "discounts")
add("quote % then fixed", {"lines": [L("A", "one_time", "700"), L("B", "recurring", "300")], "quote_discount": {"percent": "5", "fixed": "75.55"}}, "discounts")
add("exclusive single rate", {"lines": [L("A", "one_time", "1000", tax_rate="0.23")]}, "tax")
add("inclusive single rate", {"tax_mode": "inclusive", "lines": [L("A", "one_time", "1230", tax_rate="0.23")]}, "tax")
add("exclusive multi-rate", {"lines": [L("A", "one_time", "1000", tax_rate="0.23"), L("B", "one_time", "500", tax_rate="0.135"), L("C", "one_time", "250", tax_rate="0")]}, "tax")
add("inclusive multi-rate recurring", {"tax_mode": "inclusive", "lines": [L("A", "recurring", "123.00", "2", tax_rate="0.23"), L("B", "recurring", "113.50", "1", tax_rate="0.135")], "term_months": 24}, "tax")
add("fx USD line in EUR quote", {"currency": "EUR", "fx_rates": {"USD": "0.9234"}, "lines": [L("A", "recurring", "99.99", "5", currency="USD")]}, "fx")
add("fx GBP tiers", {"currency": "EUR", "fx_rates": {"GBP": "1.1712"}, "lines": [L("A", "recurring", "0", "150", currency="GBP", pricing_model="tiered", tiers=[{"up_to": "100", "unit_price": "0.75"}, {"up_to": None, "unit_price": "0.60"}])]}, "fx")
add("proration half month", {"lines": [L("S", "recurring", "100")], "proration_months": "0.5"}, "proration")
add("proration 17 of 30 days", {"lines": [L("S", "recurring", "299.00", "3")], "proration_months": "0.5667"}, "proration")
add("3y uplift 5%", {"lines": [L("S", "recurring", "100")], "term_months": 36, "annual_uplift_pct": "5"}, "multi-year")
add("18m uplift 10%", {"lines": [L("S", "recurring", "100")], "term_months": 18, "annual_uplift_pct": "10"}, "multi-year")
add("5y uplift 3.5% odd price", {"lines": [L("S", "recurring", "33.33", "7")], "term_months": 60, "annual_uplift_pct": "3.5"}, "multi-year")
add("short term 6m ACV=TCV", {"lines": [L("S", "recurring", "500")], "term_months": 6}, "acv")
add("usage estimate excluded from TCV", {"lines": [L("S", "recurring", "100"), L("U", "usage", "0.02", "0", usage_estimate="12000", unit_cost="0.01")]}, "usage")
add("cost and margin", {"lines": [L("A", "one_time", "1000", unit_cost="400"), L("S", "recurring", "100", "2", unit_cost="30")], "term_months": 24}, "margin")
add("approval: line discount over max", {"lines": [L("A", "one_time", "1000", discount={"percent": "30"})], "policy": {"max_discount_pct": "20"}}, "approval")
add("approval: margin below min", {"lines": [L("A", "one_time", "1000", unit_cost="900")], "policy": {"min_margin_pct": "25"}}, "approval")
add("approval: threshold", {"lines": [L("S", "recurring", "5000")], "term_months": 36, "policy": {"approval_threshold": "100000"}}, "approval")
add("no approval within policy", {"lines": [L("A", "one_time", "1000", discount={"percent": "10"}, unit_cost="100")], "policy": {"max_discount_pct": "20", "min_margin_pct": "25", "approval_threshold": "50000"}}, "approval")
add("optional deselected", {"lines": [L("A", "one_time", "1000"), L("O", "one_time", "500", optional=True, selected=False)]}, "optional")
add("optional selected", {"lines": [L("A", "one_time", "1000"), L("O", "one_time", "500", optional=True, selected=True)]}, "optional")
add("dependency satisfied", {"lines": [L("BASE", "recurring", "100"), L("ADDON", "recurring", "20", requires_skus=["BASE"])]}, "dependencies")
add("dependency missing", {"lines": [L("BASE", "recurring", "100", optional=True, selected=False), L("ADDON", "recurring", "20", requires_skus=["BASE"])]}, "dependencies")
add("min quantity violated", {"lines": [L("SEAT", "recurring", "10", "3", min_qty="5")]}, "quantities")
add("max quantity violated", {"lines": [L("SEAT", "recurring", "10", "300", max_qty="250")]}, "quantities")
add("bundle components at zero", {"lines": [L("BUNDLE", "recurring", "299"), L("C1", "recurring", "0", requires_skus=["BUNDLE"]), L("C2", "one_time", "0", requires_skus=["BUNDLE"])]}, "bundles")
add("deposit 30% one-time + 2y", {"lines": [L("A", "one_time", "2000", tax_rate="0.23"), L("S", "recurring", "150", "4", tax_rate="0.23")], "term_months": 24, "deposit_pct": "30"}, "deposits")
add("deposit 100%", {"lines": [L("S", "recurring", "99")], "deposit_pct": "100"}, "deposits")
add("deposit 25% inclusive multi-year uplift", {"tax_mode": "inclusive", "lines": [L("S", "recurring", "123", "3", tax_rate="0.23")], "term_months": 36, "annual_uplift_pct": "4", "deposit_pct": "25"}, "deposits")
add("renewal quote: year 2 price with uplift", {"lines": [L("S", "recurring", "105.00", "10")], "term_months": 12, "annual_uplift_pct": "0"}, "renewal")
add("amendment: added seats prorated 7 months", {"lines": [L("S", "recurring", "49", "5")], "term_months": 7}, "amendment")
add("zero-value quote", {"lines": [L("FREE", "recurring", "0")]}, "edge")
add("large quantities", {"lines": [L("API", "usage", "0.0001", "0", usage_estimate="250000000"), L("S", "recurring", "12345.67", "999")], "term_months": 60, "annual_uplift_pct": "2.5"}, "edge")
add("banker's rounding half cents", {"lines": [L("A", "one_time", "0.125", "1"), L("B", "one_time", "0.135", "1"), L("C", "one_time", "2.345", "1")]}, "rounding")

# Seeded randomised combinations of the same rules (deterministic, seed 20261203).
rnd = random.Random(20261203)
P = ["9.99", "19.00", "49.50", "99.99", "149.00", "333.33", "1000.00", "1234.56", "0.85", "12.345"]
TR = ["0", "0.09", "0.135", "0.20", "0.21", "0.23"]
while len(scen) < 130:
    i = len(scen); n = rnd.randint(1, 5); lines = []
    for j in range(n):
        ct = rnd.choice(["one_time", "recurring", "recurring"])
        kw = {"tax_rate": rnd.choice(TR), "unit_cost": rnd.choice(["0", "1.50", "10", "25.00"])}
        if ct == "recurring": kw["billing_period_months"] = rnd.choice([1, 1, 3, 12])
        r = rnd.random()
        if r < 0.15: kw.update(pricing_model="tiered", tiers=[{"up_to": "10", "unit_price": rnd.choice(P)}, {"up_to": "50", "unit_price": "5.00"}, {"up_to": None, "unit_price": "2.50"}])
        elif r < 0.25: kw.update(pricing_model="volume", tiers=[{"up_to": "10", "unit_price": rnd.choice(P)}, {"up_to": "50", "unit_price": "5.00"}, {"up_to": None, "unit_price": "2.50"}])
        dr = rnd.random()
        if dr < 0.25: kw["discount"] = {"percent": rnd.choice(["5", "7.5", "10", "12.5", "33.33"])}
        elif dr < 0.35: kw["discount"] = {"fixed": rnd.choice(["10", "99.99", "250"])}
        if rnd.random() < 0.15: kw.update(currency="USD")
        lines.append(L(f"P{j}", ct, rnd.choice(P), str(rnd.choice([1, 2, 3, 7, 12, 25, 60])), **kw))
    q = {"lines": lines, "term_months": rnd.choice([1, 6, 12, 12, 24, 36, 48]), "tax_mode": rnd.choice(["exclusive", "exclusive", "inclusive"]),
         "fx_rates": {"USD": "0.9234"}}
    if rnd.random() < 0.4: q["annual_uplift_pct"] = rnd.choice(["2", "3.5", "5", "7"])
    if rnd.random() < 0.2: q["proration_months"] = rnd.choice(["0.25", "0.5", "0.3333"])
    qr = rnd.random()
    if qr < 0.2: q["quote_discount"] = {"percent": rnd.choice(["3", "5", "10"])}
    elif qr < 0.3: q["quote_discount"] = {"fixed": rnd.choice(["50", "125.50", "999"])}
    if rnd.random() < 0.2: q["deposit_pct"] = rnd.choice(["10", "20", "33.33", "50"])
    if rnd.random() < 0.3: q["policy"] = {"max_discount_pct": "15", "min_margin_pct": "40", "approval_threshold": "25000"}
    add(f"randomised #{i}", q, "combined")

out = __file__.replace("generate_cpq_golden.py", "cpq_golden.json")
json.dump({"generated_by": "tests/golden/generate_cpq_golden.py (independent Python reference)", "engine_policy": "docs/CPQ_CALCULATIONS.md", "seed": 20261203, "scenarios": scen}, open(out, "w"), indent=1)
print(len(scen), "scenarios;", sum(1 for s in scen if "error" in s["expected"]), "expected errors")
