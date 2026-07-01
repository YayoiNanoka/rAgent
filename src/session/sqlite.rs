use std::{
    path::Path,
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

use rusqlite::{Connection, OptionalExtension, params};
use serde_json::Map;

use crate::{Error, Result, event::Event};

use super::{Session, SessionStore, State, StateScope, state_scope};

#[derive(Clone)]
pub struct SqliteSessionStore {
    connection: Arc<Mutex<Connection>>,
}

impl SqliteSessionStore {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let connection = Connection::open(path)
            .map_err(|err| Error::msg(format!("failed to open sqlite session store: {err}")))?;
        let store = Self {
            connection: Arc::new(Mutex::new(connection)),
        };
        store.migrate()?;
        Ok(store)
    }

    fn migrate(&self) -> Result<()> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| Error::msg("sqlite session store lock poisoned"))?;
        connection
            .execute_batch(
                r#"
                PRAGMA foreign_keys = ON;

                CREATE TABLE IF NOT EXISTS sessions (
                    app_name TEXT NOT NULL,
                    user_id TEXT NOT NULL,
                    session_id TEXT NOT NULL,
                    state_json TEXT NOT NULL,
                    created_at INTEGER NOT NULL,
                    updated_at INTEGER NOT NULL,
                    PRIMARY KEY (app_name, user_id, session_id)
                );

                CREATE TABLE IF NOT EXISTS events (
                    app_name TEXT NOT NULL,
                    user_id TEXT NOT NULL,
                    session_id TEXT NOT NULL,
                    event_index INTEGER NOT NULL,
                    event_id TEXT NOT NULL,
                    event_json TEXT NOT NULL,
                    PRIMARY KEY (app_name, user_id, session_id, event_index),
                    FOREIGN KEY (app_name, user_id, session_id)
                        REFERENCES sessions(app_name, user_id, session_id)
                        ON DELETE CASCADE
                );

                CREATE TABLE IF NOT EXISTS app_states (
                    app_name TEXT PRIMARY KEY,
                    state_json TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS user_states (
                    app_name TEXT NOT NULL,
                    user_id TEXT NOT NULL,
                    state_json TEXT NOT NULL,
                    PRIMARY KEY (app_name, user_id)
                );
                "#,
            )
            .map_err(|err| Error::msg(format!("failed to migrate sqlite session store: {err}")))?;
        Ok(())
    }
}

impl SessionStore for SqliteSessionStore {
    fn create(&self, app_name: &str, user_id: &str, session_id: &str) -> Result<Session> {
        let now = unix_millis(SystemTime::now())?;
        let state = State::new();
        let state_json = state_to_json(&state)?;
        let connection = self
            .connection
            .lock()
            .map_err(|_| Error::msg("sqlite session store lock poisoned"))?;
        let inserted = connection
            .execute(
                r#"
                INSERT OR IGNORE INTO sessions
                    (app_name, user_id, session_id, state_json, created_at, updated_at)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                "#,
                params![app_name, user_id, session_id, state_json, now, now],
            )
            .map_err(|err| Error::msg(format!("failed to create sqlite session: {err}")))?;
        if inserted == 0 {
            return Err(Error::msg("session already exists"));
        }

        Ok(Session::new(app_name, user_id, session_id))
    }

    fn get(&self, app_name: &str, user_id: &str, session_id: &str) -> Result<Session> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| Error::msg("sqlite session store lock poisoned"))?;
        load_session(&connection, app_name, user_id, session_id)
    }

    fn list(&self, app_name: &str, user_id: &str) -> Result<Vec<Session>> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| Error::msg("sqlite session store lock poisoned"))?;
        let mut statement = connection
            .prepare(
                r#"
                SELECT session_id
                FROM sessions
                WHERE app_name = ?1 AND user_id = ?2
                ORDER BY session_id
                "#,
            )
            .map_err(|err| Error::msg(format!("failed to list sqlite sessions: {err}")))?;
        let ids = statement
            .query_map(params![app_name, user_id], |row| row.get::<_, String>(0))
            .map_err(|err| Error::msg(format!("failed to list sqlite sessions: {err}")))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|err| Error::msg(format!("failed to read sqlite sessions: {err}")))?;

        ids.into_iter()
            .map(|session_id| load_session(&connection, app_name, user_id, &session_id))
            .collect()
    }

    fn delete(&self, app_name: &str, user_id: &str, session_id: &str) -> Result<()> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| Error::msg("sqlite session store lock poisoned"))?;
        let deleted = connection
            .execute(
                "DELETE FROM sessions WHERE app_name = ?1 AND user_id = ?2 AND session_id = ?3",
                params![app_name, user_id, session_id],
            )
            .map_err(|err| Error::msg(format!("failed to delete sqlite session: {err}")))?;
        if deleted == 0 {
            return Err(Error::msg("session not found"));
        }
        Ok(())
    }

    fn append_event(
        &self,
        app_name: &str,
        user_id: &str,
        session_id: &str,
        event: Event,
    ) -> Result<()> {
        let now = unix_millis(event.timestamp)?;
        let mut event = event;
        let mut connection = self
            .connection
            .lock()
            .map_err(|_| Error::msg("sqlite session store lock poisoned"))?;
        let tx = connection
            .transaction()
            .map_err(|err| Error::msg(format!("failed to start sqlite transaction: {err}")))?;

        let session_state_json = tx
            .query_row(
                "SELECT state_json FROM sessions WHERE app_name = ?1 AND user_id = ?2 AND session_id = ?3",
                params![app_name, user_id, session_id],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(|err| Error::msg(format!("failed to load sqlite session: {err}")))?
            .ok_or_else(|| Error::msg("session not found"))?;
        let mut session_state = state_from_json(&session_state_json)?;
        let mut app_state = load_scoped_state(&tx, "app_states", app_name, None)?;
        let mut user_state = load_scoped_state(&tx, "user_states", app_name, Some(user_id))?;
        let mut persisted_state_delta = Map::new();

        for (key, value) in event.actions.state_delta.clone() {
            match state_scope(&key) {
                StateScope::App => {
                    app_state.insert(key.clone(), value.clone());
                    persisted_state_delta.insert(key, value);
                }
                StateScope::User => {
                    user_state.insert(key.clone(), value.clone());
                    persisted_state_delta.insert(key, value);
                }
                StateScope::Session => {
                    session_state.insert(key.clone(), value.clone());
                    persisted_state_delta.insert(key, value);
                }
                StateScope::Temp => {}
            }
        }
        event.actions.state_delta = persisted_state_delta;

        save_app_state(&tx, app_name, &app_state)?;
        save_user_state(&tx, app_name, user_id, &user_state)?;

        let event_index = tx
            .query_row(
                r#"
                SELECT COALESCE(MAX(event_index), -1) + 1
                FROM events
                WHERE app_name = ?1 AND user_id = ?2 AND session_id = ?3
                "#,
                params![app_name, user_id, session_id],
                |row| row.get::<_, i64>(0),
            )
            .map_err(|err| Error::msg(format!("failed to allocate event index: {err}")))?;
        tx.execute(
            r#"
            INSERT INTO events
                (app_name, user_id, session_id, event_index, event_id, event_json)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            "#,
            params![
                app_name,
                user_id,
                session_id,
                event_index,
                event.id,
                event_to_json(&event)?
            ],
        )
        .map_err(|err| Error::msg(format!("failed to insert sqlite event: {err}")))?;
        tx.execute(
            r#"
            UPDATE sessions
            SET state_json = ?4, updated_at = ?5
            WHERE app_name = ?1 AND user_id = ?2 AND session_id = ?3
            "#,
            params![
                app_name,
                user_id,
                session_id,
                state_to_json(&session_state)?,
                now
            ],
        )
        .map_err(|err| Error::msg(format!("failed to update sqlite session state: {err}")))?;
        tx.commit()
            .map_err(|err| Error::msg(format!("failed to commit sqlite transaction: {err}")))?;
        Ok(())
    }
}

fn load_session(
    connection: &Connection,
    app_name: &str,
    user_id: &str,
    session_id: &str,
) -> Result<Session> {
    let state_json = connection
        .query_row(
            "SELECT state_json FROM sessions WHERE app_name = ?1 AND user_id = ?2 AND session_id = ?3",
            params![app_name, user_id, session_id],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(|err| Error::msg(format!("failed to load sqlite session: {err}")))?
        .ok_or_else(|| Error::msg("session not found"))?;
    let mut session = Session::new(app_name, user_id, session_id);
    session.state = state_from_json(&state_json)?;
    session
        .state
        .extend(load_scoped_state(connection, "app_states", app_name, None)?);
    session.state.extend(load_scoped_state(
        connection,
        "user_states",
        app_name,
        Some(user_id),
    )?);
    session.events = load_events(connection, app_name, user_id, session_id)?;
    Ok(session)
}

fn load_events(
    connection: &Connection,
    app_name: &str,
    user_id: &str,
    session_id: &str,
) -> Result<Vec<Event>> {
    let mut statement = connection
        .prepare(
            r#"
            SELECT event_json
            FROM events
            WHERE app_name = ?1 AND user_id = ?2 AND session_id = ?3
            ORDER BY event_index
            "#,
        )
        .map_err(|err| Error::msg(format!("failed to load sqlite events: {err}")))?;
    statement
        .query_map(params![app_name, user_id, session_id], |row| {
            row.get::<_, String>(0)
        })
        .map_err(|err| Error::msg(format!("failed to load sqlite events: {err}")))?
        .map(|row| {
            row.map_err(|err| Error::msg(format!("failed to read sqlite event: {err}")))
                .and_then(|json| event_from_json(&json))
        })
        .collect()
}

fn load_scoped_state(
    connection: &Connection,
    table: &str,
    app_name: &str,
    user_id: Option<&str>,
) -> Result<State> {
    let state_json = match user_id {
        Some(user_id) => connection
            .query_row(
                &format!("SELECT state_json FROM {table} WHERE app_name = ?1 AND user_id = ?2"),
                params![app_name, user_id],
                |row| row.get::<_, String>(0),
            )
            .optional(),
        None => connection
            .query_row(
                &format!("SELECT state_json FROM {table} WHERE app_name = ?1"),
                params![app_name],
                |row| row.get::<_, String>(0),
            )
            .optional(),
    }
    .map_err(|err| Error::msg(format!("failed to load sqlite scoped state: {err}")))?;

    state_json
        .map(|json| state_from_json(&json))
        .unwrap_or_else(|| Ok(State::new()))
}

fn save_app_state(connection: &Connection, app_name: &str, state: &State) -> Result<()> {
    connection
        .execute(
            r#"
            INSERT INTO app_states (app_name, state_json)
            VALUES (?1, ?2)
            ON CONFLICT(app_name) DO UPDATE SET state_json = excluded.state_json
            "#,
            params![app_name, state_to_json(state)?],
        )
        .map_err(|err| Error::msg(format!("failed to save app state: {err}")))?;
    Ok(())
}

fn save_user_state(
    connection: &Connection,
    app_name: &str,
    user_id: &str,
    state: &State,
) -> Result<()> {
    connection
        .execute(
            r#"
            INSERT INTO user_states (app_name, user_id, state_json)
            VALUES (?1, ?2, ?3)
            ON CONFLICT(app_name, user_id) DO UPDATE SET state_json = excluded.state_json
            "#,
            params![app_name, user_id, state_to_json(state)?],
        )
        .map_err(|err| Error::msg(format!("failed to save user state: {err}")))?;
    Ok(())
}

fn state_to_json(state: &State) -> Result<String> {
    serde_json::to_string(state).map_err(|err| Error::msg(format!("failed to encode state: {err}")))
}

fn state_from_json(json: &str) -> Result<State> {
    serde_json::from_str(json).map_err(|err| Error::msg(format!("failed to decode state: {err}")))
}

fn event_to_json(event: &Event) -> Result<String> {
    serde_json::to_string(event).map_err(|err| Error::msg(format!("failed to encode event: {err}")))
}

fn event_from_json(json: &str) -> Result<Event> {
    serde_json::from_str(json).map_err(|err| Error::msg(format!("failed to decode event: {err}")))
}

fn unix_millis(time: SystemTime) -> Result<i64> {
    let duration = time
        .duration_since(UNIX_EPOCH)
        .map_err(|err| Error::msg(format!("timestamp before unix epoch: {err}")))?;
    Ok(duration.as_millis() as i64)
}
