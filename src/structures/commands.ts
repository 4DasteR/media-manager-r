import {invoke} from "@tauri-apps/api/core"
import type {ApplicationError, MediaFileRaw, Result, Settings, SortOption} from "./types";

const invokeWithResult = async <T>(cmd: string, payload?: any): Promise<Result<T>> => {
    try {
        const data: T = await invoke(cmd, payload);
        return {success: true, data};
    } catch (error) {
        return {success: false, error: error as ApplicationError};
    }
}

export const getPage = (
    pageNum: number,
    sortOption: SortOption
): Promise<MediaFileRaw[]> => invoke('get_page', {
    pageNum,
    sortOption
})

export const getTags = (): Promise<string[]> => invoke('get_tags')
export const addTags = (tags: string[]): Promise<Result<null>> => invokeWithResult('add_tags', {tags})
export const deleteTag = (tag: string): Promise<Result<null>> => invokeWithResult('delete_tag', {tag})
export const startSync = (): Promise<Result<null>> => invokeWithResult('start_sync')
export const getSettings = (): Promise<Result<Settings>> => invokeWithResult('get_settings')
export const updateSettings = (
    directories: string[],
    thumbnailsDir: string | null,
    pageSize: number
): Promise<Result<boolean>> => invokeWithResult('update_settings', {
    directories,
    thumbnailsDir,
    pageSize
})
export const getThumbnailsDir = (): Promise<Result<string>> => invokeWithResult('get_thumbnails_dir')
export const thumbnailExists = (hash: string): Promise<Result<boolean>> => invokeWithResult('thumbnail_exists', {hash})
export const syncThumbnails = (): Promise<Result<null>> => invokeWithResult('sync_thumbnails')