//! One D1 row per agent, tool family and local day. No event payloads.
use super::*;
use crate::reports::{self, Event, Report, Row};

const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS usage_daily (
 day INTEGER NOT NULL, key_id TEXT NOT NULL, kind TEXT NOT NULL,
 calls INTEGER NOT NULL, failed INTEGER NOT NULL, partial INTEGER NOT NULL,
 mcp INTEGER NOT NULL, elapsed INTEGER NOT NULL, last_at INTEGER NOT NULL,
 last_data INTEGER NOT NULL, expires_at INTEGER NOT NULL, PRIMARY KEY(day,key_id,kind)) WITHOUT ROWID";
const INCREMENT: &str = "INSERT INTO usage_daily
 (day,key_id,kind,calls,failed,partial,mcp,elapsed,last_at,last_data,expires_at)
 SELECT ?1,?2,?3,1,?4,?5,?6,?7,?8,?9,?11
 WHERE EXISTS(SELECT 1 FROM settings WHERE id='vault' AND value=?10)
 ON CONFLICT(day,key_id,kind) DO UPDATE SET
 calls=calls+1, failed=failed+excluded.failed, partial=partial+excluded.partial,
 mcp=mcp+excluded.mcp, elapsed=elapsed+excluded.elapsed,
 last_at=MAX(last_at,excluded.last_at), last_data=MAX(last_data,excluded.last_data)";

fn num(n: i64) -> JsValue {
    JsValue::from_f64(n as f64)
}
fn prune(db: &D1Database, day: i64) -> Outcome<D1PreparedStatement> {
    Ok(db
        .prepare("DELETE FROM usage_daily WHERE day < ?")
        .bind(&[num(day - reports::KEEP + 1)])?)
}
pub(in crate::runtime) struct Sample<'a> {
    pub key_id: &'a str,
    pub revision: &'a str,
    pub offset: i32,
    pub mcp: bool,
    pub elapsed: i64,
    pub event: Event,
}
pub(in crate::runtime) async fn record(db: &D1Database, s: Sample<'_>) -> Outcome<()> {
    let at = now();
    let day = reports::day(at, s.offset);
    let e = s.event;
    // A concurrent disconnect or key revocation must not resurrect its history.
    let mut batch = vec![
        db.prepare(SCHEMA),
        prune(db, day)?,
        db.prepare(INCREMENT).bind(&[
            num(day),
            js(s.key_id),
            js(e.kind),
            num(e.failed as i64),
            num((e.partial && !e.failed) as i64),
            num(s.mcp as i64),
            num(s.elapsed.max(0)),
            num(at),
            num(if e.observed && !e.failed { at } else { 0 }),
            js(s.revision),
            num((day + reports::KEEP) * reports::SECONDS - i64::from(s.offset) * 60),
        ])?,
    ];
    if !e.failed {
        batch.push(
            db.prepare(
                "INSERT INTO settings(id,value) SELECT ?1,?2
          WHERE EXISTS(SELECT 1 FROM settings WHERE id='vault' AND value=?3)
          ON CONFLICT(id) DO UPDATE SET value=excluded.value WHERE CAST(value AS INTEGER)< ?4",
            )
            .bind(&[
                js(&format!("use:{}", s.key_id)),
                js(&at.to_string()),
                js(s.revision),
                num(at - 59),
            ])?,
        );
    }
    db.batch(batch).await.map_err(|_| STORE)?;
    Ok(())
}

pub(super) async fn load(db: &D1Database, v: &Vault, days: i64, selected: &str) -> Outcome<Report> {
    let at = now();
    let today = reports::day(at, v.offset);
    let mut batch = db
        .batch(vec![
            db.prepare(SCHEMA),
            prune(db, today)?,
            db.prepare(
                "SELECT * FROM usage_daily WHERE day BETWEEN ? AND ? AND (?3='' OR key_id=?3)",
            )
            .bind(&[num(today - days + 1), num(today), js(selected)])?,
        ])
        .await
        .map_err(|_| STORE)?;
    let rows = batch.pop().ok_or(STORE)?.results::<Row>()?;
    Ok(Report::build(v, at, days, selected, &rows))
}
pub(super) async fn remove(db: &D1Database, id: Option<&str>) -> Outcome<()> {
    let clear = match id {
        Some(k) => db
            .prepare("DELETE FROM usage_daily WHERE key_id=?")
            .bind(&[js(k)])?,
        None => db.prepare("DELETE FROM usage_daily"),
    };
    db.batch(vec![db.prepare(SCHEMA), clear])
        .await
        .map_err(|_| STORE)?;
    Ok(())
}

pub(super) async fn latest(v: &Vault) -> Outcome<reports::Check> {
    let token = access_token(v).await?;
    let today = reports::date(reports::day(now(), v.offset));
    let range = Window::parse(today, "summary", Some(7), None).ok_or(BAD)?;
    let readings = stream::iter(reports::SIGNALS)
        .map(|(signal, label)| {
            let token = &token;
            async move {
                let result = fetch_metric(signal, range, token)
                    .await
                    .map(|rows| reports::latest(signal, &rows, today, v.offset))
                    .map_err(|e| e.1);
                (label, result)
            }
        })
        .buffered(3)
        .collect()
        .await;
    Ok(reports::Check {
        refreshed: now(),
        readings,
    })
}

// Expire unused installations' report rows without touching the vault or Google.
pub(in crate::runtime) async fn expire(db: &D1Database) -> Outcome<()> {
    db.batch(vec![
        db.prepare(SCHEMA),
        db.prepare("DELETE FROM usage_daily WHERE expires_at<=?")
            .bind(&[num(now())])?,
    ])
    .await
    .map_err(|_| STORE)?;
    Ok(())
}
