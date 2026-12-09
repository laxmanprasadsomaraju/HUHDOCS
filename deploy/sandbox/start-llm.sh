#!/bin/bash
# Self-hosted open-weight model for AI verification: llama.cpp server (MIT) + Qwen2.5-0.5B-Instruct (Apache-2.0),
# OpenAI-compatible API on :8090. No data leaves the machine. Downloads: see docs/AI_VERIFICATION.md.
D=/workspace/cache/llm
for p in $(pgrep -f "llama-server[ ].*--port 8090"); do kill $p; done; sleep 1
cd $D/llama-b13104 && LD_LIBRARY_PATH=$D/llama-b13104 setsid -f sh -c "exec ./llama-server -m $D/qwen2.5-0.5b-instruct-q4_k_m.gguf --host 127.0.0.1 --port 8090 -c 4096 -t 2 --alias qwen2.5-0.5b-instruct > /tmp/llm.log 2>&1 < /dev/null"
for i in $(seq 1 60); do curl -sf localhost:8090/health >/dev/null && break; sleep 1; done; curl -s localhost:8090/health; echo
