import {STANDARD_RESOLUTIONS, UNIT} from "../constants/general";
import type {FilterDate, FilterDuration, FilterResolution} from "../constants/types";

export const trimText = (text: string, threshold: number = 50): string => {
    return (text.length < threshold) ? text : text.substring(0, threshold) + '...'
}

export const upperFirstLetter = (word: String): string => {
    return word[0].toUpperCase() + word.substring(1)
}

export const upperFirstLetterInWords = (wordsString: string): string => {
    return wordsString.split(/\s+/).map(upperFirstLetter).join(' ')
}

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

export const formatPath = (path: string): { name: string; directory: string, extension: string } => {
    const normalized = path.replace(/\\/g, '/')
    const lastSlashIndex = normalized.lastIndexOf('/')

    const directory = lastSlashIndex >= 0 ? path.slice(0, lastSlashIndex) : ''
    const fullName = lastSlashIndex >= 0 ? path.slice(lastSlashIndex + 1) : path

    const lastDotIndex = fullName.lastIndexOf('.')
    const name = lastDotIndex > 0 ? fullName.slice(0, lastDotIndex) : fullName
    const extension = fullName.slice(lastDotIndex + 1)

    return {name, directory, extension}
}

export const formatSize = (bytes: number) => {
    if (bytes >= UNIT.GB) return (bytes / UNIT.GB).toFixed(2) + ' GB'
    if (bytes >= UNIT.MB) return (bytes / UNIT.MB).toFixed(2) + ' MB'
    if (bytes >= UNIT.kB) return (bytes / UNIT.kB).toFixed(2) + ' kB'
    return bytes + ' B'
}

export const makeBlobURL = (bytes: Uint8Array): string => {
    const blob = new Blob([bytes as BlobPart], {type: 'image/webp'})
    return URL.createObjectURL(blob)
}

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

export const _ = (..._: any[]) => {
}

const parseDurationString = (raw: string): number | null => {
    const pattern = /^(?:(\d+)h)?(?:(\d+)m)?(?:(\d+)s?)?$/
    const match = raw.match(pattern)

    if (!match || (!match[1] && !match[2] && !match[3])) return null

    const hours = parseInt(match[1] || '0')
    const minutes = parseInt(match[2] || '0')
    const seconds = parseInt(match[3] || '0')

    return hours * 3600 + minutes * 60 + seconds
}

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

    return null;
}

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
