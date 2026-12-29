use contracts::message_bytes_max_pure;
use contracts::wire::lists_transfer_server::ListsTransferServer;
use foundation::delivery::deliver_events;
use foundation::hub::Hub;
use foundation::nats::{self, EventStream};
use foundation::postgres::Database;
use foundation::runtime::{Common, Service, exit_on_error, migrate_when_ready, relay_loop, serve};
use foundation::settings::Settings;
use foundation::{graphql, real, telemetry};
use lists::graphql::{Mutation, Query, Subscription};
use lists::model::ListEvent;
use lists::postgres::PostgresLists;
use lists::service::ListsService;
use lists::transfer::TransferServer;
use std::sync::Arc;

const NAME: &str = "lists";

#[tokio::main]
async fn main() {
    let common = exit_on_error(
        NAME,
        Common::read_pure(&Settings::from_environment(), "LISTS"),
    );
    telemetry::install(common.debug);
    let database = Database::new(&common.database_url, common.database_connections_max);
    let database = exit_on_error(NAME, database);
    exit_on_error(NAME, migrate_when_ready(&database, &sqlx::migrate!()).await);
    let client = exit_on_error(NAME, nats::connect(&common.nats_url).await);
    let events = Arc::new(EventStream::new(client, NAME));
    let service = Arc::new(ListsService {
        store: Arc::new(PostgresLists {
            database: database.clone(),
        }),
        clock: Arc::new(real::SystemClock),
    });
    let hub: Arc<Hub<ListEvent>> = Arc::new(Hub::default());
    let schema = graphql::build(Query, Mutation, Subscription)
        .data(Arc::clone(&service))
        .data(Arc::clone(&hub))
        .finish();
    let transfer = ListsTransferServer::new(TransferServer { service })
        .max_decoding_message_size(message_bytes_max_pure())
        .max_encoding_message_size(message_bytes_max_pure());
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
        ],
        close_subscriptions: Arc::new(move || hub.close()),
    };
    exit_on_error(NAME, serve(service).await);
}
