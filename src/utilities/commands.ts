import {invoke} from "@tauri-apps/api/core"
import type {
    ApplicationError,
    Container,
    DynamicCollection,
    FileFilter,
    FilesCountResult,
    MediaFile,
    MediaFileExtended,
    MediaFileExtendedRaw,
    MediaFileRaw,
    Result,
    Settings,
    SortOption,
    Tag,
} from "../constants/types"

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

function mapRawFile(r: MediaFileExtendedRaw): MediaFileExtended
function mapRawFile(r: MediaFileRaw): MediaFile
function mapRawFile(r: MediaFileRaw | MediaFileExtendedRaw): MediaFile | MediaFileExtended {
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
        ...('favorited' in r && {
            favorited: r.favorited,
            containers: r.containers,
        }),
    }

    switch (r.media_type) {
        case "image":
            return {
                ...base,
                media_type: "image" as const,
                width: r.width,
                height: r.height,
            }
        case "audio":
            return {
                ...base,
                media_type: "audio" as const,
                duration: r.duration,
            }
        case "video":
            return {
                ...base,
                media_type: "video" as const,
                width: r.width,
                height: r.height,
                duration: r.duration,
            }
        default:
            throw new Error(`Unknown media type: ${r.media_type}`)
    }
}

export const getPage = async (
    pageNum: number,
    pageSize: number,
    sortOption: SortOption,
    fileFilter: FileFilter
): Promise<MediaFile[]> => {
    const raw: MediaFileRaw[] = await invoke("get_page", {
        pageNum,
        pageSize,
        sortOption,
        fileFilter
    })

    return raw.map(mapRawFile)
}

export const getFile = async (fileId: number): Promise<Result<MediaFileExtended>> => {
    const result = await invokeWithResult<MediaFileExtendedRaw>('get_file', {fileId})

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

    return result as Result<MediaFileExtended>
}

export const getAdditionalData = async (fileFilter: FileFilter): Promise<Result<FilesCountResult>> =>
    invokeWithResult("get_additional_data", {fileFilter})

export const getTagsLike = (like: string, limit?: number): Promise<Tag[]> => invoke('get_tags_like', {like, limit})

export const getTagsWithCountPaged = (
    pageNum: number,
    pageSize: number,
    search?: string,
): Promise<Record<string, number>> =>
    invoke('get_tags_with_count_paged', {pageNum, pageSize, search: search || null})

export const getTotalTagsCount = (search?: string): Promise<number> =>
    invoke('get_total_tags_count', {search: search || null})

export const addTag = (tag: string): Promise<Result<null>> =>
    invokeWithResult("add_tag", {tag})

export const deleteTag = (tag: string): Promise<Result<null>> =>
    invokeWithResult("delete_tag", {tag})

export const addTagToFile = (fileId: number, tagId: number): Promise<Result<null>> =>
    invokeWithResult('add_tag_to_file', {fileId, tagId})

export const importTagsToFile = (fileId: number, importPath: string): Promise<Result<null>> =>
    invokeWithResult('import_tags_to_file', {fileId, importPath})

export const removeTagFromFile = (fileId: number, tagId: number): Promise<Result<null>> =>
    invokeWithResult('remove_tag_from_file', {fileId, tagId})

export const getContainersLike = (like: string, limit?: number): Promise<Container[]> =>
    invoke('get_containers_like', {like, limit})

export const getContainersWithCountPaged = (
    pageNum: number,
    pageSize: number,
    search?: string,
): Promise<Record<string, number>> =>
    invoke('get_containers_with_count_paged', {pageNum, pageSize, search: search || null})

export const getTotalContainersCount = (search?: string): Promise<number> =>
    invoke('get_total_containers_count', {search: search || null})

export const addContainer = (container: string): Promise<Result<null>> =>
    invokeWithResult("add_container", {container})

export const deleteContainer = (container: string): Promise<Result<null>> =>
    invokeWithResult("delete_container", {container})

export const addContainerToFile = (fileId: number, containerId: number): Promise<Result<null>> =>
    invokeWithResult("add_container_to_file", {fileId, containerId})

export const removeContainerFromFile = (fileId: number, containerId: number): Promise<Result<null>> =>
    invokeWithResult('remove_container_from_file', {fileId, containerId})

export const getCollections = (search?: string): Promise<Result<DynamicCollection[]>> =>
    invokeWithResult('get_collections', {search: search || null})

export const getCollectionByName = (name: string): Promise<Result<DynamicCollection | null>> =>
  invokeWithResult('get_collection_by_name', {name})

export const addCollectionOrReplace = (collectionName: string, filterQuery: string): Promise<Result<null>> =>
    invokeWithResult('add_collection_or_replace', {collectionName, filterQuery})

export const deleteCollection = (collectionName: string): Promise<Result<null>> =>
    invokeWithResult('delete_collection', {collectionName})

export const flipFileFavorited = (fileId: number, isFavorited: boolean): Promise<Result<null>> =>
    invokeWithResult('flip_file_favorited', {fileId, isFavorited})

export const startSync = (): Promise<Result<null>> =>
    invokeWithResult("start_sync")

export const getSettings = (): Promise<Result<Settings>> =>
    invokeWithResult("get_settings")

export const updateSettings = (
    directories: string[],
    thumbnailsDir?: string
): Promise<Result<boolean>> =>
    invokeWithResult("update_settings", {
        directories,
        thumbnailsDir,
    })

export const syncThumbnails = (): Promise<Result<null>> =>
    invokeWithResult("sync_thumbnails")

export const getThumbnailsDir = (): Promise<Result<string>> => invokeWithResult("get_thumbnails_dir")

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

export const moveRenameFile = async (oldPath: string, newPath: string): Promise<Result<null>> =>
    invokeWithResult('move_file', {oldPath, newPath})

export const deleteFile = async (path: string): Promise<Result<null>> =>
    invokeWithResult('delete_file', {path})
