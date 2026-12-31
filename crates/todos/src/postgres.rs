use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};
use foundation::fault::Fault;
use foundation::postgres::{
    Database, DatabaseTransaction, append_event, database_fault_pure as fault_pure, set_version,
    version,
};
use foundation::version::VersionedTransaction;
use sqlx::Row;
use sqlx::postgres::{PgArguments, PgRow};
use sqlx::query::Query;

use crate::model::{
    Instance, Recurring, Rollover, Todo, TodoEvent, recurrence_from_name_pure, recurrence_name_pure,
};
use crate::store::{NewRecurring, Owned, TodosStore, TodosTransaction};

const TODO: &str = "SELECT * FROM todos WHERE id = $1";
const TODOS_ON: &str = "SELECT * FROM todos WHERE user_id = $1 AND assigned_date = ANY($2)";
const TODOS_BETWEEN: &str =
    "SELECT * FROM todos WHERE user_id = $1 AND assigned_date BETWEEN $2 AND $3";
const TODOS_ALL: &str = "SELECT * FROM todos WHERE user_id = $1 ORDER BY id";
const UNFINISHED_DATES: &str = "SELECT DISTINCT assigned_date FROM todos \
     WHERE user_id = $1 AND assigned_date < $2 AND NOT is_completed";
const TODO_INSTANCE: &str =
    "SELECT * FROM todos WHERE user_id = $1 AND recurring_todo_id = $2 AND instance_date = $3";
const UNFINISHED_INSTANCES: &str = "SELECT * FROM todos WHERE user_id = $1 \
     AND recurring_todo_id = $2 AND instance_date >= $3 AND NOT is_completed";
const INSTANCES_BETWEEN: &str = "SELECT recurring_todo_id, instance_date AS date FROM todos \
     WHERE recurring_todo_id IN (SELECT id FROM recurring_todos WHERE user_id = $1) \
     AND instance_date BETWEEN $2 AND $3";
const RECURRING: &str = "SELECT * FROM recurring_todos WHERE id = $1";
const RECURRING_ACTIVE: &str = "SELECT * FROM recurring_todos \
     WHERE user_id = $1 AND (end_date IS NULL OR end_date >= $2)";
const RECURRING_ALL: &str = "SELECT * FROM recurring_todos WHERE user_id = $1 ORDER BY id";
const SKIPS_BETWEEN: &str = "SELECT recurring_todo_id, skip_date AS date FROM skipped_instances \
     WHERE recurring_todo_id IN (SELECT id FROM recurring_todos WHERE user_id = $1) \
     AND skip_date BETWEEN $2 AND $3";
const SKIPS_ALL: &str = "SELECT recurring_todo_id, skip_date AS date FROM skipped_instances \
     WHERE recurring_todo_id IN (SELECT id FROM recurring_todos WHERE user_id = $1) \
     ORDER BY recurring_todo_id, skip_date";
const ROLLOVER: &str = "SELECT rolled_over_on, rolled_over_at FROM rollovers WHERE user_id = $1";
const NEXT_RECURRING_IDS: &str = "SELECT \
     nextval(pg_get_serial_sequence('recurring_todos', 'id'))::integer AS id \
     FROM generate_series(1, $1)";
const INSERT_RECURRING: &str = "INSERT INTO recurring_todos \
     (id, user_id, text, recurrence_type, start_date, end_date) \
     SELECT id, $1, text, recurrence_type, start_date, end_date \
     FROM UNNEST($2::integer[], $3::text[], $4::text[], $5::date[], $6::date[]) \
     AS item (id, text, recurrence_type, start_date, end_date)";
const END_RECURRING: &str = "UPDATE recurring_todos SET end_date = $2 WHERE id = $1";
const INSERT_SKIPS: &str = "INSERT INTO skipped_instances (recurring_todo_id, skip_date) \
     SELECT * FROM UNNEST($1::integer[], $2::date[]) ON CONFLICT DO NOTHING";
const NEXT_TODO_IDS: &str = "SELECT nextval(pg_get_serial_sequence('todos', 'id'))::integer AS id \
     FROM generate_series(1, $1)";
const INSERT_TODOS: &str = "INSERT INTO todos (user_id, id, text, assigned_date, instance_date, \
     position, recurring_todo_id, completed_at, is_completed, is_rolled_over) \
     SELECT $1, * FROM UNNEST($2::integer[], $3::text[], $4::date[], $5::date[], $6::integer[], \
     $7::integer[], $8::timestamptz[], $9::boolean[], $10::boolean[])";
const UPDATE_TODOS: &str = "UPDATE todos SET text = item.text, \
     assigned_date = item.assigned_date, instance_date = item.instance_date, \
     position = item.position, recurring_todo_id = item.recurring_todo_id, \
     completed_at = item.completed_at, is_completed = item.is_completed, \
     is_rolled_over = item.is_rolled_over \
     FROM UNNEST($2::integer[], $3::text[], $4::date[], $5::date[], $6::integer[], \
     $7::integer[], $8::timestamptz[], $9::boolean[], $10::boolean[]) \
     AS item (id, text, assigned_date, instance_date, position, recurring_todo_id, \
     completed_at, is_completed, is_rolled_over) \
     WHERE todos.id = item.id AND todos.user_id = $1";
const DELETE_TODOS: &str = "DELETE FROM todos WHERE user_id = $1 AND id = ANY($2)";
const SET_ROLLOVER: &str = "INSERT INTO rollovers (user_id, rolled_over_on, rolled_over_at) \
     VALUES ($1, $2, $3) ON CONFLICT (user_id) \
     DO UPDATE SET rolled_over_on = $2, rolled_over_at = $3";

pub const STATEMENTS: &[&str] = &[
    TODO,
    TODOS_ON,
    TODOS_BETWEEN,
    TODOS_ALL,
    UNFINISHED_DATES,
    TODO_INSTANCE,
    UNFINISHED_INSTANCES,
    INSTANCES_BETWEEN,
    RECURRING,
    RECURRING_ACTIVE,
    RECURRING_ALL,
    SKIPS_BETWEEN,
    SKIPS_ALL,
    ROLLOVER,
    NEXT_RECURRING_IDS,
    INSERT_RECURRING,
    END_RECURRING,
    INSERT_SKIPS,
    NEXT_TODO_IDS,
    INSERT_TODOS,
    UPDATE_TODOS,
    DELETE_TODOS,
    SET_ROLLOVER,
];

pub struct PostgresTodos {
    pub database: Database,
}

struct PostgresTransaction {
    database: Database,
    transaction: DatabaseTransaction,
    user_id: i32,
}

type Prepared = Query<'static, sqlx::Postgres, PgArguments>;

fn todo_pure(row: &PgRow) -> Result<Todo, sqlx::Error> {
    Ok(Todo {
        id: Some(row.try_get("id")?),
        text: row.try_get("text")?,
        assigned_date: row.try_get("assigned_date")?,
        instance_date: row.try_get("instance_date")?,
        position: row.try_get("position")?,
        recurring_todo_id: row.try_get("recurring_todo_id")?,
        completed_at: row.try_get("completed_at")?,
        is_completed: row.try_get("is_completed")?,
        is_rolled_over: row.try_get("is_rolled_over")?,
    })
}

fn recurring_pure(row: &PgRow) -> Result<Recurring, sqlx::Error> {
    let name: String = row.try_get("recurrence_type")?;
    Ok(Recurring {
        id: row.try_get("id")?,
        text: row.try_get("text")?,
        recurrence: recurrence_from_name_pure(&name).expect("the column is constrained"),
        start_date: row.try_get("start_date")?,
        end_date: row.try_get("end_date")?,
    })
}

fn instance_pure(row: &PgRow) -> Result<Instance, sqlx::Error> {
    Ok(Instance {
        recurring_todo_id: row.try_get("recurring_todo_id")?,
        date: row.try_get("date")?,
    })
}

fn owned_pure<Record>(row: &PgRow, record: Record) -> Result<Owned<Record>, sqlx::Error> {
    Ok(Owned {
        user_id: row.try_get("user_id")?,
        record,
    })
}

fn bind_todos_pure(query: Prepared, ids: Vec<i32>, todos: Vec<Todo>) -> Prepared {
    assert!(ids.len() == todos.len());
    let column = |read: fn(&Todo) -> NaiveDate| todos.iter().map(read).collect::<Vec<_>>();
    let flag = |read: fn(&Todo) -> bool| todos.iter().map(read).collect::<Vec<_>>();
    let positions: Vec<i32> = todos.iter().map(|todo| todo.position).collect();
    let recurring: Vec<Option<i32>> = todos.iter().map(|todo| todo.recurring_todo_id).collect();
    let completed_at: Vec<Option<DateTime<Utc>>> =
        todos.iter().map(|todo| todo.completed_at).collect();
    query
        .bind(ids)
        .bind(
            todos
                .iter()
                .map(|todo| todo.text.clone())
                .collect::<Vec<String>>(),
        )
        .bind(column(|todo| todo.assigned_date))
        .bind(column(|todo| todo.instance_date))
        .bind(positions)
        .bind(recurring)
        .bind(completed_at)
        .bind(flag(|todo| todo.is_completed))
        .bind(flag(|todo| todo.is_rolled_over))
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
impl TodosStore for PostgresTodos {
    async fn write(&self, user_id: i32) -> Result<Box<dyn TodosTransaction>, Fault> {
        let transaction = self.database.begin_write(user_id).await?;
        Ok(Box::new(PostgresTransaction {
            database: self.database.clone(),
            transaction,
            user_id,
        }))
    }

    async fn read(&self, user_id: i32) -> Result<Box<dyn TodosTransaction>, Fault> {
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
impl TodosTransaction for PostgresTransaction {
    async fn todo(&mut self, id: i32) -> Result<Option<Owned<Todo>>, Fault> {
        let read = |row: &PgRow| owned_pure(row, todo_pure(row)?);
        Ok(self.rows(sqlx::query(TODO).bind(id), read).await?.pop())
    }

    async fn todos_on(&mut self, dates: &[NaiveDate]) -> Result<Vec<Todo>, Fault> {
        let query = sqlx::query(TODOS_ON)
            .bind(self.user_id)
            .bind(dates.to_vec());
        self.rows(query, todo_pure).await
    }

    async fn todos_between(
        &mut self,
        start: NaiveDate,
        end: NaiveDate,
    ) -> Result<Vec<Todo>, Fault> {
        let query = sqlx::query(TODOS_BETWEEN)
            .bind(self.user_id)
            .bind(start)
            .bind(end);
        self.rows(query, todo_pure).await
    }

    async fn unfinished_dates_before(&mut self, date: NaiveDate) -> Result<Vec<NaiveDate>, Fault> {
        let query = sqlx::query(UNFINISHED_DATES).bind(self.user_id).bind(date);
        self.rows(query, |row| row.try_get("assigned_date")).await
    }

    async fn todos_all(&mut self) -> Result<Vec<Todo>, Fault> {
        self.rows(sqlx::query(TODOS_ALL).bind(self.user_id), todo_pure)
            .await
    }

    async fn todo_instance(&mut self, instance: Instance) -> Result<Option<Todo>, Fault> {
        let query = sqlx::query(TODO_INSTANCE)
            .bind(self.user_id)
            .bind(instance.recurring_todo_id)
            .bind(instance.date);
        Ok(self.rows(query, todo_pure).await?.pop())
    }

    async fn unfinished_instances_from(&mut self, instance: Instance) -> Result<Vec<Todo>, Fault> {
        let query = sqlx::query(UNFINISHED_INSTANCES)
            .bind(self.user_id)
            .bind(instance.recurring_todo_id)
            .bind(instance.date);
        self.rows(query, todo_pure).await
    }

    async fn instances_between(
        &mut self,
        start: NaiveDate,
        end: NaiveDate,
    ) -> Result<Vec<Instance>, Fault> {
        let query = sqlx::query(INSTANCES_BETWEEN)
            .bind(self.user_id)
            .bind(start)
            .bind(end);
        self.rows(query, instance_pure).await
    }

    async fn recurring(&mut self, id: i32) -> Result<Option<Owned<Recurring>>, Fault> {
        let read = |row: &PgRow| owned_pure(row, recurring_pure(row)?);
        Ok(self
            .rows(sqlx::query(RECURRING).bind(id), read)
            .await?
            .pop())
    }

    async fn recurring_active_from(&mut self, date: NaiveDate) -> Result<Vec<Recurring>, Fault> {
        let query = sqlx::query(RECURRING_ACTIVE).bind(self.user_id).bind(date);
        self.rows(query, recurring_pure).await
    }

    async fn recurring_all(&mut self) -> Result<Vec<Recurring>, Fault> {
        self.rows(
            sqlx::query(RECURRING_ALL).bind(self.user_id),
            recurring_pure,
        )
        .await
    }

    async fn skips_between(
        &mut self,
        start: NaiveDate,
        end: NaiveDate,
    ) -> Result<Vec<Instance>, Fault> {
        let query = sqlx::query(SKIPS_BETWEEN)
            .bind(self.user_id)
            .bind(start)
            .bind(end);
        self.rows(query, instance_pure).await
    }

    async fn skips_all(&mut self) -> Result<Vec<Instance>, Fault> {
        self.rows(sqlx::query(SKIPS_ALL).bind(self.user_id), instance_pure)
            .await
    }

    async fn rollover(&mut self) -> Result<Option<Rollover>, Fault> {
        let read = |row: &PgRow| {
            Ok(Rollover {
                date: row.try_get("rolled_over_on")?,
                at: row.try_get("rolled_over_at")?,
            })
        };
        Ok(self
            .rows(sqlx::query(ROLLOVER).bind(self.user_id), read)
            .await?
            .pop())
    }

    async fn insert_recurring(&mut self, items: Vec<NewRecurring>) -> Result<Vec<i32>, Fault> {
        let ids = self.next_ids(NEXT_RECURRING_IDS, items.len()).await?;
        let names = items
            .iter()
            .map(|item| recurrence_name_pure(item.recurrence).to_owned());
        let names: Vec<String> = names.collect();
        let query = sqlx::query(INSERT_RECURRING)
            .bind(self.user_id)
            .bind(ids.clone())
            .bind(
                items
                    .iter()
                    .map(|item| item.text.clone())
                    .collect::<Vec<String>>(),
            )
            .bind(names)
            .bind(
                items
                    .iter()
                    .map(|item| item.start_date)
                    .collect::<Vec<NaiveDate>>(),
            )
            .bind(
                items
                    .iter()
                    .map(|item| item.end_date)
                    .collect::<Vec<Option<NaiveDate>>>(),
            );
        self.run(query).await?;
        Ok(ids)
    }

    async fn end_recurring(&mut self, id: i32, end_date: NaiveDate) -> Result<(), Fault> {
        self.run(sqlx::query(END_RECURRING).bind(id).bind(end_date))
            .await
    }

    async fn insert_skips(&mut self, skips: Vec<Instance>) -> Result<(), Fault> {
        let ids: Vec<i32> = skips.iter().map(|skip| skip.recurring_todo_id).collect();
        let dates: Vec<NaiveDate> = skips.iter().map(|skip| skip.date).collect();
        self.run(sqlx::query(INSERT_SKIPS).bind(ids).bind(dates))
            .await
    }

    async fn insert_todos(&mut self, todos: Vec<Todo>) -> Result<Vec<i32>, Fault> {
        let ids = self.next_ids(NEXT_TODO_IDS, todos.len()).await?;
        let query = sqlx::query(INSERT_TODOS).bind(self.user_id);
        self.run(bind_todos_pure(query, ids.clone(), todos)).await?;
        Ok(ids)
    }

    async fn update_todos(&mut self, todos: Vec<Todo>) -> Result<(), Fault> {
        let ids: Vec<i32> = todos.iter().filter_map(|todo| todo.id).collect();
        let query = sqlx::query(UPDATE_TODOS).bind(self.user_id);
        self.run(bind_todos_pure(query, ids, todos)).await
    }

    async fn delete_todos(&mut self, ids: Vec<i32>) -> Result<(), Fault> {
        self.run(sqlx::query(DELETE_TODOS).bind(self.user_id).bind(ids))
            .await
    }

    async fn set_rollover(&mut self, rollover: Rollover) -> Result<(), Fault> {
        let query = sqlx::query(SET_ROLLOVER)
            .bind(self.user_id)
            .bind(rollover.date)
            .bind(rollover.at);
        self.run(query).await
    }

    async fn emit(&mut self, event: TodoEvent) -> Result<(), Fault> {
        let payload = serde_json::to_string(&event).map_err(Fault::internal_pure)?;
        append_event(&mut self.transaction, self.user_id, &payload).await
    }

    async fn commit(self: Box<Self>) -> Result<(), Fault> {
        self.database.commit(self.transaction).await
    }
}
