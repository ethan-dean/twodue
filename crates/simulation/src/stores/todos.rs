use async_trait::async_trait;
use chrono::NaiveDate;
use foundation::fault::Fault;
use foundation::version::VersionedTransaction;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use todos::model::{Instance, Recurring, Rollover, Todo, TodoEvent};
use todos::store::{NewRecurring, Owned, TodosStore, TodosTransaction};

use crate::engine::database::{SimulatedDatabase, SimulatedTransaction, Tables};

#[derive(Clone, Default)]
pub struct TodosTables {
    pub todos: BTreeMap<i32, (i32, Todo)>,
    pub recurring: BTreeMap<i32, (i32, Recurring)>,
    pub skips: BTreeSet<Instance>,
    pub rollovers: BTreeMap<i32, Rollover>,
    pub versions: BTreeMap<i32, i32>,
}

impl Tables for TodosTables {
    fn check(&self) {
        let mut days = BTreeMap::<(i32, NaiveDate), Vec<&Todo>>::new();
        let mut instances = BTreeSet::new();
        for (user_id, todo) in self.todos.values() {
            days.entry((*user_id, todo.assigned_date))
                .or_default()
                .push(todo);
            if let Some(id) = todo.recurring_todo_id {
                assert!(self.recurring[&id].0 == *user_id);
                assert!(instances.insert((id, todo.instance_date)));
            }
        }
        for (day, mut todos) in days {
            todos.sort_by_key(|todo| todo.position);
            assert!(
                todos
                    .iter()
                    .map(|todo| todo.position)
                    .eq((1..).take(todos.len())),
                "{day:?}"
            );
            assert!(todos.is_sorted_by_key(|todo| todo.is_completed), "{day:?}");
        }
        assert!(
            self.skips
                .iter()
                .all(|skip| self.recurring.contains_key(&skip.recurring_todo_id))
        );
    }
}

impl TodosTables {
    fn of_user_pure(&self, user_id: i32) -> impl Iterator<Item = &Todo> {
        self.todos
            .values()
            .filter(move |(owner, _)| *owner == user_id)
            .map(|(_, todo)| todo)
    }

    fn owns_pure(&self, user_id: i32, recurring_todo_id: i32) -> bool {
        self.recurring
            .get(&recurring_todo_id)
            .is_some_and(|(owner, _)| *owner == user_id)
    }
}

pub struct SimulatedTodos(pub Arc<SimulatedDatabase<TodosTables>>);

struct UserTransaction {
    data: SimulatedTransaction<TodosTables>,
    user_id: i32,
}

#[async_trait]
impl TodosStore for SimulatedTodos {
    async fn write(&self, user_id: i32) -> Result<Box<dyn TodosTransaction>, Fault> {
        let data = self.0.begin(Some(i64::from(user_id))).await?;
        Ok(Box::new(UserTransaction { data, user_id }))
    }

    async fn read(&self, user_id: i32) -> Result<Box<dyn TodosTransaction>, Fault> {
        Ok(Box::new(UserTransaction {
            data: self.0.begin(None).await?,
            user_id,
        }))
    }
}

impl UserTransaction {
    async fn todos(
        &mut self,
        keep: impl Fn(&Todo) -> bool + Send + Sync,
    ) -> Result<Vec<Todo>, Fault> {
        let user_id = self.user_id;
        let query = |tables: &TodosTables| {
            tables
                .of_user_pure(user_id)
                .filter(|todo| keep(todo))
                .cloned()
                .collect()
        };
        self.data.read(query).await
    }
}

#[async_trait]
impl VersionedTransaction for UserTransaction {
    async fn version(&mut self) -> Result<i32, Fault> {
        let user_id = self.user_id;
        let query = |tables: &TodosTables| tables.versions.get(&user_id).copied().unwrap_or(0);
        self.data.read(query).await
    }

    async fn set_version(&mut self, version: i32) -> Result<(), Fault> {
        let user_id = self.user_id;
        let change = move |tables: &mut TodosTables| {
            let previous = tables.versions.insert(user_id, version).unwrap_or(0);
            assert!(version == previous + 1);
        };
        self.data.write(change).await
    }
}

#[async_trait]
impl TodosTransaction for UserTransaction {
    async fn todo(&mut self, id: i32) -> Result<Option<Owned<Todo>>, Fault> {
        let query = |tables: &TodosTables| tables.todos.get(&id).cloned();
        let found = self.data.read(query).await?;
        Ok(found.map(|(user_id, record)| Owned { user_id, record }))
    }

    async fn todos_on(&mut self, dates: &[NaiveDate]) -> Result<Vec<Todo>, Fault> {
        self.todos(|todo| dates.contains(&todo.assigned_date)).await
    }

    async fn todos_between(
        &mut self,
        start: NaiveDate,
        end: NaiveDate,
    ) -> Result<Vec<Todo>, Fault> {
        self.todos(|todo| (start..=end).contains(&todo.assigned_date))
            .await
    }

    async fn unfinished_dates_before(&mut self, date: NaiveDate) -> Result<Vec<NaiveDate>, Fault> {
        let todos = self
            .todos(|todo| todo.assigned_date < date && !todo.is_completed)
            .await?;
        let dates: BTreeSet<NaiveDate> = todos.iter().map(|todo| todo.assigned_date).collect();
        Ok(dates.into_iter().collect())
    }

    async fn todos_all(&mut self) -> Result<Vec<Todo>, Fault> {
        self.todos(|_| true).await
    }

    async fn todo_instance(&mut self, instance: Instance) -> Result<Option<Todo>, Fault> {
        let is_instance = |todo: &Todo| {
            todo.recurring_todo_id == Some(instance.recurring_todo_id)
                && todo.instance_date == instance.date
        };
        Ok(self.todos(is_instance).await?.pop())
    }

    async fn unfinished_instances_from(&mut self, instance: Instance) -> Result<Vec<Todo>, Fault> {
        let is_future = |todo: &Todo| {
            todo.recurring_todo_id == Some(instance.recurring_todo_id)
                && todo.instance_date >= instance.date
                && !todo.is_completed
        };
        self.todos(is_future).await
    }

    async fn instances_between(
        &mut self,
        start: NaiveDate,
        end: NaiveDate,
    ) -> Result<Vec<Instance>, Fault> {
        let todos = self
            .todos(|todo| (start..=end).contains(&todo.instance_date))
            .await?;
        let instance = |todo: &Todo| {
            Some(Instance {
                recurring_todo_id: todo.recurring_todo_id?,
                date: todo.instance_date,
            })
        };
        Ok(todos.iter().filter_map(instance).collect())
    }

    async fn recurring(&mut self, id: i32) -> Result<Option<Owned<Recurring>>, Fault> {
        let query = |tables: &TodosTables| tables.recurring.get(&id).cloned();
        let found = self.data.read(query).await?;
        Ok(found.map(|(user_id, record)| Owned { user_id, record }))
    }

    async fn recurring_active_from(&mut self, date: NaiveDate) -> Result<Vec<Recurring>, Fault> {
        let mut recurring = self.recurring_all().await?;
        recurring.retain(|item| item.end_date.is_none_or(|end_date| end_date >= date));
        Ok(recurring)
    }

    async fn recurring_all(&mut self) -> Result<Vec<Recurring>, Fault> {
        let user_id = self.user_id;
        let query = |tables: &TodosTables| {
            let owned = tables
                .recurring
                .values()
                .filter(|(owner, _)| *owner == user_id);
            owned.map(|(_, recurring)| recurring.clone()).collect()
        };
        self.data.read(query).await
    }

    async fn skips_between(
        &mut self,
        start: NaiveDate,
        end: NaiveDate,
    ) -> Result<Vec<Instance>, Fault> {
        let mut skips = self.skips_all().await?;
        skips.retain(|skip| (start..=end).contains(&skip.date));
        Ok(skips)
    }

    async fn skips_all(&mut self) -> Result<Vec<Instance>, Fault> {
        let user_id = self.user_id;
        let query = |tables: &TodosTables| {
            let skips = tables.skips.iter();
            skips
                .filter(|skip| tables.owns_pure(user_id, skip.recurring_todo_id))
                .copied()
                .collect()
        };
        self.data.read(query).await
    }

    async fn rollover(&mut self) -> Result<Option<Rollover>, Fault> {
        let user_id = self.user_id;
        self.data
            .read(|tables| tables.rollovers.get(&user_id).copied())
            .await
    }

    async fn insert_recurring(&mut self, items: Vec<NewRecurring>) -> Result<Vec<i32>, Fault> {
        let user_id = self.user_id;
        let ids = self.data.next_ids(items.len());
        let recurring = ids.iter().zip(items).map(|(id, item)| Recurring {
            id: *id,
            text: item.text,
            recurrence: item.recurrence,
            start_date: item.start_date,
            end_date: item.end_date,
        });
        let recurring: Vec<Recurring> = recurring.collect();
        let change = move |tables: &mut TodosTables| {
            let rows = recurring
                .iter()
                .map(|item| (item.id, (user_id, item.clone())));
            tables.recurring.extend(rows);
        };
        self.data.write(change).await?;
        Ok(ids)
    }

    async fn end_recurring(&mut self, id: i32, end_date: NaiveDate) -> Result<(), Fault> {
        let user_id = self.user_id;
        let change = move |tables: &mut TodosTables| {
            let (owner, recurring) = tables.recurring.get_mut(&id).expect("it exists");
            assert!(*owner == user_id);
            recurring.end_date = Some(end_date);
        };
        self.data.write(change).await
    }

    async fn insert_skips(&mut self, skips: Vec<Instance>) -> Result<(), Fault> {
        let user_id = self.user_id;
        let change = move |tables: &mut TodosTables| {
            assert!(
                skips
                    .iter()
                    .all(|skip| tables.owns_pure(user_id, skip.recurring_todo_id))
            );
            tables.skips.extend(skips.iter().copied());
        };
        self.data.write(change).await
    }

    async fn insert_todos(&mut self, todos: Vec<Todo>) -> Result<Vec<i32>, Fault> {
        let user_id = self.user_id;
        let ids = self.data.next_ids(todos.len());
        assert!(todos.iter().all(|todo| todo.id.is_none()));
        let rows = ids.iter().zip(todos).map(|(id, todo)| {
            (
                *id,
                Todo {
                    id: Some(*id),
                    ..todo
                },
            )
        });
        let rows: Vec<(i32, Todo)> = rows.collect();
        let change = move |tables: &mut TodosTables| {
            tables
                .todos
                .extend(rows.iter().map(|(id, todo)| (*id, (user_id, todo.clone()))));
        };
        self.data.write(change).await?;
        Ok(ids)
    }

    async fn update_todos(&mut self, todos: Vec<Todo>) -> Result<(), Fault> {
        let user_id = self.user_id;
        let change = move |tables: &mut TodosTables| {
            for todo in &todos {
                let id = todo.id.expect("updated todos have ids");
                let (owner, stored) = tables.todos.get_mut(&id).expect("it exists");
                assert!(*owner == user_id);
                *stored = todo.clone();
            }
        };
        self.data.write(change).await
    }

    async fn delete_todos(&mut self, ids: Vec<i32>) -> Result<(), Fault> {
        let user_id = self.user_id;
        let change = move |tables: &mut TodosTables| {
            for id in &ids {
                let (owner, _) = tables.todos.remove(id).expect("it exists");
                assert!(owner == user_id);
            }
        };
        self.data.write(change).await
    }

    async fn set_rollover(&mut self, rollover: Rollover) -> Result<(), Fault> {
        let user_id = self.user_id;
        let change = move |tables: &mut TodosTables| {
            tables.rollovers.insert(user_id, rollover);
        };
        self.data.write(change).await
    }

    async fn emit(&mut self, event: TodoEvent) -> Result<(), Fault> {
        let payload = serde_json::to_string(&event).expect("events serialize");
        self.data.append(event.user_id, payload).await
    }

    async fn commit(self: Box<Self>) -> Result<(), Fault> {
        self.data.commit().await
    }
}
