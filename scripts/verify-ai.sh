#!/usr/bin/env bash
# Live verification of the AI gateway against a REAL model (no mocks):
#   self-hosted:  bash deploy/sandbox/start-llm.sh && bash deploy/sandbox/start-api.sh   (Qwen2.5-0.5B-Instruct via llama.cpp)
#   hosted:       set AI_PROVIDER=openai|anthropic AI_API_KEY=… AI_EXTERNAL_ALLOWED=true and the tenant flag ai_external=true
# Writes request/response evidence to evidence/26-ai/. Exit code != 0 if any check fails.
set -euo pipefail
API=${API:-http://localhost:8080/api/v1}; OUT=${OUT:-$(dirname "$0")/../evidence/26-ai}; mkdir -p "$OUT"
export NO_PROXY=localhost,127.0.0.1
TOK=$(curl -s "$API/auth/login" -H 'content-type: application/json' -d '{"email":"demo@wigmore.dev","password":"WigmoreDemo2025!"}' | python3 -c 'import sys,json;print(json.load(sys.stdin)["token"])')
H=(-H "authorization: Bearer $TOK" -H 'content-type: application/json')
DOC=$(curl -s "$API/documents" "${H[@]}" -d '{"title":"AI verification MSA","content":{"type":"doc","content":[
 {"type":"paragraph","content":[{"type":"text","text":"The term of this agreement is twenty four months from the effective date."}]},
 {"type":"paragraph","content":[{"type":"text","text":"Liability of either party is capped at twelve months of fees paid under this agreement."}]},
 {"type":"paragraph","content":[{"type":"text","text":"Invoices are payable within thirty days of receipt."}]},
 {"type":"paragraph","content":[{"type":"text","text":"This agreement is governed by the laws of Ireland."}]}]}}' | python3 -c 'import sys,json;print(json.load(sys.stdin)["id"])')
fail=0
check() { python3 - "$1" "$2" <<'PY' || fail=1
import json,sys; f,expr=sys.argv[1],sys.argv[2]; d=json.load(open(f)); ok=eval(expr)
print(("PASS" if ok else "FAIL"), f.split('/')[-1], "|", expr); sys.exit(0 if ok else 1)
PY
}
curl -s "$API/ai/capabilities" "${H[@]}" > "$OUT/capabilities.json"
for q in "What is the liability cap?" "Which law governs the agreement?" "How long is the term?"; do
  n=$(echo "$q" | tr -cd 'a-zA-Z' | head -c 20)
  curl -s "$API/ai/ask" "${H[@]}" -d "{\"question\":\"$q\",\"document_id\":\"$DOC\"}" > "$OUT/ask-$n.json"
  check "$OUT/ask-$n.json" "d['provider']!='local' and d['grounded']==True and len(d['citations'])>=1 and all(c['document_id']=='$DOC' for c in d['citations'])"
done
curl -s "$API/ai/summarise" "${H[@]}" -d "{\"document_id\":\"$DOC\"}" > "$OUT/summarise.json"
check "$OUT/summarise.json" "d['provider']!='local' and len(str(d['result']['summary']))>20 and d['data_sent_externally']==False"
python3 - "$OUT" <<'PY'
import json,sys,glob; out=sys.argv[1]
rows=[json.load(open(f)) for f in sorted(glob.glob(out+'/ask-*.json'))]
print("model answers accepted:", sum(1 for r in rows if r['method']=='model'), "of", len(rows), "| extractive fallbacks:", sum(1 for r in rows if r['method']=='extractive'))
PY
date -u +"%Y-%m-%dT%H:%M:%SZ" > "$OUT/verified_at.txt"
exit $fail
