/**
 * Normalises both canonical HTML curricula into one machine-readable manifest.
 *
 * Every addressable unit of the source gets a stable ID and a content hash, so
 * the coverage gate can prove that nothing was dropped between the HTML source
 * and the shipped product.
 */
import { readSource, toText, stableHash } from './html-source.mjs';

export const TRACKS = [
  { trackId: 'genai-systems-engineering', file: 'genai-systems-engineering-mastery.html' },
  { trackId: 'ai-architecture', file: 'ai-architecture-mastery.html' },
];

/** Phase-terminal days carry the portfolio capstone for that phase. */
export const CAPSTONE_DAYS = [15, 30, 45, 60, 75, 90];

const pad3 = (n) => String(n).padStart(3, '0');

function normaliseResource(trackId, day, kind, index, r) {
  const url = r.url ?? null;
  let provider = null;
  if (url) {
    try { provider = new URL(url).hostname.replace(/^www\./, ''); } catch { provider = null; }
  }
  return {
    resourceId: `${trackId}/d${pad3(day)}/${kind}${index + 1}`,
    kind,
    index: index + 1,
    label: toText(r.lbl),
    labelHtml: r.lbl ?? '',
    url,
    provider,
    icon: r.ico ?? null,
    youtubeId: r.yt ?? null,
    external: true,
  };
}

export function buildTrack(trackId, sourcePath, classify, overrides) {
  const src = readSource(sourcePath);

  const phases = Object.entries(src.phases).map(([k, p]) => {
    const m = String(p.span).match(/(\d+)\s*[–-]\s*(\d+)/);
    return {
      phaseId: `${trackId}/p${k}`,
      phase: Number(k),
      num: p.num,
      name: p.name,
      span: p.span,
      dayStart: m ? Number(m[1]) : null,
      dayEnd: m ? Number(m[2]) : null,
    };
  });

  const days = src.curriculum.map((d) => {
    const dayId = `${trackId}/d${pad3(d.day)}`;

    const objectives = d.obj.map((o, i) => ({
      objectiveId: `${dayId}/o${i + 1}`, index: i + 1, html: o, text: toText(o),
    }));

    const vocabulary = d.vocab.map((v, i) => ({
      vocabId: `${dayId}/v${i + 1}`, index: i + 1,
      term: toText(v.t), definitionHtml: v.d, definitionText: toText(v.d),
    }));

    const steps = d.steps.map((s, i) => {
      const stepId = `${dayId}/s${i + 1}`;
      const text = toText(s);
      const c = classify(text, s);
      const ov = overrides[stepId];
      return {
        stepId, index: i + 1, html: s, text,
        actionType: ov ? ov.actionType : c.actionType,
        classifier: {
          proposed: c.actionType,
          confidence: c.confidence,
          margin: c.margin,
          resolvedBy: ov ? 'override' : c.resolvedBy,
          overrideRationale: ov ? ov.rationale : null,
        },
      };
    });

    const watch = d.watch.map((r, i) => normaliseResource(trackId, d.day, 'watch', i, r));
    const read = d.read.map((r, i) => normaliseResource(trackId, d.day, 'read', i, r));

    const isCapstone = CAPSTONE_DAYS.includes(d.day);

    const day = {
      dayId, trackId, phase: d.phase, day: d.day,
      title: toText(d.title), titleHtml: d.title,
      subtitle: toText(d.sub), subtitleHtml: d.sub,
      estimatedTime: d.time,
      isCapstone,
      capstoneId: isCapstone ? `${dayId}/capstone` : null,
      master: { html: d.master, text: toText(d.master) },
      objectives, vocabulary, steps, watch, read,
      build: {
        buildId: `${dayId}/build`,
        html: d.build,
        text: toText(d.build),
        artifactRequired: true,
      },
      conceptMap: d.visual
        ? { conceptMapId: `${dayId}/conceptmap`, present: true, format: /<svg/i.test(d.visual) ? 'svg' : 'table', html: d.visual }
        : { conceptMapId: `${dayId}/conceptmap`, present: false, format: 'none', html: null },
      notes: { noteFieldId: `${dayId}/notes`, persisted: true },
      progress: { progressId: `${dayId}/progress`, states: ['not_started', 'in_progress', 'blocked', 'complete', 'mastered'] },
    };
    day.sourceHash = stableHash({
      day: d.day, title: d.title, sub: d.sub, time: d.time, master: d.master,
      obj: d.obj, vocab: d.vocab, steps: d.steps, watch: d.watch, read: d.read,
      build: d.build, visual: d.visual ?? null,
    });
    return day;
  });

  const outcomes = {
    pathway: {
      pathwayId: `${trackId}/pathway`,
      title: src.outcomes.pathwayTitle,
      introHtml: src.outcomes.pathwayIntro,
      introText: toText(src.outcomes.pathwayIntro),
      stages: src.outcomes.pathway.map((p, i) => ({
        stageId: `${trackId}/pathway/s${i + 1}`, index: i + 1,
        stage: p.stage, role: p.role, level: p.level, after: p.after,
        capability: toText(p.capability), capabilityHtml: p.capability,
        skills: p.skills, titles: p.titles,
      })),
    },
    matrix: {
      matrixId: `${trackId}/matrix`,
      title: src.outcomes.matrixTitle,
      introHtml: src.outcomes.matrixIntro,
      introText: toText(src.outcomes.matrixIntro),
      entries: src.outcomes.matrix.map((m, i) => ({
        entryId: `${trackId}/matrix/e${i + 1}`, index: i + 1,
        skill: toText(m.skill), category: m.category, days: m.days, level: m.level,
      })),
    },
  };

  return {
    trackId,
    slug: src.meta.slug,
    tech: src.meta.tech,
    title: src.meta.pageTitle,
    durationLabel: src.meta.durationLabel,
    accent: src.meta.accent,
    meta: src.meta,
    source: { file: sourcePath.split('/').pop(), sha256: src.sha256, bytes: src.bytes },
    phases, days, outcomes,
  };
}

export function countTotals(tracks) {
  const t = {
    tracks: tracks.length, phases: 0, days: 0, objectives: 0, vocabulary: 0,
    steps: 0, watchResources: 0, readResources: 0, resources: 0, builds: 0,
    capstones: 0, conceptMaps: 0, noteFields: 0, progressRecords: 0,
    pathways: 0, pathwayStages: 0, matrices: 0, matrixEntries: 0,
  };
  for (const tr of tracks) {
    t.phases += tr.phases.length;
    t.days += tr.days.length;
    t.pathways += 1; t.matrices += 1;
    t.pathwayStages += tr.outcomes.pathway.stages.length;
    t.matrixEntries += tr.outcomes.matrix.entries.length;
    for (const d of tr.days) {
      t.objectives += d.objectives.length;
      t.vocabulary += d.vocabulary.length;
      t.steps += d.steps.length;
      t.watchResources += d.watch.length;
      t.readResources += d.read.length;
      t.builds += 1;
      t.noteFields += 1;
      t.progressRecords += 1;
      if (d.isCapstone) t.capstones += 1;
      if (d.conceptMap.present) t.conceptMaps += 1;
    }
  }
  t.resources = t.watchResources + t.readResources;
  return t;
}
