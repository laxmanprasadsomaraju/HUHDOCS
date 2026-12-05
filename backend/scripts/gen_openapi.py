#!/usr/bin/env python3
"""Generate openapi.yaml from the Axum route definitions in src/routes/*.rs.

Every path/method in the file exists in the router (generated, not hand-maintained).
Request/response bodies are documented with curated schemas for the core endpoints and
a generic JSON object elsewhere; see docs/API.md for field-level notes.
Run: python3 scripts/gen_openapi.py > openapi.yaml
"""
import re, pathlib, json

ROOT = pathlib.Path(__file__).resolve().parent.parent
TAGS = {"identity": "Identity & access", "crm": "CRM", "catalogue": "Catalogue & CPQ", "documents": "Documents", "signing": "E-signature",
        "contracts": "Contracts (CLM)", "automation": "Forms & workflows", "dealrooms": "Deal rooms", "reports": "Reports", "payments": "Payments",
        "ai": "AI gateway", "integrations": "Integrations", "admin": "Settings & administration"}
PUBLIC_PREFIX = ("/public/", "/auth/login", "/auth/register", "/invitations/accept", "/webhooks/payments", "/hooks/", "/health", "/auth/mfa/verify")

SCHEMAS = {
  ("POST", "/auth/login"): {"type": "object", "required": ["email", "password"], "properties": {"email": {"type": "string", "format": "email"}, "password": {"type": "string"}, "totp": {"type": "string"}}},
  ("POST", "/auth/register"): {"type": "object", "required": ["email", "password", "name", "organization"], "properties": {"email": {"type": "string"}, "password": {"type": "string", "minLength": 12}, "name": {"type": "string"}, "organization": {"type": "string"}, "accept_terms": {"type": "boolean"}}},
  ("POST", "/documents"): {"type": "object", "required": ["title"], "properties": {"title": {"type": "string"}, "template_id": {"type": "string", "format": "uuid"}, "content": {"$ref": "#/components/schemas/ProseMirrorDoc"}, "variables": {"type": "object", "additionalProperties": {"type": "string"}}, "folder_id": {"type": "string"}, "tags": {"type": "array", "items": {"type": "string"}}}},
  ("PUT", "/documents/{id}"): {"type": "object", "properties": {"base_revision": {"type": "integer", "description": "Required when content changes; 409 on mismatch"}, "title": {"type": "string"}, "content": {"$ref": "#/components/schemas/ProseMirrorDoc"}, "variables": {"type": "object"}, "page_settings": {"type": "object"}, "checkpoint": {"type": "boolean"}}},
  ("POST", "/documents/{id}/recipients"): {"type": "object", "required": ["recipients"], "properties": {"signing_mode": {"type": "string", "enum": ["sequential", "parallel"]}, "recipients": {"type": "array", "items": {"$ref": "#/components/schemas/Recipient"}}}},
  ("POST", "/documents/{id}/send"): {"type": "object", "properties": {"message": {"type": "string"}}},
  ("POST", "/documents/{id}/transition"): {"type": "object", "required": ["to"], "properties": {"to": {"type": "string", "enum": ["draft", "awaiting_approval", "approved", "sent", "viewed", "partially_signed", "completed", "declined", "expired", "voided"]}, "reason": {"type": "string"}}},
  ("POST", "/public/sign/{token}/complete"): {"type": "object", "required": ["consent", "signature"], "properties": {"consent": {"type": "boolean", "const": True}, "initials": {"type": "string"}, "fields": {"type": "object"}, "signature": {"type": "object", "required": ["method", "value"], "properties": {"method": {"type": "string", "enum": ["typed", "drawn", "uploaded"]}, "value": {"type": "string", "description": "Typed name or PNG/JPEG data URL (≤500 KB)"}}}}},
  ("POST", "/public/sign/{token}/decline"): {"type": "object", "required": ["reason"], "properties": {"reason": {"type": "string"}}},
  ("POST", "/quotes/calculate"): {"$ref": "#/components/schemas/QuoteInput"},
  ("POST", "/quotes"): {"$ref": "#/components/schemas/QuoteInput"},
  ("POST", "/contacts"): {"type": "object", "required": ["first_name", "email"], "properties": {"first_name": {"type": "string"}, "last_name": {"type": "string"}, "email": {"type": "string", "format": "email"}, "phone": {"type": "string"}, "title": {"type": "string"}, "company_id": {"type": "string"}, "marketing_consent": {"type": "boolean"}}},
  ("POST", "/companies"): {"type": "object", "required": ["name"], "properties": {"name": {"type": "string"}, "domain": {"type": "string"}, "country": {"type": "string"}, "industry": {"type": "string"}}},
  ("POST", "/contracts/import"): {"type": "object", "required": ["text"], "properties": {"title": {"type": "string"}, "text": {"type": "string"}}},
  ("POST", "/reports/run"): {"type": "object", "required": ["dataset", "metrics"], "properties": {"dataset": {"type": "string"}, "metrics": {"type": "array", "items": {"type": "string"}}, "group_by": {"type": "array", "items": {"type": "string"}}, "filters": {"type": "array", "items": {"type": "object"}}, "relative": {"type": "string"}, "from": {"type": "string", "format": "date"}, "to": {"type": "string", "format": "date"}}},
  ("POST", "/api-keys"): {"type": "object", "required": ["name"], "properties": {"name": {"type": "string"}, "scopes": {"type": "array", "items": {"type": "string", "enum": ["read", "write", "send", "admin"]}}}},
  ("POST", "/webhook-endpoints"): {"type": "object", "required": ["url"], "properties": {"url": {"type": "string", "format": "uri"}, "events": {"type": "array", "items": {"type": "string"}}}},
}

def routes():
    out = []
    for f in sorted((ROOT / "src/routes").glob("*.rs")):
        src = f.read_text()
        for m in re.finditer(r'\.route\(\s*"([^"]+)",\s*((?:[a-z]+\([^()]*(?:\([^()]*\))?[^()]*\)\.?)+)', src):
            path, chain = m.group(1), m.group(2)
            for meth, handler in re.findall(r'(get|post|put|delete|patch)\(([a-z_]*)', chain):
                out.append((f.stem, path, meth.upper(), handler or "inline"))
    return out

def y(v, ind=0):
    return json.dumps(v)

lines = ["openapi: 3.1.0", "info:", "  title: Wigmore Doc API", "  version: 1.0.0",
         "  description: |", "    REST API for Wigmore Doc (Huhbyte AI). Generated from the Axum router by scripts/gen_openapi.py.",
         "    Authenticate with a session cookie (wd_session + x-csrf-token header for mutations) or `Authorization: Bearer wd_live_…` API keys.",
         "    Money values are decimal strings computed by the CPQ engine (cpq-1.0.0); never compute them client-side.",
         "servers:", "  - url: http://localhost:8080/api/v1", "    description: Local development",
         "security:", "  - bearer: []", "  - cookie: []", "tags:"]
for k, v in TAGS.items(): lines += [f"  - name: {json.dumps(v)}"]
lines.append("paths:")
by_path = {}
for mod, path, meth, handler in routes():
    if path == "/openapi.yaml" or path == "/health" and mod == "mod": continue
    by_path.setdefault(path, []).append((mod, meth, handler))
for path in sorted(by_path):
    lines.append(f"  {json.dumps(path)}:")
    params = re.findall(r"\{(\w+)\}", path)
    for mod, meth, handler in by_path[path]:
        op = meth.lower()
        lines.append(f"    {op}:")
        lines.append(f"      operationId: {mod}_{handler}_{op}")
        lines.append(f"      tags: [{json.dumps(TAGS.get(mod, mod))}]")
        lines.append(f"      summary: {json.dumps(handler.replace('_', ' ').capitalize())}")
        if path.startswith(PUBLIC_PREFIX): lines.append("      security: []")
        if params:
            lines.append("      parameters:")
            for p in params: lines += [f"        - name: {p}", "          in: path", "          required: true", "          schema: {type: string}"]
        if meth in ("POST", "PUT", "PATCH"):
            sch = SCHEMAS.get((meth, path), {"type": "object"})
            lines += ["      requestBody:", "        content:", "          application/json:", f"            schema: {y(sch)}"]
        lines += ["      responses:", "        '200': {description: OK, content: {application/json: {schema: {type: object}}}}" if meth != "POST" else "        '200': {description: OK}",
                  "        '201': {description: Created}" if meth == "POST" else "        '204': {description: No content}",
                  "        '400': {$ref: '#/components/responses/Error'}", "        '401': {$ref: '#/components/responses/Error'}",
                  "        '403': {$ref: '#/components/responses/Error'}", "        '404': {$ref: '#/components/responses/Error'}",
                  "        '409': {$ref: '#/components/responses/Error'}", "        '429': {$ref: '#/components/responses/Error'}"]
lines += ["components:", "  securitySchemes:", "    bearer: {type: http, scheme: bearer, description: 'API key wd_live_…'}",
          "    cookie: {type: apiKey, in: cookie, name: wd_session}",
          "  responses:", "    Error:", "      description: Error", "      content:", "        application/json:", "          schema: {$ref: '#/components/schemas/Error'}",
          "  schemas:",
          "    Error: " + y({"type": "object", "properties": {"error": {"type": "string"}, "message": {"type": "string"}}}),
          "    ProseMirrorDoc: " + y({"type": "object", "required": ["type"], "properties": {"type": {"const": "doc"}, "content": {"type": "array", "items": {"type": "object"}}}, "description": "Tiptap/ProseMirror JSON. Custom nodes: signatureField, pricingTable, pageBreak, paymentBlock, formField, video, columns, conditional, variable"}),
          "    Recipient: " + y({"type": "object", "required": ["name", "email"], "properties": {"name": {"type": "string"}, "email": {"type": "string"}, "role": {"type": "string", "enum": ["signer", "approver", "viewer"]}, "signing_order": {"type": "integer"}, "auth_method": {"type": "string", "enum": ["email_link", "email_otp", "access_code"]}, "access_code": {"type": "string"}, "deadline": {"type": "string", "format": "date-time"}, "fields": {"type": "array", "items": {"type": "object", "properties": {"kind": {"type": "string", "enum": ["signature", "initials", "date", "text", "checkbox", "dropdown", "attachment"]}, "label": {"type": "string"}, "required": {"type": "boolean"}, "options": {"type": "array", "items": {"type": "string"}}}}}}}),
          "    QuoteInput: " + y({"type": "object", "required": ["items"], "properties": {"company_id": {"type": "string"}, "contact_id": {"type": "string"}, "currency": {"type": "string", "default": "EUR"}, "term_months": {"type": "integer"}, "price_book_id": {"type": "string"}, "tax_mode": {"type": "string", "enum": ["exclusive", "inclusive"]}, "annual_uplift_pct": {"type": "string"}, "quote_discount": {"type": "object", "properties": {"percent": {"type": "string"}, "fixed": {"type": "string"}}}, "items": {"type": "array", "items": {"type": "object", "required": ["sku", "quantity"], "properties": {"sku": {"type": "string"}, "quantity": {"type": "string"}, "discount": {"type": "object"}, "optional": {"type": "boolean"}}}}}}),
          ]
print("\n".join(lines))
