"""Step genai-systems-engineering/d032/s2 — FULL FIDELITY

Source step: attach metadata (source URI, section, dates, permissions tag) and
index with real embeddings into Qdrant. Needs: qdrant (Services screen -> Start
core-services) and Ollama with nomic-embed-text.
"""
import json, pathlib, urllib.request, datetime
import pathlib as _pl, json as _json
_env = _json.loads((_pl.Path(__file__).resolve().parent.parent / "studio.env.json").read_text()) if (_pl.Path(__file__).resolve().parent.parent / "studio.env.json").exists() else {"ports": {}}
QDRANT = f"http://127.0.0.1:{_env['ports'].get('qdrant', 6333)}"


ROOT = pathlib.Path(__file__).resolve().parent.parent
chunks = [json.loads(l) for l in (ROOT / "artifacts" / "chunks.jsonl").read_text().splitlines()]

def embed(texts):
    req = urllib.request.Request(
        "http://127.0.0.1:11434/api/embed",
        data=json.dumps({"model": "nomic-embed-text", "input": texts}).encode(),
        headers={"Content-Type": "application/json"},
    )
    return json.load(urllib.request.urlopen(req, timeout=120))["embeddings"]

def qdrant(method, path, body=None):
    req = urllib.request.Request(
        f"{QDRANT}{path}",
        data=json.dumps(body).encode() if body is not None else None,
        headers={"Content-Type": "application/json"}, method=method,
    )
    return json.load(urllib.request.urlopen(req, timeout=60))

vecs = embed([c["text"] for c in chunks])
dim = len(vecs[0])
qdrant("DELETE", "/collections/studio-d032")
qdrant("PUT", "/collections/studio-d032", {"vectors": {"size": dim, "distance": "Cosine"}})
now = datetime.datetime.now(datetime.timezone.utc).isoformat()
points = [{
    "id": i,
    "vector": v,
    "payload": {**{k: c[k] for k in ("docId", "sectionPath", "lines", "text")},
                "sourceUri": f"corpus/{c['docId']}",
                "createdAt": now, "modifiedAt": now,
                "permission": "restricted" if "restricted" in c["docId"] else "all"},
} for i, (c, v) in enumerate(zip(chunks, vecs))]
qdrant("PUT", "/collections/studio-d032/points?wait=true", {"points": points})
info = qdrant("GET", "/collections/studio-d032")
count = info["result"]["points_count"]
print(f"indexed {count} chunks at dim={dim}, each with sourceUri/section/dates/permission payload")
assert count == len(chunks)
print("PASS: metadata-rich vector index built in Qdrant with real embeddings")
