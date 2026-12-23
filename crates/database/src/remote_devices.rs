//! The devices paired to control OpenPresenter over the local network
//! (ADR-0023). Each is known by the secret key it got when it paired, not
//! by its address, which phones change. Written by the operator only.

use crate::Database;
use crate::error::DbError;
use rusqlite::{OptionalExtension, params};

/// A paired device's number in the table.
pub type RemoteDeviceId = i64;

/// A device paired to control OpenPresenter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteDevice {
    /// Its number in the table.
    pub id: RemoteDeviceId,
    /// Its name, as the device gave it or as renamed in Settings.
    pub name: String,
    /// The secret it proves itself with. Like the remote's password, it is
    /// kept as plain text in the library, so backups have it.
    pub key: String,
    /// When it paired, in seconds since 1970.
    pub paired_at: i64,
    /// When it last connected, in seconds since 1970.
    pub last_seen: Option<i64>,
}

impl Database {
    /// Every paired device, in the order they paired.
    pub fn remote_devices(&self) -> Result<Vec<RemoteDevice>, DbError> {
        let mut statement = self.connection.prepare(
            "SELECT id, name, key, paired_at, last_seen FROM remote_devices ORDER BY id",
        )?;
        let devices = statement
            .query_map([], |row| {
                Ok(RemoteDevice {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    key: row.get(2)?,
                    paired_at: row.get(3)?,
                    last_seen: row.get(4)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(devices)
    }

    /// Keeps a newly paired device, returning its number.
    pub fn add_remote_device(
        &self,
        name: &str,
        key: &str,
        paired_at: i64,
    ) -> Result<RemoteDeviceId, DbError> {
        self.connection.execute(
            "INSERT INTO remote_devices (name, key, paired_at, last_seen) VALUES (?1, ?2, ?3, ?3)",
            params![name, key, paired_at],
        )?;
        Ok(self.connection.last_insert_rowid())
    }

    /// Renames a device. Returns false if it isn't paired.
    pub fn rename_remote_device(&self, id: RemoteDeviceId, name: &str) -> Result<bool, DbError> {
        Ok(self.connection.execute(
            "UPDATE remote_devices SET name = ?2 WHERE id = ?1",
            params![id, name],
        )? > 0)
    }

    /// Notes when a device last connected.
    pub fn saw_remote_device(&self, id: RemoteDeviceId, when: i64) -> Result<(), DbError> {
        self.connection.execute(
            "UPDATE remote_devices SET last_seen = ?2 WHERE id = ?1",
            params![id, when],
        )?;
        Ok(())
    }

    /// Forgets a device: its key no longer works. Returns false if it
    /// wasn't paired.
    pub fn remove_remote_device(&self, id: RemoteDeviceId) -> Result<bool, DbError> {
        Ok(self
            .connection
            .execute("DELETE FROM remote_devices WHERE id = ?1", [id])?
            > 0)
    }

    /// The device with `key`, if one is paired with it.
    pub fn remote_device_with_key(&self, key: &str) -> Result<Option<RemoteDeviceId>, DbError> {
        Ok(self
            .connection
            .query_row(
                "SELECT id FROM remote_devices WHERE key = ?1",
                [key],
                |row| row.get(0),
            )
            .optional()?)
    }
}

#[cfg(test)]
#[path = "../tests/unit/remote_devices.rs"]
mod tests;
