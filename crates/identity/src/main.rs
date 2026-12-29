use foundation::nats::{self, EventStream};
use foundation::postgres::Database;
use foundation::runtime::{Common, Service, exit_on_error, migrate_when_ready, relay_loop, serve};
use foundation::settings::Settings;
use foundation::{graphql, telemetry};
use std::sync::Arc;

const NAME: &str = "identity";

struct Query;

#[async_graphql::Object]
impl Query {
    async fn identity(&self) -> bool {
        true
    }
}

#[tokio::main]
async fn main() {
    let common = exit_on_error(
        NAME,
        Common::read(&Settings::from_environment(), "IDENTITY"),
    );
    telemetry::install(common.debug);
    let database = Database::new(&common.database_url, common.database_connections_max);
    let database = exit_on_error(NAME, database);
    exit_on_error(NAME, migrate_when_ready(&database, &sqlx::migrate!()).await);
    let client = exit_on_error(NAME, nats::connect(&common.nats_url).await);
    let publisher = Arc::new(EventStream::new(client, NAME));
    let schema = graphql::build(
        Query,
        async_graphql::EmptyMutation,
        async_graphql::EmptySubscription,
    );
    let service = Service {
        name: NAME,
        http: graphql::router(schema.finish())
            .route("/jwks", axum::routing::get(|| async { "{\"keys\":[]}" })),
        http_address: common.http_address,
        grpc: tonic::service::Routes::default(),
        grpc_address: common.grpc_address,
        database: database.clone(),
        loops: vec![Box::pin(relay_loop(database, publisher))],
        close_subscriptions: Arc::new(|| {}),
    };
    exit_on_error(NAME, serve(service).await);
}
