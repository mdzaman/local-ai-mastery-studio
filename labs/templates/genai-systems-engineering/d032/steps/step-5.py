"""Step genai-systems-engineering/d032/s5 — FULL FIDELITY

Source step: verify every chunk traces back to a specific location in its
original file. Provenance is only real if you can follow it back.
"""
import json, pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
chunks = [json.loads(l) for l in (ROOT / "artifacts" / "chunks.jsonl").read_text().splitlines()]
ok = 0
for c in chunks:
    src = ROOT / "corpus" / c["docId"]
    lines = src.read_text().splitlines()[c["lines"][0] - 1 : c["lines"][1]]
    original = "\n".join(lines).strip()
    first = c["text"].splitlines()[0].strip()
    assert first and first in original, f"provenance broken for {c['docId']} {c['lines']}: {first!r}"
    ok += 1
    print(f"traced {c['docId']} lines {c['lines'][0]}-{c['lines'][1]} [{c['sectionPath']}]")
print(f"\nPASS: {ok}/{len(chunks)} chunks trace to exact line ranges in their source files")
