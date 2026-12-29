use async_trait::async_trait;
use foundation::fault::Fault;
use foundation::timezones::{TimezoneSource, UserTimezone};
use std::time::Duration;
use tonic::transport::{Channel, Endpoint};
use tonic::{Code, Status};

use crate::message_bytes_max_pure;
use crate::wire;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(2);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(60);

pub fn channel(url: &str) -> Result<Channel, Fault> {
    let endpoint = Endpoint::from_shared(url.to_owned()).map_err(Fault::internal_pure)?;
    Ok(endpoint
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(REQUEST_TIMEOUT)
        .connect_lazy())
}

pub fn status_pure(fault: Fault) -> Status {
    match fault {
        Fault::Rejected(message) => Status::invalid_argument(message),
        Fault::Conflict => Status::aborted("conflict"),
        Fault::Unauthenticated => Status::unauthenticated("unauthenticated"),
        Fault::Internal(cause) => Status::internal(cause),
    }
}

pub fn fault_pure(status: Status) -> Fault {
    match status.code() {
        Code::InvalidArgument => Fault::Rejected(status.message().to_owned().into()),
        Code::Aborted => Fault::Conflict,
        Code::Unauthenticated => Fault::Unauthenticated,
        _ => Fault::internal_pure(status),
    }
}

pub struct RemoteTimezones {
    pub channel: Channel,
}

#[async_trait]
impl TimezoneSource for RemoteTimezones {
    async fn timezone(&self, user_id: i32) -> Result<UserTimezone, Fault> {
        let mut client = wire::timezones_client::TimezonesClient::new(self.channel.clone());
        let reply = client
            .get(wire::UserRequest { user_id })
            .await
            .map_err(fault_pure)?;
        let reply = reply.into_inner();
        Ok(UserTimezone {
            user_id: reply.user_id,
            timezone: reply.timezone,
            version: reply.version,
        })
    }
}

#[async_trait]
pub trait Transfer<Records>: Send + Sync {
    async fn export(&self, user_id: i32) -> Result<Records, Fault>;
    async fn import(&self, records: Records) -> Result<(), Fault>;
}

pub struct RemoteTransfer {
    pub channel: Channel,
}

macro_rules! transfer {
    ($records:ident, $module:ident, $client:ident) => {
        #[async_trait]
        impl Transfer<wire::$records> for RemoteTransfer {
            async fn export(&self, user_id: i32) -> Result<wire::$records, Fault> {
                let mut client = wire::$module::$client::new(self.channel.clone())
                    .max_decoding_message_size(message_bytes_max_pure());
                let reply = client.export(wire::UserRequest { user_id }).await;
                Ok(reply.map_err(fault_pure)?.into_inner())
            }

            async fn import(&self, records: wire::$records) -> Result<(), Fault> {
                let mut client = wire::$module::$client::new(self.channel.clone())
                    .max_encoding_message_size(message_bytes_max_pure());
                client.import(records).await.map_err(fault_pure)?;
                Ok(())
            }
        }
    };
}

transfer!(TodosData, todos_transfer_client, TodosTransferClient);
transfer!(ListsData, lists_transfer_client, ListsTransferClient);
transfer!(
    RoutinesData,
    routines_transfer_client,
    RoutinesTransferClient
);
