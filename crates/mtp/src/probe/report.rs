//! The probe's output: fixed labels and numbers.

use std::fmt::Write;
use std::time::Duration;

use commander_core::UsbError;

use super::answers::{Dataset, only_ours};
use super::cleaning::{cleaned_device_info, cleaned_storage_info};
use crate::error::MtpError;

/// What a line may hold: no variant takes a `String`, so no text of a phone can be printed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Value {
    Count(u64),
    Code(u16),
    Yes(bool),
    Millis(u64),
    BytesPerSecond(u64),
    Percent(u64),
    /// Minutes, perhaps fewer than none.
    Minutes(i64),
    Word(&'static str),
}

impl Value {
    pub(crate) fn count(count: usize) -> Self {
        Self::Count(u64::try_from(count).unwrap_or(u64::MAX))
    }

    pub(crate) fn time(time: Duration) -> Self {
        Self::Millis(u64::try_from(time.as_millis()).unwrap_or(u64::MAX))
    }

    pub(crate) fn speed(bytes: u64, time: Duration) -> Self {
        let per_second = u128::from(bytes) * 1_000_000_000 / time.as_nanos().max(1);
        Self::BytesPerSecond(u64::try_from(per_second).unwrap_or(u64::MAX))
    }

    /// What went wrong: the phone's code, or our own word.
    pub(crate) fn error(error: MtpError) -> Self {
        match error {
            MtpError::Refused { code } => Self::Code(code),
            MtpError::Malformed => Self::Word("malformed"),
            MtpError::Cancelled => Self::Word("stopped"),
            MtpError::SourceEnded => Self::Word("the source ended"),
            MtpError::Link(UsbError::Busy) => Self::Word("busy"),
            MtpError::Link(UsbError::Gone) => Self::Word("gone"),
            MtpError::Link(UsbError::TimedOut) => Self::Word("timed out"),
            MtpError::Link(UsbError::Stalled) => Self::Word("stalled"),
            MtpError::Link(UsbError::Failed) => Self::Word("failed"),
        }
    }

    fn text(self) -> String {
        match self {
            Self::Count(count) => count.to_string(),
            Self::Code(code) => format!("{code:#06x}"),
            Self::Yes(yes) => if yes { "yes" } else { "no" }.to_owned(),
            Self::Millis(millis) => format!("{millis} ms"),
            Self::BytesPerSecond(bytes) => format!("{}.{} MB/s", bytes / 1_000_000, bytes / 100_000 % 10),
            Self::Percent(percent) => format!("{percent} %"),
            Self::Minutes(minutes) => format!("{minutes} min"),
            Self::Word(word) => word.to_owned(),
        }
    }
}

/// The lines said, each shown as soon as it is said: the person at the phone acts on them.
pub(crate) struct Report {
    lines: Vec<String>,
    show: fn(&str),
}

impl Report {
    pub(crate) fn new(show: fn(&str)) -> Self {
        Self { lines: Vec::new(), show }
    }

    pub(crate) fn say(&mut self, label: &'static str, values: &[Value]) {
        let values: Vec<String> = values.iter().map(|value| value.text()).collect();
        self.add(if values.is_empty() { label.to_owned() } else { format!("{label}: {}", values.join(", ")) });
    }

    /// The device info as hex, cleaned here, so nothing else can be given to be printed.
    pub(crate) fn device_info(&mut self, bytes: &[u8]) {
        self.hex("device info, cleaned", cleaned_device_info(bytes));
    }

    /// The storage info as hex, cleaned here.
    pub(crate) fn storage_info(&mut self, bytes: &[u8]) {
        self.hex("storage info, cleaned", cleaned_storage_info(bytes));
    }

    /// A dataset about the probe's own objects as hex; one that holds any text but `ours` and dates is not shown.
    pub(crate) fn own_dataset(&mut self, label: &'static str, dataset: Dataset, bytes: &[u8], ours: &[&str]) {
        self.hex(label, only_ours(dataset, bytes, ours));
    }

    pub(crate) fn lines(&self) -> &[String] {
        &self.lines
    }

    /// One that cannot be cleaned is said so, and none of it is shown.
    fn hex(&mut self, label: &'static str, cleaned: Result<Vec<u8>, MtpError>) {
        let bytes = match cleaned {
            Ok(bytes) => bytes,
            Err(error) => return self.say(label, &[Value::error(error)]),
        };
        self.say(label, &[Value::count(bytes.len())]);
        for row in bytes.chunks(16) {
            let mut line = String::from(" ");
            for byte in row {
                // Writing to a `String` never fails.
                let _ = write!(line, " {byte:02X}");
            }
            self.add(line);
        }
    }

    fn add(&mut self, line: String) {
        (self.show)(&line);
        self.lines.push(line);
    }
}

#[cfg(test)]
mod tests {
    mod negative {
        use commander_testing::hex_fixture;

        use crate::probe::answers::Dataset;
        use crate::probe::report::Report;

        #[test]
        fn a_dataset_with_a_name_that_is_not_ours_is_said_and_not_shown() {
            let mut report = Report::new(|_| {});
            report.own_dataset("info", Dataset::ObjectInfo, &hex_fixture("data-object-info").unwrap(), &["b.jpg"]);

            assert_eq!(report.lines(), ["info: malformed"]);
        }
    }

    mod positive {
        use std::time::Duration;

        use crate::probe::answers::Dataset;
        use crate::probe::report::{Report, Value};

        #[test]
        fn a_dataset_of_ours_is_shown_as_hex() {
            let mut report = Report::new(|_| {});
            report.own_dataset("handles", Dataset::Handles, &[1, 0, 0, 0, 0xAB, 0, 0, 0], &[]);

            assert_eq!(report.lines(), ["handles: 8", "  01 00 00 00 AB 00 00 00"]);
        }

        #[test]
        fn a_line_is_its_label_and_its_values() {
            let mut report = Report::new(|_| {});
            report.say("plain", &[]);
            report.say("all", &[Value::Count(3), Value::Code(0x2001), Value::Yes(true), Value::Yes(false)]);
            report.say("more", &[Value::Millis(7), Value::Percent(40), Value::Word("busy")]);
            report.say("off", &[Value::Minutes(-60)]);
            report.say("speed", &[Value::speed(25_600_000, Duration::from_secs(2)), Value::speed(1, Duration::ZERO)]);

            assert_eq!(
                report.lines(),
                [
                    "plain",
                    "all: 3, 0x2001, yes, no",
                    "more: 7 ms, 40 %, busy",
                    "off: -60 min",
                    "speed: 12.8 MB/s, 1000.0 MB/s"
                ]
            );
        }
    }
}
