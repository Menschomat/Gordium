import type {
  ConfidenceTier,
  GenreView,
  ResolvedTrackView,
  WorkspaceSnapshot,
} from '../api/workspace';

export type AppTab = 'library' | 'genres' | 'swipe' | 'rekordbox';
export type SwipeMode = 'fresh' | 'later';

export interface ResolutionDisplay {
  text: string;
  tone: string;
}

export interface GenreTreeRow {
  genre: GenreView;
  depth: number;
  hasChildren: boolean;
}

export function emptySnapshot(): WorkspaceSnapshot {
  return {
    roots: [],
    tracks: [],
    genres: [],
    rules: [],
    reviewGroups: [],
    duplicateGroups: [],
    pinnedGenreIds: [],
    rekordbox: { enabled: false, xmlPath: null, exportXmlPath: null },
    loudness: { targetLufs: -9.0 },
    counts: {
      total: 0,
      assigned: 0,
      missingFresh: 0,
      missingLater: 0,
      unrecognized: 0,
      conflict: 0,
      lockedFormat: 0,
      unavailable: 0,
      offline: 0,
      unreadable: 0,
      duplicates: 0,
    },
    undoLabel: null,
    undoCount: 0,
  };
}

export function collectSubtreeIds(rootId: string, genres: GenreView[]): Set<string> {
  const result = new Set<string>();
  const stack = [rootId];
  while (stack.length > 0) {
    const current = stack.pop();
    if (!current || result.has(current)) continue;
    result.add(current);
    for (const g of genres) {
      if (g.parentId === current) {
        stack.push(g.id);
      }
    }
  }
  return result;
}

export function genreDisplayLabel(genre: GenreView): string {
  return genre.hasNameCollision ? genre.fullPath : genre.name;
}

export function trackDisplayTitle(track: ResolvedTrackView): string {
  return track.title && track.title.trim().length > 0 ? track.title : track.filename;
}

/** Strips brackets, catalog codes, upload noise, and search-control punctuation for SoundCloud queries. */
export function sanitizeSearchQuery(raw: string): string {
  const cleaned = raw
    // Leading track / vinyl side numbers (e.g. "01 - ", "A1 - ", "B2. ").
    .replace(/^\s*(?:[A-Da-d]\d|\d{1,3})\s*[-._)]+\s*/u, '')
    // Common DJ upload / mastering / video noise phrases.
    .replace(
      /\b(?:official\s+(?:visualizer|music\s+video|video|audio)|lyric\s+video|free\s+(?:download|dl)|master\s*v?\d+|premieres?|out\s+now)\b/giu,
      ' ',
    )
    // Technical specs (dB, kbps, bit depth, sample rate).
    .replace(/[-+]?\d+(?:\.\d+)?\s*db\b/giu, ' ')
    .replace(/\b\d{2,3}\s*kbps\b/giu, ' ')
    .replace(/\b(?:16|24|32)\s*bit\b/giu, ' ')
    .replace(/\b(?:44\.1|48|88\.2|96)\s*khz\b/giu, ' ')
    // Uppercase label catalog codes (e.g. VNR053, CAT-042, KNG004).
    .replace(/\b[A-Z]{2,6}[-_]?\d{2,5}\b/g, ' ')
    // Apostrophes removed so contractions stay one token.
    .replace(/['’]/g, '')
    // Replace remaining punctuation/brackets/control chars with spaces.
    .replace(/[^\p{L}\p{N}]+/gu, ' ')
    .trim();

  // Collapse immediately repeated 1-3 word prefixes (e.g. "KALTE LIEBE Kalte Liebe Rosen Sind Rot").
  const words = cleaned.split(/\s+/).filter(Boolean);
  for (let len = 3; len >= 1; len -= 1) {
    if (words.length >= len * 2) {
      const first = words.slice(0, len).join(' ').toLowerCase();
      const second = words
        .slice(len, len * 2)
        .join(' ')
        .toLowerCase();
      if (first === second) {
        return words.slice(len).join(' ');
      }
    }
  }
  return words.join(' ');
}

/** Builds a clean SoundCloud search query without duplicating an artist prefix already inside the title. */
export function buildSoundCloudSearchQuery(
  artist: string | null,
  title: string | null,
  filename: string,
): string {
  const stem = filename.replace(/\.[^.]+$/, '');
  const cleanArtist = artist?.trim() ?? '';
  const cleanTitle = title?.trim() ?? '';
  if (cleanArtist && cleanTitle) {
    const normArtist = sanitizeSearchQuery(cleanArtist).toLowerCase();
    const normTitle = sanitizeSearchQuery(cleanTitle).toLowerCase();
    const raw =
      normArtist && (normTitle === normArtist || normTitle.startsWith(`${normArtist} `))
        ? cleanTitle
        : `${cleanArtist} ${cleanTitle}`;
    return sanitizeSearchQuery(raw) || raw;
  }
  const fallback = [cleanArtist, cleanTitle].filter(Boolean).join(' ').trim() || stem;
  return sanitizeSearchQuery(fallback) || fallback;
}

export function isTrackSwipeEligible(track: ResolvedTrackView): boolean {
  return track.resolution.kind === 'missing' && track.availability.status === 'available';
}

export function isEditableTarget(target: EventTarget | null): boolean {
  return (
    target instanceof HTMLInputElement ||
    target instanceof HTMLTextAreaElement ||
    target instanceof HTMLSelectElement ||
    (target instanceof HTMLElement && target.isContentEditable)
  );
}

export function isInteractiveTarget(target: EventTarget | null): boolean {
  return isEditableTarget(target) || target instanceof HTMLButtonElement;
}

export function pathBasename(path: string): string {
  return path.split('/').filter(Boolean).pop() ?? path;
}

export function confidenceBadgeClass(tier: ConfidenceTier): string {
  if (tier === 'high') {
    return 'bg-emerald-500/15 text-emerald-700 dark:text-emerald-300';
  }
  if (tier === 'medium') {
    return 'bg-amber-500/15 text-amber-700 dark:text-amber-300';
  }
  return 'bg-neutral-500/15 text-neutral-600 dark:text-neutral-300';
}

export function resolutionDisplay(
  track: ResolvedTrackView,
  genreById: Map<string, GenreView>,
): ResolutionDisplay {
  const r = track.resolution;
  if (r.kind === 'approved') {
    const g = genreById.get(r.genreId);
    return {
      text: g ? genreDisplayLabel(g) : 'Approved',
      tone: 'text-emerald-700 dark:text-emerald-300',
    };
  }
  if (r.kind === 'matched') {
    const g = genreById.get(r.genreId);
    const via = r.via === 'exact_tag' ? 'tag' : r.via === 'alias' ? 'alias' : 'broad mapping';
    return {
      text: g ? `${genreDisplayLabel(g)} (${via})` : via,
      tone: 'text-emerald-700/90 dark:text-emerald-300/90',
    };
  }
  if (r.kind === 'missing') {
    return {
      text: track.swipeDeferred ? 'Missing (Later)' : 'Missing (Fresh)',
      tone: 'text-amber-700 dark:text-amber-300',
    };
  }
  if (r.kind === 'conflict') {
    return { text: 'Conflict — review', tone: 'text-amber-700 dark:text-amber-300' };
  }
  if (r.kind === 'locked_format') {
    return { text: 'Locked — convert to AIFF', tone: 'text-amber-700 dark:text-amber-300' };
  }
  return { text: 'Unrecognized — review', tone: 'text-amber-700 dark:text-amber-300' };
}

export function flattenGenreTree(
  genres: GenreView[],
  collapsedIds?: ReadonlySet<string>,
): GenreTreeRow[] {
  const byParent = new Map<string | null, GenreView[]>();
  const validIds = new Set(genres.map((g) => g.id));
  for (const g of genres) {
    const key = g.parentId && validIds.has(g.parentId) ? g.parentId : null;
    const list = byParent.get(key) ?? [];
    list.push(g);
    byParent.set(key, list);
  }
  const rows: GenreTreeRow[] = [];
  function visit(parentId: string | null, depth: number) {
    const list = (byParent.get(parentId) ?? []).sort(
      (a, b) => a.sortOrder - b.sortOrder || a.name.localeCompare(b.name),
    );
    for (const genre of list) {
      const hasChildren = (byParent.get(genre.id)?.length ?? 0) > 0;
      rows.push({ genre, depth, hasChildren });
      if (hasChildren && !(collapsedIds?.has(genre.id) ?? false)) {
        visit(genre.id, depth + 1);
      }
    }
  }
  visit(null, 0);
  return rows;
}
