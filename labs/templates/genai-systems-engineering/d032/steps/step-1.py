"""Step genai-systems-engineering/d032/s1 — FULL FIDELITY

Source step: parse your corpus preserving headings; store the section path with
each chunk. Ships with a seed corpus of three policy documents (one restricted)
so the mechanism runs immediately; drop your own .md files into corpus/ to make
it yours.
"""
import json, pathlib, re

ROOT = pathlib.Path(__file__).resolve().parent.parent
CORPUS = ROOT / "corpus"
OUT = ROOT / "artifacts" / "chunks.jsonl"

SEED = {
    "remote-work-policy.md": "# Remote Work Policy\n\n## Eligibility\nEmployees past probation may work remotely up to 3 days per week.\n\n## Equipment\nThe company provides a laptop and one monitor. Chairs are reimbursed to $300.\n\n## Security\nVPN is mandatory on public networks. Screens lock at 5 minutes.",
    "expense-policy.md": "# Expense Policy\n\n## Travel\nEconomy class under 6 hours; premium economy beyond. Book 14 days ahead.\n\n## Meals\nPer diem is $60 domestic, $85 international. Alcohol is not reimbursable.\n\n## Approval\nExpenses over $500 need director approval before spend.",
    "restricted-salary-bands.md": "# Salary Bands (RESTRICTED)\n\n## Engineering\nL3: 90-120k. L4: 115-150k. L5: 140-185k.\n\n## Access\nHR and directors only.",
}

CORPUS.mkdir(exist_ok=True)
for name, body in SEED.items():
    p = CORPUS / name
    if not p.exists():
        p.write_text(body)

chunks = []
for doc in sorted(CORPUS.glob("*.md")):
    text = doc.read_text()
    h1, h2 = "", ""
    buf, start_line = [], 1
    def flush(end_line):
        body = "\n".join(buf).strip()
        if body:
            chunks.append({
                "docId": doc.name,
                "sectionPath": f"{h1} > {h2}" if h2 else h1,
                "lines": [start_line, end_line],
                "text": body,
            })
    for i, line in enumerate(text.splitlines(), 1):
        m1, m2 = re.match(r"^# (.+)", line), re.match(r"^## (.+)", line)
        if m1 or m2:
            flush(i - 1); buf = []; start_line = i + 1
            if m1: h1, h2 = m1.group(1), ""
            else: h2 = m2.group(1)
        else:
            buf.append(line)
    flush(len(text.splitlines()))

OUT.parent.mkdir(exist_ok=True)
OUT.write_text("\n".join(json.dumps(c) for c in chunks))
for c in chunks:
    print(f"{c['docId']:<28} [{c['sectionPath']}] lines {c['lines'][0]}-{c['lines'][1]}")
assert all(c["sectionPath"] for c in chunks), "every chunk must carry its section path"
print(f"\nPASS: {len(chunks)} chunks, each with heading-derived section path -> artifacts/chunks.jsonl")
