use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use foundation::fault::Fault;
use foundation::postgres::{
    Database, DatabaseTransaction, append_event, database_fault_pure as fault_pure, set_version,
    version,
};
use foundation::version::VersionedTransaction;
use sqlx::Row;
use sqlx::postgres::{PgArguments, PgRow};
use sqlx::query::Query;

use crate::analytics::Range;
use crate::model::{
    Execution, Routine, RoutineEvent, Schedule, Step, StepCompletion,
    execution_status_from_name_pure, execution_status_name_pure, step_status_from_name_pure,
    step_status_name_pure,
};
use crate::store::{RoutinesStore, RoutinesTransaction};

const ROUTINES: &str = "SELECT id, user_id, name FROM routines WHERE user_id = $1";
const ROUTINE: &str = "SELECT id, user_id, name FROM routines WHERE id = $1";
const NEXT_ROUTINE_IDS: &str = "SELECT nextval(pg_get_serial_sequence('routines', 'id'))::integer \
     AS id FROM generate_series(1, $1)";
const INSERT_ROUTINES: &str = "INSERT INTO routines (user_id, id, name) \
     SELECT $1, * FROM UNNEST($2::integer[], $3::text[])";
const RENAME_ROUTINE: &str = "UPDATE routines SET name = $2 WHERE id = $1";
const DELETE_ROUTINE: &str = "DELETE FROM routines WHERE id = $1";
const STEPS: &str = "SELECT * FROM routine_steps WHERE routine_id = ANY($1)";
const STEP: &str = "SELECT * FROM routine_steps WHERE id = $1";
const NEXT_STEP_IDS: &str = "SELECT \
     nextval(pg_get_serial_sequence('routine_steps', 'id'))::integer AS id \
     FROM generate_series(1, $1)";
const INSERT_STEPS: &str = "INSERT INTO routine_steps (id, routine_id, text, notes, position) \
     SELECT * FROM UNNEST($1::integer[], $2::integer[], $3::text[], $4::text[], $5::integer[])";
const UPDATE_STEPS: &str = "UPDATE routine_steps SET text = item.text, notes = item.notes, \
     position = item.position \
     FROM UNNEST($1::integer[], $2::integer[], $3::text[], $4::text[], $5::integer[]) \
     AS item (id, routine_id, text, notes, position) \
     WHERE routine_steps.id = item.id AND routine_steps.routine_id = item.routine_id";
const DELETE_STEP: &str = "DELETE FROM routine_steps WHERE id = $1";
const SCHEDULES: &str = "SELECT * FROM routine_schedules WHERE routine_id = ANY($1)";
const DELETE_SCHEDULES: &str = "DELETE FROM routine_schedules WHERE routine_id = $1";
const NEXT_SCHEDULE_IDS: &str = "SELECT \
     nextval(pg_get_serial_sequence('routine_schedules', 'id'))::integer AS id \
     FROM generate_series(1, $1)";
const INSERT_SCHEDULES: &str = "INSERT INTO routine_schedules \
     (id, routine_id, day_of_week, prompt_time) \
     SELECT * FROM UNNEST($1::integer[], $2::integer[], $3::integer[], $4::time[])";
const DISMISSED: &str = "SELECT routine_id AS id FROM prompt_dismissals \
     WHERE routine_id IN (SELECT id FROM routines WHERE user_id = $1) AND dismissed_on = $2";
const PRUNE_DISMISSALS: &str = "DELETE FROM prompt_dismissals \
     WHERE routine_id = $1 AND dismissed_on < $2::date - 2";
const DISMISS: &str = "INSERT INTO prompt_dismissals (routine_id, dismissed_on) VALUES ($1, $2) \
     ON CONFLICT DO NOTHING";
const COMPLETED_ON: &str = "SELECT DISTINCT routine_id AS id FROM executions \
     WHERE routine_id IN (SELECT id FROM routines WHERE user_id = $1) \
     AND date = $2 AND status = 'COMPLETED'";
const COMPLETED_DATES: &str = "SELECT DISTINCT date FROM executions \
     WHERE routine_id = $1 AND status = 'COMPLETED'";
const EXECUTION: &str = "SELECT * FROM executions WHERE id = $1";
const ACTIVE_EXECUTION: &str =
    "SELECT * FROM executions WHERE routine_id = $1 AND status = 'IN_PROGRESS'";
const EXECUTIONS: &str =
    "SELECT * FROM executions WHERE routine_id = $1 AND date BETWEEN $2 AND $3";
const INSERT_EXECUTION: &str = "INSERT INTO executions \
     (user_id, routine_id, date, started_at, completed_at, status) \
     VALUES ($1, $2, $3, $4, $5, $6) RETURNING id";
const FINISH_EXECUTION: &str = "UPDATE executions SET status = $2, completed_at = $3 \
     WHERE id = $1 AND status = 'IN_PROGRESS'";
const STEP_COMPLETIONS: &str = "SELECT * FROM step_completions WHERE execution_id = ANY($1)";
const INSERT_STEP_COMPLETIONS: &str = "INSERT INTO step_completions \
     (execution_id, step_id, status, completed_at) \
     SELECT * FROM UNNEST($1::integer[], $2::integer[], $3::text[], $4::timestamptz[])";
const UPDATE_STEP_COMPLETION: &str = "UPDATE step_completions SET status = $2, completed_at = $3 \
     WHERE id = $1";

pub const STATEMENTS: &[&str] = &[
    ROUTINES,
    ROUTINE,
    NEXT_ROUTINE_IDS,
    INSERT_ROUTINES,
    RENAME_ROUTINE,
    DELETE_ROUTINE,
    STEPS,
    STEP,
    NEXT_STEP_IDS,
    INSERT_STEPS,
    UPDATE_STEPS,
    DELETE_STEP,
    SCHEDULES,
    DELETE_SCHEDULES,
    NEXT_SCHEDULE_IDS,
    INSERT_SCHEDULES,
    DISMISSED,
    PRUNE_DISMISSALS,
    DISMISS,
    COMPLETED_ON,
    COMPLETED_DATES,
    EXECUTION,
    ACTIVE_EXECUTION,
    EXECUTIONS,
    INSERT_EXECUTION,
    FINISH_EXECUTION,
    STEP_COMPLETIONS,
    INSERT_STEP_COMPLETIONS,
    UPDATE_STEP_COMPLETION,
];

pub struct PostgresRoutines {
    pub database: Database,
}

struct PostgresTransaction {
    database: Database,
    transaction: DatabaseTransaction,
    user_id: i32,
}

type Prepared = Query<'static, sqlx::Postgres, PgArguments>;

fn id_pure(row: &PgRow) -> Result<i32, sqlx::Error> {
    row.try_get("id")
}

fn routine_pure(row: &PgRow) -> Result<Routine, sqlx::Error> {
    Ok(Routine {
        id: row.try_get("id")?,
        user_id: row.try_get("user_id")?,
        name: row.try_get("name")?,
    })
}

fn step_pure(row: &PgRow) -> Result<Step, sqlx::Error> {
    Ok(Step {
        id: Some(row.try_get("id")?),
        routine_id: row.try_get("routine_id")?,
        text: row.try_get("text")?,
        notes: row.try_get("notes")?,
        position: row.try_get("position")?,
    })
}

fn schedule_pure(row: &PgRow) -> Result<Schedule, sqlx::Error> {
    Ok(Schedule {
        id: Some(row.try_get("id")?),
        routine_id: row.try_get("routine_id")?,
        day_of_week: row.try_get("day_of_week")?,
        prompt_time: row.try_get("prompt_time")?,
    })
}

fn execution_pure(row: &PgRow) -> Result<Execution, sqlx::Error> {
    let status: String = row.try_get("status")?;
    Ok(Execution {
        id: Some(row.try_get("id")?),
        user_id: row.try_get("user_id")?,
        routine_id: row.try_get("routine_id")?,
        date: row.try_get("date")?,
        started_at: row.try_get("started_at")?,
        completed_at: row.try_get("completed_at")?,
        status: execution_status_from_name_pure(&status).expect("the column is constrained"),
    })
}

fn step_completion_pure(row: &PgRow) -> Result<StepCompletion, sqlx::Error> {
    let status: String = row.try_get("status")?;
    Ok(StepCompletion {
        id: Some(row.try_get("id")?),
        execution_id: row.try_get("execution_id")?,
        step_id: row.try_get("step_id")?,
        status: step_status_from_name_pure(&status).expect("the column is constrained"),
        completed_at: row.try_get("completed_at")?,
    })
}

fn bind_steps_pure(query: Prepared, ids: Vec<i32>, steps: Vec<Step>) -> Prepared {
    assert!(ids.len() == steps.len());
    query
        .bind(ids)
        .bind(
            steps
                .iter()
                .map(|step| step.routine_id)
                .collect::<Vec<i32>>(),
        )
        .bind(
            steps
                .iter()
                .map(|step| step.text.clone())
                .collect::<Vec<String>>(),
        )
        .bind(
            steps
                .iter()
                .map(|step| step.notes.clone())
                .collect::<Vec<Option<String>>>(),
        )
        .bind(steps.iter().map(|step| step.position).collect::<Vec<i32>>())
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
        self.rows(sqlx::query(statement).bind(count), id_pure).await
    }
}

#[async_trait]
impl RoutinesStore for PostgresRoutines {
    async fn write(&self, user_id: i32) -> Result<Box<dyn RoutinesTransaction>, Fault> {
        let transaction = self.database.begin_write(user_id).await?;
        Ok(Box::new(PostgresTransaction {
            database: self.database.clone(),
            transaction,
            user_id,
        }))
    }

    async fn read(&self, user_id: i32) -> Result<Box<dyn RoutinesTransaction>, Fault> {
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
impl RoutinesTransaction for PostgresTransaction {
    async fn routines(&mut self) -> Result<Vec<Routine>, Fault> {
        self.rows(sqlx::query(ROUTINES).bind(self.user_id), routine_pure)
            .await
    }

    async fn routine(&mut self, id: i32) -> Result<Option<Routine>, Fault> {
        Ok(self
            .rows(sqlx::query(ROUTINE).bind(id), routine_pure)
            .await?
            .pop())
    }

    async fn insert_routines(&mut self, names: Vec<String>) -> Result<Vec<i32>, Fault> {
        let ids = self.next_ids(NEXT_ROUTINE_IDS, names.len()).await?;
        let query = sqlx::query(INSERT_ROUTINES)
            .bind(self.user_id)
            .bind(ids.clone())
            .bind(names);
        self.run(query).await?;
        Ok(ids)
    }

    async fn rename_routine(&mut self, id: i32, name: String) -> Result<(), Fault> {
        self.run(sqlx::query(RENAME_ROUTINE).bind(id).bind(name))
            .await
    }

    async fn delete_routine(&mut self, id: i32) -> Result<(), Fault> {
        self.run(sqlx::query(DELETE_ROUTINE).bind(id)).await
    }

    async fn steps(&mut self, routine_ids: Vec<i32>) -> Result<Vec<Step>, Fault> {
        self.rows(sqlx::query(STEPS).bind(routine_ids), step_pure)
            .await
    }

    async fn step(&mut self, id: i32) -> Result<Option<Step>, Fault> {
        Ok(self
            .rows(sqlx::query(STEP).bind(id), step_pure)
            .await?
            .pop())
    }

    async fn insert_steps(&mut self, steps: Vec<Step>) -> Result<Vec<i32>, Fault> {
        let ids = self.next_ids(NEXT_STEP_IDS, steps.len()).await?;
        self.run(bind_steps_pure(
            sqlx::query(INSERT_STEPS),
            ids.clone(),
            steps,
        ))
        .await?;
        Ok(ids)
    }

    async fn update_steps(&mut self, steps: Vec<Step>) -> Result<(), Fault> {
        let ids: Vec<i32> = steps.iter().filter_map(|step| step.id).collect();
        self.run(bind_steps_pure(sqlx::query(UPDATE_STEPS), ids, steps))
            .await
    }

    async fn delete_step(&mut self, id: i32) -> Result<(), Fault> {
        self.run(sqlx::query(DELETE_STEP).bind(id)).await
    }

    async fn schedules(&mut self, routine_ids: Vec<i32>) -> Result<Vec<Schedule>, Fault> {
        self.rows(sqlx::query(SCHEDULES).bind(routine_ids), schedule_pure)
            .await
    }

    async fn delete_schedules(&mut self, routine_id: i32) -> Result<(), Fault> {
        self.run(sqlx::query(DELETE_SCHEDULES).bind(routine_id))
            .await
    }

    async fn insert_schedules(&mut self, schedules: Vec<Schedule>) -> Result<Vec<i32>, Fault> {
        let ids = self.next_ids(NEXT_SCHEDULE_IDS, schedules.len()).await?;
        let times: Vec<Option<NaiveTime>> = schedules
            .iter()
            .map(|schedule| schedule.prompt_time)
            .collect();
        let query = sqlx::query(INSERT_SCHEDULES)
            .bind(ids.clone())
            .bind(
                schedules
                    .iter()
                    .map(|schedule| schedule.routine_id)
                    .collect::<Vec<i32>>(),
            )
            .bind(
                schedules
                    .iter()
                    .map(|schedule| schedule.day_of_week)
                    .collect::<Vec<i32>>(),
            )
            .bind(times);
        self.run(query).await?;
        Ok(ids)
    }

    async fn dismissed(&mut self, date: NaiveDate) -> Result<Vec<i32>, Fault> {
        self.rows(
            sqlx::query(DISMISSED).bind(self.user_id).bind(date),
            id_pure,
        )
        .await
    }

    async fn dismiss(&mut self, routine_id: i32, date: NaiveDate) -> Result<(), Fault> {
        self.run(sqlx::query(PRUNE_DISMISSALS).bind(routine_id).bind(date))
            .await?;
        self.run(sqlx::query(DISMISS).bind(routine_id).bind(date))
            .await
    }

    async fn completed_on(&mut self, date: NaiveDate) -> Result<Vec<i32>, Fault> {
        self.rows(
            sqlx::query(COMPLETED_ON).bind(self.user_id).bind(date),
            id_pure,
        )
        .await
    }

    async fn completed_dates(&mut self, routine_id: i32) -> Result<Vec<NaiveDate>, Fault> {
        let query = sqlx::query(COMPLETED_DATES).bind(routine_id);
        self.rows(query, |row| row.try_get("date")).await
    }

    async fn execution(&mut self, id: i32) -> Result<Option<Execution>, Fault> {
        Ok(self
            .rows(sqlx::query(EXECUTION).bind(id), execution_pure)
            .await?
            .pop())
    }

    async fn active_execution(&mut self, routine_id: i32) -> Result<Option<Execution>, Fault> {
        let query = sqlx::query(ACTIVE_EXECUTION).bind(routine_id);
        Ok(self.rows(query, execution_pure).await?.pop())
    }

    async fn executions(&mut self, routine_id: i32, range: Range) -> Result<Vec<Execution>, Fault> {
        let query = sqlx::query(EXECUTIONS)
            .bind(routine_id)
            .bind(range.start)
            .bind(range.end);
        self.rows(query, execution_pure).await
    }

    async fn insert_execution(&mut self, execution: Execution) -> Result<i32, Fault> {
        let query = sqlx::query(INSERT_EXECUTION)
            .bind(execution.user_id)
            .bind(execution.routine_id)
            .bind(execution.date)
            .bind(execution.started_at)
            .bind(execution.completed_at)
            .bind(execution_status_name_pure(execution.status));
        let id = self.rows(query, id_pure).await?.pop();
        Ok(id.expect("an insert returns its id"))
    }

    async fn finish_execution(&mut self, execution: Execution) -> Result<(), Fault> {
        let query = sqlx::query(FINISH_EXECUTION)
            .bind(execution.id)
            .bind(execution_status_name_pure(execution.status))
            .bind(execution.completed_at);
        self.run(query).await
    }

    async fn step_completions(
        &mut self,
        execution_ids: Vec<i32>,
    ) -> Result<Vec<StepCompletion>, Fault> {
        self.rows(
            sqlx::query(STEP_COMPLETIONS).bind(execution_ids),
            step_completion_pure,
        )
        .await
    }

    async fn insert_step_completions(
        &mut self,
        completions: Vec<StepCompletion>,
    ) -> Result<(), Fault> {
        let names = completions
            .iter()
            .map(|item| step_status_name_pure(item.status).to_owned());
        let names: Vec<String> = names.collect();
        let completed_at: Vec<Option<DateTime<Utc>>> =
            completions.iter().map(|item| item.completed_at).collect();
        let query = sqlx::query(INSERT_STEP_COMPLETIONS)
            .bind(
                completions
                    .iter()
                    .map(|item| item.execution_id)
                    .collect::<Vec<i32>>(),
            )
            .bind(
                completions
                    .iter()
                    .map(|item| item.step_id)
                    .collect::<Vec<i32>>(),
            )
            .bind(names)
            .bind(completed_at);
        self.run(query).await
    }

    async fn update_step_completion(&mut self, completion: StepCompletion) -> Result<(), Fault> {
        let query = sqlx::query(UPDATE_STEP_COMPLETION)
            .bind(completion.id)
            .bind(step_status_name_pure(completion.status))
            .bind(completion.completed_at);
        self.run(query).await
    }

    async fn emit(&mut self, event: RoutineEvent) -> Result<(), Fault> {
        let payload = serde_json::to_string(&event).map_err(Fault::internal_pure)?;
        append_event(&mut self.transaction, self.user_id, &payload).await
    }

    async fn commit(self: Box<Self>) -> Result<(), Fault> {
        self.database.commit(self.transaction).await
    }
}
