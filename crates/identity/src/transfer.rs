use contracts::remote::status_pure;
use contracts::wire::timezones_server::Timezones;
use contracts::wire::{TimezoneReply, UserRequest};
use foundation::timezones::UserTimezone;
use std::sync::Arc;
use tonic::{Request, Response, Status};

use crate::service::IdentityService;

pub struct TimezoneServer {
    pub service: Arc<IdentityService>,
}

fn reply_pure(timezone: UserTimezone) -> TimezoneReply {
    TimezoneReply {
        user_id: timezone.user_id,
        timezone: timezone.timezone,
        version: timezone.version,
    }
}

#[tonic::async_trait]
impl Timezones for TimezoneServer {
    async fn get(&self, request: Request<UserRequest>) -> Result<Response<TimezoneReply>, Status> {
        let timezone = self.service.timezone(request.into_inner().user_id).await;
        timezone
            .map(reply_pure)
            .map(Response::new)
            .map_err(status_pure)
    }
}
