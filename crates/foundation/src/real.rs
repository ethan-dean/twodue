#![allow(clippy::disallowed_methods)]

use async_trait::async_trait;
use chrono::{DateTime, SubsecRound, Utc};
use rand::Rng;
use std::time::Duration;

use crate::ports::{Clock, Entropy};

const TIMESTAMP_DIGITS: u16 = 6;

pub struct SystemClock;

#[async_trait]
impl Clock for SystemClock {
    fn now(&self) -> DateTime<Utc> {
        Utc::now().trunc_subsecs(TIMESTAMP_DIGITS)
    }

    async fn sleep(&self, duration: Duration) {
        tokio::time::sleep(duration).await;
    }
}

pub struct SystemEntropy;

impl Entropy for SystemEntropy {
    fn fill(&self, bytes: &mut [u8]) {
        assert!(!bytes.is_empty());
        rand::rng().fill_bytes(bytes);
    }
}
