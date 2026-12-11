# Parity corpus

`nhtsa.json` holds NHTSA's own answers for a set of VINs, recorded from their public API. `baseline.json` holds how closely this project's decoder agreed with them when the baseline was last updated. NHTSA's data is in the public domain.

The VINs are synthetic. Each is generated from vPIC's patterns so that it describes a real model. The serial number is `000001` wherever the patterns leave it free; a few low-volume manufacturers encode part of their code in those positions. Four VINs already published as examples are added. None comes from a customer or a real registration.

## Check agreement

```bash
cargo run --release -p open-data -- parity --data data/build/wenmar-open-2026.11.sqlite3
```

This prints a table and fails if any field agrees less than the baseline. Per field:

| Column | Meaning |
|---|---|
| agree | Both have the same value |
| differ | Both have a value and they are not the same |
| missing | NHTSA has a value and we do not |
| extra | We have a value and NHTSA does not |
| both empty | Neither has a value |

## Known differences

As of the 2026.11 data and 518 VINs, the model year agrees on all 518, including 60 heavy vehicles whose manufacturer code is used in both 30-year cycles. The make agrees on 517 and the manufacturer on all 518. Transmission, drive type, cylinders, the driver-assistance fields, wheel sizes, base price and `gvwr` have no missing value, and nothing differs on them beyond the capitalisation below. The last of these comes from the per-vehicle-type defaults: when nothing else sets a weight class, a motorcycle or low-speed vehicle gets `Class 1A: 3,000 lb or less`, as NHTSA gives it. Every `extra` value is on the bus VIN the live API has lost, below.

The differences that remain, by cause:

- **Very small engines:** 3 `displacement_l` values, on `1HFAF1606HA000001`, `JS1JA13A7SA000001` and `MLHAR02088A000001`. NHTSA reports a 49 cc engine as 0.049 L. This project rounds litres to one decimal, so below 0.05 L it gives cubic centimetres only.
- **Names spelled differently in the live API than in the monthly release:** 9 models (`Promaster` here, `ProMaster` at NHTSA; `LAND CRUISER`, `Land Cruiser`), 17 body classes (`Off-road Vehicle`, `Off-Road Vehicle`), 3 transmissions (`Dual-clutch`, `Dual-Clutch`) and 3 engine configurations (`Horizontally opposed`, `Horizontally Opposed`). Only capitalisation differs.
- **Data the live API has lost:** `2TUHDH1A2SS000001` (2025 Motor Coach Industries bus) decodes from the release but NHTSA's live API now reports no detailed data for it (error code 8). That accounts for every `extra` value, on model, series, body, engine model and configuration, cylinders, displacement, fuel, plant city and country, and `gvwr`. `4S9M2A1E9PA569001` (2023 Kandi low-speed vehicle) is also error code 8 live, and the 2026.11 release ends its schema at model year 2022, so it now decodes no details from the release either, except the low-speed `gvwr` default, which the live API also gives.

Not covered by this corpus: for heavy vehicles NHTSA also prefers the model year with fewer invalid or unexplained characters. That check is not implemented, and the `gvwr` defaults do not count towards the choice. A wider probe during review found about 1 in 70 heavy vehicles with schemas in both cycles affected, mostly trailers. Cars, MPVs and light trucks are not affected.

## Refresh

```bash
python3 tools/corpus/generate.py data/build/wenmar-open-2026.11.sqlite3 data/build/corpus-vins.json
python3 tools/corpus/record.py data/build/corpus-vins.json data/corpus/nhtsa.json
cargo run --release -p open-data -- parity --data data/build/wenmar-open-2026.11.sqlite3 --update-baseline
```

The generator samples with a fixed seed from rows read in a fixed order, so the same data file gives the same VINs. Recording makes about 11 requests to NHTSA's API. The check compares VIN by VIN: review every VIN that newly differs before committing a new baseline.
