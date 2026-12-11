//! A [`VinData`] source backed by a Wenmar Open SQLite data file.

use std::path::Path;

use rusqlite::{Connection, OpenFlags, OptionalExtension, params_from_iter};

use crate::data::{
    DataError, DefaultRow, Element, EngineRow, Manufacturer, Pattern, SchemaRef, SpecRow, VinData,
};

/// Version of the table layout below. A data file records the version it was
/// built with, and a mismatch is refused.
pub const SCHEMA_VERSION: &str = "4";

/// The data file's tables. The data build creates the file with this.
pub const SCHEMA: &str = "
CREATE TABLE meta (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE wmi (
    code            TEXT PRIMARY KEY,
    manufacturer    TEXT NOT NULL,
    make            TEXT,
    country         TEXT,
    vehicle_type    TEXT,
    light_vehicle   INTEGER NOT NULL,
    vehicle_type_id INTEGER
);

CREATE TABLE wmi_make (
    wmi     TEXT NOT NULL,
    make_id INTEGER NOT NULL
);
CREATE INDEX wmi_make_wmi ON wmi_make (wmi);

CREATE TABLE wmi_schema (
    wmi       TEXT NOT NULL,
    schema_id INTEGER NOT NULL,
    year_from INTEGER NOT NULL,
    year_to   INTEGER
);
CREATE INDEX wmi_schema_wmi ON wmi_schema (wmi);

CREATE TABLE pattern (
    id         INTEGER PRIMARY KEY,
    schema_id  INTEGER NOT NULL,
    keys       TEXT NOT NULL,
    element_id INTEGER NOT NULL,
    value      TEXT NOT NULL,
    changed_on TEXT NOT NULL,
    make       TEXT,
    attribute  TEXT NOT NULL
);
CREATE INDEX pattern_schema ON pattern (schema_id);

CREATE TABLE spec_schema (
    id              INTEGER PRIMARY KEY,
    make_id         INTEGER NOT NULL,
    vehicle_type_id INTEGER
);

CREATE TABLE spec_schema_model (
    schema_id INTEGER NOT NULL,
    model_id  INTEGER NOT NULL
);
CREATE INDEX spec_schema_model_model ON spec_schema_model (model_id);

CREATE TABLE spec_schema_year (
    schema_id INTEGER NOT NULL,
    year      INTEGER NOT NULL
);
CREATE INDEX spec_schema_year_schema ON spec_schema_year (schema_id);

CREATE TABLE spec_row (
    id              INTEGER PRIMARY KEY,
    spec_pattern_id INTEGER NOT NULL,
    schema_id       INTEGER NOT NULL,
    is_key          INTEGER NOT NULL,
    element_id      INTEGER NOT NULL,
    attribute       TEXT NOT NULL,
    value           TEXT NOT NULL,
    changed_on      TEXT NOT NULL
);
CREATE INDEX spec_row_schema ON spec_row (schema_id);

CREATE TABLE engine_model_row (
    id           INTEGER PRIMARY KEY,
    engine_model TEXT NOT NULL,
    element_id   INTEGER NOT NULL,
    attribute    TEXT NOT NULL,
    value        TEXT NOT NULL,
    changed_on   TEXT NOT NULL
);
CREATE INDEX engine_model_row_name ON engine_model_row (engine_model);

CREATE TABLE default_value (
    vehicle_type_id INTEGER NOT NULL,
    element_id      INTEGER NOT NULL,
    attribute       TEXT NOT NULL,
    value           TEXT NOT NULL
);
CREATE INDEX default_value_type ON default_value (vehicle_type_id);
";

/// vPIC's id for the Model element, whose rows also carry the make.
const MODEL_ELEMENT_ID: i64 = 28;

/// Reads the specification rows for a manufacturer code (`?1`), model id
/// (`?2`) and model year (`?3`). It has no `ORDER BY`: sorting by row id in
/// SQL makes SQLite walk the whole of `spec_row` in id order instead of
/// starting from the few schemas that apply. The rows are sorted afterwards.
const SPECS_SQL: &str = "
SELECT r.id, r.spec_pattern_id, r.is_key, r.element_id, r.attribute, r.value, r.changed_on
FROM spec_row r
JOIN spec_schema s ON s.id = r.schema_id
WHERE s.make_id IN (SELECT make_id FROM wmi_make WHERE wmi = ?1)
  AND s.vehicle_type_id = (SELECT vehicle_type_id FROM wmi WHERE code = ?1)
  AND EXISTS (SELECT 1 FROM spec_schema_model m WHERE m.schema_id = s.id AND m.model_id = ?2)
  AND (NOT EXISTS (SELECT 1 FROM spec_schema_year y WHERE y.schema_id = s.id)
       OR EXISTS (SELECT 1 FROM spec_schema_year y WHERE y.schema_id = s.id AND y.year = ?3))";

/// Decoding data read from a Wenmar Open data file.
#[derive(Debug)]
pub struct SqliteData {
    connection: Connection,
}

impl SqliteData {
    /// Opens a data file read-only.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, DataError> {
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        Self::from_connection(Connection::open_with_flags(path, flags)?)
    }

    /// Wraps an open connection after checking it holds a data file this
    /// version of the crate understands.
    pub fn from_connection(connection: Connection) -> Result<Self, DataError> {
        let version: Option<String> = connection
            .query_row(
                "SELECT value FROM meta WHERE key = 'schema_version'",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(|_| "not a Wenmar Open data file: it has no meta table")?;
        match version.as_deref() {
            Some(SCHEMA_VERSION) => Ok(Self { connection }),
            Some(other) => Err(format!(
                "data file has schema version {other}, this build reads version {SCHEMA_VERSION}; rebuild the data file with open-data build"
            )
            .into()),
            None => Err("not a Wenmar Open data file: meta has no schema_version".into()),
        }
    }

    /// A value from the `meta` table, such as `data_version`.
    pub fn meta(&self, key: &str) -> Result<Option<String>, DataError> {
        Ok(self
            .connection
            .query_row("SELECT value FROM meta WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()?)
    }
}

impl VinData for SqliteData {
    fn manufacturer(&self, wmi: &str) -> Result<Option<Manufacturer>, DataError> {
        Ok(self
            .connection
            .query_row(
                "SELECT code, manufacturer, make, country, vehicle_type, light_vehicle, vehicle_type_id
                 FROM wmi WHERE code = ?1",
                [wmi],
                |row| {
                    Ok(Manufacturer {
                        wmi: row.get(0)?,
                        name: row.get(1)?,
                        make: row.get(2)?,
                        country: row.get(3)?,
                        vehicle_type: row.get(4)?,
                        light_vehicle: row.get::<_, i64>(5)? != 0,
                        vehicle_type_id: row.get(6)?,
                    })
                },
            )
            .optional()?)
    }

    fn schemas(&self, wmi: &str, year: u16) -> Result<Vec<SchemaRef>, DataError> {
        let mut statement = self.connection.prepare_cached(
            "SELECT schema_id, year_from FROM wmi_schema
             WHERE wmi = ?1 AND year_from <= ?2 AND (year_to IS NULL OR year_to >= ?2)",
        )?;
        let rows = statement.query_map((wmi, year), |row| {
            Ok(SchemaRef {
                id: row.get(0)?,
                year_from: row.get(1)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    fn patterns(&self, schema_ids: &[i64], match_key: &str) -> Result<Vec<Pattern>, DataError> {
        if schema_ids.is_empty() {
            return Ok(Vec::new());
        }
        // GLOB uses `?` for one character and understands `[...]` sets, so it
        // narrows the rows to those that can match. The decoder checks again.
        let placeholders = vec!["?"; schema_ids.len()].join(", ");
        let sql = format!(
            "SELECT id, schema_id, keys, element_id, value, changed_on, make, attribute
             FROM pattern
             WHERE schema_id IN ({placeholders})
               AND ?{} GLOB (REPLACE(keys, '*', '?') || '*')",
            schema_ids.len() + 1
        );
        let mut statement = self.connection.prepare(&sql)?;
        let parameters = schema_ids
            .iter()
            .map(|id| rusqlite::types::Value::Integer(*id))
            .chain([rusqlite::types::Value::Text(match_key.to_owned())]);
        let mut rows = statement.query(params_from_iter(parameters))?;

        let mut patterns = Vec::new();
        while let Some(row) = rows.next()? {
            let element_id: i64 = row.get(3)?;
            let element = element_from_id(element_id);
            let pattern = Pattern {
                id: row.get(0)?,
                schema_id: row.get(1)?,
                keys: row.get(2)?,
                element,
                attribute: row.get(7)?,
                value: row.get(4)?,
                changed_on: row.get(5)?,
            };
            if element_id == MODEL_ELEMENT_ID
                && let Some(make) = row.get::<_, Option<String>>(6)?
            {
                patterns.push(Pattern {
                    element: Element::Make,
                    attribute: make.clone(),
                    value: make,
                    ..pattern.clone()
                });
            }
            patterns.push(pattern);
        }
        Ok(patterns)
    }

    fn engine_model(&self, name: &str) -> Result<Vec<EngineRow>, DataError> {
        let mut statement = self.connection.prepare_cached(
            "SELECT id, element_id, attribute, value, changed_on
             FROM engine_model_row WHERE engine_model = ?1 ORDER BY id",
        )?;
        let rows = statement.query_map([name.trim().to_lowercase()], |row| {
            let element_id: i64 = row.get(1)?;
            Ok(EngineRow {
                id: row.get(0)?,
                element: element_from_id(element_id),
                attribute: row.get(2)?,
                value: row.get(3)?,
                changed_on: row.get(4)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    fn defaults(&self, vehicle_type_id: Option<i64>) -> Result<Vec<DefaultRow>, DataError> {
        let Some(vehicle_type_id) = vehicle_type_id else {
            return Ok(Vec::new());
        };
        let mut statement = self.connection.prepare_cached(
            "SELECT element_id, attribute, value FROM default_value
             WHERE vehicle_type_id = ?1 ORDER BY element_id",
        )?;
        let rows = statement.query_map([vehicle_type_id], |row| {
            let element_id: i64 = row.get(0)?;
            Ok(DefaultRow {
                element: element_from_id(element_id),
                attribute: row.get(1)?,
                value: row.get(2)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    fn specs(
        &self,
        wmi: &str,
        model_attribute: &str,
        year: u16,
    ) -> Result<Vec<SpecRow>, DataError> {
        let Ok(model_id) = model_attribute.trim().parse::<i64>() else {
            return Ok(Vec::new());
        };
        let mut statement = self.connection.prepare_cached(SPECS_SQL)?;
        let rows = statement.query_map((wmi, model_id, year), |row| {
            let element_id: i64 = row.get(3)?;
            Ok(SpecRow {
                id: row.get(0)?,
                spec_pattern_id: row.get(1)?,
                is_key: row.get::<_, i64>(2)? != 0,
                element: element_from_id(element_id),
                attribute: row.get(4)?,
                value: row.get(5)?,
                changed_on: row.get(6)?,
            })
        })?;
        let mut rows: Vec<SpecRow> = rows.collect::<Result<_, _>>()?;
        rows.sort_by_key(|row| row.id);
        Ok(rows)
    }
}

fn element_from_id(element_id: i64) -> Element {
    Element::from_vpic_id(element_id).unwrap_or(Element::Other(element_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_specification_query_does_not_read_every_specification_row() {
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch(SCHEMA).unwrap();
        let mut statement = connection
            .prepare(&format!("EXPLAIN QUERY PLAN {SPECS_SQL}"))
            .unwrap();
        let plan: Vec<String> = statement
            .query_map(("KM8", 900, 2023), |row| row.get::<_, String>(3))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        // Rows must be reached through their schema, which is narrowed first.
        assert!(
            plan.iter().any(|step| step.contains("spec_row_schema")),
            "{plan:#?}"
        );
        assert!(
            !plan.iter().any(|step| step.starts_with("SCAN r")),
            "{plan:#?}"
        );
    }
}
