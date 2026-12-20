import type { GenreView, ResolvedTrackView, WorkspaceSnapshot } from '../api/workspace';

export type AppTab = 'library' | 'genres' | 'swipe';
export type SwipeMode = 'fresh' | 'later';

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

export function isTrackSwipeEligible(track: ResolvedTrackView): boolean {
  return track.resolution.kind === 'missing' && track.availability.status === 'available';
}
