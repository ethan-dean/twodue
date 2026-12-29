use futures::channel::mpsc;
use std::collections::BTreeMap;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll};

use crate::fault::Fault;

pub const SUBSCRIPTIONS_PER_USER_MAX: u32 = 32;
pub const SUBSCRIPTIONS_MAX: u32 = 10_000;
pub const SUBSCRIPTION_EVENTS_MAX: u32 = 64;
pub const TOO_MANY_SUBSCRIPTIONS: &str = "Too many open subscriptions";

type Senders<Event> = BTreeMap<u64, mpsc::Sender<Event>>;

struct Registry<Event> {
    users: BTreeMap<i32, Senders<Event>>,
    subscription_next: u64,
    subscription_count: u32,
    closed: bool,
}

pub struct Hub<Event> {
    registry: Arc<Mutex<Registry<Event>>>,
}

pub struct Subscription<Event> {
    receiver: mpsc::Receiver<Event>,
    registry: Arc<Mutex<Registry<Event>>>,
    user_id: i32,
    subscription_id: u64,
}

impl<Event: Clone> Default for Hub<Event> {
    fn default() -> Self {
        Self {
            registry: Arc::new(Mutex::new(Registry {
                users: BTreeMap::new(),
                subscription_next: 0,
                subscription_count: 0,
                closed: false,
            })),
        }
    }
}

impl<Event: Clone> Hub<Event> {
    pub fn subscribe(&self, user_id: i32) -> Result<Subscription<Event>, Fault> {
        assert!(user_id > 0);
        let mut registry = self.registry.lock().unwrap_or_else(PoisonError::into_inner);
        let count_user = registry.users.get(&user_id).map_or(0, BTreeMap::len);
        let count_user = u32::try_from(count_user).expect("subscriptions are bounded");
        if registry.closed
            || count_user >= SUBSCRIPTIONS_PER_USER_MAX
            || registry.subscription_count >= SUBSCRIPTIONS_MAX
        {
            return Err(Fault::rejected_pure(TOO_MANY_SUBSCRIPTIONS));
        }
        let capacity = usize::try_from(SUBSCRIPTION_EVENTS_MAX).expect("limit fits in usize");
        let (sender, receiver) = mpsc::channel(capacity);
        let subscription_id = registry.subscription_next;
        registry.subscription_next += 1;
        registry.subscription_count += 1;
        registry
            .users
            .entry(user_id)
            .or_default()
            .insert(subscription_id, sender);
        assert!(registry.subscription_count <= SUBSCRIPTIONS_MAX);
        Ok(Subscription {
            receiver,
            registry: Arc::clone(&self.registry),
            user_id,
            subscription_id,
        })
    }

    pub fn deliver(&self, user_id: i32, event: &Event) {
        assert!(user_id > 0);
        let mut registry = self.registry.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(senders) = registry.users.get_mut(&user_id) else {
            return;
        };
        let count_before = senders.len();
        senders.retain(|_, sender| sender.try_send(event.clone()).is_ok());
        let count_removed = count_before - senders.len();
        if senders.is_empty() {
            registry.users.remove(&user_id);
        }
        let count_removed = u32::try_from(count_removed).expect("subscriptions are bounded");
        assert!(count_removed <= registry.subscription_count);
        registry.subscription_count -= count_removed;
    }

    pub fn close(&self) {
        let mut registry = self.registry.lock().unwrap_or_else(PoisonError::into_inner);
        registry.closed = true;
        registry.users.clear();
        registry.subscription_count = 0;
    }

    pub fn subscription_count(&self) -> u32 {
        let registry = self.registry.lock().unwrap_or_else(PoisonError::into_inner);
        registry.subscription_count
    }
}

impl<Event> futures::Stream for Subscription<Event> {
    type Item = Event;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Event>> {
        Pin::new(&mut self.receiver).poll_next(context)
    }
}

impl<Event> Drop for Subscription<Event> {
    fn drop(&mut self) {
        let mut registry = self.registry.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(senders) = registry.users.get_mut(&self.user_id) else {
            return;
        };
        if senders.remove(&self.subscription_id).is_none() {
            return;
        }
        if senders.is_empty() {
            registry.users.remove(&self.user_id);
        }
        assert!(registry.subscription_count > 0);
        registry.subscription_count -= 1;
    }
}
