#!/usr/bin/env python3
"""Wigmore Doc scale + concurrency measurement (stdlib only).

Usage: python3 scripts/loadtest.py http://localhost:8090 scale@wigmore.dev 'WigmoreDemo2025!' out.json
Logs in once (session), mints one API key per virtual user (the API rate-limits per credential),
then measures: (1) single-user latency per endpoint, (2) mixed read workload at increasing
concurrency, (3) concurrent writes (document creation) for correctness + throughput.
"""
import json, sys, time, statistics, threading, urllib.request, http.cookiejar
from concurrent.futures import ThreadPoolExecutor

BASE, EMAIL, PW, OUT = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4]
API = BASE + "/api/v1"

NOPROXY = urllib.request.build_opener(urllib.request.ProxyHandler({}))

def req(method, path, body=None, headers=None, opener=None):
    data = json.dumps(body).encode() if body is not None else None
    r = urllib.request.Request(API + path, data=data, method=method, headers={"content-type": "application/json", **(headers or {})})
    t = time.perf_counter()
    try:
        with (opener or NOPROXY).open(r, timeout=60) as resp:
            raw = resp.read(); code = resp.status
    except urllib.error.HTTPError as e:
        raw = e.read(); code = e.code
    return code, (time.perf_counter() - t) * 1000, raw

cj = http.cookiejar.CookieJar(); op = urllib.request.build_opener(urllib.request.ProxyHandler({}), urllib.request.HTTPCookieProcessor(cj))
c, _, raw = req("POST", "/auth/login", {"email": EMAIL, "password": PW}, opener=op); assert c == 200, raw
csrf = next(x.value for x in cj if x.name == "wd_csrf")
keys = []
for i in range(50):
    c, _, raw = req("POST", "/api-keys", {"name": f"load-{i}-{int(time.time())}", "scopes": ["read", "write"]}, {"x-csrf-token": csrf}, op)
    assert c == 201, raw; keys.append(json.loads(raw)["key"])
H = lambda i: {"authorization": "Bearer " + keys[i % len(keys)]}

some_doc = json.loads(req("GET", "/documents?limit=1", headers=H(0))[2])
some_doc = (some_doc.get("items") or some_doc)[0]["id"] if isinstance(some_doc, dict) else some_doc[0]["id"]

READS = {
    "documents list (page 1, 50 rows)": ("GET", "/documents?limit=50", None),
    "documents full-text search": ("GET", "/documents?q=proposal&limit=50", None),
    "documents filter status=completed": ("GET", "/documents?status=completed&limit=50", None),
    "document detail": ("GET", f"/documents/{some_doc}", None),
    "contacts search (ILIKE)": ("GET", "/contacts?q=contact9999", None),
    "global search": ("GET", "/search?q=Document%2042", None),
    "home dashboard": ("GET", "/home", None),
    "KPI catalogue + values": ("GET", "/reports/kpis", None),
    "report: documents by status (100k rows)": ("POST", "/reports/run", {"dataset": "documents", "metrics": ["count"], "group_by": ["status"], "relative": "all_time"}),
    "report: events by kind (1M rows)": ("POST", "/reports/run", {"dataset": "activity", "metrics": ["events", "unique_documents"], "group_by": ["kind"], "relative": "all_time"}),
    "report: events by day, last 30 days": ("POST", "/reports/run", {"dataset": "activity", "metrics": ["events"], "group_by": ["day"], "relative": "last_30_days"}),
}

def pct(xs, p): xs = sorted(xs); return round(xs[min(len(xs) - 1, int(round(p / 100 * (len(xs) - 1))))], 1)
res = {"started": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()), "base": BASE, "single_user": {}, "concurrency": [], "writes": {}}

# 1. single-user latency (3 warm-up + 20 measured)
for name, (m, p, b) in READS.items():
    for _ in range(3): req(m, p, b, H(0))
    lat, codes = [], set()
    for _ in range(20): c, ms, _ = req(m, p, b, H(0)); lat.append(ms); codes.add(c)
    res["single_user"][name] = {"p50_ms": pct(lat, 50), "p95_ms": pct(lat, 95), "max_ms": round(max(lat), 1), "status": sorted(codes)}
    print(f"{name:45s} p50 {pct(lat,50):8.1f}  p95 {pct(lat,95):8.1f}  {sorted(codes)}", flush=True)

# 2. mixed read workload at increasing concurrency, fixed 15 s per level
mix = [READS[k] for k in ["documents list (page 1, 50 rows)", "documents full-text search", "document detail", "contacts search (ILIKE)", "home dashboard", "report: documents by status (100k rows)"]]
for vus in [1, 10, 25, 50]:
    lat, errs, n = [], 0, 0; lock = threading.Lock(); stop = time.time() + 15
    def worker(i):
        nonlocal_ = 0
        k = 0
        while time.time() < stop:
            m, p, b = mix[(i + k) % len(mix)]; k += 1
            c, ms, _ = req(m, p, b, H(i))
            with lock:
                lat.append(ms)
                if c >= 400: globals()["_e"] = globals().get("_e", 0) + 1
    globals()["_e"] = 0
    t0 = time.time()
    with ThreadPoolExecutor(vus) as ex: list(ex.map(worker, range(vus)))
    dur = time.time() - t0
    row = {"virtual_users": vus, "duration_s": round(dur, 1), "requests": len(lat), "rps": round(len(lat) / dur, 1), "p50_ms": pct(lat, 50), "p95_ms": pct(lat, 95), "p99_ms": pct(lat, 99), "errors": globals()["_e"]}
    res["concurrency"].append(row); print(row, flush=True)

# 3. concurrent writes: 50 users x 10 document creations
created, wlat, werr = [], [], 0; lock = threading.Lock()
def writer(i):
    global werr
    for j in range(10):
        c, ms, raw = req("POST", "/documents", {"title": f"load {i}-{j}", "content": {"type": "doc", "content": [{"type": "paragraph", "content": [{"type": "text", "text": "x"}]}]}}, H(i))
        with lock:
            wlat.append(ms)
            if c == 201: created.append(json.loads(raw)["id"])
            else: werr += 1
t0 = time.time()
with ThreadPoolExecutor(50) as ex: list(ex.map(writer, range(50)))
dur = time.time() - t0
res["writes"] = {"virtual_users": 50, "requests": len(wlat), "created": len(created), "unique_ids": len(set(created)), "errors": werr, "duration_s": round(dur, 2), "rps": round(len(wlat) / dur, 1), "p50_ms": pct(wlat, 50), "p95_ms": pct(wlat, 95)}
print(res["writes"], flush=True)
json.dump(res, open(OUT, "w"), indent=2)
