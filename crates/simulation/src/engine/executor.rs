use futures::future::BoxFuture;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Wake, Waker};

use crate::engine::world::{Group, World};

const STEPS_MAX: u64 = 3_000_000;

type Ready = Arc<Mutex<BTreeSet<u64>>>;

struct TaskWaker {
    task: u64,
    ready: Ready,
}

impl Wake for TaskWaker {
    fn wake(self: Arc<Self>) {
        self.ready
            .lock()
            .expect("a panic ends the process")
            .insert(self.task);
    }
}

struct Task {
    group: Group,
    future: BoxFuture<'static, ()>,
    waker: Waker,
}

struct Executor {
    tasks: BTreeMap<u64, Task>,
    ready: Ready,
    task_next: u64,
}

impl Executor {
    fn adopt(&mut self, world: &World) {
        let spawned = std::mem::take(&mut world.state().spawned);
        for (group, future) in spawned {
            let task = self.task_next;
            self.task_next += 1;
            let waker = Waker::from(Arc::new(TaskWaker {
                task,
                ready: Arc::clone(&self.ready),
            }));
            self.tasks.insert(
                task,
                Task {
                    group,
                    future,
                    waker,
                },
            );
            self.ready
                .lock()
                .expect("a panic ends the process")
                .insert(task);
        }
    }

    fn bury(&mut self, world: &World) {
        let killed = std::mem::take(&mut world.state().killed);
        for group in killed {
            let dead: Vec<u64> = self
                .tasks
                .iter()
                .filter(|(_, task)| task.group == group)
                .map(|(id, _)| *id)
                .collect();
            for id in dead {
                drop(self.tasks.remove(&id));
            }
        }
    }

    fn choose(&self, world: &World) -> Option<u64> {
        let mut ready = self.ready.lock().expect("a panic ends the process");
        ready.retain(|task| self.tasks.contains_key(task));
        if ready.is_empty() {
            return None;
        }
        let index = world.state().random.index(ready.len());
        let chosen = ready
            .iter()
            .nth(index)
            .copied()
            .expect("the index is in range");
        ready.remove(&chosen);
        Some(chosen)
    }

    fn poll(&mut self, chosen: u64) {
        let task = self.tasks.get_mut(&chosen).expect("chosen tasks exist");
        let mut context = Context::from_waker(&task.waker);
        if task.future.as_mut().poll(&mut context) == Poll::Ready(()) {
            drop(self.tasks.remove(&chosen));
        }
    }
}

fn advance(world: &World) {
    let mut state = world.state();
    let ((deadline, _), waker) = state.timers.pop_first().expect("every task waits forever");
    assert!(deadline >= state.now || state.now - deadline < chrono::TimeDelta::days(1));
    state.now = state.now.max(deadline);
    drop(state);
    waker.wake();
}

pub fn run(world: &Arc<World>) -> u64 {
    let mut executor = Executor {
        tasks: BTreeMap::new(),
        ready: Ready::default(),
        task_next: 0,
    };
    for step in 0..STEPS_MAX {
        executor.adopt(world);
        executor.bury(world);
        if world.state().finished {
            return step;
        }
        match executor.choose(world) {
            Some(chosen) => executor.poll(chosen),
            None => advance(world),
        }
    }
    let now = world.state().now;
    let groups: BTreeSet<Group> = executor.tasks.values().map(|task| task.group).collect();
    let (tasks, timers) = (executor.tasks.len(), world.state().timers.len());
    panic!("no end after {STEPS_MAX} steps: {now}, {tasks} tasks of {groups:?}, {timers} timers");
}
