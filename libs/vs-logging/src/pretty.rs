//! Human-readable console formatting. The file layer uses tracing's own formatter.
//!
//! The scope names the innermost event span, or the last two components of the
//! event target when there is no span. Normal events put structured fields after
//! the message; errors put the message, fields, and guidance on separate lines.
//! On errors, use `hint` or `guidance` for text that helps the reader act.
//!
//! ```text
//! [INFO ] session // Client connected (peer=127.0.0.1)
//! [ERROR] session
//!         │ Request timed out
//!         │ hint: Check the service address
//!         └─
//! ```
//!
//! The subscriber decides whether badges may use ANSI color. Newlines in event
//! text are indented; other control characters are escaped so event content
//! cannot inject terminal control sequences.

use std::fmt::{self, Write};

use tracing::field::{Field, Visit};
use tracing::{Event, Level, Subscriber};
#[cfg(feature = "log")]
use tracing_log::NormalizeEvent;
use tracing_subscriber::fmt::format::Writer;
use tracing_subscriber::fmt::{FmtContext, FormatEvent, FormatFields};
use tracing_subscriber::registry::LookupSpan;

pub(crate) struct PrettyFormat;

impl<S, N> FormatEvent<S, N> for PrettyFormat
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    N: for<'a> FormatFields<'a> + 'static,
{
    fn format_event(
        &self,
        ctx: &FmtContext<'_, S, N>,
        mut writer: Writer<'_>,
        event: &Event<'_>,
    ) -> fmt::Result {
        #[cfg(feature = "log")]
        let normalized = event.normalized_metadata();
        #[cfg(not(feature = "log"))]
        let normalized = None;
        let metadata = normalized.as_ref().unwrap_or_else(|| event.metadata());
        let level = *metadata.level();
        let scope = match ctx.event_scope().and_then(|mut spans| spans.next()) {
            Some(span) => span.name(),
            None => short_target(metadata.target()),
        };

        write_badge(&mut writer, level)?;
        let mut output = ConsoleWriter(writer);
        output.write_str(scope)?;
        let error = level == Level::ERROR;
        output.write_str(if error { "\n" } else { " // " })?;

        let mut fields = EventFields {
            output,
            error,
            bridged: normalized.is_some(),
            has_message: false,
            extras: String::new(),
            guidance: String::new(),
            result: Ok(()),
        };
        event.record(&mut fields);
        fields.finish()
    }
}

fn short_target(target: &str) -> &str {
    match target.rmatch_indices("::").nth(1) {
        Some((index, _)) => &target[index + 2..],
        None => target,
    }
}

fn write_badge(writer: &mut Writer<'_>, level: Level) -> fmt::Result {
    let (color, reset) = if writer.has_ansi_escapes() {
        let color = match level {
            Level::ERROR => "\x1b[1;31m",
            Level::WARN => "\x1b[33m",
            Level::INFO => "\x1b[32m",
            Level::DEBUG => "\x1b[36m",
            Level::TRACE => "\x1b[2m",
        };
        (color, "\x1b[0m")
    } else {
        ("", "")
    };
    write!(writer, "{color}[{:<5}]{reset} ", level.as_str())
}

// Custom FormatEvent implementations bypass the default field formatter's ANSI guard.
// Keep continuation lines distinct from new events, including inside Display/Debug values.
struct ConsoleWriter<'a>(Writer<'a>);

impl Write for ConsoleWriter<'_> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let mut start = 0;
        for (index, ch) in text.match_indices(char::is_control) {
            self.0.write_str(&text[start..index])?;
            start = index + ch.len();
            match ch {
                "\n" => self.0.write_str("\n        │ ")?,
                "\r" if text[start..].starts_with('\n') => (),
                _ => write!(self.0, "{}", ch.escape_debug())?,
            }
        }
        self.0.write_str(&text[start..])
    }
}

// Stream the message and defer only the groups that follow it. The event may record
// fields before an explicit `message`, or omit the message entirely.
struct EventFields<'a> {
    output: ConsoleWriter<'a>,
    error: bool,
    bridged: bool,
    has_message: bool,
    extras: String,
    guidance: String,
    result: fmt::Result,
}

impl EventFields<'_> {
    fn record(&mut self, name: &str, value: fmt::Arguments<'_>) {
        if self.result.is_err() {
            return;
        }
        self.result = match name {
            "message" => {
                self.has_message = true;
                self.output.write_fmt(value)
            }
            "hint" | "guidance" if self.error => {
                if !self.guidance.is_empty() {
                    self.guidance.push('\n');
                }
                write!(self.guidance, "{name}: {value}")
            }
            _ if self.bridged && name.starts_with("log.") => Ok(()),
            _ => {
                if !self.extras.is_empty() {
                    self.extras.push_str(", ");
                }
                write!(self.extras, "{name}={value}")
            }
        };
    }

    fn finish(mut self) -> fmt::Result {
        self.result?;
        if !self.extras.is_empty() {
            match (self.has_message, self.error) {
                (false, _) => self.output.write_str(&self.extras)?,
                (true, true) => write!(self.output, "\n{}", self.extras)?,
                (true, false) => write!(self.output, " ({})", self.extras)?,
            }
        }
        if !self.guidance.is_empty() {
            if self.has_message || !self.extras.is_empty() {
                self.output.write_char('\n')?;
            }
            self.output.write_str(&self.guidance)?;
        }
        let ending = if self.error {
            "\n        └─\n"
        } else {
            "\n"
        };
        self.output.0.write_str(ending)
    }
}

impl Visit for EventFields<'_> {
    fn record_str(&mut self, field: &Field, value: &str) {
        self.record(field.name(), format_args!("{value}"));
    }

    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        self.record(field.name(), format_args!("{value:?}"));
    }
}
