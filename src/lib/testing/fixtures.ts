import type { GenreView, ResolvedTrackView } from '$lib/features/workspace/api/workspace';

export function makeTrack(overrides: Partial<ResolvedTrackView> = {}): ResolvedTrackView {
  return {
    id: 't-1',
    canonicalPath: '/music/track.mp3',
    rootId: 'r-1',
    filename: 'track.mp3',
    folderPath: '/music',
    title: 'Track 1',
    artist: 'Artist 1',
    mix: null,
    releaseAlbum: null,
    label: null,
    year: null,
    bpm: null,
    musicalKey: null,
    sourceLinks: [],
    playbackReports: [],
    durationSecs: 180,
    format: 'MP3',
    detectedContainer: 'MP3',
    extensionMismatch: false,
    codec: 'MP3',
    sampleRateHz: 44100,
    bitDepth: null,
    bitrateKbps: 320,
    bitrateKind: 'cbr',
    channels: 2,
    hasArtwork: false,
    integratedLufs: null,
    truePeakDbtp: null,
    replayGainDb: null,
    originalGenres: [],
    previousOriginalGenres: null,
    sourceTagsChanged: false,
    approvedGenreId: null,
    swipeDeferred: false,
    availability: { status: 'available' },
    fileSize: 1024,
    id3Locked: false,
    resolution: { kind: 'missing' },
    ...overrides,
  };
}

export function makeGenre(overrides: Partial<GenreView> = {}): GenreView {
  return {
    id: 'g-1',
    name: 'House',
    parentId: null,
    sortOrder: 0,
    fullPath: 'House',
    hasNameCollision: false,
    directCount: 0,
    inclusiveCount: 0,
    ...overrides,
  };
}
