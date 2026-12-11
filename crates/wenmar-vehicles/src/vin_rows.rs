//! The rows one VIN needs, read before decoding.
//!
//! `wenmar-vin` has no database code. This module asks the data file for
//! everything the decoder could want for one VIN and hands it over as a
//! [`VinData`] held in memory. The statements are the ones in
//! `wenmar_vin::sqlite`, which reads the same tables with `rusqlite`.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::source::{Source, SourceError, Value};
use wenmar_vin::{
    DataError, DefaultRow, Element, EngineRow, Manufacturer, Pattern, SchemaRef, SpecRow, Vin,
    VinData, model_year, pattern,
};

/// vPIC's ids for the two elements whose rows lead to more rows.
const MODEL_ELEMENT_ID: i64 = 28;

/// Most ids put in one `IN (...)` list. Cloudflare D1 binds at most 100
/// parameters to a statement, and the pattern statement binds one more
/// than the list.
pub(crate) const CHUNK: usize = 90;

pub(crate) const MANUFACTURERS_SQL: &str = "
SELECT code, manufacturer, make, country, vehicle_type, light_vehicle, vehicle_type_id
FROM wmi WHERE code IN (?1, ?2)";

pub(crate) const SCHEMAS_SQL: &str = "
SELECT schema_id, year_from, year_to FROM wmi_schema WHERE wmi = ?1";

pub(crate) const MAKES_SQL: &str = "SELECT make_id FROM wmi_make WHERE wmi = ?1";

pub(crate) const DEFAULTS_SQL: &str = "
SELECT element_id, attribute, value FROM default_value
WHERE vehicle_type_id = ?1 ORDER BY element_id";

/// The specification schemas that list a model (`?1`), with the make and
/// vehicle type each is for.
const SPEC_SCHEMAS_SQL: &str = "
SELECT s.id, s.make_id, s.vehicle_type_id
FROM spec_schema_model m
JOIN spec_schema s ON s.id = m.schema_id
WHERE m.model_id = ?1";

#[derive(Debug, Clone)]
pub(crate) struct SchemaRange {
    pub(crate) id: i64,
    pub(crate) year_from: u16,
    pub(crate) year_to: Option<u16>,
}

impl SchemaRange {
    pub(crate) fn covers(&self, year: u16) -> bool {
        self.year_from <= year && self.year_to.is_none_or(|to| to >= year)
    }
}

/// Everything the decoder may ask for about one VIN.
#[derive(Debug, Clone, Default)]
pub struct VinRows {
    manufacturers: Vec<Manufacturer>,
    /// The schemas of the manufacturer code the decoder will use.
    schemas: Vec<SchemaRange>,
    patterns: Vec<Pattern>,
    /// Engine model name, trimmed and in lowercase, to its rows.
    engines: HashMap<String, Vec<EngineRow>>,
    /// Model id and model year to the specification rows.
    specs: HashMap<(i64, u16), Vec<SpecRow>>,
    /// The per-vehicle-type defaults of the manufacturer's type.
    defaults: Vec<DefaultRow>,
}

fn shape(table: &'static str) -> SourceError {
    format!("unexpected row in {table}").into()
}

fn integer(row: &[Value], column: usize, table: &'static str) -> Result<i64, SourceError> {
    row.get(column)
        .and_then(Value::integer)
        .ok_or_else(|| shape(table))
}

fn text(row: &[Value], column: usize, table: &'static str) -> Result<String, SourceError> {
    row.get(column)
        .and_then(Value::text)
        .map(str::to_owned)
        .ok_or_else(|| shape(table))
}

fn optional_text(row: &[Value], column: usize) -> Option<String> {
    row.get(column).and_then(Value::text).map(str::to_owned)
}

fn year(row: &[Value], column: usize, table: &'static str) -> Result<u16, SourceError> {
    u16::try_from(integer(row, column, table)?).map_err(|_| shape(table))
}

fn element(id: i64) -> Element {
    Element::from_vpic_id(id).unwrap_or(Element::Other(id))
}

fn placeholders(count: usize) -> String {
    vec!["?"; count].join(", ")
}

/// One row of the `wmi` table: the manufacturer and its vehicle type id.
pub(crate) type ManufacturerRow = (Manufacturer, Option<i64>);

/// A pattern row with the make its model carries, for a Model row.
pub(crate) type PatternRow = (Pattern, Option<String>);

/// Where [`fetch_with`] reads each kind of row: straight from the data
/// file, or through a [`VinCache`](crate::vin_cache::VinCache).
pub(crate) trait Lookup<S: Source> {
    /// The manufacturers registered for `first` and `plain`.
    fn manufacturers(
        &self,
        source: &S,
        first: &str,
        plain: &str,
    ) -> Result<Vec<ManufacturerRow>, SourceError>;

    /// Every schema of a manufacturer code, whatever its years.
    fn schemas(&self, source: &S, wmi: &str) -> Result<Vec<SchemaRange>, SourceError>;

    /// The pattern rows of the schemas, ordered by schema and then id, that
    /// can match the key. Every row that matches must be there.
    fn patterns(
        &self,
        source: &S,
        schema_ids: &[i64],
        key: &str,
    ) -> Result<Vec<PatternRow>, SourceError>;

    /// The rows of each engine model, by its name trimmed and in lowercase,
    /// each list ordered by id.
    fn engines(
        &self,
        source: &S,
        names: &[String],
    ) -> Result<Vec<(String, Vec<EngineRow>)>, SourceError>;

    /// The make ids of a manufacturer code.
    fn makes(&self, source: &S, wmi: &str) -> Result<BTreeSet<i64>, SourceError>;

    /// The per-vehicle-type defaults of a vehicle type.
    fn defaults(&self, source: &S, vehicle_type_id: i64) -> Result<Vec<DefaultRow>, SourceError>;

    /// The specification rows of one model in each of `years`.
    fn specs(
        &self,
        source: &S,
        wmi: &str,
        model_id: i64,
        years: &BTreeSet<u16>,
        make_ids: &BTreeSet<i64>,
        type_id: Option<i64>,
    ) -> Result<HashMap<(i64, u16), Vec<SpecRow>>, SourceError>;
}

/// Reads every row from the data file, asking for each VIN afresh.
pub(crate) struct Direct;

impl<S: Source> Lookup<S> for Direct {
    fn manufacturers(
        &self,
        source: &S,
        first: &str,
        plain: &str,
    ) -> Result<Vec<ManufacturerRow>, SourceError> {
        source
            .query(MANUFACTURERS_SQL, &[first.into(), plain.into()])?
            .iter()
            .map(|row| manufacturer_row(row))
            .collect()
    }

    fn schemas(&self, source: &S, wmi: &str) -> Result<Vec<SchemaRange>, SourceError> {
        source
            .query(SCHEMAS_SQL, &[wmi.into()])?
            .iter()
            .map(|row| schema_row(row))
            .collect()
    }

    fn patterns(
        &self,
        source: &S,
        schema_ids: &[i64],
        key: &str,
    ) -> Result<Vec<PatternRow>, SourceError> {
        let mut found = Vec::new();
        for chunk in schema_ids.chunks(CHUNK) {
            // GLOB uses `?` for one character and understands `[...]` sets, so
            // it narrows the rows to those that can match. The decoder checks
            // again.
            let sql = format!(
                "SELECT id, schema_id, keys, element_id, value, changed_on, make, attribute
                 FROM pattern
                 WHERE schema_id IN ({})
                   AND ?{} GLOB (REPLACE(keys, '*', '?') || '*')",
                placeholders(chunk.len()),
                chunk.len() + 1
            );
            let mut params: Vec<Value> = chunk.iter().map(|id| Value::Integer(*id)).collect();
            params.push(key.into());
            for row in source.query(&sql, &params)? {
                found.push(pattern_row(&row)?);
            }
        }
        Ok(found)
    }

    fn engines(
        &self,
        source: &S,
        names: &[String],
    ) -> Result<Vec<(String, Vec<EngineRow>)>, SourceError> {
        let mut found: Vec<(String, Vec<EngineRow>)> = Vec::new();
        for chunk in names.chunks(CHUNK) {
            let params: Vec<Value> = chunk.iter().map(|name| name.as_str().into()).collect();
            for row in source.query(&engines_sql(chunk.len()), &params)? {
                let (name, engine) = engine_row(&row)?;
                match found.iter_mut().find(|(known, _)| *known == name) {
                    Some((_, list)) => list.push(engine),
                    None => found.push((name, vec![engine])),
                }
            }
        }
        Ok(found)
    }

    fn makes(&self, source: &S, wmi: &str) -> Result<BTreeSet<i64>, SourceError> {
        source
            .query(MAKES_SQL, &[wmi.into()])?
            .iter()
            .map(|row| integer(row, 0, "wmi_make"))
            .collect()
    }

    fn defaults(&self, source: &S, vehicle_type_id: i64) -> Result<Vec<DefaultRow>, SourceError> {
        source
            .query(DEFAULTS_SQL, &[vehicle_type_id.into()])?
            .iter()
            .map(|row| default_row(row))
            .collect()
    }

    fn specs(
        &self,
        source: &S,
        _wmi: &str,
        model_id: i64,
        years: &BTreeSet<u16>,
        make_ids: &BTreeSet<i64>,
        type_id: Option<i64>,
    ) -> Result<HashMap<(i64, u16), Vec<SpecRow>>, SourceError> {
        specs(source, model_id, years, make_ids, type_id)
    }
}

/// A row of `SELECT element_id, attribute, value FROM default_value`.
pub(crate) fn default_row(row: &[Value]) -> Result<DefaultRow, SourceError> {
    Ok(DefaultRow {
        element: element(integer(row, 0, "default_value")?),
        attribute: text(row, 1, "default_value")?,
        value: text(row, 2, "default_value")?,
    })
}

pub(crate) fn manufacturer_row(row: &[Value]) -> Result<ManufacturerRow, SourceError> {
    Ok((
        Manufacturer {
            wmi: text(row, 0, "wmi")?,
            name: text(row, 1, "wmi")?,
            make: optional_text(row, 2),
            country: optional_text(row, 3),
            vehicle_type: optional_text(row, 4),
            light_vehicle: integer(row, 5, "wmi")? != 0,
            vehicle_type_id: row.get(6).and_then(Value::integer),
        },
        row.get(6).and_then(Value::integer),
    ))
}

pub(crate) fn schema_row(row: &[Value]) -> Result<SchemaRange, SourceError> {
    Ok(SchemaRange {
        id: integer(row, 0, "wmi_schema")?,
        year_from: year(row, 1, "wmi_schema")?,
        year_to: match row.get(2) {
            Some(Value::Null) | None => None,
            Some(_) => Some(year(row, 2, "wmi_schema")?),
        },
    })
}

/// A row of `SELECT id, schema_id, keys, element_id, value, changed_on,
/// make, attribute FROM pattern`.
pub(crate) fn pattern_row(row: &[Value]) -> Result<PatternRow, SourceError> {
    let element_id = integer(row, 3, "pattern")?;
    let pattern = Pattern {
        id: integer(row, 0, "pattern")?,
        schema_id: integer(row, 1, "pattern")?,
        keys: text(row, 2, "pattern")?,
        element: element(element_id),
        attribute: text(row, 7, "pattern")?,
        value: text(row, 4, "pattern")?,
        changed_on: text(row, 5, "pattern")?,
    };
    let make = if element_id == MODEL_ELEMENT_ID {
        optional_text(row, 6)
    } else {
        None
    };
    Ok((pattern, make))
}

pub(crate) fn engines_sql(count: usize) -> String {
    format!(
        "SELECT engine_model, id, element_id, attribute, value, changed_on
         FROM engine_model_row WHERE engine_model IN ({}) ORDER BY id",
        placeholders(count)
    )
}

pub(crate) fn engine_row(row: &[Value]) -> Result<(String, EngineRow), SourceError> {
    Ok((
        text(row, 0, "engine_model_row")?,
        EngineRow {
            id: integer(row, 1, "engine_model_row")?,
            element: element(integer(row, 2, "engine_model_row")?),
            attribute: text(row, 3, "engine_model_row")?,
            value: text(row, 4, "engine_model_row")?,
            changed_on: text(row, 5, "engine_model_row")?,
        },
    ))
}

/// Reads what the decoder needs for `vin`.
///
/// `model_year` is the caller's override, if any. `current_year` must be the
/// same year the decoder is given, so both work out the same candidates.
pub fn fetch<S: Source>(
    source: &S,
    vin: &Vin,
    model_year: Option<u16>,
    current_year: u16,
) -> Result<VinRows, SourceError> {
    fetch_with(source, &Direct, vin, model_year, current_year)
}

pub(crate) fn fetch_with<S: Source, L: Lookup<S>>(
    source: &S,
    lookup: &L,
    vin: &Vin,
    model_year: Option<u16>,
    current_year: u16,
) -> Result<VinRows, SourceError> {
    let mut rows = VinRows::default();
    let mut type_ids: HashMap<String, Option<i64>> = HashMap::new();

    let plain = vin.wmi().to_owned();
    let extended = vin.extended_wmi();
    let first = extended.clone().unwrap_or_else(|| plain.clone());
    for (manufacturer, type_id) in lookup.manufacturers(source, &first, &plain)? {
        type_ids.insert(manufacturer.wmi.clone(), type_id);
        rows.manufacturers.push(manufacturer);
    }
    // The decoder prefers the six-character code when it is registered.
    let find = |code: &str| rows.manufacturers.iter().find(|found| found.wmi == code);
    let Some(manufacturer) = extended.as_deref().and_then(find).or_else(|| find(&plain)) else {
        return Ok(rows);
    };
    let wmi = manufacturer.wmi.clone();
    let light = manufacturer.light_vehicle;

    if let Some(type_id) = type_ids.get(&wmi).copied().flatten() {
        rows.defaults = lookup.defaults(source, type_id)?;
    }
    rows.schemas = lookup.schemas(source, &wmi)?;

    let years = match model_year {
        Some(year) => vec![year],
        None => model_year::candidates(vin, current_year, light),
    };
    let schema_ids: BTreeSet<i64> = rows
        .schemas
        .iter()
        .filter(|schema| years.iter().any(|year| schema.covers(*year)))
        .map(|schema| schema.id)
        .collect();
    let schema_ids: Vec<i64> = schema_ids.into_iter().collect();
    let key = vin.match_key();

    let mut engine_models: BTreeSet<String> = BTreeSet::new();
    let mut models: BTreeSet<(i64, i64)> = BTreeSet::new();
    for (found, make) in lookup.patterns(source, &schema_ids, &key)? {
        let matched = pattern::matches(&found.keys, &key);
        if matched && found.element == Element::EngineModel {
            engine_models.insert(found.value.trim().to_lowercase());
        }
        if matched
            && found.element == Element::Model
            && let Ok(model_id) = found.attribute.trim().parse::<i64>()
        {
            models.insert((found.schema_id, model_id));
        }
        if let Some(make) = make {
            rows.patterns.push(Pattern {
                element: Element::Make,
                attribute: make.clone(),
                value: make,
                ..found.clone()
            });
        }
        rows.patterns.push(found);
    }

    let engine_models: Vec<String> = engine_models.into_iter().collect();
    for (name, list) in lookup.engines(source, &engine_models)? {
        rows.engines.entry(name).or_default().extend(list);
    }

    // A specification sheet is asked for by model and year. Only the years
    // in which the model's own schema applies can be asked about.
    let mut wanted: BTreeMap<i64, BTreeSet<u16>> = BTreeMap::new();
    for (schema_id, model_id) in models {
        for candidate in &years {
            let applies = rows
                .schemas
                .iter()
                .any(|schema| schema.id == schema_id && schema.covers(*candidate));
            if applies {
                wanted.entry(model_id).or_default().insert(*candidate);
            }
        }
    }
    if wanted.is_empty() {
        return Ok(rows);
    }
    let type_id = type_ids.get(&wmi).copied().flatten();
    let make_ids = lookup.makes(source, &wmi)?;
    for (model_id, model_years) in wanted {
        let found = lookup.specs(source, &wmi, model_id, &model_years, &make_ids, type_id)?;
        rows.specs.extend(found);
    }
    Ok(rows)
}

/// The specification rows for one model in each of `years`.
///
/// This gives the rows `wenmar_vin::sqlite` reads with one statement. It is
/// done in three small steps because turso plans that statement badly: 25 ms
/// against the real data file, where these steps take under 1 ms together.
pub(crate) fn specs<S: Source>(
    source: &S,
    model_id: i64,
    years: &BTreeSet<u16>,
    make_ids: &BTreeSet<i64>,
    type_id: Option<i64>,
) -> Result<HashMap<(i64, u16), Vec<SpecRow>>, SourceError> {
    let mut found: HashMap<(i64, u16), Vec<SpecRow>> = years
        .iter()
        .map(|year| ((model_id, *year), Vec::new()))
        .collect();

    // Schemas for this model, of the manufacturer's makes and vehicle type.
    let mut schema_ids: BTreeSet<i64> = BTreeSet::new();
    for row in source.query(SPEC_SCHEMAS_SQL, &[model_id.into()])? {
        let make_id = integer(&row, 1, "spec_schema")?;
        let schema_type = row.get(2).and_then(Value::integer);
        if make_ids.contains(&make_id) && type_id.is_some() && schema_type == type_id {
            schema_ids.insert(integer(&row, 0, "spec_schema")?);
        }
    }
    let schema_ids: Vec<i64> = schema_ids.into_iter().collect();

    // The years each schema is for. A schema with no years is for every year.
    let mut schema_years: HashMap<i64, Vec<u16>> = HashMap::new();
    for chunk in schema_ids.chunks(CHUNK) {
        let sql = format!(
            "SELECT schema_id, year FROM spec_schema_year WHERE schema_id IN ({})",
            placeholders(chunk.len())
        );
        let params: Vec<Value> = chunk.iter().map(|id| Value::Integer(*id)).collect();
        for row in source.query(&sql, &params)? {
            // A year outside u16 can never be asked for.
            if let Ok(year) = u16::try_from(integer(&row, 1, "spec_schema_year")?) {
                schema_years
                    .entry(integer(&row, 0, "spec_schema_year")?)
                    .or_default()
                    .push(year);
            } else {
                schema_years
                    .entry(integer(&row, 0, "spec_schema_year")?)
                    .or_default();
            }
        }
    }
    let applies = |schema_id: i64, year: u16| {
        schema_years
            .get(&schema_id)
            .is_none_or(|listed| listed.contains(&year))
    };
    let needed: Vec<i64> = schema_ids
        .iter()
        .copied()
        .filter(|id| years.iter().any(|year| applies(*id, *year)))
        .collect();

    for chunk in needed.chunks(CHUNK) {
        let sql = format!(
            "SELECT id, spec_pattern_id, is_key, element_id, attribute, value, changed_on, schema_id
             FROM spec_row WHERE schema_id IN ({})",
            placeholders(chunk.len())
        );
        let params: Vec<Value> = chunk.iter().map(|id| Value::Integer(*id)).collect();
        for row in source.query(&sql, &params)? {
            let schema_id = integer(&row, 7, "spec_row")?;
            let spec = SpecRow {
                id: integer(&row, 0, "spec_row")?,
                spec_pattern_id: integer(&row, 1, "spec_row")?,
                is_key: integer(&row, 2, "spec_row")? != 0,
                element: element(integer(&row, 3, "spec_row")?),
                attribute: text(&row, 4, "spec_row")?,
                value: text(&row, 5, "spec_row")?,
                changed_on: text(&row, 6, "spec_row")?,
            };
            for year in years {
                if applies(schema_id, *year)
                    && let Some(list) = found.get_mut(&(model_id, *year))
                {
                    list.push(spec.clone());
                }
            }
        }
    }
    for list in found.values_mut() {
        list.sort_by_key(|row| row.id);
    }
    Ok(found)
}

impl VinData for VinRows {
    fn manufacturer(&self, wmi: &str) -> Result<Option<Manufacturer>, DataError> {
        Ok(self
            .manufacturers
            .iter()
            .find(|manufacturer| manufacturer.wmi == wmi)
            .cloned())
    }

    fn schemas(&self, _wmi: &str, year: u16) -> Result<Vec<SchemaRef>, DataError> {
        Ok(self
            .schemas
            .iter()
            .filter(|schema| schema.covers(year))
            .map(|schema| SchemaRef {
                id: schema.id,
                year_from: schema.year_from,
            })
            .collect())
    }

    fn patterns(&self, schema_ids: &[i64], _match_key: &str) -> Result<Vec<Pattern>, DataError> {
        Ok(self
            .patterns
            .iter()
            .filter(|pattern| schema_ids.contains(&pattern.schema_id))
            .cloned()
            .collect())
    }

    fn engine_model(&self, name: &str) -> Result<Vec<EngineRow>, DataError> {
        Ok(self
            .engines
            .get(&name.trim().to_lowercase())
            .cloned()
            .unwrap_or_default())
    }

    fn defaults(&self, _vehicle_type_id: Option<i64>) -> Result<Vec<DefaultRow>, DataError> {
        Ok(self.defaults.clone())
    }

    fn specs(
        &self,
        _wmi: &str,
        model_attribute: &str,
        year: u16,
    ) -> Result<Vec<SpecRow>, DataError> {
        let Ok(model_id) = model_attribute.trim().parse::<i64>() else {
            return Ok(Vec::new());
        };
        Ok(self
            .specs
            .get(&(model_id, year))
            .cloned()
            .unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    /// A manufacturer with `schemas` schemas, all current. Every statement
    /// is written down with the number of parameters it binds.
    struct Recording {
        schemas: i64,
        asked: RefCell<Vec<(String, usize)>>,
    }

    impl Source for Recording {
        fn query(&self, sql: &str, params: &[Value]) -> Result<Vec<Vec<Value>>, SourceError> {
            self.asked.borrow_mut().push((sql.to_owned(), params.len()));
            if sql == MANUFACTURERS_SQL {
                return Ok(vec![vec![
                    "1GB".into(),
                    "General Motors".into(),
                    Value::Null,
                    Value::Null,
                    Value::Null,
                    Value::Integer(1),
                    Value::Integer(3),
                ]]);
            }
            if sql == SCHEMAS_SQL {
                return Ok((1..=self.schemas)
                    .map(|id| vec![Value::Integer(id), Value::Integer(1981), Value::Null])
                    .collect());
            }
            if sql == DEFAULTS_SQL {
                return Ok(vec![vec![
                    Value::Integer(25),
                    "10".into(),
                    "Class 1A: 3,000 lb or less (1,360 kg or less)".into(),
                ]]);
            }
            Ok(Vec::new())
        }
    }

    // Cloudflare D1 binds at most 100 parameters to a statement. The
    // busiest manufacturer code in the 2026.09 data file has 444 schemas.
    #[test]
    fn no_statement_binds_more_than_a_hundred_parameters() {
        let source = Recording {
            schemas: 250,
            asked: RefCell::new(Vec::new()),
        };
        let vin = Vin::parse("1GB4K0C89KF100001").unwrap();
        fetch(&source, &vin, None, 2026).unwrap();
        let asked = source.asked.borrow();
        let patterns: Vec<usize> = asked
            .iter()
            .filter(|(sql, _)| sql.contains("FROM pattern"))
            .map(|(_, params)| *params)
            .collect();
        // 250 schema ids in lists of 90, each with the match key after it.
        assert_eq!(patterns, vec![91, 91, 71]);
        assert!(asked.iter().all(|(_, params)| *params <= 100), "{asked:?}");
    }

    #[test]
    fn fetch_reads_the_defaults_and_the_decoder_applies_them() {
        let source = Recording {
            schemas: 1,
            asked: RefCell::new(Vec::new()),
        };
        let vin = Vin::parse("1GB4K0C89KF100001").unwrap();
        let rows = fetch(&source, &vin, None, 2026).unwrap();
        assert_eq!(rows.defaults.len(), 1);
        assert_eq!(rows.defaults[0].element, Element::Gvwr);
        let decoded = wenmar_vin::Decoder::new(rows)
            .decode(
                "1GB4K0C89KF100001",
                wenmar_vin::DecodeOptions {
                    model_year: None,
                    current_year: Some(2026),
                },
            )
            .unwrap();
        assert_eq!(
            decoded.gvwr.as_deref(),
            Some("Class 1A: 3,000 lb or less (1,360 kg or less)")
        );
    }

    #[test]
    fn a_cached_fetch_asks_for_the_defaults_once() {
        let source = Recording {
            schemas: 1,
            asked: RefCell::new(Vec::new()),
        };
        let cache = crate::vin_cache::VinCache::new(100);
        let vin = Vin::parse("1GB4K0C89KF100001").unwrap();
        cache.fetch(&source, &vin, None, 2026).unwrap();
        cache.fetch(&source, &vin, None, 2026).unwrap();
        let asked = source.asked.borrow();
        let defaults = asked.iter().filter(|(sql, _)| sql == DEFAULTS_SQL).count();
        assert_eq!(defaults, 1, "{asked:?}");
    }
}
