//! **1:200,000 Seamless Geological Map of Japan V2 (`20万分の1日本シームレス地質図V2` Web API ver. 1.3.1)**
//! types, URL builders, and HTTP fetchers.
//!
//! Specification: <https://gbank.gsj.jp/seamless/v2/api/1.3.1/>

#[cfg(feature = "http")]
use alloc::vec::Vec;
use alloc::{format, string::String};
use core::fmt::Write;

use crate::data_tile_map::decode_palette_rgb;

/// Base URL of the Seamless Geological Map V2 Web API (`v1.3.1`).
pub const BASE_URL: &str = "https://gbank.gsj.jp/seamless/v2/api/1.3.1";

/// Geological map layer selection (`layer` query parameter).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GeologyLayer {
	/// `g` — Geology polygons only (zoom 0..=13). Usage for palette lookup!
	Geology,
	/// `l` — Geological boundaries only (zoom 10..=13).
	Boundaries,
	/// `f` — Faults and flexures only (zoom 10..=13).
	Faults,
	/// `s` — Legend symbols only (zoom 11..=13).
	Symbols,
	/// `glfs` *(API default)* — Composite: geology + boundaries + faults + symbols (zoom 0..=13).
	#[default]
	All,
	/// `glf` — Composite: geology + boundaries + faults (zoom 0..=13).
	GeologyBoundariesFaults,
	/// `gs` — Composite: geology + symbols (zoom 0..=13).
	GeologySymbols,
	/// `lfs` — Composite: boundaries + faults + symbols (zoom 10..=13).
	BoundariesFaultsSymbols,
	/// `lf` — Composite: boundaries + faults (zoom 10..=13).
	BoundariesFaults,
}

impl GeologyLayer {
	/// Query parameter string (`"g"`, `"l"`, `"f"`, `"s"`, `"glfs"`, etc.).
	#[must_use]
	pub const fn as_str(self) -> &'static str {
		match self {
			Self::Geology => "g",
			Self::Boundaries => "l",
			Self::Faults => "f",
			Self::Symbols => "s",
			Self::All => "glfs",
			Self::GeologyBoundariesFaults => "glf",
			Self::GeologySymbols => "gs",
			Self::BoundariesFaultsSymbols => "lfs",
			Self::BoundariesFaults => "lf",
		}
	}
}

/// Legend detail level (`type` query parameter, added / expanded in API v1.3.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum DetailLevel {
	/// `original` *(API default)* — Full Seamless V2 legend (~2,400 units).
	#[default]
	Original,
	/// `level1` — Coarse 6-unit classification.
	Level1,
	/// `level2` — Intermediate 14-unit classification.
	Level2,
	/// `level4` — ~400-unit classification (added in API v1.3.1).
	Level4,
}

impl DetailLevel {
	/// Query parameter string (`"original"`, `"level1"`, `"level2"`, `"level4"`).
	#[must_use]
	pub const fn as_str(self) -> &'static str {
		match self {
			Self::Original => "original",
			Self::Level1 => "level1",
			Self::Level2 => "level2",
			Self::Level4 => "level4",
		}
	}
}

/// Optional background base map (`base` query parameter) for the cropped `map.png` / `map.kmz` service.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BaseMap {
	/// `chiriin_std` — GSI Standard Map.
	ChiriinStd,
	/// `chiriin_pale` — GSI Pale Map.
	ChiriinPale,
	/// `chiriin_seamlessphoto` — GSI Seamless Aerial Photo.
	ChiriinSeamlessPhoto,
	/// `chiriin_blank` — GSI Blank Map.
	ChiriinBlank,
	/// `shaded` — Shaded relief map.
	Shaded,
}

impl BaseMap {
	/// Query parameter string.
	#[must_use]
	pub const fn as_str(self) -> &'static str {
		match self {
			Self::ChiriinStd => "chiriin_std",
			Self::ChiriinPale => "chiriin_pale",
			Self::ChiriinSeamlessPhoto => "chiriin_seamlessphoto",
			Self::ChiriinBlank => "chiriin_blank",
			Self::Shaded => "shaded",
		}
	}
}

/// Output format for cropped geological map extraction (`map.png` or `map.kmz`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MapFormat {
	/// `png` raster image (`<= 8192 × 8192` pixels).
	#[default]
	Png,
	/// `kmz` Google Earth overlay archive.
	Kmz,
}

impl MapFormat {
	/// File extension (`"png"` or `"kmz"`).
	#[must_use]
	pub const fn as_ext(self) -> &'static str {
		match self {
			Self::Png => "png",
			Self::Kmz => "kmz",
		}
	}
}

/// Geographic bounding box `(south, west, north, east)` in decimal degrees (`[-90, 90]`, `[-180, 180]`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LatLonBox {
	/// Southern latitude bound in degrees.
	pub south: f64,
	/// Western longitude bound in degrees.
	pub west: f64,
	/// Northern latitude bound in degrees.
	pub north: f64,
	/// Eastern longitude bound in degrees.
	pub east: f64,
}

impl LatLonBox {
	/// Creates a new `LatLonBox` `(south, west, north, east)`.
	#[must_use]
	pub const fn new(south: f64, west: f64, north: f64, east: f64) -> Self {
		Self { south, west, north, east }
	}
}

/// Geological unit entry returned by `legend.json` in Seamless Geological Map V2 (`v1.3.1`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct GeologicalUnit {
	/// Geological unit symbol (e.g. `"H_vbs_al"`).
	pub symbol: String,
	/// Red channel (`0..=255`).
	pub r: u8,
	/// Green channel (`0..=255`).
	pub g: u8,
	/// Blue channel (`0..=255`).
	pub b: u8,
	/// 6-digit lowercase hex color string (`"RRGGBB"`, e.g. `"70658f"`).
	pub value: String,
	/// Combined Japanese title (`"{formation_age_ja},{lithology_ja}"`).
	pub title: String,
	/// Formation age in Japanese.
	#[cfg_attr(feature = "serde", serde(rename = "formationAge_ja"))]
	pub formation_age_ja: String,
	/// Formation age in English.
	#[cfg_attr(feature = "serde", serde(rename = "formationAge_en"))]
	pub formation_age_en: String,
	/// Major rock group in Japanese (e.g. `"火成岩"`, `"堆積岩"`).
	#[cfg_attr(feature = "serde", serde(rename = "group_ja"))]
	pub group_ja: String,
	/// Major rock group in English (e.g. `"Igneous rocks"`).
	#[cfg_attr(feature = "serde", serde(rename = "group_en"))]
	pub group_en: String,
	/// Lithology description in Japanese.
	#[cfg_attr(feature = "serde", serde(rename = "lithology_ja"))]
	pub lithology_ja: String,
	/// Lithology description in English.
	#[cfg_attr(feature = "serde", serde(rename = "lithology_en"))]
	pub lithology_en: String,
}

impl GeologicalUnit {
	/// Returns `[self.r, self.g, self.b]`.
	#[must_use]
	pub const fn rgb(&self) -> [u8; 3] {
		[self.r, self.g, self.b]
	}

	/// Returns the 24-bit unsigned palette key (`2^16 * r + 2^8 * g + b`), matching
	/// [`decode_palette_rgb`] on `GeologyLayer::Geology` (`layer=g`) tiles.
	#[must_use]
	pub const fn pixel_value(&self) -> u32 {
		decode_palette_rgb([self.r, self.g, self.b])
	}
}

/// Builds a Seamless Geological Map V2 PNG tile URL (`{z}/{y}/{x}.png`, zoom `0..=13`).
#[must_use]
pub fn tile_url(z: u8, x: u32, y: u32, layer: GeologyLayer, detail: DetailLevel) -> String {
	match (layer, detail) {
		(GeologyLayer::All, DetailLevel::Original) => format!("{BASE_URL}/tiles/{z}/{y}/{x}.png"),
		(_, DetailLevel::Original) => format!("{BASE_URL}/tiles/{z}/{y}/{x}.png?layer={}", layer.as_str()),
		(GeologyLayer::All, _) => format!("{BASE_URL}/tiles/{z}/{y}/{x}.png?type={}", detail.as_str()),
		_ => format!("{BASE_URL}/tiles/{z}/{y}/{x}.png?layer={}&type={}", layer.as_str(), detail.as_str()),
	}
}

/// Builds a `legend.json` point query URL (`?point={lat},{lon}`).
#[must_use]
pub fn legend_point_url(lat_deg: f64, lon_deg: f64, zoom: Option<u8>, detail: DetailLevel) -> String {
	let mut url = format!("{BASE_URL}/legend.json?point={lat_deg},{lon_deg}");
	if let Some(z) = zoom {
		let _ = write!(url, "&z={z}");
	}
	if detail != DetailLevel::Original {
		let _ = write!(url, "&type={}", detail.as_str());
	}
	url
}

/// Builds a `legend.json` tile + pixel offset (`i`, `j` in `0..=255`) query URL.
#[must_use]
pub fn legend_tile_pixel_url(z: u8, x: u32, y: u32, pixel_x: u8, pixel_y: u8, detail: DetailLevel) -> String {
	let mut url = format!("{BASE_URL}/legend.json?z={z}&y={y}&x={x}&i={pixel_x}&j={pixel_y}");
	if detail != DetailLevel::Original {
		let _ = write!(url, "&type={}", detail.as_str());
	}
	url
}

/// Builds a `legend.json` bounding-box query URL (`?box={south},{west},{north},{east}`).
#[must_use]
pub fn legend_box_url(bbox: LatLonBox, zoom: Option<u8>, detail: DetailLevel) -> String {
	let mut url = format!(
		"{BASE_URL}/legend.json?box={},{},{},{}",
		bbox.south, bbox.west, bbox.north, bbox.east
	);
	if let Some(z) = zoom {
		let _ = write!(url, "&z={z}");
	}
	if detail != DetailLevel::Original {
		let _ = write!(url, "&type={}", detail.as_str());
	}
	url
}

/// Builds a `legend.json` URL listing all geological units in `detail`.
#[must_use]
pub fn legend_all_url(detail: DetailLevel) -> String {
	if detail == DetailLevel::Original {
		format!("{BASE_URL}/legend.json")
	} else {
		format!("{BASE_URL}/legend.json?type={}", detail.as_str())
	}
}

/// Builds a cropped geological map extraction URL (`map.png` or `map.kmz`).
#[must_use]
pub fn map_url(
	format: MapFormat,
	bbox: LatLonBox,
	zoom: Option<u8>,
	layer: GeologyLayer,
	detail: DetailLevel,
	base: Option<BaseMap>,
	opacity: Option<f64>,
) -> String {
	let mut url = format!(
		"{BASE_URL}/map.{}?box={},{},{},{}",
		format.as_ext(),
		bbox.south,
		bbox.west,
		bbox.north,
		bbox.east
	);
	if let Some(z) = zoom {
		let _ = write!(url, "&z={z}");
	}
	if layer != GeologyLayer::All {
		let _ = write!(url, "&layer={}", layer.as_str());
	}
	if detail != DetailLevel::Original {
		let _ = write!(url, "&type={}", detail.as_str());
	}
	if let Some(base_map) = base {
		let _ = write!(url, "&base={}", base_map.as_str());
	}
	if let Some(alpha) = opacity {
		let _ = write!(url, "&opacity={alpha}");
	}
	url
}

/// Fetches the geological unit at `(lat_deg, lon_deg)`, returning `Ok(None)` for unmapped / ocean locations.
///
/// For batch queries, prefer reusing a [`GsjClient`](crate::client::GsjClient).
///
/// # Errors
///
/// Returns [`GsjError`](crate::GsjError) on network failure, invalid coordinates (`400`), or JSON parse failure.
#[cfg(feature = "http")]
#[cfg_attr(docsrs, doc(cfg(feature = "http")))]
pub async fn fetch_legend_at_point(
	lat_deg: f64,
	lon_deg: f64,
	zoom: Option<u8>,
	detail: DetailLevel,
) -> Result<Option<GeologicalUnit>, crate::GsjError> {
	crate::client::GsjClient::new()
		.fetch_geology_legend_at_point(lat_deg, lon_deg, zoom, detail)
		.await
}

/// Fetches all geological units intersecting `bbox`.
///
/// # Errors
///
/// Returns [`GsjError`](crate::GsjError) on network failure, non-2xx HTTP status, or JSON parse failure.
#[cfg(feature = "http")]
#[cfg_attr(docsrs, doc(cfg(feature = "http")))]
pub async fn fetch_legend_in_box(bbox: LatLonBox, zoom: Option<u8>, detail: DetailLevel) -> Result<Vec<GeologicalUnit>, crate::GsjError> {
	crate::client::GsjClient::new()
		.fetch_geology_legend_in_box(bbox, zoom, detail)
		.await
}
