use contracts::message_bytes_max_pure;
use contracts::remote::{RemoteTimezones, channel};
use contracts::wire::todos_transfer_server::TodosTransferServer;
use foundation::delivery::{deliver_events, deliver_timezones};
use foundation::hub::Hub;
use foundation::nats::{self, Broadcast, EventStream, SNAPSHOT_SUBJECT};
use foundation::postgres::Database;
use foundation::runtime::{Common, Service, exit_on_error, migrate_when_ready, relay_loop, serve};
use foundation::settings::Settings;
use foundation::timezones::{TimezoneCache, Timezones};
use foundation::{graphql, real, telemetry};
use std::sync::Arc;
use todos::graphql::{Mutation, Query, Subscription};
use todos::model::TodoEvent;
use todos::postgres::PostgresTodos;
use todos::service::TodosService;
use todos::transfer::TransferServer;

const NAME: &str = "todos";

#[tokio::main]
async fn main() {
    let settings = Settings::from_environment();
    let common = exit_on_error(NAME, Common::read_pure(&settings, "TODOS"));
    let identity_url = exit_on_error(NAME, settings.url_pure("IDENTITY_GRPC_URL", &["http"]));
    telemetry::install(common.debug);
    let database = Database::new(&common.database_url, common.database_connections_max);
    let database = exit_on_error(NAME, database);
    exit_on_error(NAME, migrate_when_ready(&database, &sqlx::migrate!()).await);
    let client = exit_on_error(NAME, nats::connect(&common.nats_url).await);
    let events = Arc::new(EventStream::new(client.clone(), NAME));
    let cache = Arc::new(TimezoneCache::default());
    let source = RemoteTimezones {
        channel: exit_on_error(NAME, channel(&identity_url)),
    };
    let service = Arc::new(TodosService {
        store: Arc::new(PostgresTodos {
            database: database.clone(),
        }),
        clock: Arc::new(real::SystemClock),
        timezones: Arc::new(Timezones {
            cache: Arc::clone(&cache),
            source: Arc::new(source),
        }),
    });
    let hub: Arc<Hub<TodoEvent>> = Arc::new(Hub::default());
    let schema = graphql::build(Query, Mutation, Subscription)
        .data(Arc::clone(&service))
        .data(Arc::clone(&hub))
        .finish();
    let transfer = TodosTransferServer::new(TransferServer { service })
        .max_decoding_message_size(message_bytes_max_pure())
        .max_encoding_message_size(message_bytes_max_pure());
    let deltas = EventStream::new(client.clone(), "identity");
    let delta_cache = Arc::clone(&cache);
    let snapshots = Broadcast {
        client,
        subject: SNAPSHOT_SUBJECT,
    };
    let delivery_hub = Arc::clone(&hub);
    let service = Service {
        name: NAME,
        http: graphql::router(schema),
        http_address: common.http_address,
        grpc: tonic::service::Routes::new(transfer),
        grpc_address: common.grpc_address,
        database: database.clone(),
        loops: vec![
            Box::pin(relay_loop(database, Arc::clone(&events) as _)),
            Box::pin(async move {
                deliver_events(events.as_ref(), &delivery_hub, |event| event.user_id).await;
            }),
            Box::pin(async move { deliver_timezones(&deltas, &delta_cache).await }),
            Box::pin(async move { deliver_timezones(&snapshots, &cache).await }),
        ],
        close_subscriptions: Arc::new(move || hub.close()),
    };
    exit_on_error(NAME, serve(service).await);
}
