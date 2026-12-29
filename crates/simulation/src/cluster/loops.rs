use chrono::TimeDelta;
use foundation::delivery::deliver_timezones;
use foundation::outbox::relay_batch;
use foundation::timezones::TimezoneCache;
use futures::StreamExt;
use identity::service::IdentityService;
use serde::Serialize;
use std::sync::Arc;

use crate::cluster::{COPIES, Cluster, PLACES, Place, name_pure, number_pure};
use crate::engine::broker::{SNAPSHOTS, SimulatedConsumer, SimulatedPublisher};
use crate::engine::database::{SimulatedDatabase, SimulatedOutbox, Tables};
use crate::engine::world::Group;

const RETRY_DELAY: TimeDelta = TimeDelta::seconds(1);
const SNAPSHOT_INTERVAL: TimeDelta = TimeDelta::hours(3);

async fn reset_loop(cluster: Arc<Cluster>, service: Arc<IdentityService>) {
    let database = Arc::clone(&cluster.databases.identity);
    loop {
        let is_waiting = || !database.committed().requests.is_empty();
        database.changed.wait_until(is_waiting).await;
        let is_done = service.process_reset().await == Ok(true);
        if !is_done {
            cluster.world.sleep_for(RETRY_DELAY).await;
        }
    }
}

impl Cluster {
    fn publisher(&self, place: Place) -> SimulatedPublisher {
        SimulatedPublisher {
            broker: Arc::clone(&self.broker),
            service: name_pure(place),
            place: number_pure(place),
        }
    }

    pub(super) fn consumer(&self, source: Place, place: Place) -> SimulatedConsumer {
        SimulatedConsumer {
            broker: Arc::clone(&self.broker),
            service: name_pure(source),
            place: number_pure(place),
            is_lossy: false,
        }
    }

    pub(super) fn spawn_relay<Data: Tables>(
        &self,
        group: Group,
        place: Place,
        database: &Arc<SimulatedDatabase<Data>>,
    ) {
        let database = Arc::clone(database);
        let publisher = self.publisher(place);
        self.world.spawn(group, async move {
            let outbox = SimulatedOutbox(Arc::clone(&database));
            loop {
                database
                    .changed
                    .wait_until(|| database.outbox_count() > 0)
                    .await;
                let relayed = relay_batch(&outbox, &publisher).await;
                if !relayed.is_ok_and(|count| count > 0) {
                    database.world.sleep_for(RETRY_DELAY).await;
                }
            }
        });
    }

    pub(super) fn spawn_timezones(&self, group: Group, place: Place, cache: &Arc<TimezoneCache>) {
        let deltas = self.consumer(Place::Identity, place);
        let snapshots = SimulatedConsumer {
            service: SNAPSHOTS,
            is_lossy: true,
            ..self.consumer(Place::Identity, place)
        };
        for consumer in [deltas, snapshots] {
            let cache = Arc::clone(cache);
            self.world.spawn(
                group,
                async move { deliver_timezones(&consumer, &cache).await },
            );
        }
    }

    pub(super) fn spawn_identity_loops(
        self: &Arc<Self>,
        group: Group,
        service: Arc<IdentityService>,
    ) {
        self.world
            .spawn(group, reset_loop(Arc::clone(self), Arc::clone(&service)));
        let broadcast = self.publisher(Place::Identity);
        let world = Arc::clone(&self.world);
        self.world.spawn(group, async move {
            loop {
                let sent = service.broadcast_timezones(&broadcast).await;
                world.record(|| format!("snapshot sent: {}", sent.is_ok()));
                world.sleep_for(SNAPSHOT_INTERVAL).await;
            }
        });
    }

    pub fn watched_users(&self) -> Vec<i32> {
        self.watched
            .lock()
            .expect("a panic ends the process")
            .iter()
            .copied()
            .collect()
    }

    pub fn watch(self: &Arc<Self>, user_id: i32) {
        assert!(
            self.watched
                .lock()
                .expect("a panic ends the process")
                .insert(user_id)
        );
        for place in PLACES {
            for copy in 0..usize::try_from(COPIES).expect("copies are few") {
                if self.is_running(place, copy) {
                    self.watch_at(place, copy, user_id);
                }
            }
        }
    }

    pub(super) fn watch_at(self: &Arc<Self>, place: Place, copy: usize, user_id: i32) {
        let Some(group) = self.group(place, copy) else {
            return;
        };
        let full = "subscriptions are few";
        match place {
            Place::Identity => {}
            Place::Todos => {
                let running = self.instances.todos.get(copy).expect("it was started");
                let events = running.hub.subscribe(user_id).expect(full);
                self.collect(group, (place, copy, user_id), events, |event| event.user_id);
            }
            Place::Lists => {
                let running = self.instances.lists.get(copy).expect("it was started");
                let events = running.hub.subscribe(user_id).expect(full);
                self.collect(group, (place, copy, user_id), events, |event| event.user_id);
            }
            Place::Routines => {
                let running = self.instances.routines.get(copy).expect("it was started");
                let events = running.hub.subscribe(user_id).expect(full);
                self.collect(group, (place, copy, user_id), events, |event| event.user_id);
            }
        }
    }

    fn collect<Event: Serialize + Send + 'static>(
        self: &Arc<Self>,
        group: Group,
        (place, copy, user_id): (Place, usize, i32),
        events: foundation::hub::Subscription<Event>,
        owner: fn(&Event) -> i32,
    ) {
        let cluster = Arc::clone(self);
        self.world.spawn(group, async move {
            let mut events = events;
            while let Some(event) = events.next().await {
                assert!(owner(&event) == user_id, "an event reached the wrong user");
                cluster.world.count("event received");
                let payload = serde_json::to_string(&event).expect("events serialize");
                let mut received = cluster.received.lock().expect("a panic ends the process");
                received.insert((place, copy, user_id, payload));
            }
        });
    }
}
