use foundation::fault::Fault;
use futures::channel::oneshot;
use std::future::Future;
use std::sync::{Arc, Mutex};

use crate::engine::world::{Group, Link, World, lost_pure};

type Slot<Instance> = Option<(Group, Arc<Instance>)>;

pub struct Slots<Instance> {
    link: Link,
    instances: Mutex<Vec<Slot<Instance>>>,
}

impl<Instance: Send + Sync + 'static> Slots<Instance> {
    pub fn new(count: u32, link: Link) -> Self {
        let count = usize::try_from(count).expect("instances are few");
        Self {
            link,
            instances: Mutex::new((0..count).map(|_| None).collect()),
        }
    }

    pub fn set(&self, index: usize, instance: Slot<Instance>) {
        let mut instances = self.instances.lock().expect("a panic ends the process");
        let previous = std::mem::replace(&mut instances[index], instance);
        drop(instances);
        drop(previous);
    }

    pub fn group(&self, index: usize) -> Option<Group> {
        let instances = self.instances.lock().expect("a panic ends the process");
        instances[index].as_ref().map(|(group, _)| *group)
    }

    pub fn get(&self, index: usize) -> Option<Arc<Instance>> {
        let instances = self.instances.lock().expect("a panic ends the process");
        instances[index]
            .as_ref()
            .map(|(_, instance)| Arc::clone(instance))
    }

    pub fn choose(&self, world: &World) -> Option<(Group, Arc<Instance>)> {
        let instances = self.instances.lock().expect("a panic ends the process");
        let live: Vec<_> = instances.iter().flatten().collect();
        if live.is_empty() {
            return None;
        }
        let (group, instance) = *world.state().random.pick(&live);
        Some((*group, Arc::clone(instance)))
    }

    pub async fn call<Reply, Work>(
        &self,
        world: &Arc<World>,
        work: impl FnOnce(Arc<Instance>) -> Work + Send,
    ) -> Result<Reply, Fault>
    where
        Reply: Send + 'static,
        Work: Future<Output = Result<Reply, Fault>> + Send + 'static,
    {
        world.pause().await;
        if world.is_cut(self.link) || world.fails("request lost", |rates| rates.request_lost) {
            return Err(lost_pure("the request was lost"));
        }
        let Some((group, instance)) = self.choose(world) else {
            return Err(lost_pure("no instance is running"));
        };
        let (sender, receiver) = oneshot::channel();
        let work = work(instance);
        world.spawn(group, async move {
            let _ = sender.send(work.await);
        });
        let Ok(reply) = receiver.await else {
            world.record(|| "a request died with its instance".to_owned());
            return Err(lost_pure("the instance crashed"));
        };
        world.pause().await;
        if world.fails("reply lost", |rates| rates.reply_lost) {
            return Err(lost_pure("the reply was lost"));
        }
        reply
    }
}
