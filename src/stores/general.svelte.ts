import type {ContainersState, FileFilter, GalleryState, TagsState, ViewMode} from "../constants/types"
import {createFileFilterBuilder, FileFilterBuilder} from "../utilities/fileFilterBuilder";

let hideSidebar: boolean = $state(false)
export const sidebar = {
    get hidden() {
        return hideSidebar
    },
    toggle() {
        hideSidebar = !hideSidebar
    },
}

const galleryState: GalleryState = $state({
    pageNum: 1,
    pageSize: 12,
    columns: 6,
    rows: 2,
    sortOption: 'Newest',
    fileFilter: createFileFilterBuilder().build(),
    filterExpanded: false,
    filterContent: ''
})

export const gallery: GalleryState = {
    get pageNum() {
        return galleryState.pageNum
    },
    set pageNum(num) {
        galleryState.pageNum = num
    },

    get pageSize() {
        return galleryState.pageSize
    },
    set pageSize(size) {
        galleryState.pageSize = size
    },

    get columns() {
        return galleryState.columns
    },
    set columns(cols) {
        galleryState.columns = cols
    },

    get rows() {
        return galleryState.rows
    },
    set rows(r) {
        galleryState.rows = r
    },

    get sortOption() {
        return galleryState.sortOption
    },
    set sortOption(option) {
        galleryState.sortOption = option
    },

    get fileFilter() {
        return galleryState.fileFilter
    },

    set fileFilter(fileFilter: FileFilter) {
        galleryState.fileFilter = fileFilter
    },

    get filterExpanded() {
        return galleryState.filterExpanded
    },

    set filterExpanded(expanded) {
        galleryState.filterExpanded = expanded
    },

    get filterContent() {
        return galleryState.filterContent
    },
    set filterContent(content) {
        galleryState.filterContent = content
    }
}

const tagsState: TagsState = $state({
    pageNum: 1,
    pageSize: 150
})

export const tags: TagsState = {
    get pageNum() {
        return tagsState.pageNum
    },
    set pageNum(num) {
        tagsState.pageNum = num
    },

    get pageSize() {
        return tagsState.pageSize
    },
    set pageSize(size) {
        tagsState.pageSize = size
    }
}

const containersState: ContainersState = $state({
    pageNum: 1,
    pageSize: 50,
})

export const containers: ContainersState = {
    get pageNum() {
        return containersState.pageNum
    },
    get pageSize() {
        return containersState.pageSize
    },
    set pageNum(num: number) {
        containersState.pageNum = num
    },
    set pageSize(size: number) {
        containersState.pageSize = size
    }
}

export const resetFilter = () => {
    galleryState.filterContent = ''
    galleryState.fileFilter = createFileFilterBuilder().build()
    galleryState.filterExpanded = false
}

export const updateFilter = (updater: (builder: FileFilterBuilder) => FileFilterBuilder) => {
    const builder = createFileFilterBuilder(gallery.fileFilter)
    galleryState.fileFilter = updater(builder).build()
}

export const filterToggle = (type: 'image' | 'video' | 'audio') => {
    updateFilter(builder => builder.toggleType(type))
}

export const convertIntoFilter = (filterString?: string) => {
    if (!filterString?.length) {
        updateFilter(builder => builder.reset())
        return
    }
    updateFilter(builder => builder.fromString(filterString))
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
    setFile() {
        viewMode = 'file'
    },
}

let settingsOpen: boolean = $state(false)
let thumbnailsDirInner: string = $state("")
export const settingsState = {
    get isOpened() {
        return settingsOpen
    },
    toggle() {
        settingsOpen = !settingsOpen
    },
    get thumbnailsDir() {
        return thumbnailsDirInner
    },
    set thumbnailsDir(dir: string) {
        thumbnailsDirInner = dir
    }
}

let filterBuilderOpen: boolean = $state(false)
export const filterBuilderState = {
    get isOpened() {
        return filterBuilderOpen
    },
    toggle() {
        filterBuilderOpen = !filterBuilderOpen
    }
}