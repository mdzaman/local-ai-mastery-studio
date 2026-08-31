"""Step ai-architecture/d003/s5 — FULL FIDELITY

Source step: add an explicit max-turn stop condition and a total-token counter;
trigger the stop deliberately. A minimal agent loop with hard budgets.
"""
import json, urllib.request

MAX_TURNS = 3
MAX_TOKENS = 400

def chat(messages):
    req = urllib.request.Request(
        "http://127.0.0.1:11434/v1/chat/completions",
        data=json.dumps({"model": "qwen2.5:0.5b", "messages": messages}).encode(),
        headers={"Content-Type": "application/json"},
    )
    r = json.load(urllib.request.urlopen(req, timeout=120))
    return r["choices"][0]["message"], r.get("usage", {})

history = [{"role": "user", "content": "Keep asking me interesting one-line questions."}]
total_tokens, turn, stop_reason = 0, 0, None
while True:
    turn += 1
    if turn > MAX_TURNS:
        stop_reason = f"max turns ({MAX_TURNS}) reached"
        break
    msg, usage = chat(history)
    total_tokens += usage.get("total_tokens", 0)
    print(f"turn {turn}: tokens so far={total_tokens} | {str(msg['content'])[:70]}")
    history.append(msg)
    history.append({"role": "user", "content": "Another one."})
    if total_tokens > MAX_TOKENS:
        stop_reason = f"token budget ({MAX_TOKENS}) exceeded at {total_tokens}"
        break

print(f"\nSTOPPED: {stop_reason}")
assert stop_reason, "loop must stop by an explicit condition, never by luck"
print("PASS: the loop terminated by an explicit budget — an agent without a")
print("stopping condition is an outage, not a product.")
