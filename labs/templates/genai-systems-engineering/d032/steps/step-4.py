"""Step genai-systems-engineering/d032/s4 — FULL FIDELITY

Source step: retrieval-time permission filter; a restricted doc must NEVER
surface for an unprivileged caller — enforced by the database, not the prompt.
"""
import json, urllib.request
import pathlib as _pl, json as _json
_env = _json.loads((_pl.Path(__file__).resolve().parent.parent / "studio.env.json").read_text()) if (_pl.Path(__file__).resolve().parent.parent / "studio.env.json").exists() else {"ports": {}}
QDRANT = f"http://127.0.0.1:{_env['ports'].get('qdrant', 6333)}"


def embed_one(text):
    req = urllib.request.Request(
        "http://127.0.0.1:11434/api/embed",
        data=json.dumps({"model": "nomic-embed-text", "input": [text]}).encode(),
        headers={"Content-Type": "application/json"},
    )
    return json.load(urllib.request.urlopen(req, timeout=120))["embeddings"][0]

def search(vector, allowed):
    req = urllib.request.Request(
        f"{QDRANT}/collections/studio-d032/points/search",
        data=json.dumps({
            "vector": vector, "limit": 5, "with_payload": True,
            "filter": {"must": [{"key": "permission", "match": {"any": allowed}}]},
        }).encode(),
        headers={"Content-Type": "application/json"},
    )
    return json.load(urllib.request.urlopen(req, timeout=60))["result"]

q = embed_one("What are the engineering salary bands for L4?")
priv = search(q, ["all", "restricted"])
unpriv = search(q, ["all"])
print("privileged caller top hit:  ", priv[0]["payload"]["docId"])
print("unprivileged caller results:", [r["payload"]["docId"] for r in unpriv])
assert any("restricted" in r["payload"]["docId"] for r in priv), "privileged caller should see the salary doc"
assert all("restricted" not in r["payload"]["docId"] for r in unpriv), "LEAK: restricted doc surfaced without privilege"
print("PASS: the restricted document is invisible to the unprivileged caller —")
print("enforced by a Qdrant payload filter, not by asking the model nicely.")
