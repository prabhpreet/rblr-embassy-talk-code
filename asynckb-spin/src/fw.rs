use tracing::{Level, event};

use std::fs::File;
use std::sync::{Once, OnceLock};
use tracing_perfetto_sdk_layer::NativeLayer;
use tracing_subscriber::layer::SubscriberExt;

// --- lazy init plumbing ---

static INIT_ONCE: Once = Once::new();
static INIT_RESULT: OnceLock<Result<(), &'static str>> = OnceLock::new();

fn ensure_tracing() {
    // Prevent races and re-entrancy; run init only once.
    INIT_ONCE.call_once(|| {
        // IMPORTANT: do not use any `tracing::` macros in here to avoid recursion.
        let res = (|| -> Result<(), &'static str> {
            // Minimal config; adjust sizes and data sources as needed.
            let cfg = tracing_perfetto_sdk_schema::TraceConfig {
                buffers: vec![tracing_perfetto_sdk_schema::trace_config::BufferConfig {
                    size_kb: Some(1024),
                    ..Default::default()
                }],
                data_sources: vec![tracing_perfetto_sdk_schema::trace_config::DataSource {
                    config: Some(tracing_perfetto_sdk_schema::DataSourceConfig {
                        name: Some("rust_tracing".into()),
                        ..Default::default()
                    }),
                    ..Default::default()
                }],
                ..Default::default()
            };

            let out = File::create("embassy.perfetto.pftrace").map_err(|_| "file_create_failed")?;
            let layer = NativeLayer::from_config(cfg, out)
                .build()
                .map_err(|_| "layer_build_failed")?;
            let subscriber = tracing_subscriber::registry().with(layer);

            tracing::subscriber::set_global_default(subscriber).map_err(|_| "set_global_failed")?;
            Ok(())
        })();

        let _ = INIT_RESULT.set(res);
    });

    // Optional: observe failure (don’t log with `tracing`—might recurse if init failed).
    if let Some(Err(_why)) = INIT_RESULT.get() {
        // You could fall back to stderr here if you like.
    }
}

// --- embassy trace hooks wired to tracing ---

use core::cell::RefCell;
use std::collections::HashMap;
use tracing::{Span, info_span};

thread_local! {
    static TASK_RUN_SPANS: RefCell<HashMap<u32, Span>> = RefCell::new(HashMap::new());
}

#[unsafe(no_mangle)]
fn _embassy_trace_poll_start(_executor_id: u32) {
    ensure_tracing();
    //event!(Level::TRACE, state = "sched_begin");
}

#[unsafe(no_mangle)]
fn _embassy_trace_executor_idle(_executor_id: u32) {
    ensure_tracing();
    //event!(Level::TRACE, state = "idle");
}

#[unsafe(no_mangle)]
fn _embassy_trace_task_new(_executor_id: u32, task_id: u32) {
    ensure_tracing();
    event!(Level::DEBUG, task_id, state = "spawned");
}

#[unsafe(no_mangle)]
fn _embassy_trace_task_end(_executor_id: u32, task_id: u32) {
    ensure_tracing();
    event!(Level::DEBUG, task_id, state = "ended");
}

#[unsafe(no_mangle)]
fn _embassy_trace_task_exec_begin(_executor_id: u32, task_id: u32) {
    ensure_tracing();
    event!(Level::TRACE, task_id, state = "running");
}

#[unsafe(no_mangle)]
fn _embassy_trace_task_exec_end(_executor_id: u32, task_id: u32) {
    ensure_tracing();
    event!(Level::TRACE, task_id, state = "post_poll");
}

#[unsafe(no_mangle)]
fn _embassy_trace_task_ready_begin(_executor_id: u32, task_id: u32) {
    ensure_tracing();
    event!(Level::TRACE, task_id, state = "woken");
}
