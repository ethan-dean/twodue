use metrics::{Counter, Gauge, Histogram, Key, KeyName, Metadata, SharedString, Unit};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Level, Subscriber};

struct DebugSubscriber {
    span_next: AtomicU64,
}

struct LineVisitor {
    line: String,
}

impl Visit for LineVisitor {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        self.line.push_str(&format!(" {}={value:?}", field.name()));
    }
}

impl Subscriber for DebugSubscriber {
    fn enabled(&self, metadata: &tracing::Metadata<'_>) -> bool {
        let ours = ["foundation", "identity", "todos", "lists", "routines"];
        let target = metadata.target().split("::").next().unwrap_or_default();
        *metadata.level() <= Level::DEBUG && ours.contains(&target)
    }

    fn new_span(&self, _attributes: &Attributes<'_>) -> Id {
        Id::from_u64(self.span_next.fetch_add(1, Ordering::Relaxed))
    }

    fn record(&self, _span: &Id, _values: &Record<'_>) {}

    fn record_follows_from(&self, _span: &Id, _follows: &Id) {}

    fn event(&self, event: &Event<'_>) {
        let mut visitor = LineVisitor {
            line: String::new(),
        };
        event.record(&mut visitor);
        let metadata = event.metadata();
        eprintln!("{} {}{}", metadata.level(), metadata.target(), visitor.line);
    }

    fn enter(&self, _span: &Id) {}

    fn exit(&self, _span: &Id) {}
}

struct DebugRecorder;

struct DebugMetric {
    name: String,
}

impl metrics::CounterFn for DebugMetric {
    fn increment(&self, value: u64) {
        tracing::debug!(metric = %self.name, value, "counter");
    }

    fn absolute(&self, value: u64) {
        tracing::debug!(metric = %self.name, value, "counter");
    }
}

impl metrics::Recorder for DebugRecorder {
    fn describe_counter(&self, _: KeyName, _: Option<Unit>, _: SharedString) {}

    fn describe_gauge(&self, _: KeyName, _: Option<Unit>, _: SharedString) {}

    fn describe_histogram(&self, _: KeyName, _: Option<Unit>, _: SharedString) {}

    fn register_counter(&self, key: &Key, _: &Metadata<'_>) -> Counter {
        Counter::from_arc(Arc::new(DebugMetric {
            name: key.to_string(),
        }))
    }

    fn register_gauge(&self, _: &Key, _: &Metadata<'_>) -> Gauge {
        Gauge::noop()
    }

    fn register_histogram(&self, _: &Key, _: &Metadata<'_>) -> Histogram {
        Histogram::noop()
    }
}

pub fn install(debug: bool) {
    if !debug {
        return;
    }
    let subscriber = DebugSubscriber {
        span_next: AtomicU64::new(1),
    };
    tracing::subscriber::set_global_default(subscriber).expect("telemetry is installed once");
    metrics::set_global_recorder(DebugRecorder).expect("telemetry is installed once");
}
