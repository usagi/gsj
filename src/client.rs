//! Connection-pooled HTTP clients ([`GsjClient`] and optional [`GsjBlockingClient`]) for GSJ tile and legend services.

use alloc::{boxed::Box, string::String, vec, vec::Vec};
use core::time::Duration;

use image::{DynamicImage, GenericImageView, ImageFormat};

use crate::{
	GsjError,
	altitude_tile::{NishiokaNagatsuError, nishioka_nagatsu_2015, terrain_rgb},
	elev::{DdMapMetadata, ElevSource, ElevTileVariant, ddmap_url, tile_url_variant},
	seamless_v2::{
		DetailLevel, GeologicalUnit, GeologyLayer, LatLonBox, legend_all_url, legend_box_url, legend_point_url, legend_tile_pixel_url,
		tile_url as geology_tile_url,
	},
};

const DEFAULT_USER_AGENT: &str = concat!(env!("CARGO_PKG_NAME"), "/", env!("CARGO_PKG_VERSION"));
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(serde::Deserialize)]
#[serde(untagged)]
enum MaybeGeologicalUnit {
	Unit(Box<GeologicalUnit>),
	Empty {},
}

/// Asynchronous HTTP client for GSJ's Seamless Elevation Tile and Seamless Geological Map V2 services.
///
/// Internally wraps a connection-pooled [`reqwest::Client`] (`Clone` is cheap).
#[derive(Debug, Clone)]
pub struct GsjClient {
	http: reqwest::Client,
}

impl Default for GsjClient {
	fn default() -> Self {
		Self::new()
	}
}

impl GsjClient {
	/// Creates a new [`GsjClient`] with a 30-second request timeout and `gsj/<version>` User-Agent.
	#[must_use]
	pub fn new() -> Self {
		let http = reqwest::Client::builder()
			.user_agent(DEFAULT_USER_AGENT)
			.timeout(DEFAULT_TIMEOUT)
			.build()
			.unwrap_or_else(|_| reqwest::Client::new());
		Self { http }
	}

	/// Wraps a caller-configured [`reqwest::Client`].
	#[must_use]
	pub const fn with_client(http: reqwest::Client) -> Self {
		Self { http }
	}

	/// Returns a reference to the underlying [`reqwest::Client`].
	#[must_use]
	pub const fn inner(&self) -> &reqwest::Client {
		&self.http
	}

	/// Fetches raw bytes from an arbitrary GSJ URL, returning [`GsjError::HttpStatus`] on non-2xx responses.
	///
	/// # Errors
	///
	/// Returns [`GsjError`] on transport error or non-2xx HTTP status.
	pub async fn fetch_bytes(&self, url: &str) -> Result<Vec<u8>, GsjError> {
		let response = self.http.get(url).send().await?;
		let status = response.status();
		if !status.is_success() {
			return Err(GsjError::HttpStatus {
				status: status.as_u16(),
				url: String::from(url),
			});
		}
		let bytes = response.bytes().await?;
		Ok(bytes.to_vec())
	}

	/// Fetches a GSJ Seamless Elevation Tile as a decoded [`DynamicImage`] (automatically handling PNG and WebP).
	///
	/// # Errors
	///
	/// Returns [`GsjError`] on transport error, non-2xx status, or image decode failure.
	pub async fn fetch_elev_image(
		&self,
		source: ElevSource<'_>,
		variant: ElevTileVariant,
		z: u8,
		x: u32,
		y: u32,
	) -> Result<DynamicImage, GsjError> {
		let url = tile_url_variant(source, variant, z, x, y);
		let bytes = self.fetch_bytes(&url).await?;
		decode_elev_bytes(&bytes, variant)
	}

	/// Fetches and decodes a GSJ Seamless Elevation Tile into altitudes (or geoid heights for [`ElevSource::GsiGeoid`]) in meters.
	///
	/// Automatically selects `ImageFormat::WebP` vs `ImageFormat::Png`, validates the tile dimensions (`256 × 256` or `257 × 257`),
	/// handles transparent no-data pixels (`alpha == 0` → `f64::NAN`), and uses either the signed numerical decoder
	/// (with `source.resolution_factor()`) or the Terrain-RGB decoder according to `variant`.
	///
	/// # Errors
	///
	/// Returns [`GsjError`] on transport error, non-2xx HTTP status (e.g. `404`), dimension mismatch, or image decode error.
	pub async fn fetch_elev_altitudes(
		&self,
		source: ElevSource<'_>,
		variant: ElevTileVariant,
		z: u8,
		x: u32,
		y: u32,
	) -> Result<Vec<f64>, GsjError> {
		let img = self.fetch_elev_image(source, variant, z, x, y).await?;
		decode_elev_image_to_altitudes(&img, source, variant)
	}

	/// Fetches a GSJ Seamless Elevation Tile, returning a tile filled with `f64::NAN` on HTTP `404 Not Found`
	/// as specified by GSJ Data Tile Map ver. 2.2 ("タイル画像が存在しない場合は，すべてのピクセルが無効値であるとして取り扱う").
	///
	/// # Errors
	///
	/// Returns [`GsjError`] on network failures, non-404 HTTP errors, or malformed image data.
	pub async fn fetch_elev_altitudes_or_nodata(
		&self,
		source: ElevSource<'_>,
		variant: ElevTileVariant,
		z: u8,
		x: u32,
		y: u32,
	) -> Result<Vec<f64>, GsjError> {
		match self.fetch_elev_altitudes(source, variant, z, x, y).await {
			Ok(altitudes) => Ok(altitudes),
			Err(err) if err.is_not_found() => Ok(vec![f64::NAN; variant.expected_pixels()]),
			Err(err) => Err(err),
		}
	}

	/// Fetches `ddmap.json` metadata for a GSJ Seamless Elevation Tile `source`.
	///
	/// # Errors
	///
	/// Returns [`GsjError`] on transport error, non-2xx status, or JSON parse failure.
	pub async fn fetch_elev_ddmap(&self, source: ElevSource<'_>) -> Result<DdMapMetadata, GsjError> {
		let url = ddmap_url(source);
		let bytes = self.fetch_bytes(&url).await?;
		Ok(serde_json::from_slice(&bytes)?)
	}

	/// Fetches a PNG map tile from GSJ's 1:200,000 Seamless Geological Map V2 (`z` in `0..=13`).
	///
	/// Note: GSJ returns a transparent `256 × 256` PNG rather than HTTP 404 when a tile has no geological data.
	///
	/// # Errors
	///
	/// Returns [`GsjError`] on transport error, non-2xx status, or PNG decode error.
	pub async fn fetch_geology_tile(
		&self,
		z: u8,
		x: u32,
		y: u32,
		layer: GeologyLayer,
		detail: DetailLevel,
	) -> Result<DynamicImage, GsjError> {
		let url = geology_tile_url(z, x, y, layer, detail);
		let bytes = self.fetch_bytes(&url).await?;
		Ok(image::load_from_memory_with_format(&bytes, ImageFormat::Png)?)
	}

	/// Queries `legend.json` at `(lat_deg, lon_deg)`, returning `Ok(None)` if no geological unit exists at that location
	/// (handling both `{}` per API docs and empty-body `500` responses returned by GSJ's backend on ocean coordinates).
	///
	/// # Errors
	///
	/// Returns [`GsjError`] on transport error, `400 Bad Request`, or malformed JSON.
	pub async fn fetch_geology_legend_at_point(
		&self,
		lat_deg: f64,
		lon_deg: f64,
		zoom: Option<u8>,
		detail: DetailLevel,
	) -> Result<Option<GeologicalUnit>, GsjError> {
		let url = legend_point_url(lat_deg, lon_deg, zoom, detail);
		self.fetch_optional_geology_unit(&url).await
	}

	/// Queries `legend.json` at a specific tile `(z, x, y)` and intra-tile pixel `(pixel_x, pixel_y)` (`0..=255`).
	///
	/// # Errors
	///
	/// Returns [`GsjError`] on transport error, `400 Bad Request`, or malformed JSON.
	pub async fn fetch_geology_legend_at_tile_pixel(
		&self,
		z: u8,
		x: u32,
		y: u32,
		pixel_x: u8,
		pixel_y: u8,
		detail: DetailLevel,
	) -> Result<Option<GeologicalUnit>, GsjError> {
		let url = legend_tile_pixel_url(z, x, y, pixel_x, pixel_y, detail);
		self.fetch_optional_geology_unit(&url).await
	}

	/// Queries all geological units within `bbox` from `legend.json`.
	///
	/// # Errors
	///
	/// Returns [`GsjError`] on transport error, non-2xx status, or JSON parse failure.
	pub async fn fetch_geology_legend_in_box(
		&self,
		bbox: LatLonBox,
		zoom: Option<u8>,
		detail: DetailLevel,
	) -> Result<Vec<GeologicalUnit>, GsjError> {
		let url = legend_box_url(bbox, zoom, detail);
		let bytes = self.fetch_bytes(&url).await?;
		Ok(serde_json::from_slice(&bytes)?)
	}

	/// Fetches the complete list of geological units for `detail` from `legend.json`.
	///
	/// # Errors
	///
	/// Returns [`GsjError`] on transport error, non-2xx status, or JSON parse failure.
	pub async fn fetch_geology_legend_all(&self, detail: DetailLevel) -> Result<Vec<GeologicalUnit>, GsjError> {
		let url = legend_all_url(detail);
		let bytes = self.fetch_bytes(&url).await?;
		Ok(serde_json::from_slice(&bytes)?)
	}

	async fn fetch_optional_geology_unit(&self, url: &str) -> Result<Option<GeologicalUnit>, GsjError> {
		let response = self.http.get(url).send().await?;
		let status = response.status();
		let bytes = response.bytes().await?;
		parse_optional_geology_unit(status.as_u16(), &bytes, url)
	}
}

/// Synchronous (blocking) HTTP client for GSJ services, enabled by the `blocking` Cargo feature.
#[cfg(feature = "blocking")]
#[cfg_attr(docsrs, doc(cfg(feature = "blocking")))]
#[derive(Debug, Clone)]
pub struct GsjBlockingClient {
	http: reqwest::blocking::Client,
}

#[cfg(feature = "blocking")]
impl Default for GsjBlockingClient {
	fn default() -> Self {
		Self::new()
	}
}

#[cfg(feature = "blocking")]
impl GsjBlockingClient {
	/// Creates a new blocking GSJ client with a 30-second timeout.
	#[must_use]
	pub fn new() -> Self {
		let http = reqwest::blocking::Client::builder()
			.user_agent(DEFAULT_USER_AGENT)
			.timeout(DEFAULT_TIMEOUT)
			.build()
			.unwrap_or_else(|_| reqwest::blocking::Client::new());
		Self { http }
	}

	/// Wraps a caller-configured [`reqwest::blocking::Client`].
	#[must_use]
	pub const fn with_client(http: reqwest::blocking::Client) -> Self {
		Self { http }
	}

	/// Fetches raw bytes from an arbitrary GSJ URL.
	///
	/// # Errors
	///
	/// Returns [`GsjError`] on transport error or non-2xx HTTP status.
	pub fn fetch_bytes(&self, url: &str) -> Result<Vec<u8>, GsjError> {
		let response = self.http.get(url).send()?;
		let status = response.status();
		if !status.is_success() {
			return Err(GsjError::HttpStatus {
				status: status.as_u16(),
				url: String::from(url),
			});
		}
		Ok(response.bytes()?.to_vec())
	}

	/// Fetches and decodes a GSJ Seamless Elevation Tile into altitudes (or geoid heights) in meters.
	///
	/// # Errors
	///
	/// Returns [`GsjError`] on transport error, non-2xx status, dimension mismatch, or image decode failure.
	pub fn fetch_elev_altitudes(
		&self,
		source: ElevSource<'_>,
		variant: ElevTileVariant,
		z: u8,
		x: u32,
		y: u32,
	) -> Result<Vec<f64>, GsjError> {
		let url = tile_url_variant(source, variant, z, x, y);
		let bytes = self.fetch_bytes(&url)?;
		let img = decode_elev_bytes(&bytes, variant)?;
		decode_elev_image_to_altitudes(&img, source, variant)
	}

	/// Queries `legend.json` at `(lat_deg, lon_deg)`.
	///
	/// # Errors
	///
	/// Returns [`GsjError`] on transport error, `400 Bad Request`, or malformed JSON.
	pub fn fetch_geology_legend_at_point(
		&self,
		lat_deg: f64,
		lon_deg: f64,
		zoom: Option<u8>,
		detail: DetailLevel,
	) -> Result<Option<GeologicalUnit>, GsjError> {
		let url = legend_point_url(lat_deg, lon_deg, zoom, detail);
		let response = self.http.get(&url).send()?;
		let status = response.status();
		let bytes = response.bytes()?;
		parse_optional_geology_unit(status.as_u16(), &bytes, &url)
	}
}

fn decode_elev_bytes(bytes: &[u8], variant: ElevTileVariant) -> Result<DynamicImage, GsjError> {
	let format = match variant {
		ElevTileVariant::Webp => ImageFormat::WebP,
		_ => ImageFormat::Png,
	};
	Ok(image::load_from_memory_with_format(bytes, format)?)
}

fn decode_elev_image_to_altitudes(img: &DynamicImage, source: ElevSource<'_>, variant: ElevTileVariant) -> Result<Vec<f64>, GsjError> {
	nishioka_nagatsu_2015::check_data_tile(img)?;
	let (w, h) = img.dimensions();
	let expected = variant.expected_size();
	if w != expected || h != expected {
		let err = if expected == nishioka_nagatsu_2015::TILE_SIZE {
			NishiokaNagatsuError::SizeIsNot256x256Pixels { w, h }
		} else {
			NishiokaNagatsuError::SizeIsNot256Or257Pixels { w, h }
		};
		return Err(GsjError::AltitudeTile(err));
	}
	if variant.is_terrain_rgb() {
		Ok(terrain_rgb::decode(img))
	} else {
		Ok(nishioka_nagatsu_2015::decode(img, source.resolution_factor()))
	}
}

fn parse_optional_geology_unit(status: u16, bytes: &[u8], url: &str) -> Result<Option<GeologicalUnit>, GsjError> {
	if (200..300).contains(&status) {
		if bytes.iter().all(u8::is_ascii_whitespace) {
			return Ok(None);
		}
		return match serde_json::from_slice::<MaybeGeologicalUnit>(bytes)? {
			MaybeGeologicalUnit::Unit(unit) => Ok(Some(*unit)),
			MaybeGeologicalUnit::Empty {} => Ok(None),
		};
	}
	// GSJ's ENV-2026 backend returns an empty-body 500 when `point` falls on unmapped ocean pixels.
	if status == 404 || (status == 500 && bytes.is_empty()) {
		return Ok(None);
	}
	Err(GsjError::HttpStatus {
		status,
		url: String::from(url),
	})
}
