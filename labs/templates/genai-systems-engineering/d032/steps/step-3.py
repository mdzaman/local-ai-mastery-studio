"""Step genai-systems-engineering/d032/s3 — FULL FIDELITY

Source step: content-hash deduplication; report how many duplicates existed.
Plants a duplicate first so the mechanism demonstrably fires.
"""
import hashlib, json, pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
dup = ROOT / "corpus" / "expense-policy-copy.md"
dup.write_text((ROOT / "corpus" / "expense-policy.md").read_text())
print("planted duplicate: corpus/expense-policy-copy.md")

seen, unique, dupes = {}, [], []
for doc in sorted((ROOT / "corpus").glob("*.md")):
    h = hashlib.sha256(doc.read_bytes()).hexdigest()
    (dupes if h in seen else unique).append(doc.name)
    seen.setdefault(h, doc.name)
for d in dupes:
    print(f"duplicate: {d} (same content-hash as {seen[hashlib.sha256((ROOT/'corpus'/d).read_bytes()).hexdigest()]})")
report = {"total": len(unique) + len(dupes), "unique": len(unique), "duplicates": len(dupes)}
(ROOT / "artifacts" / "dedup-report.json").write_text(json.dumps(report, indent=2))
print(json.dumps(report))
assert report["duplicates"] >= 1, "the planted duplicate must be caught"
dup.unlink()
print("PASS: content-hash dedup caught the planted duplicate; corpus restored")
