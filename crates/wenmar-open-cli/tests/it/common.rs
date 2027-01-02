//! A small data file, built with `rusqlite` the way `open-data` builds the
//! real one, and a way to run the tool in this process.

// These helpers are shared by every test module, and not every module uses
// every one of them.
#![allow(dead_code)]

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde_json::Value;
use tempfile::TempDir;
use wenmar_open_cli::env::{DATA_FILE, Env, SHOP_FILE};

/// A Hyundai Kona, model year 2023. Its check digit is right.
pub const KONA: &str = "KM8K2CAB4PU001140";
/// The same VIN with a wrong check digit.
pub const KONA_BAD_CHECK: &str = "KM8K2CAB0PU001140";
/// A VIN whose model, in the data, carries terminal control characters.
/// Data is never trusted to be plain text.
pub const HOSTILE: &str = "KM8K3CAB4PU001140";
/// No manufacturer is registered for `ZZZ`.
pub const UNKNOWN: &str = "ZZZK2CAB4PU001140";

const DECODER_ROWS: &str = "
INSERT INTO meta VALUES
  ('data_version', '2026.09'),
  ('vpic_release', 'vPICList_lite_2026_09'),
  ('built_at', '2026-10-01 04:25:57');
INSERT INTO wmi VALUES
  ('KM8', 'Hyundai Motor Co', 'Hyundai', 'South Korea', 'Multipurpose Passenger Vehicle (MPV)', 1, 7);
INSERT INTO wmi_make VALUES ('KM8', 498);
INSERT INTO wmi_schema VALUES ('KM8', 1, 2022, NULL), ('KM8', 2, 1990, 1995);
INSERT INTO pattern VALUES
  (10, 1, 'K2***', 28, 'Kona', '2022-05-01 00:00:00', 'Hyundai', '900'),
  (11, 1, 'K[2-3]CA', 38, 'SE', '2022-05-01 00:00:00', NULL, 'SE'),
  (13, 1, '*****|*U', 31, 'Ulsan', '2022-05-01 00:00:00', NULL, 'Ulsan'),
  (15, 2, 'K2***', 28, 'Old Model', '1995-01-01 00:00:00', 'Hyundai', '901'),
  (16, 1, 'K2***', 18, 'G4NH', '2022-05-01 00:00:00', NULL, 'G4NH'),
  (17, 1, 'K2***', 13, '2.0', '2022-05-01 00:00:00', NULL, '2.0'),
  (18, 1, 'K2***', 5, 'Sport Utility Vehicle (SUV)/Multi-Purpose Vehicle (MPV)', '2022-05-01 00:00:00', NULL, '7'),
  (19, 1, 'K3***', 28, 'Kona' || char(27) || '[31m' || char(7) || ' Red', '2022-05-01 00:00:00', 'Hyundai', '902');
INSERT INTO spec_schema VALUES (50, 498, 7);
INSERT INTO spec_schema_model VALUES (50, 900);
INSERT INTO spec_schema_year VALUES (50, 2023);
INSERT INTO spec_row VALUES
  (1, 10, 50, 1, 38, 'SE', 'SE', '2023-01-01 00:00:00'),
  (2, 10, 50, 0, 86, '1', 'Standard', '2023-01-01 00:00:00'),
  (6, 10, 50, 0, 168, '1', 'Direct', '2023-01-01 00:00:00'),
  (7, 10, 50, 0, 37, '2', 'Automatic', '2023-01-01 00:00:00');
INSERT INTO engine_model_row VALUES
  (1, 'g4nh', 9, '4', '4', '2020-01-01 00:00:00'),
  (2, 'g4nh', 24, '4', 'Gasoline', '2020-01-01 00:00:00');
";

/// Type bits: passenger car 4, truck 8, trailer 64, MPV 128.
const CATALOG_ROWS: &str = "
INSERT INTO catalog_type VALUES
  (2, 'Passenger Car'), (3, 'Truck'), (6, 'Trailer'),
  (7, 'Multipurpose Passenger Vehicle (MPV)');
INSERT INTO catalog_make VALUES
  (460, 'ford', 'Ford', 'ford', 2, 8, 1),
  (467, 'chevrolet', 'Chevrolet', 'chevrolet', 3, 8, 1),
  (474, 'honda', 'Honda', 'honda', 4, 132, 1),
  (498, 'hyundai', 'Hyundai', 'hyundai', 12, 132, 1),
  (5000, 'ranger-trailers', 'Ranger Trailers', 'rangertrailers', NULL, 64, 0);
INSERT INTO catalog_alias VALUES ('chevy', 467);
INSERT INTO catalog_model VALUES
  (900, 498, 'kona', 'Kona', 'kona', 2022, 2023, 128, 1),
  (1801, 460, 'f-150', 'F-150', 'f150', 2019, 2019, 8, 1),
  (1850, 467, 'silverado', 'Silverado', 'silverado', 2019, 2019, 8, 1),
  (1863, 474, 'civic', 'Civic', 'civic', 2018, 2020, 4, 1),
  (1865, 474, 'cr-v', 'CR-V', 'crv', 2019, 2019, 128, 1),
  (9100, 5000, 'tilt-deck', 'Tilt Deck', 'tiltdeck', 2019, 2019, 64, 0);
INSERT INTO catalog_vehicle VALUES
  (1, 2018, 474, 1863, 4, 1, 1),
  (2, 2019, 460, 1801, 8, 1, 2),
  (3, 2019, 467, 1850, 8, 1, 3),
  (4, 2019, 474, 1863, 4, 1, 1),
  (5, 2019, 474, 1865, 128, 1, NULL),
  (6, 2019, 5000, 9100, 64, 0, NULL),
  (7, 2020, 474, 1863, 4, 1, 4),
  (8, 2022, 498, 900, 128, 1, 5),
  (9, 2023, 498, 900, 128, 1, 5);
INSERT INTO catalog_detail VALUES
  (1, NULL, 'FWD', NULL),
  (2, 'Pickup', NULL, NULL),
  (3, NULL, NULL, NULL),
  (4, 'Sedan', 'FWD', 'CVT'),
  (5, 'SUV', NULL, NULL);
INSERT INTO catalog_submodel VALUES
  (1, 1, 'LX', 'lx', 'trim', 1, NULL, NULL, NULL),
  (2, 1, 'Si', 'si', 'trim', 1, 'Sedan', NULL, 'Manual'),
  (3, 1, 'Touring', 'touring', 'trim', 1, NULL, NULL, 'CVT'),
  (4, 2, 'Raptor', 'raptor', 'trim', 1, NULL, '4WD', NULL),
  (5, 2, 'XLT', 'xlt', 'preset', 1, NULL, NULL, NULL),
  (7, 3, 'LT', 'lt', 'trim', 1, NULL, NULL, NULL),
  (10, 4, 'LX', 'lx', 'trim', 1, NULL, NULL, NULL),
  (11, 5, 'SE', 'se', 'trim', 1, NULL, NULL, NULL),
  (12, 5, 'Limited', 'limited', 'trim', 1, NULL, NULL, NULL);
INSERT INTO catalog_engine VALUES
  (1, 1, '1.5L Turbo', NULL, 'vpic'),
  (2, 1, '2.0L', NULL, 'vpic'),
  (3, 2, '3.5L Turbo V6', '4G', 'vpic'),
  (4, 2, '5.0L V8', '5', 'vpic'),
  (5, 3, '5.3L V8', 'CR', 'vpic'),
  (7, 4, '2.0L', NULL, 'preset'),
  (8, 5, '2.0L', 'A', 'vpic'),
  (9, 5, '1.6L Turbo', NULL, 'vpic');
INSERT INTO catalog_submodel_engine VALUES (2, 1);
";

/// Opens a throwaway test database to write to. It does not wait for the
/// disk after each statement: on a busy disk that wait was nearly all the
/// time these tests took, and nothing here has to survive a power cut.
pub fn writable(path: impl AsRef<std::path::Path>) -> Connection {
    let connection = Connection::open(path).unwrap();
    connection
        .execute_batch("PRAGMA synchronous = OFF;")
        .unwrap();
    connection
}

/// A data directory in a temporary directory, removed when dropped.
pub struct Fixture {
    directory: TempDir,
}

impl Fixture {
    /// The data directory.
    pub fn directory(&self) -> &Path {
        self.directory.path()
    }

    /// The data file inside it.
    pub fn file(&self) -> PathBuf {
        self.directory.path().join(DATA_FILE)
    }

    /// The shop file inside it.
    pub fn shop_file(&self) -> PathBuf {
        self.directory.path().join(SHOP_FILE)
    }

    /// The names of the files in the data directory.
    pub fn files(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.directory())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }
}

/// Writes a data file of the given schema version at `path`.
pub fn write_data_file(path: &Path, schema_version: &str, data_version: &str) {
    let connection = writable(path);
    connection
        .execute_batch(wenmar_vin::sqlite::SCHEMA)
        .unwrap();
    connection
        .execute_batch(&format!(
            "INSERT INTO meta VALUES ('schema_version', '{schema_version}');"
        ))
        .unwrap();
    connection.execute_batch(DECODER_ROWS).unwrap();
    connection
        .execute_batch(&format!(
            "UPDATE meta SET value = '{data_version}' WHERE key = 'data_version';"
        ))
        .unwrap();
    connection
        .execute_batch(wenmar_vehicles::schema::SCHEMA)
        .unwrap();
    connection.execute_batch(CATALOG_ROWS).unwrap();
    connection.close().unwrap();
}

/// An empty data directory.
pub fn empty_dir() -> Fixture {
    Fixture {
        directory: tempfile::tempdir().unwrap(),
    }
}

/// A data directory holding a data file of the current schema version.
pub fn data_dir() -> Fixture {
    let fixture = empty_dir();
    write_data_file(
        &fixture.file(),
        wenmar_vehicles::schema::SCHEMA_VERSION,
        "2026.09",
    );
    fixture
}

/// A data directory holding a data file of an older schema version.
pub fn old_data_dir() -> Fixture {
    let fixture = empty_dir();
    write_data_file(&fixture.file(), "2", "2026.03");
    fixture
}

/// An address on this computer that refuses connections. No test may
/// reach the real API.
pub const NO_API: &str = "http://127.0.0.1:1";

/// Surroundings with no terminal, no home directory, this data directory,
/// and no API to fall back on.
pub fn env(fixture: &Fixture) -> Env {
    Env {
        data_dir: Some(fixture.directory().to_path_buf()),
        api: Some(NO_API.to_owned()),
        releases: Some(NO_API.to_owned()),
        ..Env::default()
    }
}

/// What one invocation did.
pub struct Run {
    pub code: u8,
    pub stdout: String,
    pub stderr: String,
}

impl Run {
    /// Standard output as JSON.
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.stdout)
            .unwrap_or_else(|error| panic!("{error}: {:?} / {:?}", self.stdout, self.stderr))
    }

    /// Standard error as JSON: `{ "error": { ... } }`.
    pub fn error(&self) -> Value {
        serde_json::from_str(&self.stderr)
            .unwrap_or_else(|error| panic!("{error}: {:?} / {:?}", self.stderr, self.stdout))
    }
}

/// Runs the tool in this process with the given standard input.
pub fn run_with_input(env: &Env, args: &[&str], input: &[u8]) -> Run {
    let mut args: Vec<OsString> = args.iter().map(OsString::from).collect();
    args.insert(0, OsString::from("wenmar-open"));
    let mut stdin = input;
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    let code = wenmar_open_cli::run(args, env, &mut stdin, &mut stdout, &mut stderr);
    Run {
        code,
        stdout: String::from_utf8(stdout).unwrap(),
        stderr: String::from_utf8(stderr).unwrap(),
    }
}

/// Runs the tool in this process.
pub fn run(env: &Env, args: &[&str]) -> Run {
    run_with_input(env, args, b"")
}

// ----- the shop file -----

/// The `datasets` value of the fixture shop file: the recalls of both
/// countries.
pub const SHOP_DATASETS: &str = r#"{"recalls_us":{"as_of":"2026-10-11","rows":3,"licence":"public-domain","attribution":""},"recalls_ca":{"as_of":"2026-10-06","rows":1,"licence":"ogl-canada","attribution":"Contains information licensed under the Open Government Licence - Canada."}}"#;

/// Four campaigns against the catalog above. The columns are those of
/// `wenmar_shopdata::schema::RECALLS`, in order. The Kona of model year
/// 2023, which [`KONA`] decodes to, has three: one with the "do not drive"
/// advisory, one with "park outside" and one Canadian.
pub const SHOP_ROWS: &str = "
INSERT INTO recall VALUES
  (1, 'nhtsa', '19V888000', 'General Motors LLC', '2019-12-12', '2020-03-09', 'ELECTRICAL SYSTEM:12V/24V/48V BATTERY:CABLES', NULL, NULL, NULL, 'The battery cable nut may be loose.', 'A fire may start.', 'Dealers will tighten the nut.', NULL, NULL, 'N192273510', NULL, 350371, 0, 0),
  (2, 'nhtsa', '23V123000', 'Hyundai Motor America', '2023-03-02', '2023-04-20', 'ELECTRICAL SYSTEM:WIRING', NULL, NULL, NULL, 'A wiring harness may overheat.', 'A fire may start while the vehicle is parked.', 'Dealers will replace the harness.', NULL, NULL, '240', '91850-J9000', 5000, 0, 1),
  (3, 'nhtsa', '24V456000', 'Hyundai Motor America', '2024-05-10', NULL, 'SERVICE BRAKES, HYDRAULIC', NULL, NULL, NULL, 'The brake control unit may fail.', 'Braking distance may increase.', 'Dealers will replace the unit.', NULL, NULL, '257', NULL, 800, 1, 0),
  (4, 'tc', '2023101', NULL, '2023-03-10', NULL, 'Electrical', 'Circuit electrique', 'Safety Mfr', 'Securite - fabricant', 'Issue:' || char(10) || 'A wiring harness may overheat.', NULL, NULL, NULL, 'Un faisceau peut surchauffer.', '240', NULL, 410, NULL, NULL);
INSERT INTO recall_vehicle VALUES
  (1, 2019, 467, 1850, 'CHEVROLET', 'SILVERADO 1500', 'base', '2018-07-11', '2019-11-22'),
  (1, 2019, NULL, NULL, 'GMC', 'SIERRA 1500', NULL, NULL, NULL),
  (2, 2023, 498, 900, 'HYUNDAI', 'KONA', 'exact', '2022-09-01', '2023-01-31'),
  (3, 2023, 498, 900, 'HYUNDAI', 'KONA ELECTRIC', 'base', NULL, NULL),
  (4, 2023, 498, 900, 'HYUNDAI', 'KONA', 'exact', NULL, NULL);
";

/// Writes a shop file at `path`: version `data_version`, matched against
/// the data file of version `catalog_data_version`, holding the recalls
/// above.
pub fn write_shop_file(path: &Path, data_version: &str, catalog_data_version: &str) {
    let connection = writable(path);
    connection
        .execute_batch(wenmar_shopdata::schema::META)
        .unwrap();
    for (key, value) in [
        ("schema_version", wenmar_shopdata::schema::SCHEMA_VERSION),
        ("data_version", data_version),
        ("catalog_data_version", catalog_data_version),
        ("built_at", "2026-10-12 06:00:00"),
        ("datasets", SHOP_DATASETS),
    ] {
        connection
            .execute(
                "INSERT INTO meta (key, value) VALUES (?1, ?2)",
                [key, value],
            )
            .unwrap();
    }
    connection
        .execute_batch(wenmar_shopdata::schema::RECALLS)
        .unwrap();
    connection.execute_batch(SHOP_ROWS).unwrap();
    connection.close().unwrap();
}

/// A data directory holding a data file and the shop file that goes with
/// it.
pub fn shop_dir() -> Fixture {
    let fixture = data_dir();
    write_shop_file(&fixture.shop_file(), "2026.10.12", "2026.09");
    fixture
}

/// The `datasets` value of a shop file that holds the job list.
pub const JOB_DATASETS: &str =
    r#"{"jobs":{"as_of":"2026-10-11","rows":3,"licence":"mit","attribution":""}}"#;

/// Three made-up jobs.
pub const JOB_ROWS: &str = r#"
INSERT INTO component VALUES
  ('engine', 'Engine', NULL),
  ('timing-belt', 'Timing belt or chain', 'engine'),
  ('brakes', 'Brakes', NULL);
INSERT INTO job VALUES
  ('test-job-a', 'Test job A', 'engine', '["made-up step one","made-up step two"]', '["made-up exclusion"]', '["test-job-b"]', 0),
  ('test-job-b', 'Test job B', 'brakes', '["made-up step"]', '[]', '[]', 1),
  ('test-job-c', 'Test job C', 'engine', '["made-up step"]', '[]', '[]', 2);
INSERT INTO job_component VALUES ('test-job-a', 'timing-belt', 0), ('test-job-a', 'engine', 1);
"#;

/// A data directory holding a data file and the shop file that goes with
/// it, with the job list in it.
pub fn jobs_dir() -> Fixture {
    let fixture = data_dir();
    let connection = writable(fixture.shop_file());
    connection
        .execute_batch(wenmar_shopdata::schema::META)
        .unwrap();
    for (key, value) in [
        ("schema_version", wenmar_shopdata::schema::SCHEMA_VERSION),
        ("data_version", "2026.10.12"),
        ("catalog_data_version", "2026.09"),
        ("built_at", "2026-10-12 06:00:00"),
        ("datasets", JOB_DATASETS),
    ] {
        connection
            .execute(
                "INSERT INTO meta (key, value) VALUES (?1, ?2)",
                [key, value],
            )
            .unwrap();
    }
    connection
        .execute_batch(wenmar_shopdata::schema::COMPONENTS)
        .unwrap();
    connection
        .execute_batch(wenmar_shopdata::schema::JOBS)
        .unwrap();
    connection.execute_batch(JOB_ROWS).unwrap();
    connection.close().unwrap();
    fixture
}

// ----- crash test ratings -----

/// The `datasets` value of a shop file that holds the crash test ratings
/// beside the recalls of both countries.
pub const RATING_DATASETS: &str = r#"{"recalls_us":{"as_of":"2026-10-11","rows":3,"licence":"public-domain","attribution":""},"recalls_ca":{"as_of":"2026-10-06","rows":1,"licence":"ogl-canada","attribution":"Contains information licensed under the Open Government Licence - Canada."},"ratings":{"as_of":"2026-08-07","rows":3,"licence":"public-domain","attribution":""}}"#;

/// Three ratings of the Kona of model year 2023. The columns are those of
/// `wenmar_shopdata::schema::RATINGS`, in order. The figures are made up.
/// Two are rated, by drive; the third NHTSA lists and has not tested, and
/// it reached the model through `KONA ELECTRIC`.
pub const RATING_ROWS: &str = "
INSERT INTO rating VALUES
  (1, 2023, 'HYUNDAI', 'KONA', 'SUV', 'MPV', 'AWD', 1, 5, 4, 4, 4, 5, 5, 5, 5, 5, 5, 5, 4, 148, 0, 3225, NULL, 'standard', 'meets', 'standard', 'meets', 'standard', 'does_not_meet', 'standard', 'pending', NULL, 'optional', 'standard', 'standard', NULL),
  (2, 2023, 'HYUNDAI', 'KONA', 'SUV', 'MPV', 'FWD', 1, 4, 4, 4, 4, 5, 5, 5, 5, 5, 5, 5, 4, 155, 0, 3005, NULL, 'standard', 'meets', 'standard', 'meets', 'both', 'upgrade_only', 'both', 'standard_only', NULL, 'optional', 'standard', 'standard', 'These ratings do not apply to the N Line.' || char(10) || 'The rear door opened in the side test.'),
  (3, 2023, 'HYUNDAI', 'KONA ELECTRIC', 'SUV', 'MPV', 'FWD', 1, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, 'standard', 'pending', 'standard', 'pending', NULL, NULL, NULL, NULL, NULL, NULL, 'standard', 'standard', NULL);
INSERT INTO rating_vehicle VALUES
  (1, 2023, 498, 900, 'HYUNDAI', 'KONA', 'exact'),
  (2, 2023, 498, 900, 'HYUNDAI', 'KONA', 'exact'),
  (3, 2023, 498, 900, 'HYUNDAI', 'KONA ELECTRIC', 'base');
";

/// A data directory holding a data file and a shop file that goes with it
/// and holds the recalls of [`SHOP_ROWS`] and the ratings above.
pub fn ratings_dir() -> Fixture {
    let fixture = data_dir();
    let connection = writable(fixture.shop_file());
    connection
        .execute_batch(wenmar_shopdata::schema::META)
        .unwrap();
    for (key, value) in [
        ("schema_version", wenmar_shopdata::schema::SCHEMA_VERSION),
        ("data_version", "2026.10.12"),
        ("catalog_data_version", "2026.09"),
        ("built_at", "2026-10-12 06:00:00"),
        ("datasets", RATING_DATASETS),
    ] {
        connection
            .execute(
                "INSERT INTO meta (key, value) VALUES (?1, ?2)",
                [key, value],
            )
            .unwrap();
    }
    for sql in [
        wenmar_shopdata::schema::RECALLS,
        SHOP_ROWS,
        wenmar_shopdata::schema::RATINGS,
        RATING_ROWS,
    ] {
        connection.execute_batch(sql).unwrap();
    }
    connection.close().unwrap();
    fixture
}
