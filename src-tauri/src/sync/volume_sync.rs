use crate::sync::{DataSyncError, ResolvedPath};
use ahash::AHashMap;
use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSqlOutput, ValueRef};
use rusqlite::{params, Connection, ToSql};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use strum::{AsRefStr, EnumString};
use sysinfo::{Disk, Disks};

/// Type representing all types of the storage in the system.
#[derive(PartialEq, Eq, PartialOrd, Ord, Serialize, EnumString, AsRefStr)]
#[strum(serialize_all = "lowercase")]
#[serde(rename_all = "lowercase")]
pub(crate) enum StorageType {
    Internal,
    Removable,
    Network,
    Unknown,
}

impl FromSql for StorageType {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        let s = value.as_str()?;
        StorageType::from_str(s).map_err(|e| FromSqlError::Other(Box::new(e)))
    }
}

impl ToSql for StorageType {
    fn to_sql(&self) -> Result<ToSqlOutput<'_>, rusqlite::Error> {
        Ok(ToSqlOutput::from(self.as_ref()))
    }
}

/// Cache of all available volumes within the system with tracked mounting point changes.
pub struct VolumeCache {
    volumes: Vec<(i64, PathBuf)>,
    changes: AHashMap<PathBuf, PathBuf>,
}

impl VolumeCache {
    /// Constructor function for `VolumeCache`.
    ///
    /// # Arguments
    /// * `conn` - reference to the sqlite connection.
    /// * `changes` - `AHashMap` where key is the old mounting point and value is new mounting point.
    ///
    /// # Errors
    /// If database operations fail, returns `Err`.
    ///
    fn new(
        conn: &Connection,
        changes: AHashMap<PathBuf, PathBuf>,
    ) -> Result<Self, rusqlite::Error> {
        let mut stmt = conn.prepare(
            "SELECT id, mount_point FROM volumes
             WHERE available = 1
             ORDER BY LENGTH(mount_point) DESC",
        )?;

        let volumes = stmt
            .query_map([], |row| {
                let id: i64 = row.get(0)?;
                let mount_str: String = row.get(1)?;

                Ok((id, PathBuf::from(mount_str)))
            })?
            .filter_map(Result::ok)
            .collect();

        Ok(Self { volumes, changes })
    }

    /// Resolves absolute path to the file into a tuple of
    /// database volume id for corresponding mounting point from the absolute file
    /// and remaining relative path.
    ///
    /// # Arguments
    /// * `path` - absolute path to the file.
    ///
    /// # Returns
    /// `Some((volume id, relative path))` if path can be resolved, otherwise `None`.
    ///
    pub fn resolve_path(&self, path: &Path) -> Option<ResolvedPath> {
        for (id, mount_point) in &self.volumes {
            if let Ok(rel_path) = path.strip_prefix(mount_point) {
                return Some(ResolvedPath(*id, rel_path.to_string_lossy().into_owned()));
            }
        }
        None
    }

    /// Replaces mounting point within absolute path based on the changes stored in `VolumeCache`.
    ///
    /// # Arguments
    /// * `path` - absolute path to the file.
    ///
    /// # Returns
    /// Returns new absolute path to the file.
    ///
    pub fn replace_abs_path_mounting_point(&self, path: &Path) -> PathBuf {
        for (old_mount, new_mount) in &self.changes {
            if let Ok(suffix) = path.strip_prefix(old_mount) {
                return new_mount.join(suffix);
            }
        }
        path.to_path_buf()
    }

    /// Returns true if any mounting point changed, otherwise false.
    pub fn any_changes(&self) -> bool {
        !self.changes.is_empty()
    }
}

/// Synchronizes system volumes with the database.
///
/// Creates or updates volumes' UUID, label, mounting point, system storage type and current availability.
///
/// # Arguments
/// * `conn` - reference to the sqlite connection.
///
/// # Returns
/// Returns a cache of all available volumes, with tracked mounting point changes.
///
/// # Errors
/// If database operations fail, returns `Err`.
///
pub fn sync_volumes(conn: &mut Connection) -> Result<VolumeCache, DataSyncError> {
    let disks = Disks::new_with_refreshed_list();

    let mut stmt = conn.prepare("SELECT uuid, mount_point FROM volumes WHERE available = 1")?;

    #[cfg(target_os = "windows")]
    let old_mounts: AHashMap<String, PathBuf> = stmt
        .query_map([], |row| {
            let uuid: String = row.get(0)?;
            let mount: String = row.get(1)?;

            Ok((uuid, PathBuf::from(mount)))
        })?
        .filter_map(Result::ok)
        .collect();

    drop(stmt);

    let tx = conn.transaction()?;
    tx.execute("UPDATE volumes SET available = 0", [])?;

    let changes = AHashMap::new();

    #[cfg(target_os = "windows")]
    let mut changes = changes;

    for disk in disks.list() {
        let mount_point = disk.mount_point();
        let label = disk.name().to_string_lossy().into_owned();
        let storage_type = classify_storage(disk);
        let uuid = get_volume_uuid(disk).unwrap_or_else(|| {
            format!(
                "fallback-{}-{}-{}",
                label,
                disk.total_space(),
                mount_point.to_string_lossy()
            )
        });

        #[cfg(target_os = "windows")]
        {
            if let Some(old_mount) = old_mounts.get(&uuid) {
                if old_mount != mount_point {
                    changes.insert(old_mount.clone(), mount_point.to_path_buf());
                }
            }
        }

        tx.execute(
            "INSERT INTO volumes (uuid, label, mount_point, storage_type, available)
             VALUES (?1, ?2, ?3, ?4, 1)
             ON CONFLICT(uuid) DO UPDATE SET
                label = excluded.label,
                mount_point = excluded.mount_point,
                storage_type = excluded.storage_type,
                available = 1",
            params![uuid, label, mount_point.to_string_lossy(), &storage_type],
        )?;
    }

    tx.commit()?;
    let cache = VolumeCache::new(conn, changes)?;
    Ok(cache)
}

/// Returns id of the volume in the database for given path.
///
/// Operates only on available volumes.
///
/// # Arguments
/// * `conn` - reference to the sqlite connection.
/// * `path` - absolute path to the file.
///
/// # Returns
/// Returns id of the volume in the database.
///
/// # Errors
/// If matching volume cannot be found in the database, returns `Err`.
///
pub fn get_volume_id_for_path_db(conn: &Connection, path: &str) -> Result<i64, DataSyncError> {
    let mut stmt = conn.prepare(
        "SELECT id FROM volumes
         WHERE ?1 LIKE mount_point || '%'
         AND available = 1
         ORDER BY LENGTH(mount_point) DESC
         LIMIT 1",
    )?;

    let volume_id: i64 = stmt
        .query_row(params![path], |row| row.get(0))
        .map_err(|_| DataSyncError::Other(format!("No volume found in DB for path: {}", path)))?;

    Ok(volume_id)
}

#[cfg(target_os = "windows")]
pub fn classify_storage(disk: &Disk) -> StorageType {
    use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
    let mount_path = disk.mount_point().to_string_lossy();
    let wide_path: Vec<u16> = mount_path
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    let drive_type = unsafe { GetDriveTypeW(wide_path.as_ptr()) };

    match drive_type {
        2 => StorageType::Removable, // DRIVE_REMOVABLE
        3 => StorageType::Internal,  // DRIVE_FIXED
        4 => StorageType::Network,   // DRIVE_REMOTE
        5 => StorageType::Removable, // DRIVE_CDROM
        6 => StorageType::Internal,  // DRIVE_RAMDISK
        _ => StorageType::Unknown,
    }
}

#[cfg(target_os = "linux")]
pub fn classify_storage(disk: &Disk) -> StorageType {
    let fs = disk.file_system().to_string_lossy().to_lowercase();

    let network_fs = ["nfs", "cifs", "smbfs", "fuse.sshfs", "davfs"];
    if network_fs.iter().any(|&net_fs| fs.contains(net_fs)) {
        return StorageType::Network;
    }

    let path = disk.mount_point().to_string_lossy();
    if path.starts_with("/media") || path.starts_with("/run/media") {
        return StorageType::Removable;
    }

    StorageType::Internal
}

#[cfg(target_os = "macos")]
pub fn classify_storage(disk: &Disk) -> StorageType {
    let fs = disk.file_system().to_string_lossy().to_lowercase();

    let network_fs = ["nfs", "cifs", "smbfs", "fuse.sshfs", "afpfs"];
    if network_fs.iter().any(|&net_fs| fs.contains(net_fs)) {
        return StorageType::Network;
    }

    let path = disk.mount_point().to_string_lossy();
    if path.starts_with("/Volumes/") {
        return StorageType::Removable;
    }

    StorageType::Internal
}

#[cfg(target_os = "windows")]
fn get_volume_uuid(disk: &Disk) -> Option<String> {
    use windows_sys::Win32::Storage::FileSystem::GetVolumeInformationW;

    let mount_path = disk.mount_point().to_string_lossy();
    let mut wide_path: Vec<u16> = mount_path.encode_utf16().collect();

    if !mount_path.ends_with("\\") {
        wide_path.push('\\' as u16);
    }

    wide_path.push(0);

    let mut volume_serial_number = 0u32;

    let success = unsafe {
        GetVolumeInformationW(
            wide_path.as_ptr(),
            std::ptr::null_mut(),
            0,
            &mut volume_serial_number,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            0,
        )
    };

    if success != 0 {
        Some(format!("{:08X}", volume_serial_number))
    } else {
        None
    }
}

#[cfg(target_os = "linux")]
fn get_volume_uuid(disk: &Disk) -> Option<String> {
    use std::fs;

    let mount_point = disk.mount_point().to_str()?;
    let mounts = fs::read_to_string("/proc/self/mounts").ok()?;

    for line in mounts.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() > 1 && parts[1] == mount_point {
            let device = parts[0];
            let canonical_device = fs::canonicalize(device).ok()?;

            if let Ok(entries) = fs::read_dir("/dev/disk/by-uuid") {
                for entry in entries.flatten() {
                    if let Ok(link) = fs::read_link(entry.path()) {
                        let full_link =
                            fs::canonicalize(entry.path().parent().unwrap().join(link)).ok()?;
                        if full_link == canonical_device {
                            return entry.file_name().to_str().map(|s| s.to_string());
                        }
                    }
                }
            }
        }
    }
    None
}

#[cfg(target_os = "macos")]
fn get_volume_uuid(disk: &Disk) -> Option<String> {
    use libc::{attrlist, getattrlist, ATTR_BIT_MAP_COUNT, ATTR_VOL_INFO, ATTR_VOL_UUID};
    use std::ffi::CString;
    use std::mem::{size_of, zeroed};

    #[repr(C)]
    struct VolUuidAttr {
        length: u32,
        uuid: [u8; 16],
    }

    let path = CString::new(disk.mount_point().to_string_lossy().as_bytes()).ok()?;

    let mut attr: attrlist = unsafe { zeroed() };
    attr.bitmapcount = ATTR_BIT_MAP_COUNT;
    attr.volattr = ATTR_VOL_INFO | ATTR_VOL_UUID;

    let mut buffer: VolUuidAttr = unsafe { zeroed() };

    let result = unsafe {
        getattrlist(
            path.as_ptr(),
            &mut attr,
            &mut buffer as *mut _ as *mut _,
            size_of::<VolUuidAttr>(),
            0,
        )
    };

    if result == 0 {
        Some(uuid::Uuid::from_bytes(buffer.uuid).to_string())
    } else {
        None
    }
}
