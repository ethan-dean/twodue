use async_trait::async_trait;

use crate::fault::Fault;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edit {
    pub user_id: i32,
    pub version: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Versioned<Data> {
    pub version: i32,
    pub data: Data,
}

#[async_trait]
pub trait VersionedTransaction: Send {
    async fn version(&mut self) -> Result<i32, Fault>;
    async fn set_version(&mut self, version: i32) -> Result<(), Fault>;
}

pub const fn is_next_pure(stored: i32, version: i32) -> bool {
    assert!(stored >= 0);
    match stored.checked_add(1) {
        Some(next) => next == version,
        None => false,
    }
}

pub async fn accept_edit<Transaction: VersionedTransaction + ?Sized>(
    transaction: &mut Transaction,
    edit: Edit,
) -> Result<(), Fault> {
    assert!(edit.user_id > 0);
    let stored = transaction.version().await?;
    if !is_next_pure(stored, edit.version) {
        return Err(Fault::Conflict);
    }
    transaction.set_version(edit.version).await
}

pub async fn raise_version<Transaction: VersionedTransaction + ?Sized>(
    transaction: &mut Transaction,
) -> Result<i32, Fault> {
    let stored = transaction.version().await?;
    let version = stored.checked_add(1).ok_or(Fault::Conflict)?;
    assert!(version > 0);
    transaction.set_version(version).await?;
    Ok(version)
}
