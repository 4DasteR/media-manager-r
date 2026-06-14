use crate::app_state::AppState;
use crate::util::sync_app_data;
use notify::EventKind::*;
use notify::RecursiveMode;
use notify_debouncer_full::{new_debouncer, DebounceEventResult, Debouncer, FileIdMap};
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::Manager;

#[derive(thiserror::Error, Debug)]
pub enum FileWatcherError {
    #[error(transparent)]
    Notify(#[from] notify::Error),

    #[error(transparent)]
    Io(#[from] io::Error),
}

pub struct FileWatcherManager {
    debouncer: Option<Debouncer<notify::RecommendedWatcher, FileIdMap>>,
    watched_directories: Vec<PathBuf>,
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

        let valid_dirs: Vec<PathBuf> = directories
            .into_iter()
            .map(PathBuf::from)
            .filter(|p| p.exists() && p.is_dir())
            .collect();

        if valid_dirs.is_empty() {
            return Ok(());
        }

        let valid_dirs_clone = valid_dirs.clone();

        let mut debouncer = new_debouncer(
            Duration::from_millis(500),
            None,
            move |result: DebounceEventResult| match result {
                Ok(events) => {
                    let has_relevant_events = events
                        .iter()
                        .any(|event| matches!(event.kind, Create(_) | Modify(_) | Remove(_) | Any));

                    if has_relevant_events {
                        let dirs_strings: Vec<String> = valid_dirs_clone
                            .iter()
                            .map(|p| p.to_string_lossy().into_owned())
                            .collect();

                        if let Ok(mut conn) = pool_clone.get() {
                            sync_app_data(&app_handle, &mut conn, &dirs_strings)
                        }
                    }
                }
                Err(errors) => {
                    eprintln!("File watcher errors: {:?}", errors);
                }
            },
        )?;

        for dir in &valid_dirs {
            let path = Path::new(dir);
            if path.exists() && path.is_dir() {
                debouncer.watch(path, RecursiveMode::Recursive)?;
            }
        }

        self.watched_directories = valid_dirs;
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
