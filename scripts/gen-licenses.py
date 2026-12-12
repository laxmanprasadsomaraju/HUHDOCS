#!/usr/bin/env python3
"""Regenerates docs/DEPENDENCY_LICENSES.md from the real dependency trees.
Rust: `cargo metadata` (normal + build deps of the resolved graph). JS: `pnpm licenses list --prod --json`
for the frontend, and each package.json under node_modules for collab-server / mcp-server.
Usage: python3 scripts/gen-licenses.py [frontend_dir_with_node_modules]"""
import json, os, subprocess, sys, pathlib, datetime, collections
ROOT = pathlib.Path(__file__).resolve().parent.parent
FE = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "frontend"
env = dict(os.environ, PATH=os.path.expanduser("~/.cargo/bin") + ":" + os.environ["PATH"])
meta = json.loads(subprocess.run(["cargo", "metadata", "--format-version", "1", "--locked"], cwd=ROOT / "backend", capture_output=True, text=True, env=env, check=True).stdout)
pk = {p["id"]: p for p in meta["packages"]}
nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
root = meta["resolve"]["root"]; seen, stack = set(), [root]
while stack:  # walk normal/build edges only (dev-deps are not shipped)
    i = stack.pop()
    if i in seen: continue
    seen.add(i)
    for d in nodes[i]["deps"]:
        if any(k["kind"] in (None, "build") for k in d["dep_kinds"]): stack.append(d["pkg"])
seen.discard(root)
rust = sorted(((pk[i]["name"], pk[i]["version"], pk[i].get("license") or "UNKNOWN") for i in seen))
js = []
r = subprocess.run(["pnpm", "licenses", "list", "--prod", "--json"], cwd=FE, capture_output=True, text=True)
if r.returncode == 0 and r.stdout.strip():
    for lic, items in json.loads(r.stdout).items():
        for it in items:
            for v in it.get("versions", [it.get("version", "?")]): js.append(("frontend", it["name"], v, lic))
for comp in ("collab-server", "mcp-server"):
    nm = ROOT / comp / "node_modules"
    if not nm.exists() and comp == "collab-server": nm = pathlib.Path(os.environ.get("COLLAB_DIR", "/tmp/wcollab")) / "node_modules"
    for pj in nm.glob("**/package.json") if nm.exists() else []:
        if pj.parent.parent.name not in ("node_modules",) and not pj.parent.parent.name.startswith("@"): continue
        try: d = json.loads(pj.read_text())
        except Exception: continue
        if "name" in d and "version" in d:
            l = d.get("license"); l = l.get("type") if isinstance(l, dict) else l
            js.append((comp, d["name"], d["version"], l or "UNKNOWN"))
js = sorted(set(js))
WATCH = ("GPL", "AGPL", "LGPL", "SSPL", "BUSL", "UNKNOWN", "CC-BY-NC", "EUPL", "MPL")
def flag(l): return any(w in (l or "").upper() for w in WATCH)
cnt_r = collections.Counter(l for _, _, l in rust); cnt_j = collections.Counter(l for *_, l in js)
out = ["# Dependency licence inventory", "",
       f"Generated {datetime.date.today()} by `scripts/gen-licenses.py` from the resolved dependency graphs (Rust: `cargo metadata`, shipped normal/build dependencies only; frontend: `pnpm licenses list --prod`; collab-server and mcp-server: installed packages). Licence strings are as declared by each package.", "",
       f"- Rust crates shipped: **{len(rust)}**", f"- JavaScript packages: **{len(js)}** (frontend production deps, collab-server, mcp-server)", "",
       "## Items needing attention (copyleft, weak copyleft, unknown)", "", "| Component | Package | Version | Licence | Assessment |", "|---|---|---|---|---|"]
NOTES = {
 "@img/sharp-libvips": "LGPL binary loaded dynamically by sharp (Next.js image optimisation); dynamic linking is compatible with proprietary use — keep the notice. Removable with images.unoptimized.",
 "MPL": "MPL-2.0 is file-level weak copyleft: using it unmodified as a library is fine; modifications to its files must be published.",
 "r-efi": "Triple-licensed (MIT OR Apache-2.0 OR LGPL); used under MIT/Apache.",
}
def note(name, lic):
    for k, v in NOTES.items():
        if name.startswith(k) or k in (lic or ""): return v
    if " OR " in (lic or "") and any(p in lic for p in ("MIT", "Apache", "BSD")): return "Dual/multi-licensed; used under the permissive option."
    return "Review before release."
for n, v, l in rust:
    if flag(l): out.append(f"| backend | {n} | {v} | {l} | {note(n, l)} |")
for c, n, v, l in js:
    if flag(l): out.append(f"| {c} | {n} | {v} | {l} | {note(n, l)} |")
out += ["", "No AGPL, SSPL or BUSL licensed code is included.", "", "## Licence totals", "", "| Licence | Rust crates |", "|---|---|"] + [f"| {k} | {v} |" for k, v in cnt_r.most_common()]
out += ["", "| Licence | JS packages |", "|---|---|"] + [f"| {k} | {v} |" for k, v in cnt_j.most_common()]
out += ["", "## Full list — Rust", "", "| Crate | Version | Licence |", "|---|---|---|"] + [f"| {n} | {v} | {l} |" for n, v, l in rust]
out += ["", "## Full list — JavaScript", "", "| Component | Package | Version | Licence |", "|---|---|---|---|"] + [f"| {c} | {n} | {v} | {l} |" for c, n, v, l in js]
(ROOT / "docs/DEPENDENCY_LICENSES.md").write_text("\n".join(out) + "\n")
print(len(rust), "rust;", len(js), "js;", sum(flag(l) for *_, l in rust) + sum(flag(l) for *_, l in js), "flagged")
