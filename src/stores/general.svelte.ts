import type {FileFilter, GalleryState, ViewMode} from "../constants/types";

let hideSidebar: boolean = $state(false)
export const flipHideSidebarSwitch = () => {
    hideSidebar = !hideSidebar
}
export const isHidden = () => hideSidebar

export const syncState = $state({
    isSynced: false
});

export const galleryState: GalleryState = $state({
    pageNum: 1,
    pageSize: 12,
    columns: 6,
    rows: 2,
    sortOption: 'Newest',
    fileFilter: {image: true, video: true, audio: true},
    filterExpanded: false,
    filterContent: ''
})

export const resetFilter = () => {
    galleryState.filterContent = ''
    galleryState.fileFilter = {image: true, video: true, audio: true}
}

export const filterToggle = (type: 'image' | 'video' | 'audio') => {
    if (!galleryState.fileFilter[type]) {
        galleryState.fileFilter[type] = true;
        return;
    }

    const activeCount = (galleryState.fileFilter.image ? 1 : 0) + (galleryState.fileFilter.video ? 1 : 0) + (galleryState.fileFilter.audio ? 1 : 0);

    if (activeCount > 1) {
        galleryState.fileFilter[type] = false;
    }
}

export const convertIntoFilter = (filterString?: string) => {
    if (!filterString || filterString.length === 0) {
        delete galleryState.fileFilter.names
        delete galleryState.fileFilter.tags
        delete galleryState.fileFilter.extensions
        return
    }

    const names: string[] = []
    const tags: string[] = []
    const extensions: string[] = []

    filterString.split(';').forEach((part) => {
        const segment = part.trim()
        if (!segment) return

        if (segment.startsWith('$tag:')) {
            const value = segment.slice('$tag:'.length).trim()
            if (value) tags.push(value)
        } else if (segment.startsWith('$ext:')) {
            const value = segment.slice('$ext:'.length).trim()
            if (value) extensions.push(value)
        } else names.push(segment)
    })

    if (names.length > 0) galleryState.fileFilter.names = names
    if (tags.length > 0) galleryState.fileFilter.tags = tags
    if (extensions.length > 0) galleryState.fileFilter.extensions = extensions
}

let viewMode: ViewMode = $state('gallery')

export const view = {
    isGallery: () => viewMode === 'gallery',
    isTags: () => viewMode === 'tags',
    isSettings: () => viewMode === 'settings',
    isContainers: () => viewMode === 'containers',

    setGallery: () => {
        viewMode = 'gallery'
    },
    setTags: () => {
        viewMode = 'tags'
    },
    setContainers: () => {
        viewMode = 'containers'
    },
    setSettings: () => {
        viewMode = 'settings'
    },
    clear: () => {
        viewMode = null
    },
}