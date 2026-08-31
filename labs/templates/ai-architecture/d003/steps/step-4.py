"""Step ai-architecture/d003/s4 — FULL FIDELITY

Source step: print the full message history after each turn and confirm you
can point at where state lives. The answer this step teaches: state lives in
the messages array YOU maintain — the API is stateless.
"""
import json, urllib.request

def chat(messages):
    req = urllib.request.Request(
        "http://127.0.0.1:11434/v1/chat/completions",
        data=json.dumps({"model": "qwen2.5:0.5b", "messages": messages}).encode(),
        headers={"Content-Type": "application/json"},
    )
    return json.load(urllib.request.urlopen(req, timeout=120))["choices"][0]["message"]

history = [{"role": "user", "content": "My name is Mohammad. Reply in one short sentence."}]
history.append(chat(history))
history.append({"role": "user", "content": "What is my name? One word."})
history.append(chat(history))

for i, m in enumerate(history):
    print(f"turn {i}: {m['role']:<9} | {str(m.get('content'))[:90]}")
final = str(history[-1]["content"])
assert "ohammad" in final, f"model lost state it was given: {final!r}"
print("\nPASS: the model recalled the name ONLY because we resent the whole")
print("history — client-side messages array IS the conversation state.")
