use std::io::Write;
use std::sync::mpsc as std_mpsc;
use std::sync::OnceLock;

use anyhow::Context;
use notify::{RecommendedWatcher, Watcher};
use parking_lot::Mutex;
use tracing::{Level, Subscriber};
use tracing_appender::{
    non_blocking::WorkerGuard,
    rolling::{RollingFileAppender, Rotation},
};
use tracing_subscriber::{
    filter::{filter_fn, FilterExt, Targets},
    fmt::{layer, time::LocalTime},
    layer::SubscriberExt,
    registry::LookupSpan,
    util::SubscriberInitExt,
    Layer, Registry,
};

use crate::config::ConfigStore;
use crate::context::{AppContext, AppPaths, EventBus};
use crate::events::{CoreEvent, LogEvent};

struct LogEventWriter {
    events: EventBus,
}

impl Write for LogEventWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let log_string = String::from_utf8_lossy(buf);
        match serde_json::from_str::<LogEvent>(&log_string) {
            Ok(log_event) => self.events.emit(CoreEvent::Log(log_event)),
            Err(err) => {
                let log_string = log_string.to_string();
                let err_msg = err.to_string();
                tracing::error!(log_string, err_msg, "将日志字符串解析为LogEvent失败");
            }
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

type BoxedLayer = Box<dyn Layer<Registry> + Send + Sync>;
type FileLayerHandle = tracing_subscriber::reload::Handle<BoxedLayer, Registry>;

struct LoggerState {
    paths: AppPaths,
    config: ConfigStore,
    guard: Mutex<Option<WorkerGuard>>,
    reload_handle: FileLayerHandle,
}

static STATE: OnceLock<LoggerState> = OnceLock::new();

pub fn init(app: &AppContext) -> anyhow::Result<()> {
    let lib_module_path = module_path!();
    let lib_target = lib_module_path.split("::").next().context(format!(
        "解析lib_target失败: lib_module_path={lib_module_path}"
    ))?;
    let target_filter = Targets::new().with_target(lib_target, Level::TRACE);

    let (file_layer, guard): (BoxedLayer, Option<WorkerGuard>) =
        create_file_layer(app.paths(), app.config())?;
    let (reloadable_file_layer, reload_handle) = tracing_subscriber::reload::Layer::new(file_layer);

    let console_layer = layer()
        .with_writer(std::io::stdout)
        .with_timer(LocalTime::rfc_3339())
        .with_file(true)
        .with_line_number(true)
        .with_filter(target_filter.clone());

    let log_event_writer = std::sync::Mutex::new(LogEventWriter {
        events: app.events().clone(),
    });
    let log_event_layer = layer()
        .with_writer(log_event_writer)
        .with_timer(LocalTime::rfc_3339())
        .with_file(true)
        .with_line_number(true)
        .json()
        .with_filter(target_filter.clone().and(filter_fn(|metadata| {
            metadata.module_path() != Some(lib_module_path)
        })));

    Registry::default()
        .with(reloadable_file_layer)
        .with(console_layer)
        .with(log_event_layer)
        .init();

    let paths = app.paths().clone();
    STATE.set(LoggerState {
        paths,
        config: app.config().clone(),
        guard: Mutex::new(guard),
        reload_handle,
    }).map_err(|_| anyhow::anyhow!("日志系统重复初始化"))?;

    {
        let paths = app.paths().clone();
        std::thread::spawn(move || file_log_watcher(&paths));
    }

    Ok(())
}

pub fn reload_file_logger() -> anyhow::Result<()> {
    let state = STATE.get().context("日志系统未初始化")?;
    let (file_layer, guard): (BoxedLayer, Option<WorkerGuard>) =
        create_file_layer(&state.paths, &state.config)?;
    state.reload_handle.reload(file_layer).context("重载文件日志层失败")?;
    *state.guard.lock() = guard;
    Ok(())
}

pub fn disable_file_logger() -> anyhow::Result<()> {
    let state = STATE.get().context("日志系统未初始化")?;
    if let Some(guard) = state.guard.lock().take() {
        drop(guard);
    }
    Ok(())
}

fn create_file_layer<S>(
    paths: &AppPaths,
    config: &ConfigStore,
) -> anyhow::Result<(Box<dyn Layer<S> + Send + Sync>, Option<WorkerGuard>)>
where
    S: Subscriber + for<'a> LookupSpan<'a>,
{
    if !config.read().enable_file_logger {
        let sink_layer = layer()
            .with_writer(std::io::sink)
            .with_timer(LocalTime::rfc_3339())
            .with_ansi(false)
            .with_file(true)
            .with_line_number(true);
        return Ok((Box::new(sink_layer), None));
    }

    let logs_dir = logs_dir(paths)?;
    let file_appender = RollingFileAppender::builder()
        .filename_prefix("picadowner")
        .filename_suffix("log")
        .rotation(Rotation::DAILY)
        .build(&logs_dir)
        .context("创建RollingFileAppender失败")?;
    let (non_blocking_appender, guard) = tracing_appender::non_blocking(file_appender);
    let file_layer = layer()
        .with_writer(non_blocking_appender)
        .with_timer(LocalTime::rfc_3339())
        .with_ansi(false)
        .with_file(true)
        .with_line_number(true);
    Ok((Box::new(file_layer), Some(guard)))
}

fn file_log_watcher(paths: &AppPaths) {
    let (sender, receiver) = std_mpsc::channel();

    let event_handler = move |res: notify::Result<notify::Event>| {
        if let Err(err) = sender.send(res) {
            tracing::error!(%err, "发送日志文件watcher事件失败");
        }
    };

    let Ok(mut watcher) = RecommendedWatcher::new(event_handler, notify::Config::default()) else {
        tracing::error!("创建日志文件watcher失败");
        return;
    };

    let logs_dir = logs_dir(paths).unwrap_or_else(|err| {
        tracing::error!(message = err.to_string(), "日志文件watcher获取日志目录失败");
        paths.data_dir.clone()
    });

    if let Err(err) = std::fs::create_dir_all(&logs_dir) {
        tracing::error!(message = err.to_string(), "创建日志目录失败");
        return;
    }

    if let Err(err) = watcher.watch(&logs_dir, notify::RecursiveMode::NonRecursive) {
        tracing::error!(message = err.to_string(), "日志文件watcher监听日志目录失败");
        return;
    }

    while let Ok(res) = receiver.recv() {
        match res {
            Ok(event) if matches!(event.kind, notify::EventKind::Remove(_)) => {
                if let Err(err) = reload_file_logger() {
                    tracing::error!(message = err.to_string(), "重置日志文件失败");
                }
            }
            Ok(_) => {}
            Err(err) => tracing::error!(message = err.to_string(), "日志文件watcher事件失败"),
        }
    }
}

pub fn logs_dir(paths: &AppPaths) -> anyhow::Result<std::path::PathBuf> {
    Ok(paths.logs_dir())
}
