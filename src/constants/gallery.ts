export const SORT_OPTIONS = [
  "Newest",
  "Oldest",
  "Largest",
  "Smallest",
  "Name",
] as const;

export const LAYOUT = {
  CARD_WIDTH: 215.047,
  CARD_HEIGHT: 338.016,
  GAP: 14.4,
  SETTINGS_HEIGHT: 44,
  PAGE_CONTROLS_HEIGHT: 40,
  MIN_COLUMNS: 6,
  MAX_COLUMNS: 8,
  MIN_ROWS: 2,
  MAX_ROWS: 3,
  MAX_PAGE_SIZE: 24,
  DEBOUNCE_MS: 150,
  MAX_THUMBNAILS_CACHE: 120,
} as const;

export const FILTER_PREFIXES = {
  tag: "$tag:",
  ext: "$ext:",
  dur: "$dur:",
  container: "$container:",
  date: "$date:",
  res: "$res:",
  w: "$w:",
  h: "$h:",
  asp: "$asp:",
  dup: "$duplicates",
} as const;
