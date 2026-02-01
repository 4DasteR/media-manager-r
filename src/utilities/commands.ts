import {invoke} from "@tauri-apps/api/core"
import type {
    ApplicationError,
    AudioFile,
    ImageFile,
    MediaFile,
    MediaFileRaw,
    Result,
    Settings,
    SortOption,
    VideoFile,
} from "../constants/types"

/**
 * Helper to invoke a Tauri command and wrap the response in a Result object.
 * Catches any errors thrown by the backend and formats them as ApplicationError.
 *
 * @param cmd - The command label to invoke.
 * @param payload - Optional parameters to pass to the command.
 * @returns A Result containing the data on success or an ApplicationError on failure.
 */
const invokeWithResult = async <T>(
    cmd: string,
    payload?: any
): Promise<Result<T>> => {
    try {
        const data: T = await invoke(cmd, payload)
        return {success: true, data}
    } catch (error) {
        return {success: false, error: error as ApplicationError}
    }
}

const mapRawFile = (r: MediaFileRaw) => {
    const base = {
        file_id: r.file_id,
        path: r.path,
        hash: r.hash,
        mime_type: r.mime_type,
        size: r.size,
        extension: r.extension,
        tags: r.tags.toSorted(),
        created_at: new Date(r.created_at * 1000),
        modified_at: new Date(r.modified_at * 1000),
    }

    switch (r.media_type) {
        case "image":
            return {
                ...base,
                media_type: "image" as const,
                width: r.width,
                height: r.height,
            } as ImageFile
        case "audio":
            return {
                ...base,
                media_type: "audio" as const,
                duration: r.duration,
            } as AudioFile
        case "video":
            return {
                ...base,
                media_type: "video" as const,
                width: r.width,
                height: r.height,
                duration: r.duration,
            } as VideoFile
        default:
            throw new Error(`Unknown media type: ${r.media_type}`)
    }
}

/**
 * Fetches a specific page of media files from the database.
 * Transforms raw backend data into strongly typed MediaFile objects (Image, Audio, or Video).
 *
 * @param pageNum - The index of the page to fetch.
 * @param pageSize - The number of items per page.
 * @param sortOption - The sorting criteria (e.g., Newest, Oldest, Name).
 * @returns A promise resolving to an array of processed MediaFile objects.
 * @throws Error if an unknown media type is encountered in the raw data.
 */
export const getPage = async (
    pageNum: number,
    pageSize: number,
    sortOption: SortOption
): Promise<MediaFile[]> => {
    const raw: MediaFileRaw[] = await invoke("get_page", {
        pageNum,
        pageSize,
        sortOption,
    })

    return raw.map(mapRawFile)
}

/**
 * Fetches media file from the database by its ID.
 * Transforms raw backend data into strongly typed MediaFile objects (Image, Audio, or Video).
 *
 * @param fileId The ID of the file to fetch.
 * @returns A promise resolving to a Result of MediaFile object.
 * @throws Error if an unknown media type is encountered in the raw data.
 */
export const getFile = async (fileId: number): Promise<Result<MediaFile>> => {
    const result = await invokeWithResult<MediaFileRaw>('get_file', {fileId})

    if (result.success) {
        try {
            return {success: true, data: mapRawFile(result.data)}
        } catch (e) {
            return {
                success: false,
                error: {message: (e as Error).message || "Failed to process file data"} as ApplicationError
            }
        }
    }

    return result as Result<MediaFile>
}

/**
 * Retrieves additional metadata about the collection.
 * Currently, fetches the total number of files in the database.
 *
 * @returns A Result containing the total file count.
 */
export const getAdditionalData = async (): Promise<Result<number>> =>
    invokeWithResult("get_additional_data")

/**
 * Retrieves all unique tags currently registered in the database.
 *
 * @returns A promise resolving to a list of tag strings.
 */
export const getTags = (): Promise<string[]> => invoke("get_tags")

/**
 * Registers a list of new tags in the database.
 *
 * @param tags - Array of strings representing the tags to add.
 * @returns A Result indicating success or failure.
 */
export const addTags = (tags: string[]): Promise<Result<null>> =>
    invokeWithResult("add_tags", {tags})

/**
 * Deletes a specific tag from the database.
 *
 * @param tag - The tag string to delete.
 * @returns A Result indicating success or failure.
 */
export const deleteTag = (tag: string): Promise<Result<null>> =>
    invokeWithResult("delete_tag", {tag})

/**
 * Initiates the synchronization process between the filesystem and the database.
 * This runs as a background task and emits 'sync-completed' events.
 *
 * @returns A Result indicating if the command was successfully invoked.
 */
export const startSync = (): Promise<Result<null>> =>
    invokeWithResult("start_sync")

/**
 * Retrieves the current application configuration.
 *
 * @returns A Result containing the Settings object.
 */
export const getSettings = (): Promise<Result<Settings>> =>
    invokeWithResult("get_settings")

/**
 * Updates application settings.
 *
 * Side Effects:
 * - If directories change, triggers a database resync.
 * - If the thumbnails directory changes, moves existing thumbnails to the new location.
 *
 * @param directories - List of directory paths to scan for media.
 * @param thumbnailsDir - Optional custom path for storing thumbnails.
 * @returns A Result containing a boolean indicating if changes were processed successfully.
 */
export const updateSettings = (
    directories: string[],
    thumbnailsDir?: string
): Promise<Result<boolean>> =>
    invokeWithResult("update_settings", {
        directories,
        thumbnailsDir,
    })

/**
 * Checks if a generated thumbnail file exists for a specific media hash.
 *
 * @param hash - The unique hash of the file.
 * @returns A Result containing true if the thumbnail exists, false otherwise.
 */
export const thumbnailExists = (hash: string): Promise<Result<boolean>> =>
    invokeWithResult("thumbnail_exists", {hash})

export const thumbnailsExist = (hashes: string[]): Promise<Result<Record<string, boolean>>> =>
    invokeWithResult("thumbnails_exist", {hashes})

/**
 * Starts the background process to generate missing thumbnails and clean up orphans.
 * This process utilizes multi-threading and emits 'thumbnail-generation' events (start/finish).
 *
 * @returns A Result indicating if the process started successfully.
 */
export const syncThumbnails = (): Promise<Result<null>> =>
    invokeWithResult("sync_thumbnails")

export const readThumbnail = async (hash: string): Promise<Result<Uint8Array>> => {
    const result = await invokeWithResult<number[]>("read_thumbnail", {hash})

    if (result.success) {
        return {
            success: true,
            data: new Uint8Array(result.data)
        }
    }

    return result
}

export const readImageFile = async (path: string): Promise<Result<Uint8Array>> => {
    const result = await invokeWithResult<number[]>("read_image_file", {path})

    if (result.success) {
        return {
            success: true,
            data: new Uint8Array(result.data)
        }
    }

    return result
}

export const readThumbnails = async (
    fileHashes: string[]
): Promise<Result<Record<string, Uint8Array>>> => {
    const result = await invokeWithResult<Record<string, number[]>>("read_thumbnails", {fileHashes})

    if (result.success) {
        const convertedData: Record<string, Uint8Array> = {}

        for (const [hash, bytes] of Object.entries(result.data)) {
            convertedData[hash] = new Uint8Array(bytes)
        }

        return {
            success: true,
            data: convertedData
        }
    }

    return result as Result<Record<string, Uint8Array>>
}