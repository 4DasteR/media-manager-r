export type ViewMode = "gallery" | "tags" | "containers" | "favourites" | "settings" | "file"

export interface MediaFileRaw {
    file_id: number
    path: string
    hash: string
    media_type: string
    mime_type: string
    size: number
    extension: string
    width: number
    height: number
    duration: number
    created_at: number
    modified_at: number
    tags: string[]
}

export interface MediaFileExtendedRaw extends MediaFileRaw {
    favorited: boolean
    containers: string[]
}

export type Tag = {
    tag_id: number
    name: string
}

export type Container = {
    container_id: number
    name: string
}

export type DynamicCollection = {
    collection_id: number
    name: string
    filter_query: string
}

interface MediaFileBase {
    file_id: number
    path: string
    hash: string
    mime_type: string
    size: number
    extension: string
    created_at: Date
    modified_at: Date
    tags: string[]
}

interface Dimensions {
    width: number
    height: number
}

interface Duration {
    duration: number
}

export interface ImageFile extends MediaFileBase, Dimensions {
    media_type: "image"
}

export interface AudioFile extends MediaFileBase, Duration {
    media_type: "audio"
}

export interface VideoFile extends MediaFileBase, Dimensions, Duration {
    media_type: "video"
}

export type MediaFile = ImageFile | AudioFile | VideoFile

export type MediaFileExtended = MediaFile & {
    favorited: boolean
    containers: string[]
}

export type SortOption = "Newest" | "Oldest" | "Largest" | "Smallest" | "Name"

export type Theme = "light" | "dark" | "warm"

export type Settings = {
    directories: string[]
    theme: Theme
    thumbnails_dir?: string
}

export type Error = "DataSync" | "State" | "Thumbnail" | "Config" | "Tag" | "IO" | "Poison" | "Tauri" | "Other"

export type ApplicationError = {
    error_type: Error
    message: string
    source?: string
}

export type Result<T, E = ApplicationError> =
    | { success: true; data: T }
    | { success: false; error: E }

export type Resolution = {
    width: number
    height: number
    name: string
    aliases?: string[]
}

export type GalleryState = {
    pageNum: number
    pageSize: number
    columns: number
    rows: number
    sortOption: SortOption
    fileFilter: FileFilter
    filterExpanded: boolean
    filterContent: string
}

export type FilesCountResult = [number, boolean]

export type PopupMode = 'RenameFile' | 'MoveFile' | 'DeleteFile' | null

export type Popup = {
    mode: PopupMode,
    visible: boolean
}

export type FileFilter = {
    image: boolean
    video: boolean
    audio: boolean
    only_favorites: boolean
    only_duplicates: boolean
    names?: string[]
    tags?: string[]
    exclude_tags?: string[]
    containers?: string[]
    extensions?: string[]
    durations?: FilterDuration[]
    dates?: FilterDate[]
    resolutions?: FilterResolution[]
}

export type FilterDuration =
    | { type: "Exact"; value: number }
    | { type: "Range"; value: [number, number] }
    | { type: "GreaterThan"; value: number }
    | { type: "GreaterThanEq"; value: number }
    | { type: "LessThan"; value: number }
    | { type: "LessThanEq"; value: number }

export type FilterDate =
    | { type: 'Exact'; value: number }
    | { type: 'Year'; value: number }
    | { type: 'Month'; value: [number, number] }
    | { type: 'YearRange'; value: [number, number] }
    | { type: 'Range'; value: [number, number] }
    | { type: 'Before'; value: number }
    | { type: 'After'; value: number }
    | { type: 'YearBefore'; value: number }
    | { type: 'YearAfter'; value: number}

export type FilterResolution =
    | { type: 'Exact'; value: [number, number, boolean] } // [width, height, bothOrientations]
    | { type: 'Tolerance'; value: [number, number, number, boolean] } // [width, height, tolerance, bothOrientations]
    | { type: 'Width', value: number }
    | { type: 'Height', value: number }
    | { type: 'WidthTolerance', value: [number, number] }    // [width, percent]
    | { type: 'HeightTolerance', value: [number, number] }   // [height, percent]
    | { type: 'WidthGreater', value: number }
    | { type: 'WidthGreaterEq', value: number }
    | { type: 'WidthLess', value: number }
    | { type: 'WidthLessEq', value: number }
    | { type: 'HeightGreater', value: number }
    | { type: 'HeightGreaterEq', value: number }
    | { type: 'HeightLess', value: number }
    | { type: 'HeightLessEq', value: number }
    | { type: 'AspectRatio', value: [number, number] };      // [ratio, percent]

export type TagsState = {
    pageNum: number
    pageSize: number
}

export type ContainersState = {
    pageNum: number
    pageSize: number
}

export type NavigationMemento = {
    navigationUrl: string
    navigationWindowType: "gallery" | "tags" | "containers" | "file"
    firstItemIndex?: number //gallery
    filterContent?: string //gallery
    fileFilter?: FileFilter //gallery
    sortOption?: SortOption //gallery
    activeSearch?: string //tags/containers
}

export type FilePath = {
    name: string
    directory: string
    extension: string
}
