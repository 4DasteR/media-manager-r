import type {FilterDuration, GalleryState, TagsState, ViewMode} from "../constants/types"
import {FILTER_PREFIXES} from "../constants/gallery"
import {parseDurationFilter} from "../utilities/util";

let hideSidebar: boolean = $state(false)
export const sidebar = {
    get isHidden() {
        return hideSidebar
    },
    toggle() {
        hideSidebar = !hideSidebar
    },
}

export const galleryState: GalleryState = $state({
    pageNum: 1,
    pageSize: 12,
    columns: 6,
    rows: 2,
    sortOption: 'Newest',
    fileFilter: {image: true, video: true, audio: true, only_favorites: false},
    filterExpanded: false,
    filterContent: ''
})

export const tagsState: TagsState = $state({
    pageNum: 1,
    pageSize: 150
})

export const containersState = $state({
    pageNum: 1,
    pageSize: 50,
})

export const resetFilter = () => {
    galleryState.filterContent = ''
    galleryState.fileFilter = {image: true, video: true, audio: true, only_favorites: false}
    galleryState.filterExpanded = false
}

export const filterToggle = (type: 'image' | 'video' | 'audio') => {
    const filter = galleryState.fileFilter

    if (!filter[type]) {
        filter[type] = true
        return
    }

    const activeCount = [filter.image, filter.video, filter.audio]
        .filter(Boolean).length

    if (activeCount > 1) {
        filter[type] = false
    }
}

export const convertIntoFilter = (filterString?: string) => {
    const filter = galleryState.fileFilter

    delete filter.names
    delete filter.tags
    delete filter.extensions
    delete filter.durations

    if (!filterString?.length) return

    const names: string[] = []
    const tags: string[] = []
    const extensions: string[] = []
    const durations: FilterDuration[] = []

    for (const part of filterString.split(';')) {
        const segment = part.trim()
        if (!segment) continue

        if (segment.startsWith(FILTER_PREFIXES.tag)) {
            const value = segment.slice(FILTER_PREFIXES.tag.length).trim()
            if (value) tags.push(value)
        } else if (segment.startsWith(FILTER_PREFIXES.ext)) {
            const value = segment.slice(FILTER_PREFIXES.ext.length).trim()
            if (value) extensions.push(value)
        } else if (segment.startsWith(FILTER_PREFIXES.dur)) {
            const value = segment.slice(FILTER_PREFIXES.dur.length).trim()
            const duration = parseDurationFilter(value)
            if (duration) durations.push(duration)
        } else {
            names.push(segment)
        }
    }

    if (names.length) filter.names = names
    if (tags.length) filter.tags = tags
    if (extensions.length) filter.extensions = extensions
    if (durations.length) filter.durations = durations
}

let viewMode: ViewMode = $state('gallery')

export const view = {
    get isGallery() {
        return viewMode === 'gallery'
    },
    get isTags() {
        return viewMode === 'tags'
    },
    get isContainers() {
        return viewMode === 'containers'
    },

    setGallery() {
        viewMode = 'gallery'
    },
    setTags() {
        viewMode = 'tags'
    },
    setContainers() {
        viewMode = 'containers'
    },
    clear() {
        viewMode = null
    },
}

let settingsOpen: boolean = $state(false)
export const settingsState = {
    get isOpened() {
        return settingsOpen
    },
    toggle() {
        settingsOpen = !settingsOpen
    },
}