import {STANDARD_RESOLUTIONS, UNIT} from "../constants/general";
import type {FilterDuration} from "../constants/types";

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

    // Range: n-m
    const rangeParts = value.match(/^(.+?)-([^-].*)$/)
    if (rangeParts) {
        const from = parseDurationString(rangeParts[1])
        const to = parseDurationString(rangeParts[2])
        if (from === null || to === null) return null
        return {type: 'Range', value: [from, to]}
    }

    // Exact
    const seconds = parseDurationString(value)
    if (seconds === null) return null
    return {type: 'Exact', value: seconds}
}