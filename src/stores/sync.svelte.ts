import {listen} from "@tauri-apps/api/event";
import {startSync, syncThumbnails} from "../utilities/commands";

export const syncState = $state({
    isInitialized: true,
    areFilesSynced: false,
    areThumbnailsSynced: false
})

export const setupSync = async () => {
    const unlistenSyncStarted = await listen('sync-started', () => {
        syncState.areFilesSynced = false
        syncState.areThumbnailsSynced = false
    })

    const unlistenSyncComplete = await listen('sync-completed', (event) => {
        syncState.areFilesSynced = event.payload as boolean
        if (syncState.areFilesSynced) {
            syncThumbnails().then(r => {
                if (r.success) syncState.areThumbnailsSynced = true
            })
        }
    })

    if (syncState.isInitialized) {
        const sync = await startSync()
        if (!sync.success) {
            syncState.areFilesSynced = false
            syncState.areThumbnailsSynced = false
        }
        syncState.isInitialized = false
    }

    return () => {
        unlistenSyncStarted()
        unlistenSyncComplete()
    }
}