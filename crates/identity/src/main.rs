use contracts::remote::{RemoteTransfer, channel};
use contracts::wire::timezones_server::TimezonesServer;
use foundation::nats::{self, Broadcast, EventStream, SNAPSHOT_SUBJECT};
use foundation::ports::Clock;
use foundation::postgres::Database;
use foundation::runtime::{Common, Service, exit_on_error, migrate_when_ready, relay_loop, serve};
use foundation::settings::{SettingError, Settings};
use foundation::{graphql, real, telemetry};
use identity::adapters::{Argon2Passwords, ResendMailer, RsaSigner};
use identity::graphql::{Mutation, Query};
use identity::postgres::PostgresIdentity;
use identity::service::{IdentityService, REGISTRATIONS_MAX};
use identity::transfer::TimezoneServer;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Semaphore;

const NAME: &str = "identity";
const RESET_INTERVAL: Duration = Duration::from_secs(1);
const SNAPSHOT_INTERVAL: Duration = Duration::from_secs(60);

struct IdentitySettings {
    signing_key_file: String,
    resend_url: String,
    resend_key: String,
    email_from: String,
    application_url: String,
    todos_url: String,
    lists_url: String,
    routines_url: String,
}

impl IdentitySettings {
    fn read_pure(settings: &Settings) -> Result<Self, SettingError> {
        let web = ["http", "https"];
        Ok(Self {
            signing_key_file: settings.text_pure("IDENTITY_SIGNING_KEY_FILE")?,
            resend_url: settings.url_pure("RESEND_URL", &web)?,
            resend_key: settings.text_pure("RESEND_API_KEY")?,
            email_from: settings.text_pure("EMAIL_FROM")?,
            application_url: settings.url_pure("APP_URL", &web)?,
            todos_url: settings.url_pure("TODOS_GRPC_URL", &["http"])?,
            lists_url: settings.url_pure("LISTS_GRPC_URL", &["http"])?,
            routines_url: settings.url_pure("ROUTINES_GRPC_URL", &["http"])?,
        })
    }
}

fn remote(url: &str) -> Arc<RemoteTransfer> {
    Arc::new(RemoteTransfer {
        channel: exit_on_error(NAME, channel(url)),
    })
}

async fn reset_loop(service: Arc<IdentityService>) {
    loop {
        match service.process_reset().await {
            Ok(true) => continue,
            Ok(false) => {}
            Err(fault) => tracing::debug!(?fault, "a password reset email was not sent"),
        }
        service.clock.sleep(RESET_INTERVAL).await;
    }
}

async fn snapshot_loop(service: Arc<IdentityService>, broadcast: Broadcast) {
    loop {
        if let Err(fault) = service.broadcast_timezones(&broadcast).await {
            tracing::debug!(?fault, "the timezone snapshot was not sent");
        }
        real::SystemClock.sleep(SNAPSHOT_INTERVAL).await;
    }
}

#[tokio::main]
async fn main() {
    let settings = Settings::from_environment();
    let common = exit_on_error(NAME, Common::read_pure(&settings, "IDENTITY"));
    let own = exit_on_error(NAME, IdentitySettings::read_pure(&settings));
    telemetry::install(common.debug);
    let signer = exit_on_error(NAME, RsaSigner::from_file(&own.signing_key_file));
    let public_keys = exit_on_error(NAME, signer.public_keys_pure());
    let mailer = ResendMailer::new(&own.resend_url, own.resend_key, own.email_from);
    let database = Database::new(&common.database_url, common.database_connections_max);
    let database = exit_on_error(NAME, database);
    exit_on_error(NAME, migrate_when_ready(&database, &sqlx::migrate!()).await);
    let client = exit_on_error(NAME, nats::connect(&common.nats_url).await);
    let service = Arc::new(IdentityService {
        store: Arc::new(PostgresIdentity {
            database: database.clone(),
        }),
        clock: Arc::new(real::SystemClock),
        entropy: Arc::new(real::SystemEntropy),
        mailer: Arc::new(exit_on_error(NAME, mailer)),
        passwords: Arc::new(exit_on_error(NAME, Argon2Passwords::new())),
        signer: Arc::new(signer),
        todos: remote(&own.todos_url),
        lists: remote(&own.lists_url),
        routines: remote(&own.routines_url),
        application_url: own.application_url,
        registrations: Semaphore::new(REGISTRATIONS_MAX),
    });
    let schema = graphql::build(Query, Mutation, async_graphql::EmptySubscription);
    let schema = schema.data(Arc::clone(&service)).finish();
    let jwks = move || async move { ([("content-type", "application/json")], public_keys) };
    let timezones = TimezonesServer::new(TimezoneServer {
        service: Arc::clone(&service),
    });
    let publisher = Arc::new(EventStream::new(client.clone(), NAME));
    let broadcast = Broadcast {
        client,
        subject: SNAPSHOT_SUBJECT,
    };
    let service = Service {
        name: NAME,
        http: graphql::router(schema).route("/jwks", axum::routing::get(jwks)),
        http_address: common.http_address,
        grpc: tonic::service::Routes::new(timezones),
        grpc_address: common.grpc_address,
        database: database.clone(),
        loops: vec![
            Box::pin(relay_loop(database, publisher)),
            Box::pin(reset_loop(Arc::clone(&service))),
            Box::pin(snapshot_loop(service, broadcast)),
        ],
        close_subscriptions: Arc::new(|| {}),
    };
    exit_on_error(NAME, serve(service).await);
}
