use rusqlite::Connection;
use wenmar_vehicles::schema::{SCHEMA, SCHEMA_VERSION};
use wenmar_vehicles::sqlite::SqliteSource;
use wenmar_vehicles::{Catalog, Scope};

/// A small catalog. Type bits: passenger car 4, truck 8, trailer 64, MPV
/// 128, incomplete vehicle 1024.
///
/// - Honda Civic 2018 to 2020. 2018 and 2019 have LX, Si and Touring; the
///   Si comes only with the 1.5L Turbo. 2020 has LX only.
/// - Honda CR-V 2019, with nothing below the model.
/// - Ford F-150 2019: one trim, two presets, engines told apart by the
///   eighth VIN character. Ford Ranger 2019.
/// - Chevrolet Silverado 2019: a trim, and series that are searchable but
///   not offered.
/// - Ram 2500 2019 and Pontiac 2000 1983: models that look like numbers.
/// - Ranger Trailers: a trailer maker, outside the default scope.
/// - Checker: a car maker with a model but no model year in 2019.
fn connection() -> Connection {
    let connection = Connection::open_in_memory().unwrap();
    connection
        .execute_batch("CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);")
        .unwrap();
    connection.execute_batch(SCHEMA).unwrap();
    connection
        .execute_batch(&format!(
            "INSERT INTO meta VALUES ('schema_version', '{SCHEMA_VERSION}');
             INSERT INTO catalog_type VALUES
               (2, 'Passenger Car'), (3, 'Truck'), (6, 'Trailer'),
               (7, 'Multipurpose Passenger Vehicle (MPV)'), (10, 'Incomplete Vehicle');
             INSERT INTO catalog_make VALUES
               (460, 'ford', 'Ford', 'ford', 2, 1032, 1),
               (467, 'chevrolet', 'Chevrolet', 'chevrolet', 3, 8, 1),
               (474, 'honda', 'Honda', 'honda', 4, 132, 1),
               (480, 'ram', 'Ram', 'ram', 9, 8, 1),
               (490, 'pontiac', 'Pontiac', 'pontiac', 38, 4, 1),
               (5000, 'ranger-trailers', 'Ranger Trailers', 'rangertrailers', NULL, 64, 0),
               (5001, 'checker', 'Checker', 'checker', NULL, 4, 1);
             INSERT INTO catalog_alias VALUES ('chevy', 467), ('chev', 467);
             INSERT INTO catalog_model VALUES
               (1801, 460, 'f-150', 'F-150', 'f150', 2019, 2019, 1032, 1),
               (1802, 460, 'ranger', 'Ranger', 'ranger', 2019, 2019, 8, 1),
               (1850, 467, 'silverado', 'Silverado', 'silverado', 2019, 2019, 8, 1),
               (1863, 474, 'civic', 'Civic', 'civic', 2018, 2020, 4, 1),
               (1865, 474, 'cr-v', 'CR-V', 'crv', 2019, 2019, 128, 1),
               (1900, 480, '2500', '2500', '2500', 2019, 2019, 8, 1),
               (1950, 490, '2000', '2000', '2000', 1983, 1983, 4, 1),
               (9100, 5000, 'tilt-deck', 'Tilt Deck', 'tiltdeck', 2019, 2019, 64, 0),
               (9200, 5001, 'marathon', 'Marathon', 'marathon', 1982, 1982, 4, 1);
             INSERT INTO catalog_vehicle VALUES
               (1, 1982, 5001, 9200, 4, 1, NULL),
               (2, 1983, 490, 1950, 4, 1, NULL),
               (3, 2018, 474, 1863, 4, 1, 1),
               (4, 2019, 460, 1801, 1032, 1, 2),
               (5, 2019, 460, 1802, 8, 1, NULL),
               (6, 2019, 467, 1850, 8, 1, 3),
               (7, 2019, 474, 1863, 4, 1, 1),
               (8, 2019, 474, 1865, 128, 1, NULL),
               (9, 2019, 480, 1900, 8, 1, NULL),
               (10, 2019, 5000, 9100, 64, 0, NULL),
               (11, 2020, 474, 1863, 4, 1, 4);
             INSERT INTO catalog_detail VALUES
               (1, NULL, 'FWD', NULL),
               (2, 'Pickup', NULL, NULL),
               (3, NULL, NULL, NULL),
               (4, 'Sedan', 'FWD', 'CVT');
             INSERT INTO catalog_submodel VALUES
               (1, 1, 'LX', 'lx', 'trim', 1, NULL, NULL, NULL),
               (2, 1, 'Si', 'si', 'trim', 1, 'Sedan', NULL, 'Manual'),
               (3, 1, 'Touring', 'touring', 'trim', 1, NULL, NULL, 'CVT'),
               (4, 2, 'Raptor', 'raptor', 'trim', 1, NULL, '4WD', NULL),
               (5, 2, 'XLT', 'xlt', 'preset', 1, NULL, NULL, NULL),
               (6, 2, 'Lariat', 'lariat', 'preset', 1, NULL, NULL, NULL),
               (7, 3, 'LT', 'lt', 'trim', 1, NULL, NULL, NULL),
               (8, 3, '1500', '1500', 'series', 0, NULL, NULL, NULL),
               (9, 3, '2500', '2500', 'series', 0, NULL, NULL, NULL),
               (10, 4, 'LX', 'lx', 'trim', 1, NULL, NULL, NULL);
             INSERT INTO catalog_engine VALUES
               (1, 1, '1.5L Turbo', NULL, 'vpic'),
               (2, 1, '2.0L', NULL, 'vpic'),
               (3, 2, '3.5L Turbo V6', '4G', 'vpic'),
               (4, 2, '5.0L V8', '5', 'vpic'),
               (5, 3, '5.3L V8', 'CR', 'vpic'),
               (6, 3, '6.2L', 'J', 'vpic'),
               (7, 4, '2.0L', NULL, 'preset');
             INSERT INTO catalog_submodel_engine VALUES (2, 1);
             INSERT INTO catalog_rename VALUES
               ('si/si hpt', 'Si'), ('touring edition', 'Touring'), ('1500 ld', '1500');"
        ))
        .unwrap();
    connection
}

fn catalog() -> Catalog<SqliteSource> {
    Catalog::new(SqliteSource::from_connection(connection()).unwrap()).unwrap()
}

// ----- opening -----

#[test]
fn refuses_a_file_of_another_schema_version() {
    let connection = connection();
    connection
        .execute(
            "UPDATE meta SET value = '2' WHERE key = 'schema_version'",
            [],
        )
        .unwrap();
    let error = SqliteSource::from_connection(connection)
        .unwrap_err()
        .to_string();
    assert_eq!(
        error,
        "data file has schema version 2, this build reads version 4; rebuild the data file with open-data build"
    );
    let empty = Connection::open_in_memory().unwrap();
    let error = SqliteSource::from_connection(empty)
        .unwrap_err()
        .to_string();
    assert!(error.contains("not a Wenmar Open data file"), "{error}");
}

#[test]
fn an_empty_catalog_answers_with_nothing() {
    let connection = Connection::open_in_memory().unwrap();
    connection
        .execute_batch("CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);")
        .unwrap();
    connection.execute_batch(SCHEMA).unwrap();
    connection
        .execute(
            "INSERT INTO meta VALUES ('schema_version', ?1)",
            [SCHEMA_VERSION],
        )
        .unwrap();
    let catalog = Catalog::new(SqliteSource::from_connection(connection).unwrap()).unwrap();
    assert!(catalog.years(Scope::All, "").unwrap().is_empty());
    assert!(catalog.makes(None, Scope::All, "", 50).unwrap().is_empty());
    assert!(
        catalog
            .search("2019 civic", Scope::All, 10)
            .unwrap()
            .is_empty()
    );
    assert_eq!(catalog.entry("2019_honda_civic").unwrap(), None);
}

// ----- the cascade -----

#[test]
fn years_newest_first() {
    let catalog = catalog();
    assert_eq!(
        catalog.years(Scope::Light, "").unwrap(),
        vec![2020, 2019, 2018, 1983, 1982]
    );
    assert_eq!(
        catalog.years(Scope::Light, "20").unwrap(),
        vec![2020, 2019, 2018]
    );
    assert_eq!(
        catalog.years(Scope::Light, "198").unwrap(),
        vec![1983, 1982]
    );
    assert_eq!(catalog.years(Scope::Type(6), "").unwrap(), vec![2019]);
    assert!(catalog.years(Scope::Light, "%").unwrap().is_empty());
    assert!(catalog.years(Scope::Light, "20x").unwrap().is_empty());
}

#[test]
fn a_year_term_of_any_length_finds_nothing_and_errors_nothing() {
    let catalog = catalog();
    // SQLite refuses a `LIKE` pattern of tens of thousands of characters.
    for digits in ["20190", "00002019", &"1".repeat(100_000)] {
        assert_eq!(
            catalog.years(Scope::All, digits).unwrap(),
            Vec::<u16>::new(),
            "{} digits",
            digits.len()
        );
    }
    assert_eq!(catalog.years(Scope::All, " 2019 ").unwrap(), vec![2019]);
}

fn make_names(
    catalog: &Catalog<SqliteSource>,
    year: Option<u16>,
    scope: Scope,
    term: &str,
) -> Vec<String> {
    catalog
        .makes(year, scope, term, 50)
        .unwrap()
        .into_iter()
        .map(|make| make.name)
        .collect()
}

#[test]
fn makes_popular_first_and_only_those_with_a_model_that_year() {
    let catalog = catalog();
    assert_eq!(
        make_names(&catalog, Some(2019), Scope::Light, ""),
        vec!["Ford", "Chevrolet", "Honda", "Ram"]
    );
    assert_eq!(
        make_names(&catalog, None, Scope::Light, ""),
        vec!["Ford", "Chevrolet", "Honda", "Ram", "Pontiac", "Checker"]
    );
    assert_eq!(
        make_names(&catalog, Some(2019), Scope::All, ""),
        vec!["Ford", "Chevrolet", "Honda", "Ram", "Ranger Trailers"]
    );
    assert_eq!(
        make_names(&catalog, Some(2019), Scope::Type(6), ""),
        vec!["Ranger Trailers"]
    );
    assert_eq!(
        make_names(&catalog, Some(1999), Scope::All, ""),
        Vec::<String>::new()
    );
}

#[test]
fn makes_by_prefix_or_alias() {
    let catalog = catalog();
    assert_eq!(
        make_names(&catalog, None, Scope::Light, "che"),
        vec!["Chevrolet", "Checker"]
    );
    assert_eq!(
        make_names(&catalog, None, Scope::Light, "Chevy"),
        vec!["Chevrolet"]
    );
    // `ra` is Ram, not the trailer maker, and never a make that merely contains it.
    assert_eq!(make_names(&catalog, None, Scope::Light, "ra"), vec!["Ram"]);
    assert_eq!(
        make_names(&catalog, None, Scope::All, "ra"),
        vec!["Ram", "Ranger Trailers"]
    );
    assert_eq!(
        make_names(&catalog, None, Scope::All, "%"),
        Vec::<String>::new()
    );
    let makes = catalog.makes(None, Scope::Light, "", 2).unwrap();
    assert_eq!(makes.len(), 2);
    assert_eq!((makes[0].id.as_str(), makes[0].popular), ("ford", true));
}

fn model_names(
    catalog: &Catalog<SqliteSource>,
    make: &str,
    year: Option<u16>,
    term: &str,
) -> Vec<String> {
    catalog
        .models(make, year, Scope::Light, term, 50)
        .unwrap()
        .into_iter()
        .map(|model| model.name)
        .collect()
}

#[test]
fn models_of_a_make_named_any_way() {
    let catalog = catalog();
    assert_eq!(
        model_names(&catalog, "ford", Some(2019), ""),
        vec!["F-150", "Ranger"]
    );
    assert_eq!(
        model_names(&catalog, "FORD", Some(2019), ""),
        vec!["F-150", "Ranger"]
    );
    assert_eq!(
        model_names(&catalog, "chevy", Some(2019), ""),
        vec!["Silverado"]
    );
    assert_eq!(
        model_names(&catalog, "honda", None, ""),
        vec!["Civic", "CR-V"]
    );
    assert_eq!(
        model_names(&catalog, "honda", Some(2020), ""),
        vec!["Civic"]
    );
    assert_eq!(
        model_names(&catalog, "nobody", Some(2019), ""),
        Vec::<String>::new()
    );
    assert_eq!(
        model_names(&catalog, "", Some(2019), ""),
        Vec::<String>::new()
    );
    // A trailer maker is outside the default scope.
    assert_eq!(
        model_names(&catalog, "ranger-trailers", Some(2019), ""),
        Vec::<String>::new()
    );
    let models = catalog.models("honda", None, Scope::Light, "", 50).unwrap();
    assert_eq!(
        (
            models[0].id.as_str(),
            models[0].year_from,
            models[0].year_to
        ),
        ("civic", 2018, 2020)
    );
}

#[test]
fn models_match_without_punctuation() {
    let catalog = catalog();
    assert_eq!(
        model_names(&catalog, "ford", Some(2019), "f150"),
        vec!["F-150"]
    );
    assert_eq!(
        model_names(&catalog, "ford", Some(2019), "F-1"),
        vec!["F-150"]
    );
    assert_eq!(
        model_names(&catalog, "honda", Some(2019), "crv"),
        vec!["CR-V"]
    );
    assert_eq!(
        model_names(&catalog, "honda", None, "c"),
        vec!["Civic", "CR-V"]
    );
    assert_eq!(
        model_names(&catalog, "honda", Some(2019), "%"),
        Vec::<String>::new()
    );
    assert_eq!(
        model_names(&catalog, "honda", Some(2019), "_"),
        Vec::<String>::new()
    );
}

fn submodel_names(
    catalog: &Catalog<SqliteSource>,
    make: &str,
    model: &str,
    year: u16,
    term: &str,
) -> Vec<String> {
    catalog
        .submodels(make, model, year, term)
        .unwrap()
        .into_iter()
        .map(|submodel| format!("{} ({}, {})", submodel.name, submodel.id, submodel.kind))
        .collect()
}

#[test]
fn submodels_offered_for_a_model_year() {
    let catalog = catalog();
    assert_eq!(
        submodel_names(&catalog, "honda", "civic", 2019, ""),
        vec!["LX (lx, trim)", "Si (si, trim)", "Touring (touring, trim)"]
    );
    assert_eq!(
        submodel_names(&catalog, "Honda", "Civic", 2020, ""),
        vec!["LX (lx, trim)"]
    );
    assert_eq!(
        submodel_names(&catalog, "ford", "F150", 2019, ""),
        vec![
            "Lariat (lariat, preset)",
            "Raptor (raptor, trim)",
            "XLT (xlt, preset)"
        ]
    );
    // Series are kept for search but not offered beside trims.
    assert_eq!(
        submodel_names(&catalog, "chevy", "silverado", 2019, ""),
        vec!["LT (lt, trim)"]
    );
    assert_eq!(
        submodel_names(&catalog, "honda", "civic", 2019, "s"),
        vec!["Si (si, trim)"]
    );
    assert!(submodel_names(&catalog, "honda", "cr-v", 2019, "").is_empty());
    assert!(submodel_names(&catalog, "honda", "civic", 1999, "").is_empty());
    assert!(submodel_names(&catalog, "honda", "prelude", 2019, "").is_empty());
}

fn engine_names(
    catalog: &Catalog<SqliteSource>,
    make: &str,
    model: &str,
    year: u16,
    submodel: Option<&str>,
    term: &str,
) -> Vec<String> {
    catalog
        .engines(make, model, year, submodel, term)
        .unwrap()
        .into_iter()
        .map(|engine| {
            format!(
                "{} ({}, {})",
                engine.label,
                engine.id,
                engine.vin8.as_deref().unwrap_or("-")
            )
        })
        .collect()
}

#[test]
fn engines_narrowed_by_the_submodel() {
    let catalog = catalog();
    assert_eq!(
        engine_names(&catalog, "honda", "civic", 2019, None, ""),
        vec!["1.5L Turbo (1-5l-turbo, -)", "2.0L (2-0l, -)"]
    );
    assert_eq!(
        engine_names(&catalog, "honda", "civic", 2019, Some("si"), ""),
        vec!["1.5L Turbo (1-5l-turbo, -)"]
    );
    assert_eq!(
        engine_names(&catalog, "honda", "civic", 2019, Some("Si"), ""),
        vec!["1.5L Turbo (1-5l-turbo, -)"]
    );
    // The LX does not narrow the list.
    assert_eq!(
        engine_names(&catalog, "honda", "civic", 2019, Some("lx"), "").len(),
        2
    );
    // A submodel the model year does not have.
    assert!(engine_names(&catalog, "honda", "civic", 2019, Some("type-r"), "").is_empty());
}

#[test]
fn engines_carry_the_eighth_vin_character() {
    let catalog = catalog();
    assert_eq!(
        engine_names(&catalog, "ford", "f-150", 2019, None, ""),
        vec!["3.5L Turbo V6 (3-5l-turbo-v6, 4G)", "5.0L V8 (5-0l-v8, 5)"]
    );
    assert_eq!(
        engine_names(&catalog, "ford", "f-150", 2019, None, "5"),
        vec!["5.0L V8 (5-0l-v8, 5)"]
    );
    assert_eq!(
        engine_names(&catalog, "ford", "f-150", 2019, None, "3.5l t"),
        vec!["3.5L Turbo V6 (3-5l-turbo-v6, 4G)"]
    );
    assert!(engine_names(&catalog, "ford", "f-150", 2019, None, "%").is_empty());
    let preset = catalog.engines("honda", "civic", 2020, None, "").unwrap();
    assert!(preset[0].preset);
}

// ----- entries by id -----

fn summary(catalog: &Catalog<SqliteSource>, id: &str) -> Option<String> {
    catalog.entry(id).unwrap().map(|entry| {
        assert_eq!(entry.id, id);
        entry.summary
    })
}

#[test]
fn an_id_names_an_entry_at_each_level() {
    let catalog = catalog();
    assert_eq!(
        summary(&catalog, "2019_honda_civic").as_deref(),
        Some("2019 Honda Civic, FWD")
    );
    assert_eq!(
        summary(&catalog, "2019_honda_civic_si").as_deref(),
        Some("2019 Honda Civic Si, Manual, FWD, Sedan")
    );
    assert_eq!(
        summary(&catalog, "2019_honda_civic_si_1-5l-turbo").as_deref(),
        Some("2019 Honda Civic Si, 1.5L Turbo, Manual, FWD, Sedan")
    );
    assert_eq!(
        summary(&catalog, "2019_ford_f-150__5-0l-v8").as_deref(),
        Some("2019 Ford F-150, 5.0L V8, Pickup")
    );
    assert_eq!(
        summary(&catalog, "2019_ford_f-150_raptor").as_deref(),
        Some("2019 Ford F-150 Raptor, 4WD, Pickup")
    );
    // A series has an id even though the submodel step does not offer it.
    assert_eq!(
        summary(&catalog, "2019_chevrolet_silverado_1500").as_deref(),
        Some("2019 Chevrolet Silverado 1500")
    );
    assert_eq!(
        summary(&catalog, "2019_honda_cr-v").as_deref(),
        Some("2019 Honda CR-V")
    );
    assert_eq!(
        summary(&catalog, "2020_honda_civic").as_deref(),
        Some("2020 Honda Civic, CVT, FWD, Sedan")
    );
}

#[test]
fn an_entry_lists_its_fields_and_vehicle_types() {
    let entry = catalog()
        .entry("2019_ford_f-150_raptor_3-5l-turbo-v6")
        .unwrap()
        .unwrap();
    assert_eq!(entry.year, 2019);
    assert_eq!(
        (entry.make.as_str(), entry.model.as_str()),
        ("Ford", "F-150")
    );
    assert_eq!(entry.submodel.as_deref(), Some("Raptor"));
    assert_eq!(entry.engine.as_deref(), Some("3.5L Turbo V6"));
    assert_eq!(entry.drive.as_deref(), Some("4WD"));
    assert_eq!(entry.body.as_deref(), Some("Pickup"));
    assert_eq!(entry.transmission, None);
    assert_eq!(entry.vehicle_types, vec!["Truck", "Incomplete Vehicle"]);

    let json = serde_json::to_value(&entry).unwrap();
    assert_eq!(json["id"], "2019_ford_f-150_raptor_3-5l-turbo-v6");
    assert_eq!(
        json["summary"],
        "2019 Ford F-150 Raptor, 3.5L Turbo V6, 4WD, Pickup"
    );
    assert!(json.get("transmission").is_none());
}

#[test]
fn what_is_not_in_the_catalog_has_no_entry() {
    let catalog = catalog();
    for id in [
        "",
        "garbage",
        "2019_honda",
        "2017_honda_civic",
        "2019_acura_civic",
        "2019_honda_prelude",
        "2019_honda_civic_type-r",
        "2019_honda_civic_si_6-2l",
        // The engine exists for the Civic, but the Si does not come with it.
        "2019_honda_civic_si_2-0l",
        "2019_Honda_Civic",
        "2019_honda_civic_%",
    ] {
        assert_eq!(catalog.entry(id).unwrap(), None, "{id:?}");
    }
}

// ----- search -----

fn found(catalog: &Catalog<SqliteSource>, text: &str) -> Vec<String> {
    catalog
        .search(text, Scope::Light, 10)
        .unwrap()
        .into_iter()
        .map(|entry| entry.id)
        .collect()
}

#[test]
fn search_reads_year_make_model_and_submodel() {
    let catalog = catalog();
    assert_eq!(
        found(&catalog, "2019 civic si"),
        vec!["2019_honda_civic_si", "2019_honda_civic"]
    );
    assert_eq!(
        found(&catalog, "Honda Civic 2019 Si"),
        vec!["2019_honda_civic_si", "2019_honda_civic"]
    );
    assert_eq!(found(&catalog, "2019 honda cr-v"), vec!["2019_honda_cr-v"]);
    assert_eq!(found(&catalog, "2019 ranger"), vec!["2019_ford_ranger"]);
}

#[test]
fn search_matches_without_punctuation_and_by_alias() {
    let catalog = catalog();
    assert_eq!(found(&catalog, "f150"), vec!["2019_ford_f-150"]);
    assert_eq!(found(&catalog, "F 150"), vec!["2019_ford_f-150"]);
    assert_eq!(found(&catalog, "crv"), vec!["2019_honda_cr-v"]);
    assert_eq!(
        found(&catalog, "chevy silverado"),
        vec!["2019_chevrolet_silverado"]
    );
    // No Chevrolet model is called 1500; a Silverado series is.
    assert_eq!(
        found(&catalog, "chevy 1500"),
        vec!["2019_chevrolet_silverado_1500"]
    );
}

#[test]
fn search_without_a_year_gives_the_newest_year_that_fits() {
    let catalog = catalog();
    assert_eq!(found(&catalog, "civic"), vec!["2020_honda_civic"]);
    // The 2020 Civic has no Si.
    assert_eq!(
        found(&catalog, "civic si"),
        vec!["2019_honda_civic_si", "2020_honda_civic"]
    );
    assert_eq!(
        found(&catalog, "ford"),
        vec!["2019_ford_f-150", "2019_ford_ranger"]
    );
    assert_eq!(
        found(&catalog, "2019 honda"),
        vec!["2019_honda_civic", "2019_honda_cr-v"]
    );
}

#[test]
fn a_number_is_a_year_only_when_it_can_be() {
    let catalog = catalog();
    assert_eq!(found(&catalog, "ram 2500"), vec!["2019_ram_2500"]);
    assert_eq!(found(&catalog, "2019 2500"), vec!["2019_ram_2500"]);
    // 2000 is a year the catalog covers, but nothing is found that way.
    assert_eq!(found(&catalog, "pontiac 2000"), vec!["1983_pontiac_2000"]);
}

#[test]
fn search_ranks_a_full_match_above_a_prefix_and_popular_makes_first() {
    let catalog = catalog();
    // `c` starts Civic and CR-V (Honda); nothing matches it in full.
    assert_eq!(
        found(&catalog, "2019 c"),
        vec!["2019_honda_civic", "2019_honda_cr-v"]
    );
    // `r` starts Ranger (Ford, rank 2); a model beats nothing.
    assert_eq!(found(&catalog, "2019 r"), vec!["2019_ford_ranger"]);
    assert_eq!(
        catalog.search("2019 honda", Scope::Light, 1).unwrap().len(),
        1
    );
    assert!(
        catalog
            .search("2019 honda", Scope::Light, 0)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn search_respects_the_scope() {
    let catalog = catalog();
    assert!(found(&catalog, "tilt deck").is_empty());
    let all: Vec<String> = catalog
        .search("ranger trailers tilt", Scope::All, 10)
        .unwrap()
        .into_iter()
        .map(|entry| entry.id)
        .collect();
    // The trailer maker's model explains all three words. The Ford Ranger
    // explains one, so it follows.
    assert_eq!(
        all,
        vec!["2019_ranger-trailers_tilt-deck", "2019_ford_ranger"]
    );
    assert!(
        catalog
            .search("civic", Scope::Type(6), 10)
            .unwrap()
            .is_empty()
    );
    assert!(
        catalog
            .search("civic", Scope::Type(250), 10)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn text_that_names_nothing_finds_nothing() {
    let catalog = catalog();
    let long = "civic ".repeat(5_000);
    for text in [
        "",
        "   ",
        "%",
        "%%% ___",
        "'; DROP TABLE catalog_make; --",
        "zzzz",
        "🚗",
        "2019",
    ] {
        assert!(found(&catalog, text).is_empty(), "{text:?}");
    }
    // Only the first six words are read: the first names a model and the
    // rest name nothing.
    assert_eq!(found(&catalog, &long), vec!["2020_honda_civic"]);
    assert_eq!(found(&catalog, &"a".repeat(100_000)), Vec::<String>::new());
    // The tables are still there.
    assert_eq!(found(&catalog, "f150"), vec!["2019_ford_f-150"]);
}

// ----- from a decoded VIN -----

use wenmar_vin::{DecodeOptions, Decoded, Decoder, Element, Manufacturer, MemoryData};

/// A decode of `vin` from patterns given as (keys, element, value).
fn decode(wmi: &str, make: &str, vin: &str, patterns: &[(&str, Element, &str)]) -> Decoded {
    let mut data = MemoryData::new()
        .with_manufacturer(Manufacturer {
            wmi: wmi.to_owned(),
            name: format!("{make} Motor Co"),
            make: Some(make.to_owned()),
            country: None,
            vehicle_type: None,
            vehicle_type_id: None,
            light_vehicle: true,
        })
        .with_schema(wmi, 1, 2016, None);
    for (keys, element, value) in patterns {
        data = data.with_pattern(1, keys, *element, value);
    }
    let options = DecodeOptions {
        model_year: None,
        current_year: Some(2026),
    };
    Decoder::new(data).decode(vin, options).unwrap()
}

const CIVIC: &str = "2HGFC1E50KH000001";
const F150: &str = "1FTFW1E55KFA00001";

#[test]
fn a_decode_reaches_the_entry_the_cascade_would() {
    let decoded = decode(
        "2HG",
        "Honda",
        CIVIC,
        &[
            ("FC1**", Element::Model, "Civic"),
            ("FC1*5", Element::Trim, "Si"),
            ("FC1**", Element::DisplacementL, "1.5"),
            ("FC1**", Element::Turbo, "Yes"),
            ("FC1**", Element::BodyClass, "Coupe"),
            ("FC1*5", Element::TransmissionStyle, "Manual/Standard"),
        ],
    );
    assert_eq!(decoded.year, Some(2019));
    let selection = catalog().selection(&decoded).unwrap().unwrap();
    assert_eq!(selection.vehicle_id, "2019_honda_civic");
    assert_eq!(selection.submodel_id.as_deref(), Some("si"));
    assert_eq!(selection.engine_id.as_deref(), Some("1-5l-turbo"));
    assert_eq!(selection.entry.id, "2019_honda_civic_si_1-5l-turbo");
    // The decode's own body beats the catalog's, which only knows what all Si share.
    assert_eq!(
        selection.entry.summary,
        "2019 Honda Civic Si, 1.5L Turbo, Manual, FWD, Coupe"
    );
}

#[test]
fn the_eighth_character_settles_the_engine_when_the_decode_has_none() {
    let decoded = decode("1FT", "FORD", F150, &[("*W1E*", Element::Model, "F-150")]);
    assert_eq!(decoded.engine, None);
    let selection = catalog().selection(&decoded).unwrap().unwrap();
    assert_eq!(selection.vehicle_id, "2019_ford_f-150");
    assert_eq!(selection.submodel_id, None);
    assert_eq!(selection.engine_id.as_deref(), Some("5-0l-v8"));
    assert_eq!(selection.entry.id, "2019_ford_f-150__5-0l-v8");
}

#[test]
fn a_decoded_label_without_a_cylinder_layout_still_finds_its_engine() {
    // The catalog has `5.3L V8`; this decode says `5.3L`.
    let decoded = decode(
        "1GC",
        "Chevrolet",
        "1GCUYDED0KZ000001",
        &[
            ("*****", Element::Model, "Silverado"),
            ("*****", Element::DisplacementL, "5.3"),
            ("*****", Element::Series, "1500"),
        ],
    );
    let selection = catalog().selection(&decoded).unwrap().unwrap();
    assert_eq!(selection.engine_id.as_deref(), Some("5-3l-v8"));
    // With no trim, the series is the submodel.
    assert_eq!(selection.submodel_id.as_deref(), Some("1500"));
    assert_eq!(selection.entry.id, "2019_chevrolet_silverado_1500_5-3l-v8");
}

#[test]
fn a_list_of_trims_selects_no_submodel() {
    let decoded = decode(
        "2HG",
        "Honda",
        CIVIC,
        &[
            ("FC1**", Element::Model, "Civic"),
            ("FC1**", Element::Trim, "LX, Si"),
        ],
    );
    let selection = catalog().selection(&decoded).unwrap().unwrap();
    assert_eq!(selection.submodel_id, None);
    assert_eq!(selection.engine_id, None);
    assert_eq!(selection.entry.id, "2019_honda_civic");

    // A list with one trim the catalog knows selects it.
    let decoded = decode(
        "2HG",
        "Honda",
        CIVIC,
        &[
            ("FC1**", Element::Model, "Civic"),
            ("FC1**", Element::Trim, "Si, Si HPT"),
        ],
    );
    let selection = catalog().selection(&decoded).unwrap().unwrap();
    assert_eq!(selection.submodel_id.as_deref(), Some("si"));
}

#[test]
fn a_trim_the_build_renamed_selects_the_submodel_it_became() {
    // vPIC's trim for the Civic Si is `Si/Si HPT`. The build stores it as
    // `Si`, and a decode still says `Si/Si HPT`.
    let trim = |raw: &str| {
        let decoded = decode(
            "2HG",
            "Honda",
            CIVIC,
            &[
                ("FC1**", Element::Model, "Civic"),
                ("FC1**", Element::Trim, raw),
                ("FC1**", Element::DisplacementL, "1.5"),
                ("FC1**", Element::Turbo, "Yes"),
            ],
        );
        catalog().selection(&decoded).unwrap().unwrap()
    };
    let selection = trim("Si/Si HPT");
    assert_eq!(selection.submodel_id.as_deref(), Some("si"));
    assert_eq!(selection.entry.id, "2019_honda_civic_si_1-5l-turbo");
    // Matched as the build matches it: any case, spaces tidied.
    assert_eq!(trim("SI/SI   hpt").submodel_id.as_deref(), Some("si"));
    // Each trim of a list is renamed on its own, as the build does.
    assert_eq!(
        trim("Touring Edition, EX").submodel_id.as_deref(),
        Some("touring")
    );
    assert_eq!(trim("Si/Si HPT, Touring Edition").submodel_id, None);
    // A spelling that was not renamed is still not found.
    assert_eq!(trim("Si/Si").submodel_id, None);

    // A series is renamed the same way.
    let decoded = decode(
        "1GC",
        "Chevrolet",
        "1GCUYDED0KZ000001",
        &[
            ("*****", Element::Model, "Silverado"),
            ("*****", Element::Series, "1500 LD"),
        ],
    );
    let selection = catalog().selection(&decoded).unwrap().unwrap();
    assert_eq!(selection.submodel_id.as_deref(), Some("1500"));
}

#[test]
fn a_decode_the_catalog_cannot_place_selects_nothing() {
    let catalog = catalog();
    // A model the catalog does not have.
    let decoded = decode(
        "2HG",
        "Honda",
        CIVIC,
        &[("FC1**", Element::Model, "Prelude")],
    );
    assert_eq!(catalog.selection(&decoded).unwrap(), None);
    // No model at all.
    let decoded = decode("2HG", "Honda", CIVIC, &[("FC1**", Element::Trim, "Si")]);
    assert_eq!(catalog.selection(&decoded).unwrap(), None);
    // A model year the catalog does not have (2016).
    let decoded = decode(
        "2HG",
        "Honda",
        "2HGFC1E50GH000001",
        &[("FC1**", Element::Model, "Civic")],
    );
    assert_eq!(decoded.year, Some(2016));
    assert_eq!(catalog.selection(&decoded).unwrap(), None);
    // No year: position 10 holds a character that is not a year code.
    let decoded = decode(
        "2HG",
        "Honda",
        "2HGFC1E500H000001",
        &[("FC1**", Element::Model, "Civic")],
    );
    assert_eq!(decoded.year, None);
    assert_eq!(catalog.selection(&decoded).unwrap(), None);
}

// ----- names that share an id form or a matching form -----

/// The small catalog, plus what the real data has that it does not:
///
/// - Two trailer makers whose names differ only in punctuation. The one
///   with the lower id holds the plain id form, and is listed second.
/// - Infiniti, with the alias `infinity`, and a trailer maker called
///   Infinity.
/// - Oshkosh, with `H Series` to 2012 and `H-Series` from 2013.
fn twins() -> Catalog<SqliteSource> {
    let connection = connection();
    connection
        .execute_batch(
            "INSERT INTO catalog_make VALUES
               (1602, 'b-b-trailers', 'B+B Trailers', 'bbtrailers', NULL, 64, 0),
               (7310, 'b-b-trailers-2', 'B & B Trailers', 'bbtrailers', NULL, 64, 0),
               (4800, 'infiniti', 'Infiniti', 'infiniti', 20, 4, 1),
               (12764, 'infinity', 'Infinity', 'infinity', NULL, 64, 0),
               (700, 'oshkosh', 'Oshkosh', 'oshkosh', NULL, 8, 1);
             INSERT INTO catalog_alias VALUES ('infinity', 4800);
             INSERT INTO catalog_model VALUES
               (9300, 1602, 'dump', 'Dump', 'dump', 2019, 2019, 64, 0),
               (9301, 7310, 'utility', 'Utility', 'utility', 2019, 2019, 64, 0),
               (9302, 4800, 'q50', 'Q50', 'q50', 2019, 2019, 4, 1),
               (9303, 12764, 'cargo', 'Cargo', 'cargo', 2019, 2019, 64, 0),
               (9304, 700, 'h-series', 'H Series', 'hseries', 1995, 2012, 8, 1),
               (9305, 700, 'h-series-2', 'H-Series', 'hseries', 2013, 2027, 8, 1);
             INSERT INTO catalog_vehicle VALUES
               (20, 2019, 1602, 9300, 64, 0, NULL),
               (21, 2019, 7310, 9301, 64, 0, NULL),
               (22, 2019, 4800, 9302, 4, 1, NULL),
               (23, 2019, 12764, 9303, 64, 0, NULL),
               (24, 2000, 700, 9304, 8, 1, 10),
               (25, 2019, 700, 9305, 8, 1, 11);
             INSERT INTO catalog_detail VALUES (10, NULL, NULL, NULL), (11, NULL, NULL, NULL);
             INSERT INTO catalog_engine VALUES
               (20, 10, '8.3L', NULL, 'vpic'),
               (21, 11, '12.8L', NULL, 'vpic');",
        )
        .unwrap();
    Catalog::new(SqliteSource::from_connection(connection).unwrap()).unwrap()
}

#[test]
fn every_make_id_names_its_own_make_in_the_next_step() {
    let catalog = twins();
    let models = |make: &str, scope: Scope| -> Vec<String> {
        catalog
            .models(make, None, scope, "", 50)
            .unwrap()
            .into_iter()
            .map(|model| model.name)
            .collect()
    };
    // The id the make step hands out, whichever make is listed first.
    assert_eq!(models("b-b-trailers", Scope::All), vec!["Dump"]);
    assert_eq!(models("b-b-trailers-2", Scope::All), vec!["Utility"]);
    // An exact name, when two makes share a matching form.
    assert_eq!(models("B+B Trailers", Scope::All), vec!["Dump"]);
    assert_eq!(models("b & b trailers", Scope::All), vec!["Utility"]);
    // An id form or a name beats another make's alias.
    assert_eq!(models("infinity", Scope::All), vec!["Cargo"]);
    assert_eq!(models("Infinity", Scope::All), vec!["Cargo"]);
    // Out of scope, the id form names nothing and the alias still works.
    assert_eq!(models("infinity", Scope::Light), vec!["Q50"]);

    // Every id handed out leads back to the same make.
    for make in catalog.makes(None, Scope::All, "", 500).unwrap() {
        let found = catalog.index().resolve(&make.id, Scope::All).unwrap();
        assert_eq!(found.name, make.name, "{}", make.id);
        let found = catalog.index().resolve(&make.name, Scope::All).unwrap();
        assert_eq!(found.slug, make.id, "{}", make.name);
    }
}

#[test]
fn every_model_id_names_its_own_model_in_the_next_step() {
    let catalog = twins();
    let engines = |model: &str, year: u16| -> Vec<String> {
        catalog
            .engines("oshkosh", model, year, None, "")
            .unwrap()
            .into_iter()
            .map(|engine| engine.label)
            .collect()
    };
    // The ids the model step hands out.
    assert_eq!(engines("h-series", 2000), vec!["8.3L"]);
    assert_eq!(engines("h-series-2", 2019), vec!["12.8L"]);
    assert!(engines("h-series", 2019).is_empty());
    // The names as written.
    assert_eq!(engines("H Series", 2000), vec!["8.3L"]);
    assert_eq!(engines("H-Series", 2019), vec!["12.8L"]);
    // Anything looser goes to the newer model, as before.
    assert_eq!(engines("hseries", 2019), vec!["12.8L"]);
}

#[test]
fn a_decoded_make_reaches_the_make_of_that_name() {
    let catalog = twins();
    for (make, model, id) in [
        ("B+B Trailers", "Dump", "2019_b-b-trailers_dump"),
        ("B & B TRAILERS", "Utility", "2019_b-b-trailers-2_utility"),
        ("INFINITY", "Cargo", "2019_infinity_cargo"),
        ("INFINITI", "Q50", "2019_infiniti_q50"),
    ] {
        let decoded = decode("2HG", make, CIVIC, &[("FC1**", Element::Model, model)]);
        let selection = catalog.selection(&decoded).unwrap().unwrap();
        assert_eq!(selection.vehicle_id, id);
    }
}

// ----- how search reads the tables -----

/// The steps SQLite takes to answer a statement.
fn plan(connection: &Connection, sql: &str) -> Vec<String> {
    let mut statement = connection
        .prepare(&format!("EXPLAIN QUERY PLAN {sql}"))
        .unwrap();
    // The plan does not depend on the values, so every parameter is NULL.
    let nulls = vec![rusqlite::types::Null; statement.parameter_count()];
    statement
        .query_map(rusqlite::params_from_iter(nulls), |row| {
            row.get::<_, String>(3)
        })
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

// `catalog_vehicle` has a row for every model year: 490,000 in the 2026.09
// data file, against 31,470 models. A search runs a dozen of these
// statements, so none of them may read that table from end to end.
#[test]
fn the_search_statements_do_not_read_every_model_year() {
    use wenmar_vehicles::sql;

    let connection = connection();
    for (name, statement) in [
        ("SEARCH_MODELS", sql::SEARCH_MODELS),
        ("SEARCH_MODELS_PREFIX", sql::SEARCH_MODELS_PREFIX),
        ("SEARCH_MAKE_MODELS", sql::SEARCH_MAKE_MODELS),
        ("SEARCH_SUBMODELS", sql::SEARCH_SUBMODELS),
        ("SEARCH_MAKE_SUBMODELS", sql::SEARCH_MAKE_SUBMODELS),
    ] {
        let plan = plan(&connection, statement);
        // Model years are reached from their model.
        assert!(
            plan.iter()
                .any(|step| step.starts_with("SEARCH v USING INDEX catalog_vehicle_model")),
            "{name}: {plan:#?}"
        );
        assert!(
            !plan.iter().any(|step| step.starts_with("SCAN v")),
            "{name}: {plan:#?}"
        );
    }
}

#[test]
fn search_gives_the_newest_year_inside_the_scope() {
    let connection = connection();
    // A model that was a truck until 2018 and has been a trailer since. A
    // model's types, and its make's, are those of all its years together.
    connection
        .execute_batch(
            "UPDATE catalog_make SET types = 1096 WHERE id = 460;
             INSERT INTO catalog_model VALUES
               (1803, 460, 'hauler', 'Hauler', 'hauler', 2017, 2019, 72, 1);
             INSERT INTO catalog_vehicle VALUES
               (20, 2017, 460, 1803, 8, 1, NULL),
               (21, 2018, 460, 1803, 8, 1, NULL),
               (22, 2019, 460, 1803, 64, 0, NULL);",
        )
        .unwrap();
    let catalog = Catalog::new(SqliteSource::from_connection(connection).unwrap()).unwrap();
    let ids = |text: &str, scope: Scope| -> Vec<String> {
        catalog
            .search(text, scope, 10)
            .unwrap()
            .into_iter()
            .map(|entry| entry.id)
            .collect()
    };
    for text in ["hauler", "haul", "ford hauler", "ford haul"] {
        assert_eq!(ids(text, Scope::Light), ["2018_ford_hauler"], "{text}");
        assert_eq!(ids(text, Scope::All), ["2019_ford_hauler"], "{text}");
        assert_eq!(ids(text, Scope::Type(3)), ["2018_ford_hauler"], "{text}");
        assert_eq!(ids(text, Scope::Type(6)), ["2019_ford_hauler"], "{text}");
        assert_eq!(ids(text, Scope::Type(2)), Vec::<String>::new(), "{text}");
    }
    assert_eq!(ids("2019 hauler", Scope::Light), Vec::<String>::new());
    assert_eq!(ids("2019 hauler", Scope::All), ["2019_ford_hauler"]);
    assert_eq!(ids("2017 haul", Scope::Light), ["2017_ford_hauler"]);
}

#[test]
fn only_the_whole_text_matches_the_start_of_a_model_name() {
    let catalog = catalog();
    // `civ` begins Civic, and is everything that was typed.
    assert_eq!(found(&catalog, "civ"), vec!["2020_honda_civic"]);
    assert_eq!(found(&catalog, "honda civ"), vec!["2020_honda_civic"]);
    // With more words after it, a model has to be named in full.
    assert_eq!(found(&catalog, "civ si"), Vec::<String>::new());
    assert_eq!(found(&catalog, "2019 civ si"), Vec::<String>::new());
    // A matching form is letters and digits, so nothing typed is a pattern.
    assert_eq!(
        found(&catalog, "c%"),
        vec!["2020_honda_civic", "2019_honda_cr-v"]
    );
    assert_eq!(found(&catalog, "cr_"), vec!["2019_honda_cr-v"]);
    assert_eq!(found(&catalog, "_iv"), Vec::<String>::new());
}
