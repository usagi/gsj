//! Encoder and decoder for **Nishioka-Nagatsu 2015** and **GSJ Data Tile Map (PNG数値タイル)**
//! 24-bit signed elevation tiles.
//!
//! ## Specification Summary
//!
//! Each pixel `(R, G, B)` (with optional `A`) encodes a 24-bit signed two's-complement integer:
//!
//! - `x = R * 65536 + G * 256 + B` (if `x >= 2^23`, `x -= 2^24`)
//! - **No-data (`NaN`) representations**:
//!   - **GSJ Data Tile Map ver. 2.2 / GSJ Seamless Elevation Tile**: any fully transparent pixel (`A == 0`,
//!     canonically [`NO_DATA_RGBA_TRANSPARENT`] `= [0, 0, 0, 0]`) represents missing / invalid elevation (`NaN`).
//!   - **GSI DEM PNG / Nishioka-Nagatsu 2015**: `(R, G, B) = (128, 0, 0)` ([`NO_DATA_RGB`], `x = -2^23 = -8_388_608`)
//!     represents missing / invalid elevation (`NaN`).
//!   - All decoders in this module recognize **both** representations automatically.
//! - Valid raw integer range: `[-8_388_607, +8_388_607]` ([`MIN_RAW_VALUE`] ..= [`MAX_RAW_VALUE`]).
//! - Physical value in meters: `h = x * u`, where `u` is `resolution_factor`
//!   ([`DEFAULT_RESOLUTION_FACTOR`] `= 0.01` m for DEM tiles, [`GEOID_RESOLUTION_FACTOR`] `= 0.0001` m for GSJ `gsigeoid`).
//!
//! ## References
//!
//! - Nishioka, Y. and Nagatsu, S. (2015): <https://www.jstage.jst.go.jp/article/geoinformatics/26/4/26_155/_article/-char/en>
//! - GSJ Seamless Elevation Tile specification: <https://tiles.gsj.jp/tiles/elev/tiles.html>
//! - GSJ Data Tile Map specification ver. 2.2: <https://gsj-seamless.jp/labs/datatilemap/datatilemap_22.html>
//! - GSI DEM Tile specification: <https://maps.gsi.go.jp/development/demtile.html>

#[cfg(feature = "alloc")]
use alloc::vec::Vec;

#[cfg(feature = "image")]
use image::{DynamicImage, GenericImageView, ImageBuffer, Pixel, Rgb, Rgba};

use super::error::NishiokaNagatsuError;

/// Standard tile edge dimension in pixels (`256`).
pub const TILE_SIZE: u32 = 256;

/// Total number of pixels in a standard `256 × 256` tile (`65,536`).
pub const TILE_PIXELS: usize = (TILE_SIZE as usize) * (TILE_SIZE as usize);

/// Expanded tile ("拡大タイプ" / `tiles257`) edge dimension in pixels (`257`), including east & south boundary samples.
pub const EXPANDED_TILE_SIZE: u32 = 257;

/// Total number of pixels in an expanded `257 × 257` tile (`66,049`).
pub const EXPANDED_TILE_PIXELS: usize = (EXPANDED_TILE_SIZE as usize) * (EXPANDED_TILE_SIZE as usize);

/// Reserved RGB triplet `[128, 0, 0]` (`-2^23`) representing no-data (`NaN`) in GSI DEM PNG / Nishioka-Nagatsu 2015.
pub const NO_DATA_RGB: [u8; 3] = [128, 0, 0];

/// Canonical transparent RGBA quadruplet `[0, 0, 0, 0]` (`alpha == 0`) representing no-data (`NaN`) in GSJ Data Tile Map.
pub const NO_DATA_RGBA_TRANSPARENT: [u8; 4] = [0, 0, 0, 0];

/// Standard vertical resolution factor (`0.01` m = `1.0e-2` m) used by GSJ and GSI DEM PNG tiles.
pub const DEFAULT_RESOLUTION_FACTOR: f64 = 1.0e-2;

/// Geoid height resolution factor (`0.0001` m = `1.0e-4` m) used by GSJ's `gsigeoid` ("日本のジオイド2011") tile set.
pub const GEOID_RESOLUTION_FACTOR: f64 = 1.0e-4;

/// Minimum valid 24-bit signed raw value (`-8,388,607`; `-8,388,608` is reserved for [`NO_DATA_RGB`]).
pub const MIN_RAW_VALUE: i32 = -((1 << 23) - 1);

/// Maximum valid 24-bit signed raw value (`+8,388,607`).
pub const MAX_RAW_VALUE: i32 = (1 << 23) - 1;

const F64_EXACT_INT_LIMIT: f64 = 4_503_599_627_370_496.0;
const F64_I64_UPPER_BOUND: f64 = 9_223_372_036_854_775_808.0;

/// Returns `true` if `rgb` equals [`NO_DATA_RGB`] (`[128, 0, 0]`).
#[must_use]
pub const fn is_no_data_rgb(rgb: [u8; 3]) -> bool {
	rgb[0] == NO_DATA_RGB[0] && rgb[1] == NO_DATA_RGB[1] && rgb[2] == NO_DATA_RGB[2]
}

/// Returns `true` if `rgba` is transparent (`rgba[3] == 0`, GSJ no-data) or equals `[128, 0, 0, _]` (GSI no-data).
#[must_use]
pub const fn is_no_data_rgba(rgba: [u8; 4]) -> bool {
	rgba[3] == 0 || is_no_data_rgb([rgba[0], rgba[1], rgba[2]])
}

/// Decodes a single `[R, G, B]` pixel into its signed 24-bit integer value, or `None` for [`NO_DATA_RGB`].
#[must_use]
pub const fn decode_rgb_raw(rgb: [u8; 3]) -> Option<i32> {
	if is_no_data_rgb(rgb) {
		return None;
	}
	let r = rgb[0] as i32;
	let g = rgb[1] as i32;
	let b = rgb[2] as i32;
	let unsigned = (r << 16) | (g << 8) | b;
	let signed = if unsigned < (1 << 23) { unsigned } else { unsigned - (1 << 24) };
	Some(signed)
}

/// Decodes a single `[R, G, B, A]` pixel into its signed 24-bit integer value,
/// returning `None` when `A == 0` (GSJ transparent no-data) or `[R, G, B] == [128, 0, 0]` (GSI no-data).
#[must_use]
pub const fn decode_rgba_raw(rgba: [u8; 4]) -> Option<i32> {
	if rgba[3] == 0 {
		return None;
	}
	decode_rgb_raw([rgba[0], rgba[1], rgba[2]])
}

/// Decodes a single `[R, G, B]` pixel into an altitude in meters (`f64::NAN` for [`NO_DATA_RGB`]).
#[must_use]
pub const fn decode_rgb(rgb: [u8; 3], resolution_factor: f64) -> f64 {
	match decode_rgb_raw(rgb) {
		Some(raw) => (raw as f64) * resolution_factor,
		None => f64::NAN,
	}
}

/// Decodes a single `[R, G, B, A]` pixel into an altitude in meters,
/// returning `f64::NAN` when `A == 0` (GSJ transparent no-data) or `[R, G, B] == [128, 0, 0]` (GSI no-data).
#[must_use]
pub const fn decode_rgba(rgba: [u8; 4], resolution_factor: f64) -> f64 {
	match decode_rgba_raw(rgba) {
		Some(raw) => (raw as f64) * resolution_factor,
		None => f64::NAN,
	}
}

/// Encodes an optional signed 24-bit raw integer (`None` → [`NO_DATA_RGB`]) into `[R, G, B]`.
///
/// # Errors
///
/// Returns [`NishiokaNagatsuError::AltitudeOutOfRange`] if `Some(raw)` falls outside
/// [`MIN_RAW_VALUE`]..=[`MAX_RAW_VALUE`].
pub const fn encode_rgb_raw(raw: Option<i32>) -> Result<[u8; 3], NishiokaNagatsuError> {
	match raw {
		None => Ok(NO_DATA_RGB),
		Some(v) if v < MIN_RAW_VALUE || v > MAX_RAW_VALUE => Err(NishiokaNagatsuError::AltitudeOutOfRange {
			index: None,
			raw: v as i64,
		}),
		Some(v) => Ok(pack_checked_i32_to_rgb(v)),
	}
}

/// Encodes an optional signed 24-bit raw integer (`None` → [`NO_DATA_RGBA_TRANSPARENT`], `Some` → `[R, G, B, 255]`)
/// following GSJ's Data Tile Map ver. 2.2 transparent no-data convention.
///
/// # Errors
///
/// Returns [`NishiokaNagatsuError::AltitudeOutOfRange`] if `Some(raw)` falls outside
/// [`MIN_RAW_VALUE`]..=[`MAX_RAW_VALUE`].
pub const fn encode_rgba_raw(raw: Option<i32>) -> Result<[u8; 4], NishiokaNagatsuError> {
	match raw {
		None => Ok(NO_DATA_RGBA_TRANSPARENT),
		Some(v) if v < MIN_RAW_VALUE || v > MAX_RAW_VALUE => Err(NishiokaNagatsuError::AltitudeOutOfRange {
			index: None,
			raw: v as i64,
		}),
		Some(v) => {
			let [r, g, b] = pack_checked_i32_to_rgb(v);
			Ok([r, g, b, 255])
		}
	}
}

/// Strictly encodes a single altitude sample into `[R, G, B]` (`NaN` → [`NO_DATA_RGB`]).
///
/// # Errors
///
/// - [`NishiokaNagatsuError::InvalidResolutionFactor`] if `resolution_factor` is non-finite or `<= 0.0`.
/// - [`NishiokaNagatsuError::NonFiniteAltitude`] if `altitude` is `+∞` or `-∞`.
/// - [`NishiokaNagatsuError::AltitudeOutOfRange`] if the rounded 24-bit integer exceeds `[-8_388_607, +8_388_607]`.
pub const fn encode_rgb(altitude: f64, resolution_factor: f64) -> Result<[u8; 3], NishiokaNagatsuError> {
	encode_rgb_at(altitude, resolution_factor, None)
}

/// Strictly encodes a single altitude sample into `[R, G, B, A]` using GSJ's transparent no-data convention
/// (`NaN` → `[0, 0, 0, 0]`, finite values → `[R, G, B, 255]`).
///
/// # Errors
///
/// Same error conditions as [`encode_rgb`].
pub const fn encode_rgba(altitude: f64, resolution_factor: f64) -> Result<[u8; 4], NishiokaNagatsuError> {
	encode_rgba_at(altitude, resolution_factor, None)
}

/// Lossily encodes a single altitude sample into `[R, G, B]` (`NaN`/`±∞`/invalid resolution → [`NO_DATA_RGB`],
/// finite out-of-range values clamped to `[-8_388_607, +8_388_607]`).
#[must_use]
#[allow(clippy::cast_lossless, clippy::cast_possible_truncation)]
pub const fn encode_rgb_lossy(altitude: f64, resolution_factor: f64) -> [u8; 3] {
	match scale_lossy_raw(altitude, resolution_factor) {
		Some(raw) => pack_checked_i32_to_rgb(raw),
		None => NO_DATA_RGB,
	}
}

/// Lossily encodes a single altitude sample into `[R, G, B, A]` using GSJ's transparent no-data convention
/// (`NaN`/`±∞`/invalid resolution → `[0, 0, 0, 0]`, finite out-of-range values clamped to `[-8_388_607, +8_388_607]`).
#[must_use]
pub const fn encode_rgba_lossy(altitude: f64, resolution_factor: f64) -> [u8; 4] {
	match scale_lossy_raw(altitude, resolution_factor) {
		Some(raw) => {
			let [r, g, b] = pack_checked_i32_to_rgb(raw);
			[r, g, b, 255]
		}
		None => NO_DATA_RGBA_TRANSPARENT,
	}
}

pub(crate) const fn validate_resolution_factor(resolution_factor: f64) -> Result<(), NishiokaNagatsuError> {
	if resolution_factor.is_finite() && resolution_factor > 0.0 {
		Ok(())
	} else {
		Err(NishiokaNagatsuError::InvalidResolutionFactor(resolution_factor))
	}
}

#[allow(clippy::cast_lossless, clippy::cast_possible_truncation)]
const fn scale_lossy_raw(altitude: f64, resolution_factor: f64) -> Option<i32> {
	if !resolution_factor.is_finite() || resolution_factor <= 0.0 || !altitude.is_finite() {
		return None;
	}
	let scaled = altitude / resolution_factor;
	let raw = if scaled >= (MAX_RAW_VALUE as f64) {
		MAX_RAW_VALUE
	} else if scaled <= (MIN_RAW_VALUE as f64) {
		MIN_RAW_VALUE
	} else {
		let trunc = scaled as i32;
		let frac = scaled - (trunc as f64);
		if frac >= 0.5 {
			trunc + 1
		} else if frac <= -0.5 {
			trunc - 1
		} else {
			trunc
		}
	};
	Some(raw)
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
const fn pack_checked_i32_to_rgb(raw: i32) -> [u8; 3] {
	let u24 = (raw as u32) & 0x00FF_FFFF;
	[((u24 >> 16) & 0xFF) as u8, ((u24 >> 8) & 0xFF) as u8, (u24 & 0xFF) as u8]
}

#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
const fn scale_checked_raw_at(altitude: f64, resolution_factor: f64, index: Option<usize>) -> Result<Option<i32>, NishiokaNagatsuError> {
	if let Err(err) = validate_resolution_factor(resolution_factor) {
		return Err(err);
	}
	if altitude.is_nan() {
		return Ok(None);
	}
	if !altitude.is_finite() {
		return Err(NishiokaNagatsuError::NonFiniteAltitude { index, value: altitude });
	}
	let scaled = altitude / resolution_factor;
	if scaled >= F64_I64_UPPER_BOUND {
		return Err(NishiokaNagatsuError::AltitudeOutOfRange { index, raw: i64::MAX });
	}
	if scaled <= -F64_I64_UPPER_BOUND {
		return Err(NishiokaNagatsuError::AltitudeOutOfRange { index, raw: i64::MIN });
	}
	let raw = if scaled >= F64_EXACT_INT_LIMIT || scaled <= -F64_EXACT_INT_LIMIT {
		scaled as i64
	} else {
		let trunc = scaled as i64;
		let frac = scaled - (trunc as f64);
		if frac >= 0.5 {
			trunc + 1
		} else if frac <= -0.5 {
			trunc - 1
		} else {
			trunc
		}
	};
	if raw < (MIN_RAW_VALUE as i64) || raw > (MAX_RAW_VALUE as i64) {
		return Err(NishiokaNagatsuError::AltitudeOutOfRange { index, raw });
	}
	Ok(Some(raw as i32))
}

const fn encode_rgb_at(altitude: f64, resolution_factor: f64, index: Option<usize>) -> Result<[u8; 3], NishiokaNagatsuError> {
	match scale_checked_raw_at(altitude, resolution_factor, index) {
		Ok(Some(raw)) => Ok(pack_checked_i32_to_rgb(raw)),
		Ok(None) => Ok(NO_DATA_RGB),
		Err(err) => Err(err),
	}
}

const fn encode_rgba_at(altitude: f64, resolution_factor: f64, index: Option<usize>) -> Result<[u8; 4], NishiokaNagatsuError> {
	match scale_checked_raw_at(altitude, resolution_factor, index) {
		Ok(Some(raw)) => {
			let [r, g, b] = pack_checked_i32_to_rgb(raw);
			Ok([r, g, b, 255])
		}
		Ok(None) => Ok(NO_DATA_RGBA_TRANSPARENT),
		Err(err) => Err(err),
	}
}

/// Decodes a packed `RGB8` byte slice (`[R0, G0, B0, ...]`) into altitudes in meters.
///
/// # Errors
///
/// - [`NishiokaNagatsuError::InvalidResolutionFactor`] if `resolution_factor` is non-finite or `<= 0.0`.
/// - [`NishiokaNagatsuError::InvalidByteSliceLength`] if `rgb_bytes.len()` is not a multiple of `3`.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub fn decode_rgb_bytes(rgb_bytes: &[u8], resolution_factor: f64) -> Result<Vec<f64>, NishiokaNagatsuError> {
	validate_resolution_factor(resolution_factor)?;
	if !rgb_bytes.len().is_multiple_of(3) {
		return Err(NishiokaNagatsuError::InvalidByteSliceLength {
			len: rgb_bytes.len(),
			channels: 3,
		});
	}
	Ok(decode_rgb_bytes_unchecked(rgb_bytes, resolution_factor))
}

/// Decodes a packed `RGBA8` byte slice (`[R0, G0, B0, A0, ...]`) into altitudes in meters,
/// treating both `A == 0` (GSJ transparent no-data) and `[128, 0, 0]` (GSI no-data) as `f64::NAN`.
///
/// # Errors
///
/// - [`NishiokaNagatsuError::InvalidResolutionFactor`] if `resolution_factor` is non-finite or `<= 0.0`.
/// - [`NishiokaNagatsuError::InvalidByteSliceLength`] if `rgba_bytes.len()` is not a multiple of `4`.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub fn decode_rgba_bytes(rgba_bytes: &[u8], resolution_factor: f64) -> Result<Vec<f64>, NishiokaNagatsuError> {
	validate_resolution_factor(resolution_factor)?;
	if !rgba_bytes.len().is_multiple_of(4) {
		return Err(NishiokaNagatsuError::InvalidByteSliceLength {
			len: rgba_bytes.len(),
			channels: 4,
		});
	}
	Ok(decode_rgba_bytes_unchecked(rgba_bytes, resolution_factor))
}

#[cfg(feature = "alloc")]
fn decode_rgb_bytes_unchecked(rgb_bytes: &[u8], resolution_factor: f64) -> Vec<f64> {
	let chunks = rgb_bytes.as_chunks::<3>().0;
	let mut out = Vec::with_capacity(chunks.len());
	for &rgb in chunks {
		out.push(decode_rgb(rgb, resolution_factor));
	}
	out
}

#[cfg(feature = "alloc")]
fn decode_rgba_bytes_unchecked(rgba_bytes: &[u8], resolution_factor: f64) -> Vec<f64> {
	let chunks = rgba_bytes.as_chunks::<4>().0;
	let mut out = Vec::with_capacity(chunks.len());
	for &rgba in chunks {
		out.push(decode_rgba(rgba, resolution_factor));
	}
	out
}

/// Strictly encodes a slice of altitudes into a packed `RGB8` byte vector (`NaN` → `[128, 0, 0]`).
///
/// # Errors
///
/// Returns an error if `resolution_factor` is invalid or any sample is `±∞` or outside the 24-bit signed range.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub fn encode_rgb_bytes(altitudes: &[f64], resolution_factor: f64) -> Result<Vec<u8>, NishiokaNagatsuError> {
	validate_resolution_factor(resolution_factor)?;
	let mut out = Vec::with_capacity(altitudes.len().saturating_mul(3));
	for (idx, &alt) in altitudes.iter().enumerate() {
		out.extend_from_slice(&encode_rgb_at(alt, resolution_factor, Some(idx))?);
	}
	Ok(out)
}

/// Lossily encodes a slice of altitudes into a packed `RGB8` byte vector (`NaN` → `[128, 0, 0]`).
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
#[must_use]
pub fn encode_rgb_bytes_lossy(altitudes: &[f64], resolution_factor: f64) -> Vec<u8> {
	let mut out = Vec::with_capacity(altitudes.len().saturating_mul(3));
	for &alt in altitudes {
		out.extend_from_slice(&encode_rgb_lossy(alt, resolution_factor));
	}
	out
}

/// Strictly encodes a slice of altitudes into a packed `RGBA8` byte vector using GSJ's transparent no-data convention
/// (`NaN` → `[0, 0, 0, 0]`, valid → `[R, G, B, 255]`).
///
/// # Errors
///
/// Returns an error if `resolution_factor` is invalid or any sample is `±∞` or outside the 24-bit signed range.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub fn encode_rgba_bytes(altitudes: &[f64], resolution_factor: f64) -> Result<Vec<u8>, NishiokaNagatsuError> {
	validate_resolution_factor(resolution_factor)?;
	let mut out = Vec::with_capacity(altitudes.len().saturating_mul(4));
	for (idx, &alt) in altitudes.iter().enumerate() {
		out.extend_from_slice(&encode_rgba_at(alt, resolution_factor, Some(idx))?);
	}
	Ok(out)
}

/// Lossily encodes a slice of altitudes into a packed `RGBA8` byte vector using GSJ's transparent no-data convention.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
#[must_use]
pub fn encode_rgba_bytes_lossy(altitudes: &[f64], resolution_factor: f64) -> Vec<u8> {
	let mut out = Vec::with_capacity(altitudes.len().saturating_mul(4));
	for &alt in altitudes {
		out.extend_from_slice(&encode_rgba_lossy(alt, resolution_factor));
	}
	out
}

/// Validates that `source` conforms to the strict `256 × 256` `Rgb8` or `Rgba8` tile specification.
///
/// For GSJ expanded `257 × 257` tiles (`tiles257`), use [`check_data_tile`].
///
/// # Errors
///
/// - [`NishiokaNagatsuError::SizeIsNot256x256Pixels`] if `source.dimensions() != (256, 256)`.
/// - [`NishiokaNagatsuError::ColorTypeIsNotRgb8OrRgba8`] if `source.color()` is neither `Rgb8` nor `Rgba8`.
#[cfg(feature = "image")]
#[cfg_attr(docsrs, doc(cfg(feature = "image")))]
pub fn check(source: &DynamicImage) -> Result<(), NishiokaNagatsuError> {
	let (w, h) = source.dimensions();
	if w != TILE_SIZE || h != TILE_SIZE {
		return Err(NishiokaNagatsuError::SizeIsNot256x256Pixels { w, h });
	}
	check_color_type(source)
}

/// Validates that `source` conforms to GSJ Data Tile Map dimensions (`256 × 256` normal or `257 × 257` expanded)
/// and `Rgb8` or `Rgba8` color type.
///
/// # Errors
///
/// - [`NishiokaNagatsuError::SizeIsNot256Or257Pixels`] if dimensions are neither `(256, 256)` nor `(257, 257)`.
/// - [`NishiokaNagatsuError::ColorTypeIsNotRgb8OrRgba8`] if `source.color()` is neither `Rgb8` nor `Rgba8`.
#[cfg(feature = "image")]
#[cfg_attr(docsrs, doc(cfg(feature = "image")))]
pub fn check_data_tile(source: &DynamicImage) -> Result<(), NishiokaNagatsuError> {
	let (w, h) = source.dimensions();
	let valid_size = (w == TILE_SIZE && h == TILE_SIZE) || (w == EXPANDED_TILE_SIZE && h == EXPANDED_TILE_SIZE);
	if !valid_size {
		return Err(NishiokaNagatsuError::SizeIsNot256Or257Pixels { w, h });
	}
	check_color_type(source)
}

#[cfg(feature = "image")]
fn check_color_type(source: &DynamicImage) -> Result<(), NishiokaNagatsuError> {
	let color = source.color();
	match color {
		image::ColorType::Rgb8 | image::ColorType::Rgba8 => Ok(()),
		_ => Err(NishiokaNagatsuError::ColorTypeIsNotRgb8OrRgba8(color)),
	}
}

/// Decodes an input [`DynamicImage`] into a row-major `Vec<f64>` of altitudes in meters.
///
/// Automatically recognizes **both** GSJ transparent no-data pixels (`alpha == 0`) and
/// GSI `[128, 0, 0]` sentinel pixels as `f64::NAN`, using direct byte-slice fast paths for `Rgb8` and `Rgba8`.
#[cfg(feature = "image")]
#[cfg_attr(docsrs, doc(cfg(feature = "image")))]
#[must_use]
pub fn decode(source: &DynamicImage, resolution_factor: f64) -> Vec<f64> {
	if let Some(rgb8) = source.as_rgb8() {
		return decode_rgb_bytes_unchecked(rgb8.as_raw(), resolution_factor);
	}
	if let Some(rgba8) = source.as_rgba8() {
		return decode_rgba_bytes_unchecked(rgba8.as_raw(), resolution_factor);
	}

	let (width, height) = source.dimensions();
	let pixels = (width as usize) * (height as usize);
	let mut out = Vec::with_capacity(pixels);
	for (_, _, pixel) in source.pixels() {
		out.push(decode_rgba(pixel.to_rgba().0, resolution_factor));
	}
	out
}

/// Validates `source` as a `256 × 256` tile ([`check`]) and `resolution_factor`, then decodes into `Vec<f64>`.
///
/// # Errors
///
/// Returns [`NishiokaNagatsuError`] if [`check(source)`](check) fails or `resolution_factor` is invalid.
#[cfg(feature = "image")]
#[cfg_attr(docsrs, doc(cfg(feature = "image")))]
pub fn decode_checked(source: &DynamicImage, resolution_factor: f64) -> Result<Vec<f64>, NishiokaNagatsuError> {
	check(source)?;
	validate_resolution_factor(resolution_factor)?;
	Ok(decode(source, resolution_factor))
}

/// Validates `source` as a `256 × 256` or `257 × 257` GSJ Data Tile ([`check_data_tile`]) and `resolution_factor`,
/// then decodes into `Vec<f64>`.
///
/// # Errors
///
/// Returns [`NishiokaNagatsuError`] if [`check_data_tile(source)`](check_data_tile) fails or `resolution_factor` is invalid.
#[cfg(feature = "image")]
#[cfg_attr(docsrs, doc(cfg(feature = "image")))]
pub fn decode_data_tile_checked(source: &DynamicImage, resolution_factor: f64) -> Result<Vec<f64>, NishiokaNagatsuError> {
	check_data_tile(source)?;
	validate_resolution_factor(resolution_factor)?;
	Ok(decode(source, resolution_factor))
}

#[cfg(feature = "image")]
fn validate_grid_dimensions(len: usize, width: u32) -> Result<u32, NishiokaNagatsuError> {
	if width == 0 {
		return Err(NishiokaNagatsuError::InvalidWidth { width });
	}
	let width_usize = width as usize;
	if !len.is_multiple_of(width_usize) {
		return Err(NishiokaNagatsuError::InvalidBufferLength { len, width });
	}
	u32::try_from(len / width_usize).map_err(|_| NishiokaNagatsuError::InvalidWidth { width })
}

/// Strictly encodes a row-major altitude slice into an `Rgb8` [`DynamicImage`] (`NaN` → `[128, 0, 0]`).
///
/// To produce GSJ Data Tile Map tiles with transparent no-data pixels (`NaN` → `[0, 0, 0, 0]`), use [`encode_rgba_image`].
///
/// # Errors
///
/// Returns [`NishiokaNagatsuError`] on invalid `width`, trailing row elements, invalid `resolution_factor`, `±∞`, or out-of-range samples.
#[cfg(feature = "image")]
#[cfg_attr(docsrs, doc(cfg(feature = "image")))]
pub fn encode(source: &[f64], width: u32, resolution_factor: f64) -> Result<DynamicImage, NishiokaNagatsuError> {
	let height = validate_grid_dimensions(source.len(), width)?;
	let raw_rgb = encode_rgb_bytes(source, resolution_factor)?;
	let Some(buffer) = ImageBuffer::<Rgb<u8>, Vec<u8>>::from_raw(width, height, raw_rgb) else {
		return Err(NishiokaNagatsuError::InvalidWidth { width });
	};
	Ok(DynamicImage::ImageRgb8(buffer))
}

/// Strictly encodes a row-major altitude slice into an `Rgba8` [`DynamicImage`] using GSJ's transparent no-data convention
/// (`NaN` → `[0, 0, 0, 0]`, valid samples → `[R, G, B, 255]`).
///
/// # Errors
///
/// Same error conditions as [`encode`].
#[cfg(feature = "image")]
#[cfg_attr(docsrs, doc(cfg(feature = "image")))]
pub fn encode_rgba_image(source: &[f64], width: u32, resolution_factor: f64) -> Result<DynamicImage, NishiokaNagatsuError> {
	let height = validate_grid_dimensions(source.len(), width)?;
	let raw_rgba = encode_rgba_bytes(source, resolution_factor)?;
	let Some(buffer) = ImageBuffer::<Rgba<u8>, Vec<u8>>::from_raw(width, height, raw_rgba) else {
		return Err(NishiokaNagatsuError::InvalidWidth { width });
	};
	Ok(DynamicImage::ImageRgba8(buffer))
}

/// Lossily encodes a row-major altitude slice into an `Rgb8` [`DynamicImage`] (`NaN` → `[128, 0, 0]`).
#[cfg(feature = "image")]
#[cfg_attr(docsrs, doc(cfg(feature = "image")))]
#[must_use]
pub fn encode_lossy(source: &[f64], width: u32, resolution_factor: f64) -> DynamicImage {
	if width == 0 {
		return DynamicImage::ImageRgb8(ImageBuffer::new(0, 0));
	}
	let width_usize = width as usize;
	let rows = source.len() / width_usize;
	let Ok(height) = u32::try_from(rows) else {
		return DynamicImage::ImageRgb8(ImageBuffer::new(0, 0));
	};
	let raw_rgb = encode_rgb_bytes_lossy(&source[..rows * width_usize], resolution_factor);
	let buffer = ImageBuffer::<Rgb<u8>, Vec<u8>>::from_raw(width, height, raw_rgb).unwrap_or_else(|| ImageBuffer::new(0, 0));
	DynamicImage::ImageRgb8(buffer)
}

/// Lossily encodes a row-major altitude slice into an `Rgba8` [`DynamicImage`] using GSJ's transparent no-data convention
/// (`NaN` → `[0, 0, 0, 0]`).
#[cfg(feature = "image")]
#[cfg_attr(docsrs, doc(cfg(feature = "image")))]
#[must_use]
pub fn encode_rgba_image_lossy(source: &[f64], width: u32, resolution_factor: f64) -> DynamicImage {
	if width == 0 {
		return DynamicImage::ImageRgba8(ImageBuffer::new(0, 0));
	}
	let width_usize = width as usize;
	let rows = source.len() / width_usize;
	let Ok(height) = u32::try_from(rows) else {
		return DynamicImage::ImageRgba8(ImageBuffer::new(0, 0));
	};
	let raw_rgba = encode_rgba_bytes_lossy(&source[..rows * width_usize], resolution_factor);
	let buffer = ImageBuffer::<Rgba<u8>, Vec<u8>>::from_raw(width, height, raw_rgba).unwrap_or_else(|| ImageBuffer::new(0, 0));
	DynamicImage::ImageRgba8(buffer)
}
