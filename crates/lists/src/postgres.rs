use async_trait::async_trait;
use chrono::{DateTime, Utc};
use foundation::fault::Fault;
use foundation::postgres::{
    Database, DatabaseTransaction, append_event, database_fault_pure as fault_pure, set_version,
    version,
};
use foundation::version::VersionedTransaction;
use sqlx::Row;
use sqlx::postgres::{PgArguments, PgRow};
use sqlx::query::Query;

use crate::model::{Item, List, ListEvent};
use crate::store::{ListsStore, ListsTransaction};

const LISTS: &str = "SELECT id, user_id, name FROM lists WHERE user_id = $1";
const LIST: &str = "SELECT id, user_id, name FROM lists WHERE id = $1";
const NEXT_LIST_IDS: &str = "SELECT nextval(pg_get_serial_sequence('lists', 'id'))::integer AS id \
     FROM generate_series(1, $1)";
const INSERT_LISTS: &str = "INSERT INTO lists (user_id, id, name) \
     SELECT $1, * FROM UNNEST($2::integer[], $3::text[])";
const RENAME_LIST: &str = "UPDATE lists SET name = $2 WHERE id = $1";
const DELETE_LIST: &str = "DELETE FROM lists WHERE id = $1";
const ITEMS: &str = "SELECT * FROM list_items WHERE list_id = ANY($1)";
const ITEM: &str = "SELECT * FROM list_items WHERE id = $1";
const NEXT_ITEM_IDS: &str = "SELECT nextval(pg_get_serial_sequence('list_items', 'id'))::integer \
     AS id FROM generate_series(1, $1)";
const INSERT_ITEMS: &str = "INSERT INTO list_items \
     (id, list_id, text, position, is_completed, completed_at) \
     SELECT * FROM UNNEST($1::integer[], $2::integer[], $3::text[], $4::integer[], \
     $5::boolean[], $6::timestamptz[])";
const UPDATE_ITEMS: &str = "UPDATE list_items SET text = item.text, position = item.position, \
     is_completed = item.is_completed, completed_at = item.completed_at \
     FROM UNNEST($1::integer[], $2::integer[], $3::text[], $4::integer[], $5::boolean[], \
     $6::timestamptz[]) AS item (id, list_id, text, position, is_completed, completed_at) \
     WHERE list_items.id = item.id AND list_items.list_id = item.list_id";
const DELETE_ITEM: &str = "DELETE FROM list_items WHERE id = $1";

pub const STATEMENTS: &[&str] = &[
    LISTS,
    LIST,
    NEXT_LIST_IDS,
    INSERT_LISTS,
    RENAME_LIST,
    DELETE_LIST,
    ITEMS,
    ITEM,
    NEXT_ITEM_IDS,
    INSERT_ITEMS,
    UPDATE_ITEMS,
    DELETE_ITEM,
];

pub struct PostgresLists {
    pub database: Database,
}

struct PostgresTransaction {
    database: Database,
    transaction: DatabaseTransaction,
    user_id: i32,
}

type Prepared = Query<'static, sqlx::Postgres, PgArguments>;

fn list_pure(row: &PgRow) -> Result<List, sqlx::Error> {
    Ok(List {
        id: row.try_get("id")?,
        user_id: row.try_get("user_id")?,
        name: row.try_get("name")?,
    })
}

fn item_pure(row: &PgRow) -> Result<Item, sqlx::Error> {
    Ok(Item {
        id: Some(row.try_get("id")?),
        list_id: row.try_get("list_id")?,
        text: row.try_get("text")?,
        position: row.try_get("position")?,
        is_completed: row.try_get("is_completed")?,
        completed_at: row.try_get("completed_at")?,
    })
}

fn bind_items_pure(query: Prepared, ids: Vec<i32>, items: Vec<Item>) -> Prepared {
    assert!(ids.len() == items.len());
    let completed_at: Vec<Option<DateTime<Utc>>> =
        items.iter().map(|item| item.completed_at).collect();
    query
        .bind(ids)
        .bind(items.iter().map(|item| item.list_id).collect::<Vec<i32>>())
        .bind(
            items
                .iter()
                .map(|item| item.text.clone())
                .collect::<Vec<String>>(),
        )
        .bind(items.iter().map(|item| item.position).collect::<Vec<i32>>())
        .bind(
            items
                .iter()
                .map(|item| item.is_completed)
                .collect::<Vec<bool>>(),
        )
        .bind(completed_at)
}

impl PostgresTransaction {
    async fn rows<Record>(
        &mut self,
        query: Prepared,
        read: fn(&PgRow) -> Result<Record, sqlx::Error>,
    ) -> Result<Vec<Record>, Fault> {
        let rows = query
            .fetch_all(&mut *self.transaction)
            .await
            .map_err(fault_pure)?;
        rows.iter()
            .map(read)
            .collect::<Result<Vec<Record>, _>>()
            .map_err(fault_pure)
    }

    async fn run(&mut self, query: Prepared) -> Result<(), Fault> {
        query
            .execute(&mut *self.transaction)
            .await
            .map_err(fault_pure)?;
        Ok(())
    }

    async fn next_ids(&mut self, statement: &'static str, count: usize) -> Result<Vec<i32>, Fault> {
        assert!(count > 0);
        let count = i32::try_from(count).expect("batches are bounded");
        self.rows(sqlx::query(statement).bind(count), |row| row.try_get("id"))
            .await
    }
}

#[async_trait]
impl ListsStore for PostgresLists {
    async fn write(&self, user_id: i32) -> Result<Box<dyn ListsTransaction>, Fault> {
        let transaction = self.database.begin_write(user_id).await?;
        Ok(Box::new(PostgresTransaction {
            database: self.database.clone(),
            transaction,
            user_id,
        }))
    }

    async fn read(&self, user_id: i32) -> Result<Box<dyn ListsTransaction>, Fault> {
        let transaction = self.database.begin_read().await?;
        Ok(Box::new(PostgresTransaction {
            database: self.database.clone(),
            transaction,
            user_id,
        }))
    }
}

#[async_trait]
impl VersionedTransaction for PostgresTransaction {
    async fn version(&mut self) -> Result<i32, Fault> {
        version(&mut self.transaction, self.user_id).await
    }

    async fn set_version(&mut self, version: i32) -> Result<(), Fault> {
        set_version(&mut self.transaction, self.user_id, version).await
    }
}

#[async_trait]
impl ListsTransaction for PostgresTransaction {
    async fn lists(&mut self) -> Result<Vec<List>, Fault> {
        self.rows(sqlx::query(LISTS).bind(self.user_id), list_pure)
            .await
    }

    async fn list(&mut self, id: i32) -> Result<Option<List>, Fault> {
        Ok(self
            .rows(sqlx::query(LIST).bind(id), list_pure)
            .await?
            .pop())
    }

    async fn insert_lists(&mut self, names: Vec<String>) -> Result<Vec<i32>, Fault> {
        let ids = self.next_ids(NEXT_LIST_IDS, names.len()).await?;
        self.run(
            sqlx::query(INSERT_LISTS)
                .bind(self.user_id)
                .bind(ids.clone())
                .bind(names),
        )
        .await?;
        Ok(ids)
    }

    async fn rename_list(&mut self, id: i32, name: String) -> Result<(), Fault> {
        self.run(sqlx::query(RENAME_LIST).bind(id).bind(name)).await
    }

    async fn delete_list(&mut self, id: i32) -> Result<(), Fault> {
        self.run(sqlx::query(DELETE_LIST).bind(id)).await
    }

    async fn items(&mut self, list_ids: Vec<i32>) -> Result<Vec<Item>, Fault> {
        self.rows(sqlx::query(ITEMS).bind(list_ids), item_pure)
            .await
    }

    async fn item(&mut self, id: i32) -> Result<Option<Item>, Fault> {
        Ok(self
            .rows(sqlx::query(ITEM).bind(id), item_pure)
            .await?
            .pop())
    }

    async fn insert_items(&mut self, items: Vec<Item>) -> Result<Vec<i32>, Fault> {
        let ids = self.next_ids(NEXT_ITEM_IDS, items.len()).await?;
        self.run(bind_items_pure(
            sqlx::query(INSERT_ITEMS),
            ids.clone(),
            items,
        ))
        .await?;
        Ok(ids)
    }

    async fn update_items(&mut self, items: Vec<Item>) -> Result<(), Fault> {
        let ids: Vec<i32> = items.iter().filter_map(|item| item.id).collect();
        self.run(bind_items_pure(sqlx::query(UPDATE_ITEMS), ids, items))
            .await
    }

    async fn delete_item(&mut self, id: i32) -> Result<(), Fault> {
        self.run(sqlx::query(DELETE_ITEM).bind(id)).await
    }

    async fn emit(&mut self, event: ListEvent) -> Result<(), Fault> {
        let payload = serde_json::to_string(&event).map_err(Fault::internal_pure)?;
        append_event(&mut self.transaction, self.user_id, &payload).await
    }

    async fn commit(self: Box<Self>) -> Result<(), Fault> {
        self.database.commit(self.transaction).await
    }
}
