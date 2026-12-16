//! **GSJ Seamless Elevation Tile Service (`シームレス標高タイル` ver. 1.1.9)** types, URL builders, and fetchers.
//!
//! Note: Unlike GSI tiles (`{z}/{x}/{y}`), GSJ tile URLs use **`{z}/{y}/{x}`** order!
//! All functions in this module take explicit `(z, x, y)` parameters and construct GSJ's `{z}/{y}/{x}` paths automatically.
//!
//! Specification: <https://tiles.gsj.jp/tiles/elev/tiles.html>

use alloc::{format, string::String};

use crate::altitude_tile::nishioka_nagatsu_2015::{
	DEFAULT_RESOLUTION_FACTOR, EXPANDED_TILE_PIXELS, EXPANDED_TILE_SIZE, GEOID_RESOLUTION_FACTOR, TILE_PIXELS, TILE_SIZE,
};

/// Base URL of GSJ's Seamless Elevation Tile CDN (`https://tiles.gsj.jp/tiles/elev`).
pub const BASE_URL_TILES: &str = "https://tiles.gsj.jp/tiles/elev";

/// Base URL of GSJ's on-the-fly tile conversion service (`https://gbank.gsj.jp/seamless/elev`).
pub const BASE_URL_CONVERSION: &str = "https://gbank.gsj.jp/seamless/elev";

/// Official source datasets (`{sourceID}`) served by GSJ's Seamless Elevation Tile Service (ver. 1.1.9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ElevSource<'a> {
	/// `mixed` — Integrated global land + bathymetry DEM (zoom 0..=17, 0.01 m).
	Mixed,
	/// `land` — Integrated land-only DEM including Tokyo/Tochigi/Kochi/Hyogo `LiDAR` & GSI DEM1/5A/5B/5C/10B (zoom 0..=19, 0.01 m).
	Land,
	/// `tochigi` — Tochigi Prefecture 0.5 m `LiDAR` DEM (zoom 2..=18, 0.01 m).
	Tochigi,
	/// `tokyo` — Tokyo Digital Twin point-cloud DEM (zoom 2..=19, 0.01 m).
	Tokyo,
	/// `kanagawa` — Kanagawa Prefecture `LiDAR` DEM (zoom 2..=18, 0.01 m).
	Kanagawa,
	/// `shizuoka` — Shizuoka VIRTUAL SHIZUOKA DEM (zoom 1..=18, 0.01 m).
	Shizuoka,
	/// `hyogodsm` — Hyogo Prefecture DSM (zoom 2..=17, 0.01 m).
	HyogoDsm,
	/// `hyogodem` — Hyogo Prefecture 50 cm DEM (zoom 2..=18, 0.01 m).
	HyogoDem,
	/// `kochi` — Kochi Prefecture 0.5 m `LiDAR` DEM (zoom 2..=18, 0.01 m).
	Kochi,
	/// `gsidem` — GSI FGD DEM10B with transparent no-data (zoom 0..=14, 0.01 m; also supports WebP).
	GsiDem,
	/// `gsidem5a` — GSI FGD DEM5A with transparent no-data (zoom 0..=15, 0.01 m).
	GsiDem5a,
	/// `gsidem5b` — GSI FGD DEM5B with transparent no-data (zoom 0..=15, 0.01 m).
	GsiDem5b,
	/// `gsidem5c` — GSI FGD DEM5C with transparent no-data (zoom 0..=15, 0.01 m).
	GsiDem5c,
	/// `gsidem1` — GSI 1 m DEM via Qchizu with transparent no-data (zoom 0..=17, 0.01 m).
	GsiDem1,
	/// `gsi20230202dd5` — Nishinoshima eruption DEM (2023-02-02, zoom 12..=15, 0.01 m).
	Gsi20230202dd5,
	/// `gsi20181201dd5` — Nishinoshima eruption DEM (2018-12-01, zoom 12..=15, 0.01 m).
	Gsi20181201dd5,
	/// `gsi20180117dd5` — Nishinoshima eruption DEM (2018-01-17, zoom 12..=15, 0.01 m).
	Gsi20180117dd5,
	/// `gsi20160725dd5` — Nishinoshima eruption DEM (2016-07-25, zoom 12..=15, 0.01 m).
	Gsi20160725dd5,
	/// `gsi20160303dd5` — Nishinoshima eruption DEM (2016-03-03, zoom 12..=15, 0.01 m).
	Gsi20160303dd5,
	/// `gsi20151209dd5` — Nishinoshima eruption DEM (2015-12-09, zoom 12..=15, 0.01 m).
	Gsi20151209dd5,
	/// `gsi20150728dd5` — Nishinoshima eruption DEM (2015-07-28, zoom 12..=15, 0.01 m).
	Gsi20150728dd5,
	/// `gsi20150301dd5` — Nishinoshima eruption DEM (2015-03-01, zoom 12..=15, 0.01 m).
	Gsi20150301dd5,
	/// `gsi20141204dd5` — Nishinoshima eruption DEM (2014-12-04, zoom 12..=15, 0.01 m).
	Gsi20141204dd5,
	/// `gsi20140704dd5` — Nishinoshima eruption DEM (2014-07-04, zoom 12..=17, 0.01 m).
	Gsi20140704dd5,
	/// `gsi20140322dd5` — Nishinoshima eruption DEM (2014-03-22, zoom 12..=15, 0.01 m).
	Gsi20140322dd5,
	/// `gsi20140216dd5` — Nishinoshima eruption DEM (2014-02-16, zoom 12..=15, 0.01 m).
	Gsi20140216dd5,
	/// `gsi20131217dd5` — Nishinoshima eruption DEM (2013-12-17, zoom 12..=15, 0.01 m).
	Gsi20131217dd5,
	/// `gsi20131204dd5` — Nishinoshima eruption DEM (2013-12-04, zoom 12..=15, 0.01 m).
	Gsi20131204dd5,
	/// `caonihonkaiko` — Cabinet Office Japan Trench tsunami terrain model (zoom 0..=11, 0.01 m).
	CaoNihonkaiko,
	/// `caonankai` — Cabinet Office Nankai Trough tsunami terrain model (zoom 0..=12, 0.01 m).
	CaoNankai,
	/// `astergdemv3` — ASTER GDEM 003 global land DEM (zoom 0..=12, 0.01 m).
	AsterGdemV3,
	/// `japan250` — Kishimoto (2000) 250 m land-sea DEM around Japan (zoom 0..=8, 0.01 m).
	Japan250,
	/// `gebco` — GEBCO global 15-arcsec bathymetry/topography grid (zoom 0..=9, 0.01 m).
	Gebco,
	/// `gsidemgm` — Global Map Elevation v2 with transparent no-data (zoom 0..=8, 0.01 m).
	GsiDemGm,
	/// `gsigeoid` — Geoid model "日本のジオイド2011" Ver.2.2 (zoom 0..=8, **0.0001 m** vertical resolution).
	GsiGeoid,
	/// Custom or newly added `{sourceID}`.
	Custom(&'a str),
}

impl<'a> ElevSource<'a> {
	/// Returns the URL `{sourceID}` path segment.
	#[must_use]
	pub const fn as_str(&self) -> &'a str {
		match self {
			Self::Mixed => "mixed",
			Self::Land => "land",
			Self::Tochigi => "tochigi",
			Self::Tokyo => "tokyo",
			Self::Kanagawa => "kanagawa",
			Self::Shizuoka => "shizuoka",
			Self::HyogoDsm => "hyogodsm",
			Self::HyogoDem => "hyogodem",
			Self::Kochi => "kochi",
			Self::GsiDem => "gsidem",
			Self::GsiDem5a => "gsidem5a",
			Self::GsiDem5b => "gsidem5b",
			Self::GsiDem5c => "gsidem5c",
			Self::GsiDem1 => "gsidem1",
			Self::Gsi20230202dd5 => "gsi20230202dd5",
			Self::Gsi20181201dd5 => "gsi20181201dd5",
			Self::Gsi20180117dd5 => "gsi20180117dd5",
			Self::Gsi20160725dd5 => "gsi20160725dd5",
			Self::Gsi20160303dd5 => "gsi20160303dd5",
			Self::Gsi20151209dd5 => "gsi20151209dd5",
			Self::Gsi20150728dd5 => "gsi20150728dd5",
			Self::Gsi20150301dd5 => "gsi20150301dd5",
			Self::Gsi20141204dd5 => "gsi20141204dd5",
			Self::Gsi20140704dd5 => "gsi20140704dd5",
			Self::Gsi20140322dd5 => "gsi20140322dd5",
			Self::Gsi20140216dd5 => "gsi20140216dd5",
			Self::Gsi20131217dd5 => "gsi20131217dd5",
			Self::Gsi20131204dd5 => "gsi20131204dd5",
			Self::CaoNihonkaiko => "caonihonkaiko",
			Self::CaoNankai => "caonankai",
			Self::AsterGdemV3 => "astergdemv3",
			Self::Japan250 => "japan250",
			Self::Gebco => "gebco",
			Self::GsiDemGm => "gsidemgm",
			Self::GsiGeoid => "gsigeoid",
			Self::Custom(id) => id,
		}
	}

	/// Returns the native vertical resolution factor in meters (`0.0001` for [`ElevSource::GsiGeoid`], `0.01` for DEMs).
	#[must_use]
	pub const fn resolution_factor(&self) -> f64 {
		match self {
			Self::GsiGeoid => GEOID_RESOLUTION_FACTOR,
			Self::Custom(id) if const_str_eq(id, "gsigeoid") => GEOID_RESOLUTION_FACTOR,
			_ => DEFAULT_RESOLUTION_FACTOR,
		}
	}
}

const fn const_str_eq(a: &str, b: &str) -> bool {
	let ab = a.as_bytes();
	let bb = b.as_bytes();
	if ab.len() != bb.len() {
		return false;
	}
	let mut i = 0;
	while i < ab.len() {
		if ab[i] != bb[i] {
			return false;
		}
		i += 1;
	}
	true
}

/// Tile format & endpoint variant offered by GSJ's Seamless Elevation Tile Service.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ElevTileVariant {
	/// Standard `256 × 256` numerical PNG (`https://tiles.gsj.jp/tiles/elev/{source}/{z}/{y}/{x}.png`).
	#[default]
	StandardPng,
	/// Standard `256 × 256` lossless numerical WebP (`https://tiles.gsj.jp/tiles/elev/webp/{source}/{z}/{y}/{x}.webp`, currently `gsidem`).
	Webp,
	/// Expanded `257 × 257` numerical PNG (`https://gbank.gsj.jp/seamless/elev/tiles257/{source}/{z}/{y}/{x}.png`).
	Expanded257Png,
	/// Standard `256 × 256` Terrain-RGB PNG (`https://gbank.gsj.jp/seamless/elev/terrainRGB/{source}/{z}/{y}/{x}.png`).
	TerrainRgbPng,
	/// Expanded `257 × 257` Terrain-RGB PNG (`https://gbank.gsj.jp/seamless/elev/terrainRGB257/{source}/{z}/{y}/{x}.png`).
	TerrainRgb257Png,
}

impl ElevTileVariant {
	/// Expected pixel edge length (`256` or `257`).
	#[must_use]
	pub const fn expected_size(self) -> u32 {
		match self {
			Self::StandardPng | Self::Webp | Self::TerrainRgbPng => TILE_SIZE,
			Self::Expanded257Png | Self::TerrainRgb257Png => EXPANDED_TILE_SIZE,
		}
	}

	/// Expected total sample count (`65,536` or `66,049`).
	#[must_use]
	pub const fn expected_pixels(self) -> usize {
		match self {
			Self::StandardPng | Self::Webp | Self::TerrainRgbPng => TILE_PIXELS,
			Self::Expanded257Png | Self::TerrainRgb257Png => EXPANDED_TILE_PIXELS,
		}
	}

	/// Returns `true` if this variant encodes altitudes as unsigned Terrain-RGB rather than signed GSJ numerical PNG.
	#[must_use]
	pub const fn is_terrain_rgb(self) -> bool {
		matches!(self, Self::TerrainRgbPng | Self::TerrainRgb257Png)
	}
}

/// Builds a GSJ Seamless Elevation Tile URL (`{z}/{y}/{x}` order) for standard `256 × 256` PNG tiles.
#[must_use]
pub fn tile_url(source: ElevSource<'_>, z: u8, x: u32, y: u32) -> String {
	tile_url_variant(source, ElevTileVariant::StandardPng, z, x, y)
}

/// Builds a GSJ Seamless Elevation Tile URL (`{z}/{y}/{x}` order) for any [`ElevTileVariant`].
#[must_use]
pub fn tile_url_variant(source: ElevSource<'_>, variant: ElevTileVariant, z: u8, x: u32, y: u32) -> String {
	let id = source.as_str();
	match variant {
		ElevTileVariant::StandardPng => format!("{BASE_URL_TILES}/{id}/{z}/{y}/{x}.png"),
		ElevTileVariant::Webp => format!("{BASE_URL_TILES}/webp/{id}/{z}/{y}/{x}.webp"),
		ElevTileVariant::Expanded257Png => format!("{BASE_URL_CONVERSION}/tiles257/{id}/{z}/{y}/{x}.png"),
		ElevTileVariant::TerrainRgbPng => format!("{BASE_URL_CONVERSION}/terrainRGB/{id}/{z}/{y}/{x}.png"),
		ElevTileVariant::TerrainRgb257Png => format!("{BASE_URL_CONVERSION}/terrainRGB257/{id}/{z}/{y}/{x}.png"),
	}
}

/// Builds the `ddmap.json` metadata URL for `source` (`https://tiles.gsj.jp/tiles/elev/{source}/ddmap.json`).
#[must_use]
pub fn ddmap_url(source: ElevSource<'_>) -> String {
	format!("{BASE_URL_TILES}/{}/ddmap.json", source.as_str())
}

/// Dataset metadata returned by `https://tiles.gsj.jp/tiles/elev/{source}/ddmap.json` (`DDMap` ver. 0.2.4).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct DdMapMetadata {
	/// Tile URL template (`https://tiles.gsj.jp/tiles/elev/.../{z}/{y}/{x}.png`).
	pub url: String,
	/// Human-readable Japanese dataset title.
	pub title: String,
	/// Minimum supported zoom level.
	#[cfg_attr(feature = "serde", serde(rename = "minZoom"))]
	pub min_zoom: u8,
	/// Maximum supported zoom level.
	#[cfg_attr(feature = "serde", serde(rename = "maxZoom"))]
	pub max_zoom: u8,
	/// Optional geographic bounding box `[[south_lat, west_lon], [north_lat, east_lon]]`.
	#[cfg_attr(feature = "serde", serde(default))]
	pub bounds: Option<[[f64; 2]; 2]>,
	/// Attribution HTML fragment.
	#[cfg_attr(feature = "serde", serde(default))]
	pub attribution: String,
	/// Tile edge size in pixels (typically `256`).
	#[cfg_attr(feature = "serde", serde(rename = "tileSize", default = "default_tile_size"))]
	pub tile_size: u32,
}

#[cfg(feature = "serde")]
const fn default_tile_size() -> u32 {
	TILE_SIZE
}

/// Fetches and decodes a standard `256 × 256` GSJ Seamless Elevation Tile into altitudes (or geoid heights) in meters.
///
/// For batch requests, prefer reusing a [`GsjClient`](crate::client::GsjClient).
///
/// # Errors
///
/// Returns [`GsjError`](crate::GsjError) on network failure, non-2xx HTTP status (e.g. `404`), or image decoding failure.
#[cfg(feature = "http")]
#[cfg_attr(docsrs, doc(cfg(feature = "http")))]
pub async fn fetch_altitudes(source: ElevSource<'_>, z: u8, x: u32, y: u32) -> Result<alloc::vec::Vec<f64>, crate::GsjError> {
	crate::client::GsjClient::new()
		.fetch_elev_altitudes(source, ElevTileVariant::StandardPng, z, x, y)
		.await
}

/// Fetches `ddmap.json` metadata for `source`.
///
/// # Errors
///
/// Returns [`GsjError`](crate::GsjError) on network failure, non-2xx HTTP status, or JSON parse failure.
#[cfg(feature = "http")]
#[cfg_attr(docsrs, doc(cfg(feature = "http")))]
pub async fn fetch_ddmap(source: ElevSource<'_>) -> Result<DdMapMetadata, crate::GsjError> {
	crate::client::GsjClient::new().fetch_elev_ddmap(source).await
}
