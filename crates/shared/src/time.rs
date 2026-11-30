use chrono::{DateTime, NaiveDate, NaiveDateTime, SecondsFormat, Utc};
use rusqlite::types::ValueRef;

pub fn now_rfc3339() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Millis, false)
}

pub fn parse_sqlite_datetime(val: &ValueRef<'_>) -> Option<DateTime<Utc>> {
    match val {
        ValueRef::Integer(value) => DateTime::from_timestamp_millis(*value),
        ValueRef::Text(bytes) => {
            let value = std::str::from_utf8(bytes).ok()?;
            if let Ok(parsed) = DateTime::parse_from_rfc3339(value) {
                return Some(parsed.with_timezone(&Utc));
            }
            if let Ok(parsed) = NaiveDateTime::parse_from_str(value, "%Y-%m-%d %H:%M:%S%.f") {
                return Some(parsed.and_utc());
            }
            NaiveDate::parse_from_str(value, "%Y-%m-%d")
                .ok()?
                .and_hms_opt(0, 0, 0)
                .map(|parsed| parsed.and_utc())
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use chrono::{TimeZone, Timelike, Utc};
    use rusqlite::types::ValueRef;

    use super::{now_rfc3339, parse_sqlite_datetime};

    #[test]
    fn parses_supported_sqlite_datetimes() {
        let rfc3339 = parse_sqlite_datetime(&ValueRef::Text(b"2026-07-20T01:22:00.501+00:00"))
            .expect("RFC3339 timestamp");
        assert_eq!(rfc3339.nanosecond(), 501_000_000);

        let current_timestamp =
            parse_sqlite_datetime(&ValueRef::Text(b"2026-07-29 15:19:09")).unwrap();
        assert_eq!(
            current_timestamp,
            Utc.with_ymd_and_hms(2026, 7, 29, 15, 19, 9).unwrap()
        );

        let date = parse_sqlite_datetime(&ValueRef::Text(b"2026-07-07")).unwrap();
        assert_eq!(date, Utc.with_ymd_and_hms(2026, 7, 7, 0, 0, 0).unwrap());

        let unix_ms = parse_sqlite_datetime(&ValueRef::Integer(1_753_000_000_000)).unwrap();
        assert_eq!(unix_ms.timestamp_millis(), 1_753_000_000_000);
        assert!(parse_sqlite_datetime(&ValueRef::Null).is_none());
    }

    #[test]
    fn formats_current_time_with_milliseconds_and_utc_offset() {
        let now = now_rfc3339();
        assert!(now.ends_with("+00:00"));
        assert_eq!(now.len(), 29);
    }
}
