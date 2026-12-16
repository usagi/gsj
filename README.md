# GSJ

[![Crates.io](https://img.shields.io/crates/v/gsj.svg)](https://crates.io/crates/gsj)
[![Docs.rs](https://docs.rs/gsj/badge.svg)](https://docs.rs/gsj)
[![License: MIT](https://img.shields.io/crates/l/gsj.svg)](LICENSE)

Rust `#![no_std]`-compatible codecs and Web API clients for **Geological Survey of Japan (GSJ / 産総研地質調査総合センター)** data tiles and map services.

## Supported Specifications & Services

1. **Altitude & Numerical Tile Codecs (`gsj::altitude_tile`, `gsj::data_tile_map`)**
   - **GSJ Data Tile Map (データタイルマップ) ver. 2.2** & **Nishioka-Nagatsu 2015** 24-bit signed PNG/WebP numerical tiles:
     - Recognizes **both** GSJ's transparent no-data pixels (`alpha == 0`) and GSI's `[128, 0, 0]` sentinel as `f64::NAN`.
     - Supports both standard `256 × 256` tiles and expanded `257 × 257` tiles (`拡大タイプ` / `tiles257`).
     - Supports `0.01 m` DEM resolution (`DEFAULT_RESOLUTION_FACTOR`), `0.0001 m` geoid resolution (`GEOID_RESOLUTION_FACTOR`), and arbitrary linear `NumericalTileSpec` (`v = f * i + o`).
     - Encodes both GSI-compatible `Rgb8` (`[128, 0, 0]` no-data) and GSJ-native `Rgba8` (`[0, 0, 0, 0]` transparent no-data).
   - **Terrain-RGB (`gsj::altitude_tile::terrain_rgb`)**: Unsigned 24-bit `-10000 + raw * 0.1` codec (`alpha == 0` → `NaN`).
   - **PNG Palette Tiles & JSON Legend Format (`gsj::data_tile_map`)**: 24-bit RGB palette keys and serde legend models.
2. **GSJ Seamless Elevation Tile Service (`gsj::elev`, シームレス標高タイル ver. 1.1.9)**
   - Typed `ElevSource` covering all 35 official datasets (`mixed`, `land`, municipal LiDAR DEMs `tokyo`/`tochigi`/`kanagawa`/`shizuoka`/`hyogodem`/`hyogodsm`/`kochi`, `gsidem*`, Nishinoshima series, `caonankai`, `caonihonkaiko`, `astergdemv3`, `japan250`, `gebco`, `gsidemgm`, `gsigeoid`, plus `Custom`).
   - Automatic `{z}/{y}/{x}` URL construction across `StandardPng`, lossless `Webp`, `Expanded257Png`, `TerrainRgbPng`, `TerrainRgb257Png`, and `ddmap.json`.
3. **1:200,000 Seamless Geological Map of Japan V2 (`gsj::seamless_v2`, Web API ver. 1.3.1)**
   - Tile URLs & fetchers (`tiles/{z}/{y}/{x}.png` with `layer` and `type = original | level1 | level2 | level4`).
   - `legend.json` queries by `(lat, lon)`, tile + pixel `(z, x, y, i, j)`, bounding box, or full catalog, returning typed `GeologicalUnit` records.
   - Cropped `map.png` / `map.kmz` URL builder.

## Cargo Features

| Feature | Default | Description |
| --- | :---: | --- |
| `image` | Yes | Enables `DynamicImage` PNG & lossless WebP codecs via `image` 0.25 and re-exports `gsj::image` (implies `std`). |
| `http` | No | Enables async `GsjClient` (`reqwest` 0.13 + `rustls` + `serde_json`) for live tile & legend retrieval. |
| `blocking` | No | Adds synchronous `GsjBlockingClient` (implies `http`). |
| `serde` | No | Enables `Serialize`/`Deserialize` on `LegendItem`, `LegendDocument`, `DdMapMetadata`, and `GeologicalUnit` (implies `alloc`). |
| `std` | *(via `image`)* | Enables `std` support (implies `alloc`). |
| `alloc` | *(via `image`)* | Enables `Vec` byte-slice codecs and `gsj::elev` / `gsj::seamless_v2` URL builders without `std` or `image`. |

## Quick Start

### Offline Tile Encoding & Decoding

```rust
use gsj::altitude_tile::nishioka_nagatsu_2015::{
	DEFAULT_RESOLUTION_FACTOR, TILE_SIZE, decode_checked, encode_rgba_image,
};

let mut altitudes = vec![3776.24_f64; (TILE_SIZE * TILE_SIZE) as usize];
altitudes[0] = f64::NAN; // Encoded as transparent [0, 0, 0, 0] in GSJ Rgba8 format

let tile_image = encode_rgba_image(&altitudes, TILE_SIZE, DEFAULT_RESOLUTION_FACTOR)?;
let decoded = decode_checked(&tile_image, DEFAULT_RESOLUTION_FACTOR)?;
assert!(decoded[0].is_nan());
assert!((decoded[1] - 3776.24).abs() < 1e-9);
# Ok::<(), gsj::altitude_tile::NishiokaNagatsuError>(())
```

### Live GSJ Tile & Geology Retrieval (`features = ["http"]`)

```rust,no_run
use gsj::{
	elev::{ElevSource, fetch_altitudes},
	seamless_v2::{DetailLevel, fetch_legend_at_point},
};

# #[tokio::main(flavor = "current_thread")]
# async fn main() -> Result<(), gsj::GsjError> {
// Fetch Mt. Fuji summit DEM tile from GSJ Seamless Elevation Tiles (z=14, x=14505, y=6469)
let altitudes = fetch_altitudes(ElevSource::Land, 14, 14505, 6469).await?;

// Query 1:200,000 Seamless Geological Map V2 at Mt. Fuji summit
if let Some(unit) = fetch_legend_at_point(35.3606, 138.7274, None, DetailLevel::Original).await? {
	println!("{}: {} ({})", unit.symbol, unit.lithology_ja, unit.formation_age_ja);
}
# Ok(())
# }
```

## References

- Nishioka, Y. and Nagatsu, S. (2015), *Geoinformatics*, Vol. 26, No. 4, pp. 155–163: <https://www.jstage.jst.go.jp/article/geoinformatics/26/4/26_155/_article/-char/en>
- GSJ Data Tile Map Specification ver. 2.2: <https://gsj-seamless.jp/labs/datatilemap/datatilemap_22.html>
- GSJ Seamless Elevation Tile Service Specification: <https://tiles.gsj.jp/tiles/elev/tiles.html>
- GSJ 1:200,000 Seamless Geological Map of Japan V2 Web API (v1.3.1): <https://gbank.gsj.jp/seamless/v2/api/1.3.1/>
- GSI DEM Tile Specification: <https://maps.gsi.go.jp/development/demtile.html>

### GSI Test Fixtures in `tests/`

The files `tests/gsi-dem-z8-x229-y94.png` and `tests/gsi-dem-z8-x229-y94.txt` are GSI DEM tiles used solely for offline unit tests (<https://www.gsi.go.jp/kikakuchousei/kikakuchousei40182.html>).

## License

- [MIT](LICENSE)

## Author

- USAGI.NETWORK / Usagi Ito <https://usagi.network/>
