use std::future::Future;
use std::pin::Pin;
use std::sync::Mutex;
use std::task::{Context, Poll, Waker};

#[derive(Default)]
pub struct Signal {
    wakers: Mutex<Vec<Waker>>,
}

impl Signal {
    pub fn notify(&self) {
        let wakers = std::mem::take(&mut *self.wakers.lock().expect("a panic ends the process"));
        for waker in wakers {
            waker.wake();
        }
    }

    pub fn wait_until<Check>(&self, check: Check) -> Wait<'_, Check>
    where
        Check: Fn() -> bool + Unpin,
    {
        Wait {
            signal: self,
            check,
        }
    }
}

pub struct Wait<'signal, Check> {
    signal: &'signal Signal,
    check: Check,
}

impl<Check: Fn() -> bool + Unpin> Future for Wait<'_, Check> {
    type Output = ();

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        if (self.check)() {
            return Poll::Ready(());
        }
        let mut wakers = self.signal.wakers.lock().expect("a panic ends the process");
        wakers.push(context.waker().clone());
        Poll::Pending
    }
}
