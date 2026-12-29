use arc_swap::ArcSwap;
use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

use crate::fault::Fault;

pub const CACHED_USERS_MAX: u32 = 200_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserTimezone {
    pub user_id: i32,
    pub timezone: String,
    pub version: i64,
}

#[async_trait]
pub trait TimezoneSource: Send + Sync {
    async fn timezone(&self, user_id: i32) -> Result<UserTimezone, Fault>;
}

type Entries = BTreeMap<i32, (Tz, i64)>;

#[derive(Default)]
pub struct TimezoneCache {
    entries: ArcSwap<Entries>,
}

impl TimezoneCache {
    pub fn get(&self, user_id: i32) -> Option<Tz> {
        self.entries
            .load()
            .get(&user_id)
            .map(|(timezone, _)| *timezone)
    }

    pub fn apply(&self, updates: &[UserTimezone]) {
        if updates
            .iter()
            .any(|update| is_news_pure(&self.entries.load(), update))
        {
            self.entries
                .rcu(|entries| Arc::new(merge_pure(entries, updates)));
        }
    }
}

fn is_news_pure(entries: &Entries, update: &UserTimezone) -> bool {
    entries
        .get(&update.user_id)
        .is_none_or(|(_, version)| *version < update.version)
}

pub fn merge_pure(entries: &Entries, updates: &[UserTimezone]) -> Entries {
    let entries_max = usize::try_from(CACHED_USERS_MAX).expect("limit fits in usize");
    let mut merged = entries.clone();
    for update in updates {
        let Some(timezone) = parse_timezone_pure(&update.timezone) else {
            continue;
        };
        if !is_news_pure(&merged, update) {
            continue;
        }
        if merged.len() < entries_max || merged.contains_key(&update.user_id) {
            merged.insert(update.user_id, (timezone, update.version));
        }
    }
    assert!(merged.len() <= entries_max);
    merged
}

pub fn parse_timezone_pure(name: &str) -> Option<Tz> {
    name.parse::<Tz>()
        .ok()
        .filter(|timezone| timezone.name() == name)
}

pub fn today_pure(now: DateTime<Utc>, timezone: Tz) -> NaiveDate {
    now.with_timezone(&timezone).date_naive()
}

pub struct Timezones {
    pub cache: Arc<TimezoneCache>,
    pub source: Arc<dyn TimezoneSource>,
}

impl Timezones {
    pub async fn today(&self, user_id: i32, now: DateTime<Utc>) -> Result<NaiveDate, Fault> {
        assert!(user_id > 0);
        if let Some(timezone) = self.cache.get(user_id) {
            return Ok(today_pure(now, timezone));
        }
        let fetched = self.source.timezone(user_id).await?;
        assert!(fetched.user_id == user_id);
        let Some(timezone) = parse_timezone_pure(&fetched.timezone) else {
            return Err(Fault::internal_pure(
                "identity returned an unknown timezone",
            ));
        };
        self.cache.apply(&[fetched]);
        Ok(today_pure(now, timezone))
    }
}
