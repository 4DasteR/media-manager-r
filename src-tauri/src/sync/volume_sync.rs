use crate::sync::DataSyncError;
use ahash::AHashMap;
use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSqlOutput, ValueRef};
use rusqlite::{params, Connection, ToSql};
use serde::Serialize;
use std::str::FromStr;
use strum::{AsRefStr, EnumString};
use sysinfo::{Disk, Disks};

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

pub struct VolumeCache {
    volumes: Vec<(i64, String)>,
    changes: AHashMap<String, String>,
}

impl VolumeCache {
    fn new(conn: &Connection, changes: AHashMap<String, String>) -> Result<Self, rusqlite::Error> {
        let mut stmt = conn.prepare(
            "SELECT id, mount_point FROM volumes
             WHERE available = 1
             ORDER BY LENGTH(mount_point) DESC",
        )?;

        let volumes = stmt
            .query_map([], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
            })?
            .filter_map(Result::ok)
            .collect();

        Ok(Self { volumes, changes })
    }

    pub fn resolve_path(&self, abs_path: &str) -> Option<(i64, String)> {
        for (id, mount_point) in &self.volumes {
            if let Some(suffix) = abs_path.strip_prefix(mount_point) {
                let rel_path = suffix.trim_start_matches(['/', '\\']).to_string();
                return Some((*id, rel_path));
            }
        }
        None
    }

    pub fn replace_abs_path_mounting_point(&self, abs_path: &str) -> String {
        for (old_mount, new_mount) in &self.changes {
            if let Some(suffix) = abs_path.strip_prefix(old_mount) {
                return format!("{}{}", new_mount, suffix);
            }
        }
        abs_path.to_string()
    }

    pub fn any_changes(&self) -> bool {
        !self.changes.is_empty()
    }
}

pub fn sync_volumes(conn: &mut Connection) -> Result<VolumeCache, DataSyncError> {
    let disks = Disks::new_with_refreshed_list();

    let mut stmt = conn.prepare("SELECT uuid, mount_point FROM volumes WHERE available = 1")?;
    let old_mounts: AHashMap<String, String> = stmt
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .filter_map(Result::ok)
        .collect();

    drop(stmt);

    let tx = conn.transaction()?;
    tx.execute("UPDATE volumes SET available = 0", [])?;

    let mut changes = AHashMap::new();

    for disk in disks.list() {
        let mount_point = disk.mount_point().to_string_lossy().to_string();
        let label = disk.name().to_string_lossy().to_string();
        let storage_type = classify_storage(disk);
        let uuid = get_real_volume_uuid(disk)
            .unwrap_or_else(|| format!("fallback-{}-{}", label, disk.total_space()));

        if let Some(old_mount) = old_mounts.get(&uuid) {
            if old_mount != &mount_point {
                changes.insert(old_mount.clone(), mount_point.clone());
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
            params![uuid, label, mount_point, &storage_type],
        )?;
    }

    tx.commit()?;
    let cache = VolumeCache::new(conn, changes)?;
    Ok(cache)
}

pub fn get_volume_id_for_path_db(conn: &Connection, path_str: &str) -> Result<i64, DataSyncError> {
    let mut stmt = conn.prepare(
        "SELECT id FROM volumes
         WHERE ?1 LIKE mount_point || '%'
         AND available = 1
         ORDER BY LENGTH(mount_point) DESC
         LIMIT 1",
    )?;

    let volume_id: i64 = stmt
        .query_row(params![path_str], |row| row.get(0))
        .map_err(|_| {
            DataSyncError::Other(format!("No volume found in DB for path: {}", path_str))
        })?;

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
pub fn get_real_volume_uuid(disk: &Disk) -> Option<String> {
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
pub fn get_real_volume_uuid(disk: &Disk) -> Option<String> {
    use std::fs;

    let mount_point = disk.mount_point();

    let mounts = fs::read_to_string("/proc/self/mounts").ok()?;

    for line in mounts.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() > 1 {
            let parsed_mount = parts[1]
                .replace("\\040", " ")
                .replace("\\011", "\t")
                .replace("\\134", "\\");

            if parsed_mount == mount_point.to_string_lossy() {
                let device = parts[0];
                let by_uuid = fs::read_dir("/dev/disk/by-uuid").ok()?;
                for entry in by_uuid.flatten() {
                    if let Ok(target) = fs::read_link(entry.path()) {
                        if let Ok(canonical_target) = fs::canonicalize(entry.path()) {
                            if let Ok(canonical_device) = fs::canonicalize(device) {
                                if canonical_target == canonical_device {
                                    return entry.file_name().to_str().map(|s| s.to_string());
                                }
                            }
                        }
                    }
                }
            }
        }

        None
    }
}

#[cfg(target_os = "macos")]
pub fn get_real_volume_uuid(disk: &Disk) -> Option<String> {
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
