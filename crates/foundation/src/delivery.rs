use serde::de::DeserializeOwned;

use crate::hub::Hub;
use crate::ports::EventConsumer;
use crate::timezones::{TimezoneCache, UserTimezone};

pub async fn deliver_events<Event>(
    consumer: &dyn EventConsumer,
    hub: &Hub<Event>,
    user_id: fn(&Event) -> i32,
) where
    Event: Clone + Send + DeserializeOwned + 'static,
{
    let handle = |payload: &[u8]| match serde_json::from_slice::<Event>(payload) {
        Ok(event) => hub.deliver(user_id(&event), &event),
        Err(error) => tracing::debug!(%error, "an event could not be read"),
    };
    consumer.consume(&handle).await;
}

pub async fn deliver_timezones(consumer: &dyn EventConsumer, cache: &TimezoneCache) {
    let handle = |payload: &[u8]| match serde_json::from_slice::<Vec<UserTimezone>>(payload) {
        Ok(updates) => cache.apply(&updates),
        Err(error) => tracing::debug!(%error, "a timezone update could not be read"),
    };
    consumer.consume(&handle).await;
}
