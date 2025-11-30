export interface MediaFileRaw {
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

export interface MediaFile {
    path: string
    hash: string
    media_type: string
    mime_type: string
    size: number
    extension: string
    width: number
    height: number
    duration: number
    created_at: Date // num * 1000
    modified_at: Date // num * 1000
    tags: string[]
}

export type SortOption = "Newest" | "Oldest" | "Largest" | "Smallest" | "Name"

export type Theme = "light" | "dark" | "warm"

export interface Settings {
    directories: string[]
    page_size: number
    theme: Theme
    thumbnails_dir?: string
}

export type Error = "DataSync" | "State" | "Thumbnail" | "Config" | "Tag" | "IO" | "Poison" | "Tauri" | "Other"

export interface ApplicationError {
    error_type: Error;
    message: string;
    source?: string;
}

export type Result<T, E = ApplicationError> =
    | { success: true; data: T }
    | { success: false; error: E };