import {STANDARD_RESOLUTIONS, UNIT} from "../constants/general";
import type {FilePath, FilterDate, FilterDuration, FilterResolution} from "../constants/types";

/**
 * Returns text trimmed to specific threshold.
 * @param text - text to trim.
 * @param threshold - from which character text should be trimmed.
 * @returns text trimmed at given threshold, if threshold is over text size returns unchanged text.
 */
export const trimText = (text: string, threshold: number = 50): string => {
    return (text.length < threshold) ? text : text.substring(0, threshold) + '...'
}

export const upperFirstLetter = (word: String): string => {
    return word[0].toUpperCase() + word.substring(1)
}

export const upperFirstLetterInWords = (wordsString: string): string => {
    return wordsString.split(/\s+/).map(upperFirstLetter).join(' ')
}

/**
 * Formats duration in seconds to human readable string.
 * @param duration - duration in seconds.
 * @returns duration formatted to human readable text form follwing format `(hh:)mm:ss`.
 */
export const formatDuration = (duration: number): string => {
    const hours = Math.floor(duration / 3600)
    const minutes = Math.floor((duration % 3600) / 60)
    const seconds = Math.floor(duration % 60)

    const formattedMinutes = minutes.toString().padStart(2, '0')
    const formattedSeconds = seconds.toString().padStart(2, '0')

    if (hours > 0) {
        return `${hours}:${formattedMinutes}:${formattedSeconds}`
    }

    return `${minutes}:${formattedSeconds}`
};

/**
 * Formats width and height to resolution standard or one string.
 * If resolution is within 5% tolerance the standard is displayed with prefix `~`.
 * @param width - width in pixels.
 * @param height  - height in pixels.
 * @returns matching resolution standard, if cannot be found returns `w×h`.
 */
export const formatResolution = (width: number, height: number): string => {
    const TOLERANCE_PERCENT = 5;
    const [w, h] = width >= height ? [width, height] : [height, width];

    for (const res of STANDARD_RESOLUTIONS) {
        if (w === res.width && h === res.height) {
            return res.name;
        }
    }

    for (const res of STANDARD_RESOLUTIONS) {
        const widthDiff = (Math.abs(w - res.width) / res.width) * 100;
        const heightDiff = (Math.abs(h - res.height) / res.height) * 100;

        if (widthDiff <= TOLERANCE_PERCENT && heightDiff <= TOLERANCE_PERCENT) {
            return '~' + res.name;
        }
    }

    return `${width}×${height}`;
};

/**
 * Extracts name, directory and extension of the file from absolute path.
 * @param path - absolute path to the file.
 * @returns object separating name, directory and extension of the file from its absolute path.
 */
export const formatPath = (path: string): FilePath => {
    const normalized = path.replace(/\\/g, '/')
    const lastSlashIndex = normalized.lastIndexOf('/')

    const directory = lastSlashIndex >= 0 ? path.slice(0, lastSlashIndex) : ''
    const fullName = lastSlashIndex >= 0 ? path.slice(lastSlashIndex + 1) : path

    const lastDotIndex = fullName.lastIndexOf('.')
    const name = lastDotIndex > 0 ? fullName.slice(0, lastDotIndex) : fullName
    const extension = fullName.slice(lastDotIndex + 1)

    return {name, directory, extension}
}

/**
 * Formats bytes into human readable format with unit.
 * @param bytes - number of bytes.
 * @returns bytes matched to maximum possible size with unit indicator.
 */
export const formatSize = (bytes: number): string => {
    if (bytes >= UNIT.GB) return (bytes / UNIT.GB).toFixed(2) + ' GB'
    if (bytes >= UNIT.MB) return (bytes / UNIT.MB).toFixed(2) + ' MB'
    if (bytes >= UNIT.kB) return (bytes / UNIT.kB).toFixed(2) + ' kB'
    return bytes + ' B'
}

/**
 * Converts passed binary data into BLOB and returns URL for it.
 * @param bytes - `Uint8Array` of bytes.
 * @returns URL containing BLOB object for given bytes.
 */
export const makeBlobURL = (bytes: Uint8Array): string => {
    const blob = new Blob([bytes as BlobPart], {type: 'image/webp'})
    return URL.createObjectURL(blob)
}

/**
 * Creates debounced wrapper for provided function.
 * @param fn - function wrapped by the debouncer. Must return `void`.
 * @param delay - debounding delay.
 * @returns function wrapped with debouncer.
 * @example
 * ```ts
 * const dFn = createDebounce((a: any) => {console.log(a)}, 150)
 * dFn()
 * ```
 */
export const createDebounce = <T extends (...args: any[]) => void>(fn: T, delay: number) => {
    let timeoutId: ReturnType<typeof setTimeout> | null = null

    const debounced = (...args: Parameters<T>) => {
        if (timeoutId) clearTimeout(timeoutId)
        timeoutId = setTimeout(() => fn(...args), delay)
    }

    debounced.cancel = () => {
        if (timeoutId) clearTimeout(timeoutId)
        timeoutId = null
    }

    return debounced
}

/**
 * Executes given function after passed delay. During delay changes cursor to processing.
 * @param fn - function to be executed.
 * @param delay - delay after which function will execute.
 * @returns result of the executed function.
 */
export const fakeProcessing = async <T>(fn: () => Promise<T>, delay?: number): Promise<T> => {
    const style = document.createElement('style')
    style.textContent = '* { cursor: progress !important; }'
    document.head.appendChild(style)
    try {
        await new Promise(_ => setTimeout(_, delay ?? 0))
        return await fn()
    } finally {
        style.remove()
    }
}

/**
 * Dummy function to satisfy ARIA requirements.
 */
export const _ = (..._: any[]) => {
}

/**
 * Parses duration from string to seconds.
 * @param raw - duration in human readable format `(hh)`h`(mm)`m`ss`(s).
 * @returns duration in seconds.
 * @example
 * ```ts
 * parseDurationString("12s") // 12
 * parseDurationString("2m12") // 132
 * parseDurationString("1h2m12s") // 3732
 * ```
 */
const parseDurationString = (raw: string): number | null => {
    const pattern = /^(?:(\d+)h)?(?:(\d+)m)?(?:(\d+)s?)?$/
    const match = raw.match(pattern)

    if (!match || (!match[1] && !match[2] && !match[3])) return null

    const hours = parseInt(match[1] || '0')
    const minutes = parseInt(match[2] || '0')
    const seconds = parseInt(match[3] || '0')

    return hours * 3600 + minutes * 60 + seconds
}

/**
 * Parses duration filter string into `FilterDuration` object for the `FileFilter`.
 *
 * Uses `parseDurationString function.
 * @param value - duration filter string.
 * @returns object representing filtering operation for the duration or `null` if parsing fails.
 * @example
 * ```ts
 * parseDurationFilter(">12s") // {type: 'GreaterThan', value: 12}
 * parseDurationFilter("12-5m") // {type: 'Range', value: [12, 300]}
 * ```
 */
export const parseDurationFilter = (value: string): FilterDuration | null => {
    if (value.startsWith('>=')) {
        const seconds = parseDurationString(value.slice(2))
        if (seconds === null) return null
        return {type: 'GreaterThanEq', value: seconds}
    }

    if (value.startsWith('>')) {
        const seconds = parseDurationString(value.slice(1))
        if (seconds === null) return null
        return {type: 'GreaterThan', value: seconds}
    }

    if (value.startsWith('<=')) {
        const seconds = parseDurationString(value.slice(2))
        if (seconds === null) return null
        return {type: 'LessThanEq', value: seconds}
    }

    if (value.startsWith('<')) {
        const seconds = parseDurationString(value.slice(1))
        if (seconds === null) return null
        return {type: 'LessThan', value: seconds}
    }

    const rangeParts = value.match(/^(.+?)-([^-].*)$/)
    if (rangeParts) {
        const from = parseDurationString(rangeParts[1])
        const to = parseDurationString(rangeParts[2])
        if (from === null || to === null) return null
        return {type: 'Range', value: [from, to]}
    }

    const seconds = parseDurationString(value)
    if (seconds === null) return null
    return {type: 'Exact', value: seconds}
}

/**
 * Parses date filter string into `FilterDate` object for the `FileFilter`.
 * @param value - date filter in text.
 * @returns object representing filtering operation for modification date or `null` if parsing fails.
 * @example
 * ```ts
 * parseDateFilter("<2025-01-01") // {type: 'Before', value: 1735686000}
 * parseDateFilter("2022..2025") // {type: 'YearRange', value: [2022, 2025]}
 * ```
 */
export function parseDateFilter(value: string): FilterDate | null {
    const yearRangeMatch = value.match(/^(\d{4})\.\.(\d{4})$/);
    if (yearRangeMatch) {
        return {
            type: 'YearRange',
            value: [parseInt(yearRangeMatch[1], 10), parseInt(yearRangeMatch[2], 10)]
        };
    }

    const dateRangeMatch = value.match(/^(\d{4}-\d{2}-\d{2})\.\.(\d{4}-\d{2}-\d{2})$/);
    if (dateRangeMatch) {
        const startTimestamp = new Date(`${dateRangeMatch[1]}T00:00:00Z`).getTime() / 1000;
        const endTimestamp = new Date(`${dateRangeMatch[2]}T23:59:59Z`).getTime() / 1000;

        return {
            type: 'Range',
            value: [Math.floor(startTimestamp), Math.floor(endTimestamp)]
        };
    }

    const beforeMatch = value.match(/^<(\d{4}-\d{2}-\d{2})$/);
    if (beforeMatch) {
        const timestamp = new Date(`${beforeMatch[1]}T00:00:00Z`).getTime() / 1000;
        return {type: 'Before', value: Math.floor(timestamp)};
    }

    const afterMatch = value.match(/^>(\d{4}-\d{2}-\d{2})$/);
    if (afterMatch) {
        const timestamp = new Date(`${afterMatch[1]}T00:00:00Z`).getTime() / 1000;
        return {type: 'After', value: Math.floor(timestamp)};
    }

    const dateMatch = value.match(/^(\d{4})-(\d{2})-(\d{2})$/);
    if (dateMatch) {
        const timestamp = new Date(`${value}T00:00:00Z`).getTime() / 1000;
        return {type: 'Exact', value: Math.floor(timestamp)};
    }

    const monthMatch = value.match(/^(\d{4})-(\d{2})$/);
    if (monthMatch) {
        return {
            type: 'Month',
            value: [parseInt(monthMatch[1], 10), parseInt(monthMatch[2], 10)]
        };
    }

    const yearMatch = value.match(/^(\d{4})$/);
    if (yearMatch) {
        return {type: 'Year', value: parseInt(yearMatch[1], 10)};
    }

    const yearAfterMatch = value.match(/^>(\d{4})$/)
    if (yearAfterMatch) {
        return {type: 'YearAfter', value: parseInt(yearAfterMatch[1], 10)}
    }

    const yearBeforeMatch = value.match(/^<(\d{4})$/)
    if (yearBeforeMatch) {
        return {type: 'YearBefore', value: parseInt(yearBeforeMatch[1], 10)}
    }

    return null;
}

/**
 * Parses resolution filter string into `FilterResolution` object for the `FileFilter`.
 * @param value - resolution filter in text.
 * @returns object representing filtering operation for resolution or `null` if parsing fails.
 * @example
 * ```ts
 * parseResFilter("HD~15") // {type: 'Tolerance', value: [1280, 720, 15, true]}
 * parseResFilter("1920x1080") // {type: 'Exact', value: [1920, 1080, false]}
 * parseResFilter("Full HD") // {type: 'Exact', value: [1920, 1080, true]}
 * ```
 */
export const parseResFilter = (value: string): FilterResolution | null => {
    const exactMatch = value.match(/^(~)?(\d+)[xX](\d+)(?:~(\d+(?:\.\d+)?))?$/);
    if (exactMatch) {
        const w = parseInt(exactMatch[2], 10);
        const h = parseInt(exactMatch[3], 10);
        const isApprox = !!exactMatch[1];
        const tol = exactMatch[4] ? parseFloat(exactMatch[4]) : (isApprox ? 5 : 0);

        if (tol > 0) return {type: 'Tolerance', value: [w, h, tol, false]};
        return {type: 'Exact', value: [w, h, false]};
    }

    const nameMatch = value.match(/^(~)?([^~]+?)(?:~(\d+(?:\.\d+)?))?$/);
    if (nameMatch) {
        const isApprox = !!nameMatch[1];
        const nameToFind = nameMatch[2].trim().toLowerCase();
        const tol = nameMatch[3] ? parseFloat(nameMatch[3]) : (isApprox ? 5 : 0);

        const found = STANDARD_RESOLUTIONS.find(r =>
            r.name.toLowerCase() === nameToFind ||
            (r.aliases && r.aliases.some(alias => alias.toLowerCase() === nameToFind))
        );

        if (found) {
            if (tol > 0) return {type: 'Tolerance', value: [found.width, found.height, tol, true]};
            return {type: 'Exact', value: [found.width, found.height, true]};
        }
    }

    return null;
}

/**
 * Parses dimension resolution filter string into `FilterResolution` object for the `FileFilter`.
 * @param dim - `'w'` or `'h'` to indicate which dimension should be filtered.
 * @param value - dimension filter in text.
 * @returns object representing filtering operation for specified dimension of the resolution or `null` if parsing fails.
 * @example
 * ```ts
 * parseDimensionFilter('w', ">=1280") // {type: 'WidthGreaterEq', value: 1280}
 * parseDimensionFilter('h', "~720") // {type: 'HeightTolerance', value: [720, 5]}
 * ```
 */
const parseDimensionFilter = (dim: 'w' | 'h', value: string): FilterResolution | null => {
    const match = value.match(/^(>=|<=|>|<)?(~)?(\d+)(?:~(\d+(?:\.\d+)?))?$/);
    if (!match) return null;

    const op = match[1] || '=';
    const isApprox = !!match[2];
    const val = parseInt(match[3], 10);
    const tol = match[4] ? parseFloat(match[4]) : (isApprox ? 5 : 0);

    if (tol > 0) {
        return dim === 'w'
            ? {type: 'WidthTolerance', value: [val, tol]}
            : {type: 'HeightTolerance', value: [val, tol]};
    }

    if (op === '>=') return dim === 'w' ? {type: 'WidthGreaterEq', value: val} : {type: 'HeightGreaterEq', value: val};
    if (op === '>') return dim === 'w' ? {type: 'WidthGreater', value: val} : {type: 'HeightGreater', value: val};
    if (op === '<=') return dim === 'w' ? {type: 'WidthLessEq', value: val} : {type: 'HeightLessEq', value: val};
    if (op === '<') return dim === 'w' ? {type: 'WidthLess', value: val} : {type: 'HeightLess', value: val};

    return dim === 'w' ? {type: 'Width', value: val} : {type: 'Height', value: val};
}

export const parseWidthFilter = (value: string): FilterResolution | null => parseDimensionFilter('w', value);
export const parseHeightFilter = (value: string): FilterResolution | null => parseDimensionFilter('h', value);

/**
 * Parses aspect ratio resolution filter string into `FilterResolution` object for the `FileFilter`.
 * @param value - aspect ratio in text form.
 * @returns object representing filtering operation for specified aspect ratio of the resolution or `null` if parsing fails.
 * @example
 * ```ts
 * parseAspectFilter("16:9") // {type: 'AspectRatio', value: [1.77, 0.0]}
 * parseAspectFilter("4:3~12") // {type: 'AspectRatio', value: [1.33, 12.0]}
 * ```
 */
export const parseAspectFilter = (value: string): FilterResolution | null => {
    const arMatch = value.match(/^(\d+):(\d+)(?:~(\d+(?:\.\d+)?))?$/);
    if (arMatch) {
        const w = parseInt(arMatch[1], 10);
        const h = parseInt(arMatch[2], 10);
        if (h === 0) return null;
        const ratio = w / h;
        const tol = arMatch[3] ? parseFloat(arMatch[3]) : 5;
        return {type: 'AspectRatio', value: [ratio, tol]};
    }
    return null;
}
