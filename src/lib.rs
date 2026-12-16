//! Geological Survey of Japan (GSJ / 産総研地質調査総合センター) tile codecs and Web API clients.
//!
//! This crate supports both the original **Nishioka-Nagatsu 2015** 24-bit signed RGB altitude tile
//! algorithm and GSJ's current specifications and live tile services:
//!
//! - [`altitude_tile::nishioka_nagatsu_2015`]: 24-bit signed PNG/WebP numerical elevation codec supporting
//!   **both** GSJ's transparent no-data pixels (`alpha == 0`) and GSI's `[128, 0, 0]` sentinel, as well as
//!   standard `256 × 256` and expanded `257 × 257` tiles.
//! - [`altitude_tile::terrain_rgb`]: Unsigned 24-bit `Terrain-RGB` (`-10000 + raw * 0.1`) codec for GSJ's
//!   `terrainRGB` / `terrainRGB257` endpoints and `MapLibre` / Mapbox GL pipelines.
//! - [`data_tile_map`]: GSJ **Data Tile Map (データタイルマップ) ver. 2.2** specification — general linear
//!   `PNG数値タイル` (`v = f * i + o`), `PNGパレットタイル` 24-bit palette keys, and `JSON凡例フォーマット`.
//! - [`elev`] *(requires `alloc`; live fetching requires `http`)*: **GSJ Seamless Elevation Tile Service**
//!   (`シームレス標高タイル` ver. 1.1.9, `tiles.gsj.jp/tiles/elev/` & `gbank.gsj.jp/seamless/elev/`), covering all
//!   35 official source IDs (`mixed`, `land`, municipal `LiDAR` DEMs, `gsigeoid`, etc.), `{z}/{y}/{x}` URL builders,
//!   `ddmap.json`, WebP, `257 × 257`, and `Terrain-RGB`.
//! - [`seamless_v2`] *(requires `alloc`; live fetching requires `http`)*: **1:200,000 Seamless Geological Map of Japan V2**
//!   Web API (`20万分の1日本シームレス地質図V2` ver. 1.3.1, `gbank.gsj.jp/seamless/v2/api/1.3.1/`) for geological tiles,
//!   point/tile-pixel/bbox `legend.json` queries, and cropped geological map images.
//! - [`client::GsjClient`] *(requires `http`)*: Connection-pooled async (and optional `blocking`) HTTP client.
//!
//! # Examples
//!
//! ```
//! use gsj::altitude_tile::nishioka_nagatsu_2015::{
//!     DEFAULT_RESOLUTION_FACTOR, NO_DATA_RGB, NO_DATA_RGBA_TRANSPARENT,
//!     decode_rgb, decode_rgba, encode_rgb, encode_rgba,
//! };
//!
//! // Encode 3,776.24 m (Mt. Fuji) at 0.01 m vertical resolution
//! let rgba = encode_rgba(3776.24, DEFAULT_RESOLUTION_FACTOR).unwrap();
//! assert!((decode_rgba(rgba, DEFAULT_RESOLUTION_FACTOR) - 3776.24).abs() < 1e-9);
//!
//! // Both GSJ transparent pixels [0, 0, 0, 0] and GSI [128, 0, 0] decode to NaN
//! assert!(decode_rgba(NO_DATA_RGBA_TRANSPARENT, DEFAULT_RESOLUTION_FACTOR).is_nan());
//! assert!(decode_rgb(NO_DATA_RGB, DEFAULT_RESOLUTION_FACTOR).is_nan());
//! assert_eq!(encode_rgba(f64::NAN, DEFAULT_RESOLUTION_FACTOR).unwrap(), NO_DATA_RGBA_TRANSPARENT);
//! assert_eq!(encode_rgb(f64::NAN, DEFAULT_RESOLUTION_FACTOR).unwrap(), NO_DATA_RGB);
//! ```

#![no_std]
#![cfg_attr(docsrs, feature(doc_cfg))]

#[cfg(feature = "alloc")]
extern crate alloc;

#[cfg(feature = "std")]
extern crate std;

#[cfg(feature = "image")]
#[cfg_attr(docsrs, doc(cfg(feature = "image")))]
pub use image;

#[cfg(feature = "http")]
#[cfg_attr(docsrs, doc(cfg(feature = "http")))]
pub use reqwest;

pub mod altitude_tile;
pub mod data_tile_map;
pub mod error;

#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub mod elev;

#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub mod seamless_v2;

#[cfg(feature = "http")]
#[cfg_attr(docsrs, doc(cfg(feature = "http")))]
pub mod client;

pub use error::GsjError;
