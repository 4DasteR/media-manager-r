import {STANDARD_RESOLUTIONS} from "./constants";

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