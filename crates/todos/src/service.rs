use chrono::{DateTime, Days, NaiveDate, Utc};
use foundation::fault::Fault;
use foundation::ports::Clock;
use foundation::text::{ITEM_TEXT, check_text_pure};
use foundation::timezones::Timezones;
use foundation::version::{Edit, Versioned, accept_edit, raise_version};
use std::collections::BTreeSet;
use std::sync::Arc;

use crate::day::{
    Arrangement, Day, Reorder, arrange_pure, changed_pure, complete_pure, create_pure,
    displayed_pure, everything_pure, numbered_pure, receive_pure, reorder_pure, sorted_pure,
    uncomplete_pure, virtuals_pure,
};
use crate::messages;
use crate::model::{
    Instance, RecurrenceType, Recurring, Rollover, Todo, TodoChange, TodoEvent, new_todo_pure,
};
use crate::recurrence::{is_due_pure, parse_phrase_pure};
use crate::rollover::{RolloverInput, rollover_pure};
use crate::store::{NewRecurring, TodosStore, TodosTransaction};

pub const RANGE_DAYS_MAX: i64 = 62;

type Transaction<'a> = &'a mut dyn TodosTransaction;

pub struct TodosService {
    pub store: Arc<dyn TodosStore>,
    pub clock: Arc<dyn Clock>,
    pub timezones: Arc<Timezones>,
}

#[derive(Clone, Copy, Debug)]
pub enum Dates {
    One(NaiveDate),
    Range(NaiveDate, NaiveDate),
}

pub fn dates_pure(
    date: Option<NaiveDate>,
    start: Option<NaiveDate>,
    end: Option<NaiveDate>,
) -> Result<Dates, Fault> {
    if let Some(date) = date {
        return Ok(Dates::One(date));
    }
    let (Some(start), Some(end)) = (start, end) else {
        return Err(Fault::rejected_pure(messages::DATES_REQUIRED));
    };
    if end < start {
        return Err(Fault::rejected_pure(messages::DATES_REVERSED));
    }
    if end.signed_duration_since(start).num_days() + 1 > RANGE_DAYS_MAX {
        return Err(Fault::rejected_pure(messages::DATES_TOO_FAR_APART));
    }
    Ok(Dates::Range(start, end))
}

fn end_before_pure(recurring: &Recurring, instance_date: NaiveDate) -> NaiveDate {
    let end = instance_date
        .checked_sub_days(Days::new(1))
        .expect("dates are bounded");
    recurring.end_date.map_or(end, |existing| existing.min(end))
}

fn unlinked_pure(mut todo: Todo, text: Option<String>) -> Todo {
    todo.recurring_todo_id = None;
    if let Some(text) = text {
        todo.text = text;
    }
    todo
}

async fn load_day(
    transaction: Transaction<'_>,
    date: NaiveDate,
    today: NaiveDate,
) -> Result<Day, Fault> {
    let stored = sorted_pure(transaction.todos_on(&[date]).await?);
    if date < today {
        return Ok(Day {
            virtuals: Vec::new(),
            stored,
        });
    }
    let recurring = transaction.recurring_active_from(date).await?;
    let hidden = hidden_between(transaction, date, date).await?;
    Ok(Day {
        virtuals: virtuals_pure(date, &recurring, &hidden),
        stored,
    })
}

async fn hidden_between(
    transaction: Transaction<'_>,
    start: NaiveDate,
    end: NaiveDate,
) -> Result<BTreeSet<Instance>, Fault> {
    assert!(start <= end);
    let mut hidden: BTreeSet<Instance> = transaction
        .instances_between(start, end)
        .await?
        .into_iter()
        .collect();
    hidden.extend(transaction.skips_between(start, end).await?);
    Ok(hidden)
}

async fn save(
    transaction: Transaction<'_>,
    before: &[Todo],
    arrangement: Arrangement,
) -> Result<Todo, Fault> {
    let Arrangement { mut todos, target } = arrangement;
    let created: Vec<Todo> = todos
        .iter()
        .filter(|todo| todo.id.is_none())
        .cloned()
        .collect();
    save_all(transaction, changed_pure(before, &todos))
        .await
        .map(|ids| {
            assert!(ids.len() == created.len());
            let unsaved = todos.iter_mut().filter(|todo| todo.id.is_none());
            for (todo, id) in unsaved.zip(ids) {
                todo.id = Some(id);
            }
            todos.swap_remove(target)
        })
}

async fn save_all(transaction: Transaction<'_>, todos: Vec<Todo>) -> Result<Vec<i32>, Fault> {
    let (created, updated): (Vec<Todo>, Vec<Todo>) =
        todos.into_iter().partition(|todo| todo.id.is_none());
    if !updated.is_empty() {
        transaction.update_todos(updated).await?;
    }
    if created.is_empty() {
        return Ok(Vec::new());
    }
    transaction.insert_todos(created).await
}

async fn renumber(transaction: Transaction<'_>, dates: BTreeSet<NaiveDate>) -> Result<(), Fault> {
    let dates: Vec<NaiveDate> = dates.into_iter().collect();
    let todos = transaction.todos_on(&dates).await?;
    for date in dates {
        let before: Vec<Todo> = todos
            .iter()
            .filter(|todo| todo.assigned_date == date)
            .cloned()
            .collect();
        let after = numbered_pure(sorted_pure(before.clone()));
        save_all(transaction, changed_pure(&before, &after)).await?;
    }
    Ok(())
}

async fn owned_todo(transaction: Transaction<'_>, user_id: i32, id: i32) -> Result<Todo, Fault> {
    match transaction.todo(id).await? {
        None => Err(Fault::rejected_pure(messages::TODO_NOT_FOUND)),
        Some(owned) if owned.user_id != user_id => {
            Err(Fault::rejected_pure(messages::TODO_NOT_OWNED))
        }
        Some(owned) => Ok(owned.record),
    }
}

async fn owned_recurring(
    transaction: Transaction<'_>,
    user_id: i32,
    id: i32,
) -> Result<Recurring, Fault> {
    match transaction.recurring(id).await? {
        None => Err(Fault::rejected_pure(messages::RECURRING_NOT_FOUND)),
        Some(owned) if owned.user_id != user_id => {
            Err(Fault::rejected_pure(messages::RECURRING_NOT_OWNED))
        }
        Some(owned) => Ok(owned.record),
    }
}

struct Located {
    date: NaiveDate,
    before: Vec<Todo>,
    arrangement: Arrangement,
}

async fn locate(transaction: Transaction<'_>, todo: &Todo) -> Result<Located, Fault> {
    let date = todo.assigned_date;
    let before = sorted_pure(transaction.todos_on(&[date]).await?);
    let target = before.iter().position(|item| item.id == todo.id);
    let target = target.expect("a stored todo is on its assigned date");
    Ok(Located {
        date,
        arrangement: Arrangement {
            todos: before.clone(),
            target,
        },
        before,
    })
}

async fn locate_instance(
    transaction: Transaction<'_>,
    user_id: i32,
    instance: Instance,
) -> Result<Located, Fault> {
    let recurring = owned_recurring(transaction, user_id, instance.recurring_todo_id).await?;
    if let Some(todo) = transaction.todo_instance(instance).await? {
        return locate(transaction, &todo).await;
    }
    let skips = transaction
        .skips_between(instance.date, instance.date)
        .await?;
    if skips.contains(&instance) || !is_due_pure(&recurring, instance.date) {
        return Err(Fault::rejected_pure(messages::RECURRING_NOT_FOUND));
    }
    let before = sorted_pure(transaction.todos_on(&[instance.date]).await?);
    let mut todos = vec![new_todo_pure(
        recurring.text,
        instance.date,
        Some(recurring.id),
    )];
    todos.extend(before.clone());
    Ok(Located {
        date: instance.date,
        before,
        arrangement: Arrangement { todos, target: 0 },
    })
}

impl TodosService {
    async fn today(&self, user_id: i32) -> Result<NaiveDate, Fault> {
        self.timezones.today(user_id, self.clock.now()).await
    }

    async fn begin(&self, edit: Edit) -> Result<Box<dyn TodosTransaction>, Fault> {
        let mut transaction = self.store.write(edit.user_id).await?;
        accept_edit(transaction.as_mut(), edit).await?;
        Ok(transaction)
    }

    pub(crate) async fn finish(
        &self,
        mut transaction: Box<dyn TodosTransaction>,
        edit: Edit,
        change: TodoChange,
    ) -> Result<(), Fault> {
        assert!(edit.version > 0);
        let event = TodoEvent {
            user_id: edit.user_id,
            version: edit.version,
            change,
            at: self.clock.now(),
        };
        transaction.emit(event).await?;
        transaction.commit().await
    }

    pub async fn last_rollover(&self, user_id: i32) -> Result<Option<DateTime<Utc>>, Fault> {
        let mut transaction = self.store.read(user_id).await?;
        Ok(transaction.rollover().await?.map(|rollover| rollover.at))
    }

    pub async fn todos(&self, user_id: i32, dates: Dates) -> Result<Versioned<Vec<Todo>>, Fault> {
        let today = self.today(user_id).await?;
        let (start, end) = match dates {
            Dates::One(date) => (date, date),
            Dates::Range(start, end) => (start, end),
        };
        assert!(start <= end);
        if (start..=end).contains(&today) {
            self.roll_over(user_id, today).await?;
        }
        let mut transaction = self.store.read(user_id).await?;
        let mut todos = transaction.todos_between(start, end).await?;
        let first_virtual = start.max(today);
        if first_virtual <= end {
            let recurring = transaction.recurring_active_from(first_virtual).await?;
            let hidden = hidden_between(transaction.as_mut(), first_virtual, end).await?;
            for date in first_virtual.iter_days().take_while(|date| *date <= end) {
                todos.extend(virtuals_pure(date, &recurring, &hidden));
            }
        }
        Ok(Versioned {
            version: transaction.version().await?,
            data: displayed_pure(todos),
        })
    }

    async fn roll_over(&self, user_id: i32, today: NaiveDate) -> Result<(), Fault> {
        let mut transaction = self.store.read(user_id).await?;
        if transaction
            .rollover()
            .await?
            .is_some_and(|last| last.date == today)
        {
            return Ok(());
        }
        drop(transaction);
        let mut transaction = self.store.write(user_id).await?;
        if transaction
            .rollover()
            .await?
            .is_some_and(|last| last.date == today)
        {
            return Ok(());
        }
        let past_dates = transaction.unfinished_dates_before(today).await?;
        let stored = transaction.instances_between(today, today).await?;
        let skipped = transaction.skips_between(today, today).await?;
        let input = RolloverInput {
            today,
            past: transaction.todos_on(&past_dates).await?,
            current: transaction.todos_on(&[today]).await?,
            recurring: transaction.recurring_active_from(today).await?,
            skipped: skipped.iter().map(|skip| skip.recurring_todo_id).collect(),
            stored_today: stored
                .iter()
                .map(|instance| instance.recurring_todo_id)
                .collect(),
        };
        let result = rollover_pure(input);
        if !result.deleted.is_empty() {
            transaction.delete_todos(result.deleted).await?;
        }
        save_all(transaction.as_mut(), result.saved).await?;
        transaction
            .set_rollover(Rollover {
                date: today,
                at: self.clock.now(),
            })
            .await?;
        let version = raise_version(transaction.as_mut()).await?;
        let edit = Edit { user_id, version };
        self.finish(transaction, edit, TodoChange::Recurring).await
    }

    pub async fn create(
        &self,
        edit: Edit,
        text: String,
        date: NaiveDate,
        position: Option<i32>,
    ) -> Result<Todo, Fault> {
        check_text_pure(&text, ITEM_TEXT)?;
        let phrase = parse_phrase_pure(&text);
        if let Some((_, stripped)) = &phrase {
            check_text_pure(stripped, ITEM_TEXT)?;
        }
        let today = self.today(edit.user_id).await?;
        let mut transaction = self.begin(edit).await?;
        let day = load_day(transaction.as_mut(), date, today).await?;
        let before = day.stored.clone();
        let todo = match &phrase {
            None => new_todo_pure(text, date, None),
            Some((recurrence, stripped)) => {
                let id = start_recurring(transaction.as_mut(), stripped, *recurrence, date).await?;
                new_todo_pure(stripped.clone(), date, Some(id))
            }
        };
        let arrangement = create_pure(day, todo.clone(), position)?;
        if phrase.is_some() && date > today {
            self.finish(transaction, edit, TodoChange::Recurring)
                .await?;
            return Ok(todo);
        }
        let saved = save(transaction.as_mut(), &before, arrangement).await?;
        let change = if phrase.is_some() {
            TodoChange::Recurring
        } else {
            TodoChange::Todos(vec![date])
        };
        self.finish(transaction, edit, change).await?;
        Ok(saved)
    }

    pub async fn update_text(&self, edit: Edit, id: i32, text: String) -> Result<Todo, Fault> {
        check_text_pure(&text, ITEM_TEXT)?;
        let phrase = parse_phrase_pure(&text);
        if let Some((_, stripped)) = &phrase {
            check_text_pure(stripped, ITEM_TEXT)?;
        }
        let mut transaction = self.begin(edit).await?;
        let mut todo = owned_todo(transaction.as_mut(), edit.user_id, id).await?;
        let date = todo.assigned_date;
        skip_linked(transaction.as_mut(), &todo).await?;
        todo.recurring_todo_id = None;
        todo.text = text;
        let mut change = TodoChange::Todos(vec![date]);
        if let Some((recurrence, stripped)) = phrase {
            let recurring_id =
                start_recurring(transaction.as_mut(), &stripped, recurrence, date).await?;
            todo.recurring_todo_id = Some(recurring_id);
            todo.text = stripped;
            change = TodoChange::Recurring;
        }
        transaction.update_todos(vec![todo.clone()]).await?;
        self.finish(transaction, edit, change).await?;
        Ok(todo)
    }

    pub async fn update_instance_text(
        &self,
        edit: Edit,
        instance: Instance,
        text: String,
    ) -> Result<Todo, Fault> {
        check_text_pure(&text, ITEM_TEXT)?;
        let today = self.today(edit.user_id).await?;
        let mut transaction = self.begin(edit).await?;
        let located = locate_instance(transaction.as_mut(), edit.user_id, instance).await?;
        let day = load_day(transaction.as_mut(), instance.date, today).await?;
        transaction.insert_skips(vec![instance]).await?;
        let virtual_index = day
            .virtuals
            .iter()
            .position(|todo| todo.recurring_todo_id == Some(instance.recurring_todo_id));
        let (mut todos, target) = match virtual_index {
            Some(index) => (everything_pure(day), index),
            None => (located.arrangement.todos, located.arrangement.target),
        };
        let edited = unlinked_pure(todos.swap_remove(target), Some(text));
        todos.push(edited);
        let last = todos.len() - 1;
        todos.swap(target, last);
        let arrangement = arrange_pure(todos, target);
        let saved = save(transaction.as_mut(), &located.before, arrangement).await?;
        self.finish(transaction, edit, TodoChange::Todos(vec![located.date]))
            .await?;
        Ok(saved)
    }

    pub async fn set_completed(
        &self,
        edit: Edit,
        id: i32,
        is_completed: bool,
    ) -> Result<Todo, Fault> {
        let mut transaction = self.begin(edit).await?;
        let todo = owned_todo(transaction.as_mut(), edit.user_id, id).await?;
        let located = locate(transaction.as_mut(), &todo).await?;
        let arrangement = if is_completed {
            complete_pure(located.arrangement, self.clock.now())
        } else {
            uncomplete_pure(located.arrangement)
        };
        let saved = save(transaction.as_mut(), &located.before, arrangement).await?;
        self.finish(transaction, edit, TodoChange::Todos(vec![located.date]))
            .await?;
        Ok(saved)
    }

    pub async fn complete_instance(&self, edit: Edit, instance: Instance) -> Result<Todo, Fault> {
        let mut transaction = self.begin(edit).await?;
        let located = locate_instance(transaction.as_mut(), edit.user_id, instance).await?;
        let arrangement = complete_pure(located.arrangement, self.clock.now());
        let saved = save(transaction.as_mut(), &located.before, arrangement).await?;
        self.finish(transaction, edit, TodoChange::Todos(vec![located.date]))
            .await?;
        Ok(saved)
    }

    pub async fn update_position(&self, edit: Edit, id: i32, position: i32) -> Result<Todo, Fault> {
        let today = self.today(edit.user_id).await?;
        let mut transaction = self.begin(edit).await?;
        let todo = owned_todo(transaction.as_mut(), edit.user_id, id).await?;
        let located = locate(transaction.as_mut(), &todo).await?;
        let day = load_day(transaction.as_mut(), located.date, today).await?;
        self.reorder(transaction, edit, located, day.virtuals, false, position)
            .await
    }

    pub async fn update_instance_position(
        &self,
        edit: Edit,
        instance: Instance,
        position: i32,
    ) -> Result<Todo, Fault> {
        let today = self.today(edit.user_id).await?;
        let mut transaction = self.begin(edit).await?;
        let located = locate_instance(transaction.as_mut(), edit.user_id, instance).await?;
        let mut virtuals = load_day(transaction.as_mut(), located.date, today)
            .await?
            .virtuals;
        virtuals.retain(|todo| {
            todo.recurring_todo_id != Some(instance.recurring_todo_id)
                || todo.instance_date != instance.date
        });
        let plain = located
            .before
            .iter()
            .filter(|todo| todo.recurring_todo_id.is_none())
            .count();
        let plain = i32::try_from(plain).expect("a day fits in i32");
        let materialize_all = located.date > today && position <= plain;
        self.reorder(
            transaction,
            edit,
            located,
            virtuals,
            materialize_all,
            position,
        )
        .await
    }

    async fn reorder(
        &self,
        mut transaction: Box<dyn TodosTransaction>,
        edit: Edit,
        located: Located,
        virtuals: Vec<Todo>,
        materialize_all: bool,
        position: i32,
    ) -> Result<Todo, Fault> {
        let unchanged = located.arrangement.todos[located.arrangement.target].clone();
        match reorder_pure(virtuals, located.arrangement, materialize_all, position)? {
            Reorder::Ignored => {
                let change = TodoChange::Todos(vec![located.date]);
                self.finish(transaction, edit, change).await?;
                Ok(unchanged)
            }
            Reorder::Moved(arrangement) => {
                let saved = save(transaction.as_mut(), &located.before, arrangement).await?;
                self.finish(transaction, edit, TodoChange::Todos(vec![located.date]))
                    .await?;
                Ok(saved)
            }
        }
    }

    pub async fn update_date(&self, edit: Edit, id: i32, date: NaiveDate) -> Result<Todo, Fault> {
        let mut transaction = self.begin(edit).await?;
        let todo = owned_todo(transaction.as_mut(), edit.user_id, id).await?;
        if todo.assigned_date == date {
            self.finish(transaction, edit, TodoChange::Todos(vec![date]))
                .await?;
            return Ok(todo);
        }
        let located = locate(transaction.as_mut(), &todo).await?;
        self.move_to_date(transaction, edit, located, date).await
    }

    pub async fn update_instance_date(
        &self,
        edit: Edit,
        instance: Instance,
        date: NaiveDate,
    ) -> Result<Todo, Fault> {
        let mut transaction = self.begin(edit).await?;
        let located = locate_instance(transaction.as_mut(), edit.user_id, instance).await?;
        if located.date != date {
            return self.move_to_date(transaction, edit, located, date).await;
        }
        let Arrangement { todos, target } = located.arrangement;
        let arrangement = arrange_pure(todos, target);
        let saved = save(transaction.as_mut(), &located.before, arrangement).await?;
        self.finish(transaction, edit, TodoChange::Todos(vec![date]))
            .await?;
        Ok(saved)
    }

    async fn move_to_date(
        &self,
        mut transaction: Box<dyn TodosTransaction>,
        edit: Edit,
        located: Located,
        date: NaiveDate,
    ) -> Result<Todo, Fault> {
        assert!(located.date != date);
        let Arrangement { mut todos, target } = located.arrangement;
        let todo = todos.remove(target);
        skip_linked(transaction.as_mut(), &todo).await?;
        let remaining = numbered_pure(todos);
        save_all(
            transaction.as_mut(),
            changed_pure(&located.before, &remaining),
        )
        .await?;
        let before = sorted_pure(transaction.todos_on(&[date]).await?);
        let arrangement = receive_pure(before.clone(), unlinked_pure(todo, None), date);
        let saved = save(transaction.as_mut(), &before, arrangement).await?;
        let change = TodoChange::Todos(vec![located.date, date]);
        self.finish(transaction, edit, change).await?;
        Ok(saved)
    }

    pub async fn delete(&self, edit: Edit, id: i32, all_future: bool) -> Result<(), Fault> {
        let mut transaction = self.begin(edit).await?;
        let todo = owned_todo(transaction.as_mut(), edit.user_id, id).await?;
        transaction.delete_todos(vec![id]).await?;
        renumber(transaction.as_mut(), BTreeSet::from([todo.assigned_date])).await?;
        if let (true, Some(recurring_todo_id)) = (all_future, todo.recurring_todo_id) {
            let instance = Instance {
                recurring_todo_id,
                date: todo.instance_date,
            };
            return self.delete_future(transaction, edit, instance).await;
        }
        skip_linked(transaction.as_mut(), &todo).await?;
        let change = TodoChange::Todos(vec![todo.assigned_date]);
        self.finish(transaction, edit, change).await
    }

    pub async fn delete_instance(
        &self,
        edit: Edit,
        instance: Instance,
        all_future: bool,
    ) -> Result<(), Fault> {
        let mut transaction = self.begin(edit).await?;
        owned_recurring(
            transaction.as_mut(),
            edit.user_id,
            instance.recurring_todo_id,
        )
        .await?;
        if all_future {
            return self.delete_future(transaction, edit, instance).await;
        }
        transaction.insert_skips(vec![instance]).await?;
        let mut date = instance.date;
        if let Some(todo) = transaction.todo_instance(instance).await? {
            date = todo.assigned_date;
            let id = todo.id.expect("stored todos have ids");
            transaction.delete_todos(vec![id]).await?;
            renumber(transaction.as_mut(), BTreeSet::from([date])).await?;
        }
        self.finish(transaction, edit, TodoChange::Todos(vec![date]))
            .await
    }

    async fn delete_future(
        &self,
        mut transaction: Box<dyn TodosTransaction>,
        edit: Edit,
        instance: Instance,
    ) -> Result<(), Fault> {
        let recurring = owned_recurring(
            transaction.as_mut(),
            edit.user_id,
            instance.recurring_todo_id,
        )
        .await?;
        let end_date = end_before_pure(&recurring, instance.date);
        transaction.end_recurring(recurring.id, end_date).await?;
        let future = transaction.unfinished_instances_from(instance).await?;
        if !future.is_empty() {
            let dates = future.iter().map(|todo| todo.assigned_date).collect();
            let ids = future.iter().filter_map(|todo| todo.id).collect();
            transaction.delete_todos(ids).await?;
            renumber(transaction.as_mut(), dates).await?;
        }
        self.finish(transaction, edit, TodoChange::Recurring).await
    }
}

async fn start_recurring(
    transaction: Transaction<'_>,
    text: &str,
    recurrence: RecurrenceType,
    start_date: NaiveDate,
) -> Result<i32, Fault> {
    let item = NewRecurring {
        text: text.to_owned(),
        recurrence,
        start_date,
        end_date: None,
    };
    let ids = transaction.insert_recurring(vec![item]).await?;
    assert!(ids.len() == 1);
    Ok(ids[0])
}

async fn skip_linked(transaction: Transaction<'_>, todo: &Todo) -> Result<(), Fault> {
    let Some(recurring_todo_id) = todo.recurring_todo_id else {
        return Ok(());
    };
    let instance = Instance {
        recurring_todo_id,
        date: todo.instance_date,
    };
    transaction.insert_skips(vec![instance]).await
}
