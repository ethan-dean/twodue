use chrono::TimeDelta;
use std::sync::Arc;

use crate::cluster::{Cluster, PLACES, number_pure};
use crate::engine::random::Random;
use crate::engine::world::{CLIENTS, FaultRates, Link, NO_FAULTS};

pub fn random_rates(random: &mut Random) -> FaultRates {
    if random.chance(20) {
        return NO_FAULTS;
    }
    let scale = random.below(4) + 1;
    FaultRates {
        request_lost: random.below(scale + 1),
        reply_lost: random.below(scale + 1),
        database_failed: random.below(scale),
        commit_unknown: random.below(scale + 1),
        email_failed: random.below(40),
        message_duplicated: random.below(20),
        message_reordered: random.below(30),
        delay_ms_max: *random.pick(&[1, 5, 20, 100]),
    }
}

async fn strike(cluster: Arc<Cluster>, mut random: Random) {
    let world = &cluster.world;
    world
        .sleep_for(TimeDelta::microseconds(random.between(0, 60_000)))
        .await;
    let place = *random.pick(&PLACES);
    let recovery = TimeDelta::milliseconds(random.between(1, 20_000));
    if random.chance(60) {
        let copy = random.index(2);
        cluster.crash(place, copy);
        if random.chance(20) {
            cluster.crash(place, 1 - copy);
        }
        world.sleep_for(recovery).await;
        cluster.start(place, copy);
        cluster.start(place, 1 - copy);
        return;
    }
    let number = number_pure(place);
    let link = if random.chance(50) {
        Link::Nats(number)
    } else {
        Link::Services(number)
    };
    world.count("link cut");
    world.record(|| format!("cut {link:?}"));
    world.state().partitions.insert(link);
    world.sleep_for(recovery).await;
    world.record(|| format!("heal {link:?}"));
    world.state().partitions.remove(&link);
    cluster.broker.wake_consumers();
}

pub fn maybe_strike(cluster: &Arc<Cluster>, random: &mut Random) {
    if random.chance(20) {
        let task = strike(Arc::clone(cluster), random.fork());
        cluster.world.spawn(CLIENTS, task);
    }
    if random.chance(5) {
        cluster.world.state().rates = random_rates(random);
    }
}
