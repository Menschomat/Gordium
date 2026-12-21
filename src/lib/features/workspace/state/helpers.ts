import type {
  ConfidenceTier,
  GenreView,
  ResolvedTrackView,
  WorkspaceSnapshot,
} from '../api/workspace';

export type AppTab = 'library' | 'genres' | 'swipe';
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
    pinnedGenreIds: [],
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

/** Strips brackets, quotes, and search-control punctuation for external provider queries. */
export function sanitizeSearchQuery(raw: string): string {
  return raw
    .replace(/['’]/g, '')
    .replace(/[^\p{L}\p{N}]+/gu, ' ')
    .trim();
}

export function isTrackSwipeEligible(track: ResolvedTrackView): boolean {
  return track.resolution.kind === 'missing' && track.availability.status === 'available';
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
