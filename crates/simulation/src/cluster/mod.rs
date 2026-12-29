pub mod lists {
    pub struct Running {
        pub service: ::lists::service::ListsService,
        pub hub: foundation::hub::Hub<::lists::model::ListEvent>,
    }
}

pub mod adapters;
pub mod chaos;
pub mod loops;

use foundation::hub::Hub;
use foundation::ports::{Clock, Entropy};
use foundation::timezones::{TimezoneCache, Timezones};
use identity::service::{IdentityService, REGISTRATIONS_MAX};
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};
use tokio::sync::Semaphore;

use crate::cluster::adapters::{
    RemoteService, SimulatedMailer, SimulatedPasswords, SimulatedSigner,
};
use crate::engine::broker::Broker;
use crate::engine::database::SimulatedDatabase;
use crate::engine::network::Slots;
use crate::engine::world::{Link, World};
use crate::stores::identity::{IdentityTables, SimulatedIdentity};
use crate::stores::lists::{ListsTables, SimulatedLists};
use crate::stores::routines::{RoutinesTables, SimulatedRoutines};
use crate::stores::todos::{SimulatedTodos, TodosTables};

pub const COPIES: u32 = 2;

macro_rules! running {
    ($module:ident, $service:ty, $event:ty) => {
        pub mod $module {
            pub struct Running {
                pub service: $service,
                pub hub: foundation::hub::Hub<$event>,
                pub cache: std::sync::Arc<foundation::timezones::TimezoneCache>,
            }
        }
    };
}

running!(
    todos,
    ::todos::service::TodosService,
    ::todos::model::TodoEvent
);
running!(
    routines,
    ::routines::service::RoutinesService,
    ::routines::model::RoutineEvent
);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Place {
    Identity,
    Todos,
    Lists,
    Routines,
}

pub const PLACES: [Place; 4] = [Place::Identity, Place::Todos, Place::Lists, Place::Routines];

pub const fn number_pure(place: Place) -> u32 {
    match place {
        Place::Identity => 0,
        Place::Todos => 1,
        Place::Lists => 2,
        Place::Routines => 3,
    }
}

pub const fn name_pure(place: Place) -> &'static str {
    match place {
        Place::Identity => "identity",
        Place::Todos => "todos",
        Place::Lists => "lists",
        Place::Routines => "routines",
    }
}

pub struct Instances {
    pub identity: Slots<IdentityService>,
    pub todos: Slots<todos::Running>,
    pub lists: Slots<lists::Running>,
    pub routines: Slots<routines::Running>,
}

pub struct Databases {
    pub identity: Arc<SimulatedDatabase<IdentityTables>>,
    pub todos: Arc<SimulatedDatabase<TodosTables>>,
    pub lists: Arc<SimulatedDatabase<ListsTables>>,
    pub routines: Arc<SimulatedDatabase<RoutinesTables>>,
}

pub struct Cluster {
    pub world: Arc<World>,
    pub broker: Arc<Broker>,
    pub mailer: Arc<SimulatedMailer>,
    pub databases: Databases,
    pub instances: Arc<Instances>,
    pub watched: Mutex<BTreeSet<i32>>,
    pub received: Mutex<BTreeSet<(Place, usize, i32, String)>>,
}

impl Cluster {
    pub fn new(world: &Arc<World>) -> Arc<Self> {
        Arc::new(Self {
            world: Arc::clone(world),
            broker: Broker::new(world),
            mailer: Arc::new(SimulatedMailer {
                world: Arc::clone(world),
                mails: Mutex::new(Vec::new()),
            }),
            databases: Databases {
                identity: SimulatedDatabase::new(world),
                todos: SimulatedDatabase::new(world),
                lists: SimulatedDatabase::new(world),
                routines: SimulatedDatabase::new(world),
            },
            instances: Arc::new(Instances {
                identity: Slots::new(COPIES, Link::Services(number_pure(Place::Identity))),
                todos: Slots::new(COPIES, Link::Services(number_pure(Place::Todos))),
                lists: Slots::new(COPIES, Link::Services(number_pure(Place::Lists))),
                routines: Slots::new(COPIES, Link::Services(number_pure(Place::Routines))),
            }),
            watched: Mutex::new(BTreeSet::new()),
            received: Mutex::new(BTreeSet::new()),
        })
    }

    pub fn start_all(self: &Arc<Self>) {
        for place in PLACES {
            for copy in 0..usize::try_from(COPIES).expect("copies are few") {
                self.start(place, copy);
            }
        }
    }

    pub fn start(self: &Arc<Self>, place: Place, copy: usize) {
        if self.is_running(place, copy) {
            return;
        }
        self.world.record(|| format!("start {place:?} {copy}"));
        match place {
            Place::Identity => self.start_identity(copy),
            Place::Todos => self.start_todos(copy),
            Place::Lists => self.start_lists(copy),
            Place::Routines => self.start_routines(copy),
        }
        for user_id in self.watched_users() {
            self.watch_at(place, copy, user_id);
        }
    }

    pub fn is_running(&self, place: Place, copy: usize) -> bool {
        self.group(place, copy).is_some()
    }

    fn group(&self, place: Place, copy: usize) -> Option<u32> {
        match place {
            Place::Identity => self.instances.identity.group(copy),
            Place::Todos => self.instances.todos.group(copy),
            Place::Lists => self.instances.lists.group(copy),
            Place::Routines => self.instances.routines.group(copy),
        }
    }

    pub fn crash(&self, place: Place, copy: usize) {
        let Some(group) = self.group(place, copy) else {
            return;
        };
        self.world.count("instance crashed");
        self.world.record(|| format!("crash {place:?} {copy}"));
        self.world.kill(group);
        match place {
            Place::Identity => self.instances.identity.set(copy, None),
            Place::Todos => self.instances.todos.set(copy, None),
            Place::Lists => self.instances.lists.set(copy, None),
            Place::Routines => self.instances.routines.set(copy, None),
        }
    }

    pub fn crash_all(&self) {
        for place in PLACES {
            for copy in 0..usize::try_from(COPIES).expect("copies are few") {
                self.crash(place, copy);
            }
        }
    }

    fn clock(&self) -> Arc<dyn Clock> {
        Arc::clone(&self.world) as Arc<dyn Clock>
    }

    fn remote(&self) -> Arc<RemoteService> {
        let instances = Arc::clone(&self.instances);
        Arc::new(RemoteService {
            world: Arc::clone(&self.world),
            instances,
        })
    }

    fn start_identity(self: &Arc<Self>, copy: usize) {
        let service = Arc::new(IdentityService {
            store: Arc::new(SimulatedIdentity(Arc::clone(&self.databases.identity))),
            clock: self.clock(),
            entropy: Arc::clone(&self.world) as Arc<dyn Entropy>,
            mailer: Arc::clone(&self.mailer) as _,
            passwords: Arc::new(SimulatedPasswords {
                world: Arc::clone(&self.world),
            }),
            signer: Arc::new(SimulatedSigner),
            todos: self.remote(),
            lists: self.remote(),
            routines: self.remote(),
            application_url: "https://todue.example".to_owned(),
            registrations: Semaphore::new(REGISTRATIONS_MAX),
        });
        let group = self.world.new_group();
        self.instances
            .identity
            .set(copy, Some((group, Arc::clone(&service))));
        self.spawn_relay(group, Place::Identity, &self.databases.identity);
        self.spawn_identity_loops(group, service);
    }

    fn timezones(&self, cache: &Arc<TimezoneCache>) -> Arc<Timezones> {
        Arc::new(Timezones {
            cache: Arc::clone(cache),
            source: self.remote(),
        })
    }

    fn start_todos(self: &Arc<Self>, copy: usize) {
        let cache = Arc::new(TimezoneCache::default());
        let service = ::todos::service::TodosService {
            store: Arc::new(SimulatedTodos(Arc::clone(&self.databases.todos))),
            clock: self.clock(),
            timezones: self.timezones(&cache),
        };
        let running = todos::Running {
            service,
            hub: Hub::default(),
            cache: Arc::clone(&cache),
        };
        let running = Arc::new(running);
        let group = self.world.new_group();
        self.instances
            .todos
            .set(copy, Some((group, Arc::clone(&running))));
        self.spawn_relay(group, Place::Todos, &self.databases.todos);
        self.spawn_timezones(group, Place::Todos, &cache);
        let consumer = self.consumer(Place::Todos, Place::Todos);
        self.world.spawn(group, async move {
            let user_id = |event: &::todos::model::TodoEvent| event.user_id;
            foundation::delivery::deliver_events(&consumer, &running.hub, user_id).await;
        });
    }

    fn start_lists(self: &Arc<Self>, copy: usize) {
        let service = ::lists::service::ListsService {
            store: Arc::new(SimulatedLists(Arc::clone(&self.databases.lists))),
            clock: self.clock(),
        };
        let running = Arc::new(lists::Running {
            service,
            hub: Hub::default(),
        });
        let group = self.world.new_group();
        self.instances
            .lists
            .set(copy, Some((group, Arc::clone(&running))));
        self.spawn_relay(group, Place::Lists, &self.databases.lists);
        let consumer = self.consumer(Place::Lists, Place::Lists);
        self.world.spawn(group, async move {
            let user_id = |event: &::lists::model::ListEvent| event.user_id;
            foundation::delivery::deliver_events(&consumer, &running.hub, user_id).await;
        });
    }

    fn start_routines(self: &Arc<Self>, copy: usize) {
        let cache = Arc::new(TimezoneCache::default());
        let service = ::routines::service::RoutinesService {
            store: Arc::new(SimulatedRoutines(Arc::clone(&self.databases.routines))),
            clock: self.clock(),
            timezones: self.timezones(&cache),
        };
        let running = routines::Running {
            service,
            hub: Hub::default(),
            cache: Arc::clone(&cache),
        };
        let running = Arc::new(running);
        let group = self.world.new_group();
        self.instances
            .routines
            .set(copy, Some((group, Arc::clone(&running))));
        self.spawn_relay(group, Place::Routines, &self.databases.routines);
        self.spawn_timezones(group, Place::Routines, &cache);
        let consumer = self.consumer(Place::Routines, Place::Routines);
        self.world.spawn(group, async move {
            let user_id = |event: &::routines::model::RoutineEvent| event.user_id;
            foundation::delivery::deliver_events(&consumer, &running.hub, user_id).await;
        });
    }
}
