//! Clocks and UTC timestamps shared by bookmarks, reports, media and outputs.
//!
//! The shapes differ on purpose: a media clock zero-pads minutes under an
//! hour, an elapsed clock does not, and a bookmark clock keeps milliseconds.
//! UTC text matches the glib `DateTime` format these views used, including
//! its refusal of years outside 1..=9999.

use std::time::Duration;

use crate::fl;
use crate::infra::i18n::LANGUAGE_LOADER;

/// `[h:]mm:ss` for a media cursor, with minutes zero-padded under an hour.
pub(crate) fn media_clock(ms: i64) -> String {
    let seconds = ms / 1000;
    if seconds >= 3600 {
        format!(
            "{}:{:02}:{:02}",
            seconds / 3600,
            seconds / 60 % 60,
            seconds % 60
        )
    } else {
        format!("{:02}:{:02}", seconds / 60, seconds % 60)
    }
}

/// `[h:]m:ss` for a stream or recording that is currently active.
pub(crate) fn elapsed_clock(elapsed: Duration) -> String {
    let elapsed = elapsed.as_secs();
    let hours = elapsed / 3600;
    let minutes = (elapsed % 3600) / 60;
    let seconds = elapsed % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// `h:mm:ss.mmm` for a bookmark's recording or session offset.
pub(crate) fn precise_clock(ms: u64) -> String {
    let seconds = ms / 1000;
    format!(
        "{}:{:02}:{:02}.{:03}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60,
        ms % 1000
    )
}

/// `YYYY-MM-DD HH:MM:SS UTC` for a unix millisecond timestamp.
///
/// Out-of-range values use the same unavailable label glib `DateTime` used
/// when it refused the instant.
pub(crate) fn utc_timestamp(unix_ms: u64) -> String {
    let Some(seconds) = i64::try_from(unix_ms / 1_000).ok() else {
        return unavailable();
    };
    let Some(parts) = civil_utc(seconds) else {
        return unavailable();
    };
    let (year, month, day, hour, minute, second) = parts;
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02} UTC")
}

/// The catalog sentence for a missing clock, scene name, or alert input.
pub(crate) fn unavailable() -> String {
    fl!(LANGUAGE_LOADER, "media-time-unavailable")
}

/// Proleptic Gregorian date for a unix second, or `None` outside years 1..=9999.
///
/// glib `DateTime` refuses that range. The conversion is Howard Hinnant's
/// `civil_from_days`, shifted so day 0 is 1970-01-01.
fn civil_utc(seconds: i64) -> Option<(i64, u32, u32, u32, u32, u32)> {
    let days = seconds.div_euclid(86_400);
    let tod = seconds.rem_euclid(86_400);
    let z = days + 719_468;
    let era = (if z >= 0 { z } else { z - 146_096 }) / 146_097;
    let doe = u64::try_from(z - era * 146_097).ok()?;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let mut year = i64::try_from(yoe).ok()? + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    if month <= 2 {
        year += 1;
    }
    if !(1..=9999).contains(&year) {
        return None;
    }
    Some((
        year,
        u32::try_from(month).ok()?,
        u32::try_from(day).ok()?,
        u32::try_from(tod / 3600).ok()?,
        u32::try_from((tod % 3600) / 60).ok()?,
        u32::try_from(tod % 60).ok()?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_clock_pads_minutes_under_an_hour() {
        assert_eq!(media_clock(0), "00:00");
        assert_eq!(media_clock(59_000), "00:59");
        assert_eq!(media_clock(3_600_000), "1:00:00");
        assert_eq!(media_clock(3_661_999), "1:01:01");
        assert_eq!(media_clock(i64::MAX), "2562047788015:12:55");
    }

    #[test]
    fn elapsed_clock_leaves_minutes_unpadded_under_an_hour() {
        assert_eq!(elapsed_clock(Duration::ZERO), "0:00");
        assert_eq!(elapsed_clock(Duration::from_secs(59)), "0:59");
        assert_eq!(elapsed_clock(Duration::from_secs(3_600)), "1:00:00");
        assert_eq!(
            elapsed_clock(Duration::from_secs(u64::MAX)),
            "5124095576030431:00:15"
        );
    }

    #[test]
    fn precise_clock_keeps_milliseconds() {
        assert_eq!(precise_clock(0), "0:00:00.000");
        assert_eq!(precise_clock(59_000), "0:00:59.000");
        assert_eq!(precise_clock(3_600_000), "1:00:00.000");
        assert_eq!(precise_clock(u64::MAX), "5124095576030:25:51.615");
    }

    #[test]
    fn utc_timestamp_matches_the_glib_range() {
        assert_eq!(utc_timestamp(0), "1970-01-01 00:00:00 UTC");
        assert_eq!(utc_timestamp(59_000), "1970-01-01 00:00:59 UTC");
        assert_eq!(utc_timestamp(3_600_000), "1970-01-01 01:00:00 UTC");
        assert_eq!(utc_timestamp(1_700_000_000_000), "2023-11-14 22:13:20 UTC");
        assert_eq!(
            utc_timestamp(253_402_300_799_000),
            "9999-12-31 23:59:59 UTC"
        );
        assert_eq!(utc_timestamp(253_402_300_800_000), "Unavailable");
        assert_eq!(utc_timestamp(u64::MAX), "Unavailable");
    }
}
