//! SQL 语句日志：接管 sqlx 通过 tracing 发出的事件，写入统一的文件日志。
//!
//! 默认不注册订阅者，平时零开销；设置 `NAS_LOG_SQL=1` 后才接管，
//! 由全局级别过滤配合连接层配置决定实际输出量。
//!
//! 只记录语句模板、影响行数与耗时，不含绑定参数——sqlx 不对外暴露参数值。

use std::fmt;

use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Metadata, Subscriber};

/// sqlx 输出语句事件使用的 target。
const SQL_TARGET: &str = "sqlx::query";

/// 按环境变量决定是否接管 SQL 日志；未开启时直接返回，避免任何额外开销。
pub fn init() {
    if !crate::logger::sql_enabled() {
        return;
    }

    // 全局订阅者只能设置一次；失败说明已有其它订阅者，保持原样即可。
    let _ = tracing::subscriber::set_global_default(SqlSubscriber);
}

struct SqlSubscriber;

impl Subscriber for SqlSubscriber {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.target() == SQL_TARGET
    }

    fn new_span(&self, _: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }

    fn record(&self, _: &Id, _: &Record<'_>) {}

    fn record_follows_from(&self, _: &Id, _: &Id) {}

    fn event(&self, event: &Event<'_>) {
        let mut fields = SqlFields::default();
        event.record(&mut fields);

        let line = fields.render();
        if line.is_empty() {
            return;
        }

        // 慢查询由 sqlx 单独以更高级别发出，带上标记便于在日志里一眼筛出。
        if fields.slow {
            crate::logger::warn("数据库", format!("慢查询 {line}"));
        } else {
            crate::logger::debug("数据库", line);
        }
    }

    fn enter(&self, _: &Id) {}

    fn exit(&self, _: &Id) {}
}

/// 收集 sqlx 事件里的字段。sqlx 的语句可能分多行，渲染时压成一行便于检索。
#[derive(Default)]
struct SqlFields {
    /// 完整语句模板；sqlx 只在摘要不足以表达时才填充。
    statement: String,
    /// 语句摘要（前几个词），作为 statement 的兜底。
    message: String,
    rows: String,
    elapsed: String,
    slow: bool,
}

impl SqlFields {
    fn render(&self) -> String {
        let sql = if self.statement.is_empty() {
            self.message.as_str()
        } else {
            self.statement.as_str()
        };
        if sql.is_empty() {
            return String::new();
        }

        let mut line = sql.to_string();
        for part in [&self.rows, &self.elapsed] {
            if !part.is_empty() {
                line.push_str(" · ");
                line.push_str(part);
            }
        }
        line
    }
}

impl Visit for SqlFields {
    fn record_str(&mut self, field: &Field, value: &str) {
        match field.name() {
            "db.statement" => self.statement = squeeze(value),
            "message" => self.message = value.to_string(),
            _ => {}
        }
    }

    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        match field.name() {
            "db.statement" => self.statement = squeeze(&format!("{value:?}")),
            "message" => self.message = format!("{value:?}"),
            "elapsed" => self.elapsed = format!("{value:?}"),
            "slow_threshold" => self.slow = true,
            _ => {}
        }
    }

    fn record_u64(&mut self, field: &Field, value: u64) {
        match field.name() {
            "rows_affected" if value > 0 => self.rows = format!("{value} 行受影响"),
            "rows_returned" if value > 0 => self.rows = format!("{value} 行"),
            _ => {}
        }
    }
}

/// 把多行 SQL 压成单行，日志按行写入与检索都更可靠。
fn squeeze(sql: &str) -> String {
    sql.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::{SQL_TARGET, SqlFields, SqlSubscriber, squeeze};

    #[test]
    fn only_sqlx_events_are_accepted() {
        tracing::subscriber::with_default(SqlSubscriber, || {
            assert!(tracing::enabled!(
                target: SQL_TARGET,
                tracing::Level::DEBUG
            ));
            assert!(!tracing::enabled!(
                target: "nas::other",
                tracing::Level::DEBUG
            ));
        });
    }

    #[test]
    fn squeeze_collapses_multiline_sql() {
        assert_eq!(
            squeeze("SELECT *\n  FROM nas_log_file\n WHERE id = ?"),
            "SELECT * FROM nas_log_file WHERE id = ?"
        );
    }

    /// 按 sqlx 的字段布局发一个事件，确认字段名与渲染结果对得上。
    #[test]
    fn renders_sqlx_event_fields() {
        use std::sync::{Arc, Mutex};

        struct Capture(Arc<Mutex<String>>);

        impl tracing::Subscriber for Capture {
            fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
                true
            }
            fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
                tracing::span::Id::from_u64(1)
            }
            fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}
            fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}
            fn event(&self, event: &tracing::Event<'_>) {
                let mut fields = SqlFields::default();
                event.record(&mut fields);
                *self.0.lock().expect("捕获锁可用") = fields.render();
            }
            fn enter(&self, _: &tracing::span::Id) {}
            fn exit(&self, _: &tracing::span::Id) {}
        }

        let sink = Arc::new(Mutex::new(String::new()));
        let capture = Capture(sink.clone());
        let elapsed = std::time::Duration::from_millis(3);
        tracing::subscriber::with_default(capture, || {
            tracing::event!(
                target: SQL_TARGET,
                tracing::Level::DEBUG,
                message = "SELECT * FROM t",
                db.statement = "SELECT * FROM t\n WHERE id = ?",
                rows_affected = 2u64,
                ?elapsed,
            );
        });

        let line = sink.lock().expect("捕获锁可用").clone();
        assert!(line.contains("SELECT * FROM t WHERE id = ?"), "实际：{line}");
        assert!(line.contains("2 行受影响"), "实际：{line}");
        assert!(line.contains("3ms"), "实际：{line}");
    }
}
