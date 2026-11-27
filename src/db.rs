use std::cell::RefCell;
use std::path::PathBuf;
use std::time::Duration;

use chrono::Utc;
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior};

use crate::model::{
    ensure_meter_order, meters_in_day_order, reading_instant, validate_meter, validate_people,
    validate_reading_day, validate_settings, OrderedReading, Reading, ReadingEdit, ReadingInput,
    Settings, SettingsInput, Snapshot,
};

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    cutoff_day INTEGER NOT NULL,
    baseline_kwh REAL NOT NULL,
    baseline_on TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS readings (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    meter_kwh REAL NOT NULL,
    people INTEGER NOT NULL,
    recorded_at INTEGER NOT NULL,
    updated_at INTEGER
);
CREATE INDEX IF NOT EXISTS idx_readings_recorded_at ON readings (recorded_at, id);
";

thread_local! {
    static CONN: RefCell<Result<Connection, String>> = RefCell::new(open_database());
}

pub fn load_snapshot() -> Result<Snapshot, String> {
    with_tx(|tx| read_snapshot(tx))
}

pub fn save_settings(input: SettingsInput) -> Result<Snapshot, String> {
    with_tx(|tx| {
        validate_settings(&input, crate::model::today())?;
        let baseline_kwh = validate_meter(input.baseline_kwh)?;
        let readings = read_readings(tx)?;
        let meters: Vec<f64> = readings.iter().map(|reading| reading.meter_kwh).collect();
        ensure_meter_order(baseline_kwh, &meters)?;
        let now = now_ms();
        tx.execute(
            "INSERT INTO settings (id, cutoff_day, baseline_kwh, baseline_on, updated_at)
             VALUES (1, ?1, ?2, ?3, ?4)
             ON CONFLICT(id) DO UPDATE SET
                cutoff_day = excluded.cutoff_day,
                baseline_kwh = excluded.baseline_kwh,
                baseline_on = excluded.baseline_on,
                updated_at = excluded.updated_at",
            (
                input.cutoff_day,
                baseline_kwh,
                input.baseline_on.trim(),
                now,
            ),
        )
        .map_err(|err| err.to_string())?;
        read_snapshot(tx)
    })
}

pub fn add_reading(input: ReadingInput) -> Result<Snapshot, String> {
    with_tx(|tx| {
        let settings = require_settings(tx)?;
        let meter_kwh = validate_meter(input.meter_kwh)?;
        validate_people(input.people)?;
        let day = validate_reading_day(
            &input.reading_on,
            crate::model::today(),
            &settings.baseline_on,
        )?;
        let recorded_at = reading_instant(day)?;
        let saved_at = now_ms();
        let readings = read_readings(tx)?;
        let mut slots = reading_slots(&readings);
        slots.push(OrderedReading {
            id: i64::MAX,
            recorded_at,
            saved_at,
            meter_kwh,
        });
        ensure_meter_order(settings.baseline_kwh, &meters_in_day_order(&mut slots))?;
        tx.execute(
            "INSERT INTO readings (meter_kwh, people, recorded_at, saved_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, NULL)",
            (meter_kwh, input.people, recorded_at, saved_at),
        )
        .map_err(|err| err.to_string())?;
        read_snapshot(tx)
    })
}

pub fn update_reading(input: ReadingEdit) -> Result<Snapshot, String> {
    with_tx(|tx| {
        let settings = require_settings(tx)?;
        let meter_kwh = validate_meter(input.meter_kwh)?;
        validate_people(input.people)?;
        let day = validate_reading_day(
            &input.reading_on,
            crate::model::today(),
            &settings.baseline_on,
        )?;
        let recorded_at = reading_instant(day)?;
        let readings = read_readings(tx)?;
        let _existing = readings
            .iter()
            .find(|reading| reading.id == input.id)
            .ok_or_else(|| "That reading is no longer saved.".to_string())?;
        let mut slots = reading_slots(&readings);
        if let Some(slot) = slots.iter_mut().find(|slot| slot.id == input.id) {
            slot.recorded_at = recorded_at;
            slot.meter_kwh = meter_kwh;
        }
        ensure_meter_order(settings.baseline_kwh, &meters_in_day_order(&mut slots))?;
        let changed = tx
            .execute(
                "UPDATE readings
                 SET meter_kwh = ?1, people = ?2, recorded_at = ?3, updated_at = ?4
                 WHERE id = ?5",
                (meter_kwh, input.people, recorded_at, now_ms(), input.id),
            )
            .map_err(|err| err.to_string())?;
        if changed == 0 {
            return Err("That reading is no longer saved.".into());
        }
        read_snapshot(tx)
    })
}

pub fn delete_reading(id: i64) -> Result<Snapshot, String> {
    with_tx(|tx| {
        let changed = tx
            .execute("DELETE FROM readings WHERE id = ?1", [id])
            .map_err(|err| err.to_string())?;
        if changed == 0 {
            return Err("That reading is no longer saved.".into());
        }
        read_snapshot(tx)
    })
}

fn with_tx<T>(f: impl FnOnce(&Transaction<'_>) -> Result<T, String>) -> Result<T, String> {
    CONN.with(|cell| {
        let mut slot = cell.borrow_mut();
        let conn = slot.as_mut().map_err(|err| err.clone())?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|err| err.to_string())?;
        let value = f(&tx)?;
        tx.commit().map_err(|err| err.to_string())?;
        Ok(value)
    })
}

fn read_snapshot(conn: &Connection) -> Result<Snapshot, String> {
    let path = database_path()?;
    Ok(Snapshot {
        settings: read_settings(conn)?,
        readings: read_readings(conn)?,
        storage_note: storage_note(&path),
    })
}

fn require_settings(conn: &Connection) -> Result<Settings, String> {
    read_settings(conn)?.ok_or_else(|| {
        "Set the cutoff day and the previous billing reading before logging the meter.".to_string()
    })
}

fn read_settings(conn: &Connection) -> Result<Option<Settings>, String> {
    conn.query_row(
        "SELECT cutoff_day, baseline_kwh, baseline_on, updated_at
         FROM settings WHERE id = 1",
        [],
        |row| {
            Ok(Settings {
                cutoff_day: row.get(0)?,
                baseline_kwh: row.get(1)?,
                baseline_on: row.get(2)?,
                updated_at: row.get(3)?,
            })
        },
    )
    .optional()
    .map_err(|err| err.to_string())
}

fn reading_slots(readings: &[Reading]) -> Vec<OrderedReading> {
    readings
        .iter()
        .map(|reading| OrderedReading {
            id: reading.id,
            recorded_at: reading.recorded_at,
            saved_at: reading.saved_at,
            meter_kwh: reading.meter_kwh,
        })
        .collect()
}

fn read_readings(conn: &Connection) -> Result<Vec<Reading>, String> {
    let mut statement = conn
        .prepare(
            "SELECT id, meter_kwh, people, recorded_at, updated_at, saved_at
             FROM readings
             ORDER BY recorded_at ASC, saved_at ASC, id ASC",
        )
        .map_err(|err| err.to_string())?;
    let rows = statement
        .query_map([], |row| {
            let recorded_at: i64 = row.get(3)?;
            let saved_at: Option<i64> = row.get(5)?;
            Ok(Reading {
                id: row.get(0)?,
                meter_kwh: row.get(1)?,
                people: row.get(2)?,
                recorded_at,
                saved_at: saved_at.unwrap_or(recorded_at),
                updated_at: row.get(4)?,
            })
        })
        .map_err(|err| err.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|err| err.to_string())
}

fn open_database() -> Result<Connection, String> {
    let path = database_path()?;
    let conn = Connection::open(&path)
        .map_err(|err| format!("Could not open the SQLite file {}: {err}", path.display()))?;
    conn.busy_timeout(Duration::from_secs(3))
        .map_err(|err| err.to_string())?;
    conn.query_row("PRAGMA journal_mode = WAL", [], |row| {
        row.get::<_, String>(0)
    })
    .map_err(|err| err.to_string())?;
    conn.execute_batch(SCHEMA).map_err(|err| err.to_string())?;
    migrate(&conn)?;
    Ok(conn)
}

fn migrate(conn: &Connection) -> Result<(), String> {
    let mut statement = conn
        .prepare("PRAGMA table_info(readings)")
        .map_err(|err| err.to_string())?;
    let names = statement
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|err| err.to_string())?;
    let names = names
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| err.to_string())?;
    if !names.iter().any(|name| name == "saved_at") {
        conn.execute("ALTER TABLE readings ADD COLUMN saved_at INTEGER", [])
            .map_err(|err| err.to_string())?;
        conn.execute(
            "UPDATE readings SET saved_at = recorded_at WHERE saved_at IS NULL",
            [],
        )
        .map_err(|err| err.to_string())?;
    }
    Ok(())
}

fn now_ms() -> i64 {
    Utc::now().timestamp_millis()
}

fn storage_note(path: &std::path::Path) -> String {
    #[cfg(target_os = "android")]
    {
        format!("Saved on this phone in {}.", path.display())
    }
    #[cfg(not(target_os = "android"))]
    {
        format!(
            "Browser debug saves to {}. The Android app keeps a separate SQLite file on the phone.",
            path.display()
        )
    }
}

#[cfg(target_os = "android")]
fn database_path() -> Result<PathBuf, String> {
    Ok(PathBuf::from(android_files_dir()?).join("meralco.db"))
}

#[cfg(not(target_os = "android"))]
fn database_path() -> Result<PathBuf, String> {
    Ok(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("meralco.db"))
}

#[cfg(target_os = "android")]
fn android_files_dir() -> Result<String, String> {
    use jni::objects::{JObject, JString};

    let ctx = ndk_context::android_context();
    let vm = unsafe { jni::JavaVM::from_raw(ctx.vm().cast()) }.map_err(|err| err.to_string())?;
    let mut env = vm.attach_current_thread().map_err(|err| err.to_string())?;
    let activity = unsafe { JObject::from_raw(ctx.context().cast()) };
    let files_dir = env
        .call_method(&activity, "getFilesDir", "()Ljava/io/File;", &[])
        .map_err(|err| err.to_string())?
        .l()
        .map_err(|err| err.to_string())?;
    let path_value = env
        .call_method(files_dir, "getAbsolutePath", "()Ljava/lang/String;", &[])
        .map_err(|err| err.to_string())?
        .l()
        .map_err(|err| err.to_string())?;
    let path_string = unsafe { JString::from_raw(path_value.into_raw()) };
    let path: String = env
        .get_string(&path_string)
        .map_err(|err| err.to_string())?
        .into();
    if path.is_empty() {
        return Err("Android files directory was empty.".into());
    }
    Ok(path)
}
