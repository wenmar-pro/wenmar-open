//! A small core data file and a scratch directory for shop builds.

// Shared by every test module; not every module uses every helper.
#![allow(dead_code)]

use std::path::PathBuf;

use open_data::shop::build::ShopBuildInfo;
use rusqlite::Connection;

pub const CORE_DATA_VERSION: &str = "2026.09";

/// Catalog rows copied from the 2026.09 data file: real ids, names,
/// matching forms and year ranges. Only the ids, types and details of
/// `catalog_vehicle` are made up.
///
/// THOR is the one make that is not a light make. Oshkosh has two models
/// with the same matching form. The Silverado LD exists in 2019 only, and
/// the Civic Si has no 2018 model year in vPIC.
pub const CORE_ROWS: &str = "
INSERT INTO catalog_make VALUES
  (448, 'toyota', 'Toyota', 'toyota', 1, 140, 1),
  (449, 'mercedes-benz', 'Mercedes-Benz', 'mercedesbenz', 14, 1196, 1),
  (452, 'bmw', 'BMW', 'bmw', 13, 134, 1),
  (460, 'ford', 'Ford', 'ford', 2, 1196, 1),
  (467, 'chevrolet', 'Chevrolet', 'chevrolet', 3, 1196, 1),
  (472, 'gmc', 'GMC', 'gmc', 10, 1196, 1),
  (473, 'mazda', 'Mazda', 'mazda', 15, 1196, 1),
  (474, 'honda', 'Honda', 'honda', 4, 142, 1),
  (476, 'dodge', 'Dodge', 'dodge', 16, 1196, 1),
  (496, 'ram', 'Ram', 'ram', 9, 1160, 1),
  (517, 'oshkosh', 'Oshkosh', 'oshkosh', NULL, 1096, 1),
  (12503, 'thor', 'THOR', 'thor', NULL, 2, 0);
INSERT INTO catalog_alias VALUES
  ('chevy', 467), ('chev', 467), ('mercedes', 449), ('benz', 449);
INSERT INTO catalog_model VALUES
  (2209, 448, 'prius', 'PRIUS', 'prius', 2001, 2027, 4, 1),
  (13822, 448, 'prius-v', 'Prius V', 'priusv', 2012, 2017, 4, 1),
  (2085, 449, 'c-class', 'C-Class', 'cclass', 1994, 2026, 132, 1),
  (1709, 452, '328i', '328i', '328i', 1996, 2016, 132, 1),
  (1710, 452, 'm3', 'M3', 'm3', 1988, 2027, 4, 1),
  (1711, 452, '335i', '335i', '335i', 2007, 2017, 132, 1),
  (2172, 452, '320i', '320i', '320i', 1981, 2018, 4, 1),
  (2173, 452, '328d', '328d', '328d', 2014, 2018, 4, 1),
  (2777, 452, '330i', '330i', '330i', 2001, 2026, 132, 1),
  (1801, 460, 'f-150', 'F-150', 'f150', 1981, 2027, 1192, 1),
  (1802, 460, 'flex', 'Flex', 'flex', 2009, 2019, 128, 1),
  (7331, 460, 'f-150-heritage', 'F-150 Heritage', 'f150heritage', 2004, 2004, 1032, 1),
  (1850, 467, 'silverado', 'Silverado', 'silverado', 1999, 2027, 1160, 1),
  (1852, 467, 'tahoe', 'Tahoe', 'tahoe', 1995, 2027, 1192, 1),
  (24906, 467, 'silverado-hd', 'Silverado HD', 'silveradohd', 2019, 2027, 1032, 1),
  (25279, 467, 'silverado-ld', 'Silverado LD', 'silveradold', 2019, 2019, 1032, 1),
  (1857, 472, 'sierra', 'Sierra', 'sierra', 1989, 2027, 1192, 1),
  (24909, 472, 'sierra-hd', 'Sierra HD', 'sierrahd', 2019, 2027, 1032, 1),
  (2074, 473, 'mazda3', 'Mazda3', 'mazda3', 2004, 2027, 132, 1),
  (2369, 473, 'cx-5', 'CX-5', 'cx5', 2013, 2027, 128, 1),
  (30046, 473, 'cx-50', 'CX-50', 'cx50', 2023, 2027, 128, 1),
  (1861, 474, 'accord', 'Accord', 'accord', 1981, 2027, 132, 1),
  (1863, 474, 'civic', 'Civic', 'civic', 1981, 2027, 4, 1),
  (1865, 474, 'cr-v', 'CR-V', 'crv', 1997, 2027, 128, 1),
  (29417, 474, 'civic-si', 'CIVIC SI', 'civicsi', 1990, 2027, 4, 1),
  (1938, 476, 'ram', 'Ram', 'ram', 1994, 2012, 1196, 1),
  (13620, 496, '1500', '1500', '1500', 2013, 2027, 1160, 1),
  (2191, 517, 'h-series', 'H Series', 'hseries', 1995, 2012, 8, 1),
  (21696, 517, 'h-series-2', 'H-Series', 'hseries', 2013, 2027, 8, 1);
INSERT INTO catalog_vehicle VALUES
  (1, 2013, 448, 2209, 4, 1, NULL),
  (2, 2016, 449, 2085, 132, 1, NULL),
  (3, 2015, 452, 1709, 132, 1, NULL),
  (4, 2015, 452, 1711, 132, 1, NULL),
  (5, 2015, 452, 2172, 4, 1, NULL),
  (6, 2015, 452, 2173, 4, 1, NULL),
  (7, 2019, 452, 2777, 132, 1, NULL),
  (8, 2018, 460, 1801, 1192, 1, NULL),
  (9, 2019, 460, 1802, 128, 1, NULL),
  (10, 2019, 467, 1850, 1160, 1, NULL),
  (11, 2020, 467, 1850, 1160, 1, NULL),
  (12, 2019, 467, 25279, 1032, 1, NULL),
  (13, 2020, 467, 1852, 1192, 1, NULL),
  (14, 2015, 472, 1857, 1192, 1, NULL),
  (15, 2025, 473, 2369, 128, 1, NULL),
  (16, 2025, 473, 30046, 128, 1, NULL),
  (17, 1985, 474, 1863, 4, 1, NULL),
  (18, 2016, 474, 1863, 4, 1, NULL),
  (19, 2018, 474, 1863, 4, 1, NULL),
  (20, 1990, 474, 29417, 4, 1, NULL),
  (21, 2020, 474, 1861, 132, 1, NULL),
  (22, 2019, 474, 1865, 128, 1, NULL),
  (23, 2005, 476, 1938, 1196, 1, NULL),
  (24, 2019, 496, 13620, 1160, 1, NULL),
  (25, 2010, 517, 2191, 8, 1, NULL),
  (26, 2015, 517, 21696, 8, 1, NULL);
";

/// The curated model names the fixture builds with.
pub const MODELS_YAML: &str = "
models:
  - make: BMW
    model: 3 SERIES
    to: [320i, 328i, 328d, 330i, 335i]
  - make: Mercedes-Benz
    model: C300 4MATIC
    to: [C-Class]
";

/// The components the fixture builds with: a few of `data/components.yaml`.
pub const COMPONENTS_YAML: &str = "
components:
  - id: air-bags
    name: Air bags
    nhtsa: ['AIR BAGS']
    tc: [Airbag]
  - id: electrical
    name: Electrical system
    nhtsa: ['ELECTRICAL SYSTEM']
    tc: [Electrical]
  - id: engine
    name: Engine
    nhtsa: ['ENGINE', 'ENGINE AND ENGINE COOLING']
    tc: [Engine]
  - id: exhaust-emissions
    name: Exhaust and emissions
    nhtsa: ['ENGINE AND ENGINE COOLING:EXHAUST SYSTEM']
  - id: powertrain
    name: Transmission and driveline
    nhtsa: ['POWER TRAIN']
    tc: [Powertrain]
  - id: visibility
    name: Glass, wipers and mirrors
    nhtsa: ['VISIBILITY']
  - id: software
    name: Software
    parent: electrical
    nhtsa: ['ELECTRICAL SYSTEM:SOFTWARE']
  - id: transmission-control-module
    name: Transmission control module
    parent: powertrain
    nhtsa: ['POWER TRAIN:AUTOMATIC TRANSMISSION:CONTROL MODULE (TCM/PCM/TECM)']
  - id: timing-belt
    name: Timing belt or chain
    parent: engine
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

/// A temporary directory holding a fixture core file, removed when dropped.
pub struct Scratch {
    directory: PathBuf,
}

impl Scratch {
    pub fn new(name: &str) -> Scratch {
        let directory =
            std::env::temp_dir().join(format!("open-data-shop-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(directory.join("curated/shop")).unwrap();
        std::fs::write(directory.join("curated/shop/models.yaml"), MODELS_YAML).unwrap();
        std::fs::write(directory.join("curated/components.yaml"), COMPONENTS_YAML).unwrap();
        let scratch = Scratch { directory };
        let connection = writable(scratch.core());
        connection
            .execute_batch(wenmar_vin::sqlite::SCHEMA)
            .unwrap();
        connection
            .execute_batch(wenmar_vehicles::schema::SCHEMA)
            .unwrap();
        connection
            .execute_batch(&format!(
                "INSERT INTO meta VALUES
                   ('schema_version', '{}'),
                   ('data_version', '{CORE_DATA_VERSION}'),
                   ('vpic_release', 'vPICList_lite_2026_09'),
                   ('built_at', '2026-10-02 02:30:39');",
                wenmar_vehicles::schema::SCHEMA_VERSION
            ))
            .unwrap();
        connection.execute_batch(CORE_ROWS).unwrap();
        connection.close().unwrap();
        scratch
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.directory.join(name)
    }

    pub fn core(&self) -> PathBuf {
        self.path("core.sqlite3")
    }

    pub fn out(&self) -> PathBuf {
        self.path("shop.sqlite3")
    }

    pub fn curated(&self) -> PathBuf {
        self.path("curated")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}

pub fn info() -> ShopBuildInfo {
    ShopBuildInfo {
        data_version: "2026.10.12".to_owned(),
        built_at: "2026-10-12 06:00:00".to_owned(),
    }
}

/// Each row of a query as its columns joined by `|`, with NULL as `-`.
pub fn rows(connection: &Connection, sql: &str) -> Vec<String> {
    let mut statement = connection.prepare(sql).unwrap();
    let columns = statement.column_count();
    statement
        .query_map([], |row| {
            let mut cells = Vec::with_capacity(columns);
            for index in 0..columns {
                cells.push(match row.get_ref(index)? {
                    rusqlite::types::ValueRef::Null => "-".to_owned(),
                    rusqlite::types::ValueRef::Integer(number) => number.to_string(),
                    rusqlite::types::ValueRef::Real(number) => number.to_string(),
                    rusqlite::types::ValueRef::Text(text) => {
                        String::from_utf8_lossy(text).into_owned()
                    }
                    rusqlite::types::ValueRef::Blob(_) => "blob".to_owned(),
                });
            }
            Ok(cells.join("|"))
        })
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

/// The committed fixture of a source: `tests/fixtures/shop/<source>`.
pub fn fixture(source: &str) -> PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/shop")
        .join(source)
}

/// A fetched `nhtsa-recalls` directory made from the fixture, under
/// `scratch`: the two text files zipped under the names `open-data fetch`
/// saves, with the CR LF line ends NHTSA writes, and `RCL.txt` and
/// `source.json` beside them.
pub fn nhtsa_recalls_dir(scratch: &Scratch) -> PathBuf {
    use std::io::Write;

    let directory = scratch.path("sources/nhtsa-recalls");
    std::fs::create_dir_all(&directory).unwrap();
    for stem in ["FLAT_RCL_PRE_2010", "FLAT_RCL_POST_2010"] {
        let text = std::fs::read_to_string(fixture("nhtsa-recalls").join(format!("{stem}.txt")))
            .unwrap()
            .replace('\n', "\r\n");
        let file = std::fs::File::create(directory.join(format!("{stem}.zip"))).unwrap();
        let mut archive = zip::ZipWriter::new(file);
        archive
            .start_file(
                format!("{stem}.txt"),
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        archive.write_all(text.as_bytes()).unwrap();
        archive.finish().unwrap();
    }
    for name in ["RCL.txt", "source.json"] {
        std::fs::copy(fixture("nhtsa-recalls").join(name), directory.join(name)).unwrap();
    }
    directory
}

/// A fetched `tc-recalls` directory made from the fixture, under `scratch`:
/// the CSV under the name `open-data fetch` saves, and `source.json`.
pub fn tc_recalls_dir(scratch: &Scratch) -> PathBuf {
    let directory = scratch.path("sources/tc-recalls");
    std::fs::create_dir_all(&directory).unwrap();
    for name in ["vrdb_full_monthly.csv", "source.json"] {
        std::fs::copy(fixture("tc-recalls").join(name), directory.join(name)).unwrap();
    }
    directory
}

/// A fetched `nhtsa-investigations` directory made from the fixture, under
/// `scratch`: the text file zipped under the name `open-data fetch` saves,
/// with `INV.txt` and `source.json` beside it. As in NHTSA's file, lines
/// end with LF and the last line has no line end.
pub fn nhtsa_investigations_dir(scratch: &Scratch) -> PathBuf {
    use std::io::Write;

    let directory = scratch.path("sources/nhtsa-investigations");
    std::fs::create_dir_all(&directory).unwrap();
    let text =
        std::fs::read_to_string(fixture("nhtsa-investigations").join("FLAT_INV.txt")).unwrap();
    let file = std::fs::File::create(directory.join("FLAT_INV.zip")).unwrap();
    let mut archive = zip::ZipWriter::new(file);
    archive
        .start_file("FLAT_INV.txt", zip::write::SimpleFileOptions::default())
        .unwrap();
    archive.write_all(text.trim_end().as_bytes()).unwrap();
    archive.finish().unwrap();
    for name in ["INV.txt", "source.json"] {
        std::fs::copy(
            fixture("nhtsa-investigations").join(name),
            directory.join(name),
        )
        .unwrap();
    }
    directory
}

/// A fetched `nhtsa-recall-reports` directory made from the fixture, under
/// `scratch`: the two text files zipped under the names `open-data fetch`
/// saves, with the CR LF line ends NHTSA writes, and the two layout files
/// and `source.json` beside them.
pub fn nhtsa_recall_reports_dir(scratch: &Scratch) -> PathBuf {
    use std::io::Write;

    let directory = scratch.path("sources/nhtsa-recall-reports");
    std::fs::create_dir_all(&directory).unwrap();
    for stem in ["FLAT_RCL_Qrtly_Rpts", "FLAT_RCL_Annual_Rpts"] {
        let text =
            std::fs::read_to_string(fixture("nhtsa-recall-reports").join(format!("{stem}.txt")))
                .unwrap()
                .replace('\n', "\r\n");
        let file = std::fs::File::create(directory.join(format!("{stem}.zip"))).unwrap();
        let mut archive = zip::ZipWriter::new(file);
        archive
            .start_file(
                format!("{stem}.txt"),
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        archive.write_all(text.as_bytes()).unwrap();
        archive.finish().unwrap();
    }
    for name in ["RCL_Qtrly_Rpts.txt", "RCL_Annual_Rpts.txt", "source.json"] {
        std::fs::copy(
            fixture("nhtsa-recall-reports").join(name),
            directory.join(name),
        )
        .unwrap();
    }
    directory
}

/// A fetched `nhtsa-ratings` directory made from the fixture, under
/// `scratch`: the CSV under the name `open-data fetch` saves, and
/// `source.json`.
pub fn nhtsa_ratings_dir(scratch: &Scratch) -> PathBuf {
    let directory = scratch.path("sources/nhtsa-ratings");
    std::fs::create_dir_all(&directory).unwrap();
    for name in ["Safercar_data.csv", "source.json"] {
        std::fs::copy(fixture("nhtsa-ratings").join(name), directory.join(name)).unwrap();
    }
    directory
}

/// Manufacturer codes for the fixture core file, copied from the 2026.09
/// data file: who each belongs to and the catalog makes built under it.
/// `JF1` is Subaru's, and vPIC also lists a Toyota under it.
pub const WMI_ROWS: &str = "
INSERT INTO wmi VALUES
  ('1FM', 'FORD MOTOR COMPANY', 'Ford', 'UNITED STATES (USA)', 'Multipurpose Passenger Vehicle (MPV)', 1, 7),
  ('4F2', 'FORD MOTOR COMPANY', 'Mazda', 'UNITED STATES (USA)', 'Multipurpose Passenger Vehicle (MPV)', 1, 7),
  ('JHM', 'HONDA MOTOR CO., LTD.', 'Honda', 'JAPAN', 'Passenger Car', 1, 2),
  ('19X', 'AMERICAN HONDA MOTOR CO., INC.', 'Honda', 'UNITED STATES (USA)', 'Passenger Car', 1, 2),
  ('JF1', 'SUBARU CORPORATION', 'Subaru', 'JAPAN', 'Passenger Car', 1, 2);
INSERT INTO wmi_make VALUES
  ('1FM', 460), ('4F2', 473), ('JHM', 474), ('19X', 474), ('JF1', 448);
";

/// Adds [`WMI_ROWS`] to the scratch core file.
pub fn add_wmi_rows(scratch: &Scratch) {
    let connection = writable(scratch.core());
    connection.execute_batch(WMI_ROWS).unwrap();
    connection.close().unwrap();
}

/// A fetched `nhtsa-vin-guides` directory made from the fixture, under
/// `scratch`: the saved answers and `source.json`, which lists them.
pub fn nhtsa_vin_guides_dir(scratch: &Scratch) -> PathBuf {
    let directory = scratch.path("sources/nhtsa-vin-guides");
    std::fs::create_dir_all(&directory).unwrap();
    for name in [
        "565-1900-1984.json",
        "565-2005-04.json",
        "565-2023-04.json",
        "565-2026.json",
        "source.json",
    ] {
        std::fs::copy(fixture("nhtsa-vin-guides").join(name), directory.join(name)).unwrap();
    }
    directory
}
/// A zip at `path` holding one file, `inner`, with `text` in it.
pub fn zip_one(path: &std::path::Path, inner: &str, text: &str) {
    use std::io::Write;

    let file = std::fs::File::create(path).unwrap();
    let mut archive = zip::ZipWriter::new(file);
    archive
        .start_file(inner, zip::write::SimpleFileOptions::default())
        .unwrap();
    archive.write_all(text.as_bytes()).unwrap();
    archive.finish().unwrap();
}

/// A fetched `epa-vehicles` directory made from the fixture, under
/// `scratch`: the CSV zipped under the name `open-data fetch` saves, with
/// the CR LF line ends EPA writes, and `source.json` beside it.
pub fn epa_vehicles_dir(scratch: &Scratch) -> PathBuf {
    let directory = scratch.path("sources/epa-vehicles");
    std::fs::create_dir_all(&directory).unwrap();
    let text = std::fs::read_to_string(fixture("epa-vehicles").join("vehicles.csv"))
        .unwrap()
        .replace('\n', "\r\n");
    zip_one(&directory.join("vehicles.csv.zip"), "vehicles.csv", &text);
    std::fs::copy(
        fixture("epa-vehicles").join("source.json"),
        directory.join("source.json"),
    )
    .unwrap();
    directory
}

/// Engines, details and submodels for some vehicles of the fixture
/// catalog, copied from the 2026.09 data file: real ids and labels. The
/// details are joined to the fixture's model years by `UPDATE`, since the
/// fixture's `catalog_vehicle` rows have no detail.
pub const ENGINE_ROWS: &str = "
INSERT INTO catalog_detail VALUES
  (16775, 'Pickup', NULL, NULL),
  (17499, 'Sedan', '4x2', NULL),
  (14723, NULL, NULL, NULL),
  (13495, NULL, '4x2', NULL),
  (17599, NULL, NULL, NULL),
  (18215, NULL, NULL, NULL),
  (15499, NULL, NULL, NULL);

INSERT INTO catalog_engine VALUES
  (120814, 13495, '1.8L Hybrid', 'U', 'vpic'),
  (120815, 13495, '1.8L PHEV', 'P', 'vpic'),
  (130489, 14723, '2.0L Diesel', '5', 'vpic'),
  (138067, 15499, '1.5L', NULL, 'vpic'),
  (138068, 15499, '1.5L Hybrid', NULL, 'vpic'),
  (138069, 15499, '1.5L Turbo', NULL, 'vpic'),
  (138071, 15499, '2.0L', NULL, 'vpic'),
  (144955, 16775, '2.7L V6', 'P', 'vpic'),
  (144956, 16775, '3.0L V6 Diesel', '1', 'vpic'),
  (144957, 16775, '3.3L V6', 'B', 'vpic'),
  (144958, 16775, '3.5L Turbo V6', 'G', 'vpic'),
  (144959, 16775, '5.0L V8', '5', 'vpic'),
  (147955, 17499, '1.5L Turbo', NULL, 'vpic'),
  (147956, 17499, '2.0L Hybrid', '7', 'vpic'),
  (147957, 17499, '2.0L Turbo', NULL, 'vpic'),
  (148370, 17599, '5.7L V8', 'T', 'vpic'),
  (148371, 17599, '6.4L V8', 'J', 'vpic'),
  (155276, 18215, '4.3L V6', 'H', 'vpic'),
  (155277, 18215, '5.3L', 'DF', 'vpic'),
  (155278, 18215, '6.2L V8', 'L', 'vpic');

INSERT INTO catalog_submodel (id, detail_id, name, norm, kind, listed) VALUES
  (47514, 16775, 'Raptor', 'raptor', 'preset', 1),
  (47516, 16775, 'XL', 'xl', 'preset', 1),
  (47517, 16775, 'XLT', 'xlt', 'preset', 1),
  (90001, 17499, 'Hybrid', 'hybrid', 'preset', 1),
  (90002, 17499, 'Hidden', 'hidden', 'preset', 0);

UPDATE catalog_vehicle SET detail_id = 16775 WHERE year = 2018 AND model_id = 1801;
UPDATE catalog_vehicle SET detail_id = 18215 WHERE year = 2020 AND model_id = 1850;
UPDATE catalog_vehicle SET detail_id = 17499 WHERE year = 2020 AND model_id = 1861;
UPDATE catalog_vehicle SET detail_id = 15499 WHERE year = 2016 AND model_id = 1863;
UPDATE catalog_vehicle SET detail_id = 14723 WHERE year = 2015 AND model_id = 2173;
UPDATE catalog_vehicle SET detail_id = 13495 WHERE year = 2013 AND model_id = 2209;
UPDATE catalog_vehicle SET detail_id = 17599 WHERE year = 2019 AND model_id = 13620;
";

/// Adds [`ENGINE_ROWS`] to the scratch core file.
pub fn add_engines(scratch: &Scratch) {
    let connection = writable(scratch.core());
    connection.execute_batch(ENGINE_ROWS).unwrap();
}

/// The bytes of a one-sheet `.xlsx` workbook holding `rows`. Text goes in
/// the shared string table and numbers are stored as numbers, as a
/// spreadsheet program writes them.
pub fn xlsx_bytes(rows: &[Vec<String>]) -> Vec<u8> {
    use std::io::Write;

    fn escape(text: &str) -> String {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    }
    fn reference(column: usize, row: usize) -> String {
        let mut letters = String::new();
        let mut left = column + 1;
        while left > 0 {
            letters.insert(0, (b'A' + ((left - 1) % 26) as u8) as char);
            left = (left - 1) / 26;
        }
        format!("{letters}{}", row + 1)
    }

    let mut strings: Vec<String> = Vec::new();
    let mut sheet = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><cols><col min=\"1\" max=\"1\" width=\"9\"/></cols><sheetData>",
    );
    for (row_index, row) in rows.iter().enumerate() {
        sheet.push_str(&format!("<row r=\"{}\">", row_index + 1));
        for (column, cell) in row.iter().enumerate() {
            // An empty cell is left out, as a spreadsheet program does.
            if cell.is_empty() {
                continue;
            }
            let at = reference(column, row_index);
            if cell.parse::<f64>().is_ok() {
                sheet.push_str(&format!("<c r=\"{at}\" s=\"1\"><v>{cell}</v></c>"));
            } else {
                let index = strings
                    .iter()
                    .position(|known| known == cell)
                    .unwrap_or_else(|| {
                        strings.push(cell.clone());
                        strings.len() - 1
                    });
                sheet.push_str(&format!("<c r=\"{at}\" t=\"s\"><v>{index}</v></c>"));
            }
        }
        sheet.push_str("</row>");
    }
    sheet.push_str("</sheetData></worksheet>");
    let mut shared = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<sst xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">",
    );
    for text in &strings {
        shared.push_str(&format!("<si><t>{}</t></si>", escape(text)));
    }
    shared.push_str("</sst>");

    let mut archive = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, text) in [
        (
            "xl/workbook.xml",
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheets><sheet name=\"FEguide\" sheetId=\"1\" r:id=\"rId1\"/></sheets></workbook>".to_owned(),
        ),
        (
            "xl/_rels/workbook.xml.rels",
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/sharedStrings\" Target=\"sharedStrings.xml\"/><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet1.xml\"/></Relationships>".to_owned(),
        ),
        ("xl/sharedStrings.xml", shared),
        ("xl/worksheets/sheet1.xml", sheet),
    ] {
        archive
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        archive.write_all(text.as_bytes()).unwrap();
    }
    archive.finish().unwrap().into_inner()
}

/// A fetched `epa-guide` directory made from the fixture, under `scratch`:
/// for each `<year>.txt` of the fixture, `<yy>data.zip` holding one
/// `.xlsx` with those rows, and `source.json` beside them.
pub fn epa_guide_dir(scratch: &Scratch) -> PathBuf {
    use std::io::Write;

    let directory = scratch.path("sources/epa-guide");
    std::fs::create_dir_all(&directory).unwrap();
    for year in ["2018", "2020"] {
        let text =
            std::fs::read_to_string(fixture("epa-guide").join(format!("{year}.txt"))).unwrap();
        let rows: Vec<Vec<String>> = text
            .lines()
            .map(|line| line.split('|').map(str::to_owned).collect())
            .collect();
        let file =
            std::fs::File::create(directory.join(format!("{}data.zip", &year[2..]))).unwrap();
        let mut archive = zip::ZipWriter::new(file);
        archive
            .start_file(
                format!("{year} FE Guide for DOE public.xlsx"),
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        archive.write_all(&xlsx_bytes(&rows)).unwrap();
        archive.finish().unwrap();
    }
    std::fs::copy(
        fixture("epa-guide").join("source.json"),
        directory.join("source.json"),
    )
    .unwrap();
    directory
}

/// A fetched `epa-emissions` directory made from the fixture, under
/// `scratch`: the CSV zipped under the name `open-data fetch` saves, with
/// CR LF line ends, and `source.json` beside it.
pub fn epa_emissions_dir(scratch: &Scratch) -> PathBuf {
    let directory = scratch.path("sources/epa-emissions");
    std::fs::create_dir_all(&directory).unwrap();
    let text = std::fs::read_to_string(fixture("epa-emissions").join("emissions.csv"))
        .unwrap()
        .replace('\n', "\r\n");
    zip_one(&directory.join("emissions.csv.zip"), "emissions.csv", &text);
    std::fs::copy(
        fixture("epa-emissions").join("source.json"),
        directory.join("source.json"),
    )
    .unwrap();
    directory
}

/// A fetched `nrcan-fuel` directory made from the fixture, under
/// `scratch`: the four CSV files with the CR LF line ends NRCan writes,
/// and `source.json`.
pub fn nrcan_fuel_dir(scratch: &Scratch) -> PathBuf {
    let directory = scratch.path("sources/nrcan-fuel");
    std::fs::create_dir_all(&directory).unwrap();
    for name in [
        "my2012-2026-battery-electric-vehicles.csv",
        "my2012-2026-plug-in-hybrid-electric-vehicles.csv",
        "my2015-2024-fuel-consumption-ratings.csv",
        "my2025-fuel-consumption-ratings.csv",
    ] {
        // The files are Latin-1, so they are handled as bytes.
        let bytes = std::fs::read(fixture("nrcan-fuel").join(name)).unwrap();
        let mut with_cr = Vec::with_capacity(bytes.len() + 64);
        for byte in bytes {
            if byte == b'\n' {
                with_cr.push(b'\r');
            }
            with_cr.push(byte);
        }
        std::fs::write(directory.join(name), with_cr).unwrap();
    }
    std::fs::copy(
        fixture("nrcan-fuel").join("source.json"),
        directory.join("source.json"),
    )
    .unwrap();
    directory
}

/// A zip at `path` holding one file, `inner`, with `bytes` in it.
pub fn zip_bytes(path: &std::path::Path, inner: &str, bytes: &[u8]) {
    use std::io::Write;

    let file = std::fs::File::create(path).unwrap();
    let mut archive = zip::ZipWriter::new(file);
    archive
        .start_file(inner, zip::write::SimpleFileOptions::default())
        .unwrap();
    archive.write_all(bytes).unwrap();
    archive.finish().unwrap();
}

/// The archives of the `nhtsa-mfr-comms` fixture, oldest first.
pub const MFR_COMMS_ARCHIVES: [&str; 4] = [
    "TSBS_RECEIVED_2000-2004",
    "TSBS_RECEIVED_2015-2019",
    "TSBS_RECEIVED_2020-2024",
    "TSBS_RECEIVED_2025-2026",
];

/// A fetched `nhtsa-mfr-comms` directory made from the fixture, under
/// `scratch`: each text file zipped under the name `open-data fetch`
/// saves, with `TSBS.txt` and `source.json` beside them.
pub fn mfr_comms_dir(scratch: &Scratch) -> PathBuf {
    use std::io::Write;

    let directory = scratch.path("sources/nhtsa-mfr-comms");
    std::fs::create_dir_all(&directory).unwrap();
    for stem in MFR_COMMS_ARCHIVES {
        let bytes = std::fs::read(fixture("nhtsa-mfr-comms").join(format!("{stem}.txt"))).unwrap();
        let file = std::fs::File::create(directory.join(format!("{stem}.zip"))).unwrap();
        let mut archive = zip::ZipWriter::new(file);
        archive
            .start_file(
                format!("{stem}.txt"),
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        archive.write_all(&bytes).unwrap();
        archive.finish().unwrap();
    }
    for name in ["TSBS.txt", "source.json"] {
        std::fs::copy(fixture("nhtsa-mfr-comms").join(name), directory.join(name)).unwrap();
    }
    directory
}

/// A fetched `nhtsa-complaints` directory made from the fixture, under
/// `scratch`: the text file zipped under the name `open-data fetch` saves,
/// with `CMPL.txt` and `source.json` beside it.
pub fn complaints_dir(scratch: &Scratch) -> PathBuf {
    use std::io::Write;

    let directory = scratch.path("sources/nhtsa-complaints");
    std::fs::create_dir_all(&directory).unwrap();
    let bytes = std::fs::read(fixture("nhtsa-complaints").join("FLAT_CMPL.txt")).unwrap();
    let file = std::fs::File::create(directory.join("FLAT_CMPL.zip")).unwrap();
    let mut archive = zip::ZipWriter::new(file);
    archive
        .start_file("FLAT_CMPL.txt", zip::write::SimpleFileOptions::default())
        .unwrap();
    archive.write_all(&bytes).unwrap();
    archive.finish().unwrap();
    for name in ["CMPL.txt", "source.json"] {
        std::fs::copy(fixture("nhtsa-complaints").join(name), directory.join(name)).unwrap();
    }
    directory
}
