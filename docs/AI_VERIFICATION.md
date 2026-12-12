# AI — design, guardrails and verification

## Model access (in order of preference)

1. **Self-hosted** (`AI_SELF_HOSTED_URL`, OpenAI-compatible: llama.cpp, vLLM, Ollama, TGI). Content stays on your infrastructure; `data_sent_externally=false`. Tenants can opt out (`feature_flags.ai_llm=false`).
2. **External** (`AI_PROVIDER=openai|anthropic`, `AI_API_KEY`) only when the operator sets `AI_EXTERNAL_ALLOWED=true` **and** the organisation enables `ai_external`.
3. **None**: retrieval and extractive answers still work; generation capabilities explain what to configure.

## Grounding contract (enforced in code — `backend/src/routes/ai_grounded.rs`)

* Retrieval is deterministic: PostgreSQL full-text candidates → BM25 passage ranking (light stemming).
* Only retrieved passages are shown to the model, fenced as untrusted data (prompt-injection text inside documents is data, not instructions).
* The answer must cite passages as `[S1]…`; every sentence of ≥ 5 words needs a citation to a passage that was actually provided.
* An uncited one-sentence answer is accepted only if ≥ 80 % of its content words occur in one passage (`model_verified_overlap`).
* Anything else is **rejected** and the user gets the best passage verbatim (`extractive`), with the rejection reason returned.
* If the model claims "not in sources" while retrieval found matches, the extractive passage is shown.
* Responses always include the cited passages (document id, title, offset) so a person can check them.

Pricing: AI never produces prices. Guided selling maps answers to SKUs with tenant rules; a model may only
propose answers to the predefined questions, values outside the allowed set are discarded, and totals come from the CPQ engine.

## Tests

* `backend/tests/ai_grounded.rs` (deterministic OpenAI-compatible stub): cited answer accepted, hallucination rejected → extractive, citation to a passage never provided rejected, cross-document retrieval, tenant isolation, tenant opt-out, CSV export, guided selling rules and validated model mapping.
* Unit tests: BM25 ranking, citation checker, overlap verifier, guided-selling validation.

## Live model verification (no mocks)

```
bash deploy/sandbox/start-llm.sh      # llama.cpp b13104 (MIT) + Qwen2.5-0.5B-Instruct Q4_K_M (Apache-2.0) on :8090
bash deploy/sandbox/start-api.sh      # exports AI_SELF_HOSTED_URL when the model is up
bash scripts/verify-ai.sh             # writes evidence/26-ai/*.json; exit 0 = all checks passed
```

Downloads: `https://github.com/ggml-org/llama.cpp/releases/download/b13104/llama-b13104-bin-ubuntu-arm64.tar.gz`,
`https://huggingface.co/Qwen/Qwen2.5-0.5B-Instruct-GGUF/resolve/main/qwen2.5-0.5b-instruct-q4_k_m.gguf`.

The 0.5 B model is a **verification** model (it proves the end-to-end call path and that the guardrails hold
against a real, imperfect model). Its raw answers are frequently uncited and get rejected — see
`evidence/26-ai/ask-*.json` (`model_answer_rejected`). For production quality use a 7 B+ instruct model
self-hosted, or an external provider under the opt-in rules above, and rerun `scripts/verify-ai.sh`.
