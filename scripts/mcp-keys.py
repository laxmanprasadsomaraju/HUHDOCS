#!/usr/bin/env python3
"""Mint API keys for the MCP tests (demo org): prints AGENT_KEY and APPROVER_KEY exports."""
import json, urllib.request, http.cookiejar, sys
API = sys.argv[1] if len(sys.argv) > 1 else "http://localhost:8080/api/v1"
def session(email):
    cj = http.cookiejar.CookieJar(); op = urllib.request.build_opener(urllib.request.ProxyHandler({}), urllib.request.HTTPCookieProcessor(cj))
    r = op.open(urllib.request.Request(f"{API}/auth/login", json.dumps({"email": email, "password": "WigmoreDemo2025!"}).encode(), {"content-type": "application/json"}))
    return json.load(r)["token"], op
def key(email, name):
    tok, op = session(email)
    r = op.open(urllib.request.Request(f"{API}/api-keys", json.dumps({"name": name}).encode(), {"content-type": "application/json", "authorization": f"Bearer {tok}"}))
    return json.load(r)["key"]
print(f"export AGENT_KEY={key('rep@wigmore.dev', 'mcp-agent')} APPROVER_KEY={key('manager@wigmore.dev', 'mcp-approver')} WIGMORE_API_KEY={key('demo@wigmore.dev', 'mcp-test')}")
