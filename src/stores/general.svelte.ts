import type {GalleryState, ViewMode} from "../constants/types";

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
    sortOption: 'Newest'
})

let viewMode: ViewMode = $state('gallery')

export const view = {
    isGallery: () => viewMode === 'gallery',
    isTags: () => viewMode === 'tags',
    isSettings: () => viewMode === 'settings',

    setGallery: () => {
        viewMode = 'gallery'
    },
    setTags: () => {
        viewMode = 'tags'
    },
    clear: () => {
        viewMode = null
    },
    setSettings: () => {
        viewMode = 'settings'
    },
}