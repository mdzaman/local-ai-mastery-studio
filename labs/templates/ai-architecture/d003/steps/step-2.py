"""Step ai-architecture/d003/s2 — FULL FIDELITY

Source step: add a single tool schema so the model must call it; inspect the
tool-call message. Uses the local Ollama OpenAI-compatible endpoint.
"""
import json, urllib.request

tool = {
    "type": "function",
    "function": {
        "name": "get_weather",
        "description": "Get current weather for a city",
        "parameters": {
            "type": "object",
            "properties": {"city": {"type": "string"}},
            "required": ["city"],
        },
    },
}
req = urllib.request.Request(
    "http://127.0.0.1:11434/v1/chat/completions",
    data=json.dumps({
        "model": "qwen2.5:0.5b",
        "messages": [{"role": "user", "content": "What's the weather in Dhaka? Use the tool."}],
        "tools": [tool],
    }).encode(),
    headers={"Content-Type": "application/json"},
)
resp = json.load(urllib.request.urlopen(req, timeout=120))
msg = resp["choices"][0]["message"]
print(json.dumps(msg, indent=2)[:1200])
calls = msg.get("tool_calls") or []
assert calls, "model did not emit a tool call — inspect the raw message above and retry"
args = json.loads(calls[0]["function"]["arguments"])
print(f"\nPASS: tool call emitted: {calls[0]['function']['name']}({args})")
