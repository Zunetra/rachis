use std::time::Duration;

use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool};

use crate::jobs::{EnqueueError, JobOptions, enqueue};

/// The table schedules need, next to the one in [`JOBS_SQL`](crate::JOBS_SQL). Copy it into your own migration.
pub const SCHEDULES_SQL: &str = include_str!("../sql/schedules.sql");

const SHORTEST_INTERVAL: Duration = Duration::from_secs(1);

// === Schedule

/// When a repeating job runs. Pass it to [`Worker::schedule`](crate::Worker::schedule).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schedule {
    cadence: Cadence,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Cadence {
    Every(Duration),
    AtLocalTime { weekday: Option<Weekday>, hour: u8, minute: u8, time_zone: String },
}

/// A day of the week, for [`Schedule::weekly`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Weekday {
    Monday = 1,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

/// The hour or minute does not exist on a clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("{hour}:{minute} is not a time of day")]
pub struct InvalidTime {
    /// The hour that was given.
    pub hour: u8,
    /// The minute that was given.
    pub minute: u8,
}

/// The payload of a scheduled job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduledRun {
    /// Unix seconds when this run was due, which can be earlier than when it started.
    pub scheduled_for: i64,
}

impl Schedule {
    /// Runs once per `interval`, starting one interval from now. The shortest interval is a second.
    pub fn every(interval: Duration) -> Self {
        return Schedule { cadence: Cadence::Every(interval.max(SHORTEST_INTERVAL)) };
    }

    /// Runs every day at this time in `time_zone`, such as `Africa/Lagos`.
    ///
    /// Postgres checks the time zone when the worker starts. An unknown one is logged as an error and never runs.
    pub fn daily(hour: u8, minute: u8, time_zone: impl Into<String>) -> Result<Self, InvalidTime> {
        return Schedule::at_local_time(None, hour, minute, time_zone.into());
    }

    /// Runs every week on `weekday` at this time in `time_zone`. See [`daily`](Schedule::daily).
    pub fn weekly(weekday: Weekday, hour: u8, minute: u8, time_zone: impl Into<String>) -> Result<Self, InvalidTime> {
        return Schedule::at_local_time(Some(weekday), hour, minute, time_zone.into());
    }

    fn at_local_time(weekday: Option<Weekday>, hour: u8, minute: u8, time_zone: String) -> Result<Self, InvalidTime> {
        if hour > 23 || minute > 59 {
            return Err(InvalidTime { hour, minute });
        }
        return Ok(Schedule { cadence: Cadence::AtLocalTime { weekday, hour, minute, time_zone } });
    }

    // Stored in the table and compared there, so changing this text moves every schedule already running.
    fn stored_cadence(&self) -> String {
        return match &self.cadence {
            Cadence::Every(interval) => format!("every {}s", interval.as_secs_f64()),
            Cadence::AtLocalTime { weekday, hour, minute, time_zone } => {
                let day = weekday.map(|day| format!("{:?}", day)).unwrap_or_else(|| "daily".to_string());
                format!("{} {:02}:{:02} {}", day.to_lowercase(), hour, minute, time_zone)
            }
        };
    }
}

// === Running

/// Saves the schedule. A schedule that has not changed keeps its next run, so a restart never moves it.
pub(crate) async fn register_schedule(pool: &PgPool, kind: &str, schedule: &Schedule) -> Result<(), sqlx::Error> {
    let mut conn = pool.acquire().await?;
    let next_run = next_run_after_now(&mut conn, schedule, None).await?;
    sqlx::query(
        "INSERT INTO rachis_schedules (kind, cadence, next_run_at) VALUES ($1, $2, to_timestamp($3))
         ON CONFLICT (kind) DO UPDATE SET cadence = EXCLUDED.cadence, next_run_at = EXCLUDED.next_run_at
             WHERE rachis_schedules.cadence <> EXCLUDED.cadence",
    )
    .bind(kind)
    .bind(schedule.stored_cadence())
    .bind(next_run)
    .execute(&mut *conn)
    .await?;
    return Ok(());
}

/// Saves a job when the schedule is due, and moves the schedule on in the same transaction.
///
/// The row lock lets one worker do this per run. Matching the cadence stops a worker that still
/// has an older schedule, such as during a deploy, from running the new one at the wrong time.
pub(crate) async fn enqueue_due_run(pool: &PgPool, kind: &str, schedule: &Schedule) -> Result<(), EnqueueError> {
    let mut tx = pool.begin().await?;
    let due: Option<f64> = sqlx::query_scalar(
        "SELECT extract(epoch FROM next_run_at)::float8 FROM rachis_schedules
         WHERE kind = $1 AND cadence = $2 AND next_run_at <= now()
         FOR UPDATE SKIP LOCKED",
    )
    .bind(kind)
    .bind(schedule.stored_cadence())
    .fetch_optional(&mut *tx)
    .await?;
    let Some(due) = due else {
        return Ok(());
    };

    enqueue(&mut tx, kind, &ScheduledRun { scheduled_for: due as i64 }, JobOptions::default()).await?;
    let next_run = next_run_after_now(&mut tx, schedule, Some(due)).await?;
    sqlx::query("UPDATE rachis_schedules SET next_run_at = to_timestamp($2) WHERE kind = $1")
        .bind(kind)
        .bind(next_run)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    return Ok(());
}

// Postgres does the calendar work, so clock changes are right without a time zone library here.
async fn next_run_after_now(
    conn: &mut PgConnection,
    schedule: &Schedule,
    previous: Option<f64>,
) -> Result<f64, sqlx::Error> {
    return match &schedule.cadence {
        Cadence::Every(interval) => {
            let now: f64 = sqlx::query_scalar("SELECT extract(epoch FROM now())::float8").fetch_one(&mut *conn).await?;
            Ok(next_interval(previous.unwrap_or(now), interval.as_secs_f64(), now))
        }
        Cadence::AtLocalTime { weekday, hour, minute, time_zone } => {
            sqlx::query_scalar(
                "SELECT extract(epoch FROM min(run_at))::float8
                 FROM (
                    SELECT (today + day + make_time($2, $3, 0)) AT TIME ZONE $1::text AS run_at,
                           extract(isodow FROM today + day)::int AS weekday
                    FROM (SELECT (now() AT TIME ZONE $1::text)::date AS today) AS local_date
                    CROSS JOIN generate_series(0, 7) AS days(day)
                 ) AS runs
                 WHERE run_at > now() AND ($4::int IS NULL OR weekday = $4::int)",
            )
            .bind(time_zone)
            .bind(i32::from(*hour))
            .bind(i32::from(*minute))
            .bind(weekday.map(|day| day as i32))
            .fetch_one(&mut *conn)
            .await
        }
    };
}

// Counted from the last run, so runs do not drift, and runs missed while no worker was up are skipped.
fn next_interval(previous: f64, interval: f64, now: f64) -> f64 {
    let passed = ((now - previous) / interval).floor().max(0.0);
    return previous + interval * (passed + 1.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intervals_keep_their_rhythm_and_skip_missed_runs() {
        assert_eq!(next_interval(1000.0, 60.0, 1000.0), 1060.0);
        assert_eq!(next_interval(1000.0, 60.0, 1002.5), 1060.0);
        assert_eq!(next_interval(1000.0, 60.0, 1060.0), 1120.0);
        assert_eq!(next_interval(1000.0, 60.0, 1330.0), 1360.0);
    }

    #[test]
    fn impossible_times_are_refused() {
        assert_eq!(Schedule::daily(24, 0, "UTC"), Err(InvalidTime { hour: 24, minute: 0 }));
        assert!(Schedule::weekly(Weekday::Monday, 8, 60, "UTC").is_err());
        assert!(Schedule::daily(0, 0, "UTC").is_ok());
    }

    #[test]
    fn each_schedule_is_stored_differently() {
        assert_eq!(Schedule::every(Duration::from_secs(90)).stored_cadence(), "every 90s");
        assert_eq!(Schedule::every(Duration::ZERO).stored_cadence(), "every 1s");
        assert_eq!(Schedule::daily(20, 5, "Africa/Lagos").unwrap().stored_cadence(), "daily 20:05 Africa/Lagos");
        assert_eq!(Schedule::weekly(Weekday::Sunday, 8, 0, "UTC").unwrap().stored_cadence(), "sunday 08:00 UTC");
    }
}
