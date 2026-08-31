"""Step ai-architecture/d003/s1 — FULL FIDELITY (local provider)

Source step: pick one provider API and make a raw HTTP call — no SDK — and
read the full JSON response. Provider: the local Ollama OpenAI-compatible
endpoint (a real provider API, running on your machine).
"""
import json, urllib.request

req = urllib.request.Request(
    "http://127.0.0.1:11434/v1/chat/completions",
    data=json.dumps({
        "model": "qwen2.5:0.5b",
        "messages": [{"role": "user", "content": "Say hello in five words."}],
    }).encode(),
    headers={"Content-Type": "application/json"},
)
resp = json.load(urllib.request.urlopen(req, timeout=120))
print(json.dumps(resp, indent=2)[:1500])
assert "choices" in resp and resp["choices"][0]["message"]["content"], "no completion in response"
print("\nPASS: raw HTTP chat completion, no SDK — note id/usage/choices structure above")
