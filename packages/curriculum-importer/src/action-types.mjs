/**
 * Deterministic execution-type classifier for curriculum source steps.
 *
 * Every one of the 900 source steps must map to exactly one execution type.
 * The classifier is evidence-weighted and emits a confidence margin. Anything
 * below MIN_MARGIN is returned as `unclassified` on purpose: the CI coverage
 * gate then fails, forcing a curated decision in step-overrides.json rather
 * than letting a low-confidence guess silently become "covered".
 */

export const ACTION_TYPES = /** @type {const} */ ([
  'automated',
  'guided_with_verification',
  'interactive_workspace',
  'reading_or_reference',
  'manual_external_with_evidence',
]);

export const MIN_MARGIN = 2;

/**
 * Tie-break precedence, strictest evidence requirement first. Applied only when
 * the top scores are within MIN_MARGIN of each other. Recorded on every step as
 * resolvedBy:'precedence' so the decision is auditable in the coverage report.
 */
export const PRECEDENCE = [
  'manual_external_with_evidence',
  'guided_with_verification',
  'automated',
  'interactive_workspace',
  'reading_or_reference',
];

/** Each rule: [type, weight, regex]. Weights are additive per matching rule. */
const RULES = [
  // ---- manual_external_with_evidence: leaves the machine / third party ----
  ['manual_external_with_evidence', 7, /\b(publish|publishing|published)\b/i],
  ['manual_external_with_evidence', 7, /\bpull request\b|\bPR to\b/i],
  ['manual_external_with_evidence', 6, /\b(open-source project|upstream|maintainer)\b/i],
  ['manual_external_with_evidence', 6, /\b(teach|present to|write-up for|blog post|circulate|share (it|this) with)\b/i],
  ['manual_external_with_evidence', 5, /\b(portfolio|public repo|public repository|GitHub)\b/i],
  ['manual_external_with_evidence', 4, /\b(sign up|create an account|hosted (service|provider))\b/i],
  ['manual_external_with_evidence', 4, /\b(recruit|ask (a|another) (colleague|person|human)|human-label|peer review)\b/i],

  // ---- reading_or_reference: consuming a source ----
  ['reading_or_reference', 7, /^(read|skim|study|watch|re-read)\b/i],
  ['reading_or_reference', 5, /\bread (the|through)\b/i],
  ['reading_or_reference', 4, /\b(the (paper|spec|specification|docs|documentation)|arXiv|RFC)\b/i],
  ['reading_or_reference', 3, /\b(review the (spec|paper|docs)|reference implementation)\b/i],

  // ---- automated: a machine can run and assert this ----
  ['automated', 6, /<code>/i],
  ['automated', 6, /\b(python3?|pip|uv|venv|npm|npx|cargo|curl|docker|docker compose|ollama|lms|llama\.cpp|pytest)\b/],
  ['automated', 5, /^(run|measure|compute|benchmark|profile|load-test|train|fine-tune|quantise|quantize|tokenize|index|embed|score|plot|chart|sweep|re-?run|replay|parse|sample|batch)\b/i],
  ['automated', 4, /\b(measure|benchmark|latency|p50|p95|p99|throughput|tokens\/s|nDCG|MRR|recall@|precision|perplexity|accuracy|cost per)\b/i],
  ['automated', 4, /^(implement|build|add|wire|instrument|assemble|extend|refactor|scaffold)\b/i],
  ['automated', 3, /\b(script|test suite|unit test|CI|eval(uation)? harness|dataset|corpus)\b/i],
  ['automated', 3, /\b(generate|produce) \d+|\b\d+ (tokens|queries|cases|documents|examples|runs)\b/i],

  // ---- guided_with_verification: user acts, Studio verifies the end state ----
  ['guided_with_verification', 6, /^(install|configure|set up|set-up|enable|deploy|serve|self-host|connect|register|provision)\b/i],
  ['guided_with_verification', 5, /\b(install|set up|configure|deploy|enable)\b.*\b(environment|server|service|daemon|cluster|container|database|collector|dashboard)\b/i],
  ['guided_with_verification', 4, /\b(expose|start|launch|boot|turn on|spin up)\b.*\b(server|service|endpoint|port|container)\b/i],
  ['guided_with_verification', 3, /\b(verify|confirm|check) that\b/i],
  ['guided_with_verification', 3, /\b(API key|credential|token|secret|\.env)\b/i],

  // ---- interactive_workspace: authored artefact inside Studio ----
  ['interactive_workspace', 6, /^(write|draw|diagram|document|decide|note|list|define|sketch|describe|explain|design|map|label|classify|enumerate|shortlist|draft|revise|summarise|summarize)\b/i],
  ['interactive_workspace', 6, /\b(DECISIONS\.md|ADR|in your own words|on paper|one-page|one page)\b/i],
  ['interactive_workspace', 4, /\b(write down|write up|record (the|your)|log (the|your|today)|keep a (log|note))\b/i],
  ['interactive_workspace', 4, /\b(trade-?off|rationale|justify|argue|reflect|hypothes)/i],
  ['interactive_workspace', 3, /^(pick|choose|identify|compare|find|select|triage|assess|consider)\b/i],

  // ---- tier 2: broader lexicon, lower weight so tier-1 rules still win ----
  // Mixed steps ("change the code AND note what you saw") resolve to the
  // executable type; the observation becomes the step's required evidence.
  ['automated', 3, /^(convert|print|stream|test|count|expand|try|inspect|split|replace|attach|return|include|restructure|introduce|apply|rewrite|swap|enforce|cap|trim|truncate|serialise|serialize|persist|cache|retry|deduplicate|merge|rerank|route|reduce|vary|freeze|shuffle|reorder|insert|emit|inject|trace|port|combine|derive|evaluate|prompt|load|feed|push|pull|clone|download|ingest|populate|propagate|export|version|rank|kill|fire|hold|update|remove|repeat|start|make|model|walk|mark|take|put|give|use|wrap|handle|show|analyse|analyze|grow|extract|schedule|compose|bring|parallelise|parallelize|automate|separate|adjust|encode|construct|package|scope|time|recompute|cut|connect|track|deploy|rebuild|simulate|collect|turn|launch|force|assess|tag|persist)\b/i],
  ['automated', 3, /\b(endpoint|schema|validator|pipeline|retriever|checkpoint|middleware|adapter|wrapper|handler|exception|traceback|stack trace|regression|golden set|holdout|p95|tokenizer|embedding|vector|chunk|reranker|guardrail|span|metric|counter)\b/i],
  ['automated', 2, /\b(agent|tool|prompt|runtime|index|log|token|trace|guard|corpus|query|model call)\b/i],
  ['interactive_workspace', 3, /\b(note (what|why|how|the)|write down|observe (how|what)|characterise|characterize|diagnose|explain why|state the trade)/i],
  ['interactive_workspace', 3, /^(for each|name |decide|choose)\b/i],

  // ---- tier 3: residual verb forms observed in the 900-step corpus ----
  ['manual_external_with_evidence', 8, /\bhave (a second person|someone|another person|somebody)\b/i],
  ['manual_external_with_evidence', 6, /\b(inter-rater|second (person|annotator)|another engineer)\b/i],
  ['automated', 3, /^(decompose|capture|plant|render|translate|produce|create|generate|fix|audit|attempt|visualise|visualize|demonstrate|close|set|move|report)\b/i],
  ['automated', 3, /\b(rerun|re-run|threshold|redaction|synthetic cases|saved views|audit trail|retry policy|provenance)\b/i],
  ['interactive_workspace', 4, /^(record which|review your own|estimate the|be honest)\b/i],
  ['interactive_workspace', 3, /\b(decision table|honest (about|limits)|engineer-days|qualitatively|describe what)\b/i],
];

/**
 * @param {string} text plain-text step
 * @param {string} html original HTML step (may contain <code>)
 * @returns {{actionType:string, confidence:number, margin:number, scores:Record<string,number>, matched:string[]}}
 */
export function classifyStep(text, html = '') {
  const hay = `${text} ${html}`;
  const scores = Object.fromEntries(ACTION_TYPES.map((t) => [t, 0]));
  const matched = [];
  for (const [type, weight, re] of RULES) {
    if (re.test(hay)) {
      scores[type] += weight;
      matched.push(`${type}+${weight}:${re.source.slice(0, 40)}`);
    }
  }
  const ranked = Object.entries(scores).sort((a, b) => b[1] - a[1]);
  const [topType, topScore] = ranked[0];
  const margin = topScore - ranked[1][1];

  // No rule matched at all -> genuinely unknown. Must be curated in
  // step-overrides.json; the coverage gate fails until it is.
  if (topScore === 0) {
    return { actionType: 'unclassified', confidence: 0, margin: 0, scores, matched, resolvedBy: 'none' };
  }

  if (margin >= MIN_MARGIN) {
    return { actionType: topType, confidence: topScore, margin, scores, matched, resolvedBy: 'score' };
  }

  // Near-tie: resolve by documented precedence rather than by rule ordering.
  // Strictest evidence requirement wins, because a step that both mutates code
  // and leaves the machine still needs the external evidence to be collected.
  const contenders = ranked.filter(([, v]) => v >= topScore - (MIN_MARGIN - 1) && v > 0).map(([t]) => t);
  for (const t of PRECEDENCE) {
    if (contenders.includes(t)) {
      return { actionType: t, confidence: topScore, margin, scores, matched, resolvedBy: 'precedence' };
    }
  }
  return { actionType: 'unclassified', confidence: topScore, margin, scores, matched, resolvedBy: 'none' };
}
