//! Tests for `logfire::span!` macro attribute forms.

use logfire::{
    config::{AdvancedOptions, MetricsOptions},
    span,
};
use opentelemetry::{InstrumentationScope, KeyValue};
use opentelemetry_sdk::{
    logs::{InMemoryLogExporter, SimpleLogProcessor},
    metrics::{InMemoryMetricExporter, PeriodicReader, reader::MetricReader},
    trace::{InMemorySpanExporterBuilder, SimpleSpanProcessor},
};

#[path = "../src/test_utils.rs"]
mod test_utils;

use test_utils::{find_attr, find_span};

#[test]
fn test_custom_instrumentation_scope() {
    let span_exporter = InMemorySpanExporterBuilder::new().build();
    let log_exporter = InMemoryLogExporter::default();
    let metric_exporter = InMemoryMetricExporter::default();
    let metric_reader = PeriodicReader::builder(metric_exporter.clone()).build();
    let logfire = logfire::configure()
        .local()
        .send_to_logfire(false)
        .with_additional_span_processor(SimpleSpanProcessor::new(span_exporter.clone()))
        .with_advanced_options(
            AdvancedOptions::default()
                .with_instrumentation_scope(
                    InstrumentationScope::builder("my-app")
                        .with_version("1.2.3")
                        .with_attributes([KeyValue::new("scope.attr", "value")])
                        .build(),
                )
                .with_log_processor(SimpleLogProcessor::new(log_exporter.clone())),
        )
        .with_metrics(Some(
            MetricsOptions::default().with_additional_reader(metric_reader.clone()),
        ))
        .finish()
        .expect("logfire configured");

    let counter = logfire.metrics().u64_counter("scope_counter").build();
    counter.add(1, &[]);

    let guard = logfire::set_local_logfire(logfire);
    let _ = span!("scope_span");
    tracing::info!("scope_log");
    metric_reader.force_flush().expect("metrics flushed");
    let spans = span_exporter.get_finished_spans().expect("spans available");
    let logs = log_exporter.get_emitted_logs().expect("logs available");
    let metrics = metric_exporter
        .get_finished_metrics()
        .expect("metrics available");
    guard.shutdown().expect("shutdown succeeds");

    let checks_scope = |scope: &InstrumentationScope| {
        scope.name() == "my-app"
            && scope.version() == Some("1.2.3")
            && scope
                .attributes()
                .any(|attr| attr.key.as_str() == "scope.attr")
    };
    assert!(
        spans
            .iter()
            .any(|span| checks_scope(&span.instrumentation_scope))
    );
    assert!(logs.iter().any(|log| checks_scope(&log.instrumentation)));
    assert!(metrics.iter().any(|batch| {
        batch
            .scope_metrics()
            .any(|scope| checks_scope(scope.scope()))
    }));
}

#[test]
fn test_span_macro_attributes() {
    let exporter = InMemorySpanExporterBuilder::new().build();
    let logfire = logfire::configure()
        .local()
        .send_to_logfire(false)
        .with_additional_span_processor(opentelemetry_sdk::trace::SimpleSpanProcessor::new(
            exporter.clone(),
        ))
        .finish()
        .expect("logfire configured");
    let guard = logfire::set_local_logfire(logfire);

    let _ = span!("string_attr_span", foo = "bar");
    let _ = span!("int_attr_span", num = 42);
    let _ = span!("bool_attr_span", flag = true);
    let _ = span!("dotted_attr_span", dotted.key = "value");
    let _ = span!("multi_attr_span", a = 1, b = "two", c = false, d.e = 3);

    let spans = exporter.get_finished_spans().expect("spans available");
    guard.shutdown().expect("shutdown succeeds");

    // String attribute
    let span = find_span(&spans, "string_attr_span");
    let kv = find_attr(span, "foo");
    assert!(matches!(&kv.value, opentelemetry::Value::String(s) if s.as_str() == "bar"));

    // Integer attribute
    let span = find_span(&spans, "int_attr_span");
    let kv = find_attr(span, "num");
    assert!(matches!(&kv.value, opentelemetry::Value::I64(v) if *v == 42));

    // Boolean attribute
    let span = find_span(&spans, "bool_attr_span");
    let kv = find_attr(span, "flag");
    assert!(matches!(&kv.value, opentelemetry::Value::Bool(v) if *v));

    // Dotted key attribute
    let span = find_span(&spans, "dotted_attr_span");
    let kv = find_attr(span, "dotted.key");
    assert!(matches!(&kv.value, opentelemetry::Value::String(s) if s.as_str() == "value"));

    // Multiple attributes
    let span = find_span(&spans, "multi_attr_span");
    let kv = find_attr(span, "a");
    assert!(matches!(&kv.value, opentelemetry::Value::I64(v) if *v == 1));
    let kv = find_attr(span, "b");
    assert!(matches!(&kv.value, opentelemetry::Value::String(s) if s.as_str() == "two"));
    let kv = find_attr(span, "c");
    assert!(matches!(&kv.value, opentelemetry::Value::Bool(v) if !*v));
    let kv = find_attr(span, "d.e");
    assert!(matches!(&kv.value, opentelemetry::Value::I64(v) if *v == 3));
}

#[test]
fn test_span_macro_shorthand_ident() {
    #[derive(Debug)]
    struct Dotted {
        key: &'static str,
    }
    #[derive(Debug)]
    struct Multi {
        a: i64,
        b: &'static str,
        c: bool,
        d_e: i64,
    }

    let dotted = Dotted { key: "value" };
    let int_val = 42;
    let bool_val = true;
    let multi = Multi {
        a: 1,
        b: "two",
        c: false,
        d_e: 3,
    };

    let exporter = InMemorySpanExporterBuilder::new().build();
    let logfire = logfire::configure()
        .local()
        .send_to_logfire(false)
        .with_additional_span_processor(opentelemetry_sdk::trace::SimpleSpanProcessor::new(
            exporter.clone(),
        ))
        .finish()
        .expect("logfire configured");

    let guard = logfire::set_local_logfire(logfire);

    let _ = span!("dotted_attr_span", dotted.key);
    let _ = span!("int_attr_span", int_val);
    let _ = span!("bool_attr_span", bool_val);
    let _ = span!("multi_attr_span", multi.a, multi.b, multi.c, multi.d_e);

    let spans = exporter.get_finished_spans().expect("spans available");
    guard.shutdown().expect("shutdown succeeds");

    // Dotted key attribute
    let span = find_span(&spans, "dotted_attr_span");
    let kv = find_attr(span, "dotted.key");
    assert!(matches!(&kv.value, opentelemetry::Value::String(s) if s.as_str() == "value"));

    // Int attribute
    let span = find_span(&spans, "int_attr_span");
    let kv = find_attr(span, "int_val");
    assert!(matches!(&kv.value, opentelemetry::Value::I64(v) if *v == 42));

    // Bool attribute
    let span = find_span(&spans, "bool_attr_span");
    let kv = find_attr(span, "bool_val");
    assert!(matches!(&kv.value, opentelemetry::Value::Bool(v) if *v));

    // Multi attributes
    let span = find_span(&spans, "multi_attr_span");
    let kv = find_attr(span, "multi.a");
    assert!(matches!(&kv.value, opentelemetry::Value::I64(v) if *v == 1));
    let kv = find_attr(span, "multi.b");
    assert!(matches!(&kv.value, opentelemetry::Value::String(s) if s.as_str() == "two"));
    let kv = find_attr(span, "multi.c");
    assert!(matches!(&kv.value, opentelemetry::Value::Bool(v) if !*v));
    let kv = find_attr(span, "multi.d_e");
    assert!(matches!(&kv.value, opentelemetry::Value::I64(v) if *v == 3));
}
