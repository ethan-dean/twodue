use async_nats::jetstream::consumer::{DeliverPolicy, pull};
use async_nats::jetstream::message::PublishMessage;
use async_nats::jetstream::{Context, stream};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use futures::StreamExt;
use std::sync::atomic::Ordering;
use std::time::Duration;

use crate::fault::Fault;
use crate::outbox::OutboxEvent;
use crate::ports::{Clock, EventConsumer, EventHandler, EventPublisher};
use crate::real::SystemClock;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);
const RECONNECT_DELAY_MAX: Duration = Duration::from_secs(2);
const RETRY_DELAY: Duration = Duration::from_secs(1);
const EVENT_AGE_MAX: Duration = Duration::from_secs(600);
const DUPLICATE_WINDOW: Duration = Duration::from_secs(120);
const STREAM_BYTES_MAX: i64 = 64 * 1024 * 1024;
const EVENT_BYTES_MAX: i32 = 64 * 1024;
const BUFFERED_MESSAGES_MAX: usize = 1024;

pub async fn connect(url: &str) -> Result<async_nats::Client, Fault> {
    async_nats::ConnectOptions::new()
        .connection_timeout(CONNECT_TIMEOUT)
        .request_timeout(Some(REQUEST_TIMEOUT))
        .subscription_capacity(BUFFERED_MESSAGES_MAX)
        .client_capacity(BUFFERED_MESSAGES_MAX)
        .retry_on_initial_connect()
        .reconnect_delay_callback(|attempt| {
            let attempt = u32::try_from(attempt.min(10)).expect("attempt is bounded");
            RECONNECT_DELAY_MAX.min(Duration::from_millis(100) * attempt)
        })
        .connect(url)
        .await
        .map_err(Fault::internal_pure)
}

pub struct EventStream {
    client: async_nats::Client,
    context: Context,
    service: &'static str,
}

impl EventStream {
    pub fn new(client: async_nats::Client, service: &'static str) -> Self {
        assert!(!service.is_empty());
        let mut context = async_nats::jetstream::new(client.clone());
        context.set_timeout(REQUEST_TIMEOUT);
        Self {
            client,
            context,
            service,
        }
    }

    fn connects(&self) -> u64 {
        self.client.statistics().connects.load(Ordering::Relaxed)
    }

    async fn stream(&self) -> Result<stream::Stream, Fault> {
        let config = stream::Config {
            name: self.service.to_owned(),
            subjects: vec![subject_pure(self.service)],
            storage: stream::StorageType::File,
            retention: stream::RetentionPolicy::Limits,
            discard: stream::DiscardPolicy::Old,
            max_age: EVENT_AGE_MAX,
            max_bytes: STREAM_BYTES_MAX,
            max_message_size: EVENT_BYTES_MAX,
            duplicate_window: DUPLICATE_WINDOW,
            num_replicas: 1,
            ..Default::default()
        };
        self.context
            .get_or_create_stream(config)
            .await
            .map_err(Fault::internal_pure)
    }

    async fn consume_until_error(
        &self,
        started_at: DateTime<Utc>,
        sequence_last: &mut Option<u64>,
        handle: EventHandler<'_>,
    ) -> Result<(), Fault> {
        let deliver_policy = match *sequence_last {
            None => DeliverPolicy::ByStartTime {
                start_time: started_at,
            },
            Some(sequence) => DeliverPolicy::ByStartSequence {
                start_sequence: sequence + 1,
            },
        };
        let stream = self.stream().await?;
        let config = pull::OrderedConfig {
            filter_subject: subject_pure(self.service),
            deliver_policy,
            ..Default::default()
        };
        let consumer = stream
            .create_consumer(config)
            .await
            .map_err(Fault::internal_pure)?;
        let mut messages = consumer.messages().await.map_err(Fault::internal_pure)?;
        let connects = self.connects();
        while self.connects() == connects {
            let next = tokio::select! {
                next = messages.next() => next,
                () = SystemClock.sleep(RETRY_DELAY) => continue,
            };
            let Some(message) = next else {
                break;
            };
            let message = message.map_err(Fault::internal_pure)?;
            handle(&message.payload);
            let info = message.info().map_err(Fault::internal_pure)?;
            *sequence_last = Some(info.stream_sequence);
        }
        Err(Fault::internal_pure("the event stream ended"))
    }

    async fn sequence_resume(&self, sequence_last: Option<u64>) -> Option<u64> {
        let sequence = sequence_last?;
        match self.stream().await {
            Ok(stream) if stream.cached_info().state.last_sequence < sequence => None,
            _ => Some(sequence),
        }
    }
}

#[async_trait]
impl EventConsumer for EventStream {
    async fn consume(&self, handle: EventHandler<'_>) {
        let started_at = SystemClock.now();
        let mut sequence_last = None;
        loop {
            let result = self
                .consume_until_error(started_at, &mut sequence_last, handle)
                .await;
            if let Err(fault) = result {
                tracing::debug!(service = self.service, ?fault, "event consumer restarts");
            }
            sequence_last = self.sequence_resume(sequence_last).await;
            SystemClock.sleep(RETRY_DELAY).await;
        }
    }
}

pub fn subject_pure(service: &str) -> String {
    format!("{service}.events")
}

impl EventStream {
    async fn publish_once(&self, event: &OutboxEvent) -> Result<(), Fault> {
        let message = PublishMessage::build()
            .payload(event.payload.clone().into())
            .message_id(format!("{}-{}", self.service, event.id));
        let acknowledgement = self
            .context
            .send_publish(subject_pure(self.service), message)
            .await
            .map_err(Fault::internal_pure)?;
        acknowledgement.await.map_err(Fault::internal_pure)?;
        Ok(())
    }
}

#[async_trait]
impl EventPublisher for EventStream {
    async fn publish(&self, event: &OutboxEvent) -> Result<(), Fault> {
        assert!(event.user_id > 0);
        if self.publish_once(event).await.is_ok() {
            return Ok(());
        }
        self.stream().await?;
        self.publish_once(event).await
    }
}

pub struct Broadcast {
    pub client: async_nats::Client,
    pub subject: &'static str,
}

impl Broadcast {
    pub async fn send(&self, payload: String) -> Result<(), Fault> {
        assert!(!payload.is_empty());
        self.client
            .publish(self.subject, payload.into())
            .await
            .map_err(Fault::internal_pure)
    }
}

#[async_trait]
impl EventConsumer for Broadcast {
    async fn consume(&self, handle: EventHandler<'_>) {
        loop {
            match self.client.subscribe(self.subject).await {
                Ok(mut messages) => {
                    while let Some(message) = messages.next().await {
                        handle(&message.payload);
                    }
                }
                Err(error) => tracing::debug!(%error, "broadcast subscription failed"),
            }
            SystemClock.sleep(RETRY_DELAY).await;
        }
    }
}

pub const SNAPSHOT_SUBJECT: &str = "timezones.snapshot";
