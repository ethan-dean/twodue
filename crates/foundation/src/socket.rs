#![allow(clippy::disallowed_methods)]

use futures::Sink;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;
use tokio::time::Sleep;

pub const SEND_TIMEOUT: Duration = Duration::from_secs(10);

pub struct TimedSink<Inner> {
    inner: Inner,
    deadline: Option<Pin<Box<Sleep>>>,
}

#[derive(Debug)]
pub struct SendFailed;

impl<Inner> TimedSink<Inner> {
    pub const fn new(inner: Inner) -> Self {
        Self {
            inner,
            deadline: None,
        }
    }

    fn check<Failure>(
        &mut self,
        context: &mut Context<'_>,
        progress: Poll<Result<(), Failure>>,
    ) -> Poll<Result<(), SendFailed>> {
        if let Poll::Ready(result) = progress {
            self.deadline = None;
            return Poll::Ready(result.map_err(|_| SendFailed));
        }
        let deadline = self
            .deadline
            .get_or_insert_with(|| Box::pin(tokio::time::sleep(SEND_TIMEOUT)));
        deadline.as_mut().poll(context).map(|()| Err(SendFailed))
    }
}

impl<Item, Inner: Sink<Item> + Unpin> Sink<Item> for TimedSink<Inner> {
    type Error = SendFailed;

    fn poll_ready(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
    ) -> Poll<Result<(), SendFailed>> {
        let progress = Pin::new(&mut self.inner).poll_ready(context);
        self.check(context, progress)
    }

    fn start_send(mut self: Pin<&mut Self>, item: Item) -> Result<(), SendFailed> {
        let sent = Pin::new(&mut self.inner).start_send(item);
        sent.map_err(|_| SendFailed)
    }

    fn poll_flush(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
    ) -> Poll<Result<(), SendFailed>> {
        let progress = Pin::new(&mut self.inner).poll_flush(context);
        self.check(context, progress)
    }

    fn poll_close(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
    ) -> Poll<Result<(), SendFailed>> {
        let progress = Pin::new(&mut self.inner).poll_close(context);
        self.check(context, progress)
    }
}
