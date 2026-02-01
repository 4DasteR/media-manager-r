use crate::app_state::{AppState, DbPool};
use crate::data_sync;
use notify::RecursiveMode;
use notify_debouncer_full::{new_debouncer, DebounceEventResult, Debouncer, FileIdMap};
use std::io;
use std::path::Path;
use std::time::Duration;
use tauri::{Emitter, Manager};

#[derive(thiserror::Error, Debug)]
pub enum FileWatcherError {
    #[error(transparent)]
    Notify(#[from] notify::Error),

    #[error(transparent)]
    Io(#[from] io::Error),
}

pub struct FileWatcherManager {
    debouncer: Option<Debouncer<notify::RecommendedWatcher, FileIdMap>>,
    watched_directories: Vec<String>,
}

impl FileWatcherManager {
    pub fn new() -> Self {
        Self {
            debouncer: None,
            watched_directories: Vec::new(),
        }
    }

    pub fn start(
        &mut self,
        directories: Vec<String>,
        app_handle: tauri::AppHandle,
    ) -> Result<(), FileWatcherError> {
        self.stop();
        let state: tauri::State<AppState> = app_handle.state();
        let pool_clone = state.pool.clone();
        let dirs_clone = directories.clone();

        let mut debouncer = new_debouncer(
            Duration::from_millis(200),
            None,
            move |result: DebounceEventResult| match result {
                Ok(events) => {
                    let has_relevant_events = events.iter().any(|event| {
                        use notify::EventKind::*;
                        matches!(event.kind, Create(_) | Modify(_) | Remove(_))
                    });

                    if has_relevant_events {
                        if let Ok(mut conn) = pool_clone.get() {
                            match data_sync::sync_database_with_filesystem(&mut conn, &dirs_clone) {
                                Ok(_) => {
                                    let _ = app_handle.emit("sync-completed", true);
                                }
                                Err(e) => {
                                    let _ = app_handle.emit("sync-completed", false);
                                }
                            }
                        }
                    }
                }
                Err(errors) => {
                    eprintln!("File watcher errors: {:?}", errors);
                }
            },
        )?;

        // Watch all configured directories
        for dir in &directories {
            let path = Path::new(dir);
            if path.exists() && path.is_dir() {
                debouncer.watch(path, RecursiveMode::Recursive)?;
            }
        }

        self.watched_directories = directories;
        self.debouncer = Some(debouncer);
        Ok(())
    }

    pub fn stop(&mut self) {
        if let Some(debouncer) = self.debouncer.take() {
            drop(debouncer);
        }
        self.watched_directories.clear();
    }
}

impl Drop for FileWatcherManager {
    fn drop(&mut self) {
        self.stop();
    }
}
