//! Encoder and decoder for **Terrain-RGB** 24-bit unsigned elevation tiles
//! (`height = -10000.0 + (R * 65536 + G * 256 + B) * 0.1`), as served by GSJ's
//! `terrainRGB` and `terrainRGB257` tile conversion endpoints.

#[cfg(feature = "image")]
use alloc::vec::Vec;

#[cfg(feature = "image")]
use image::{DynamicImage, GenericImageView, ImageBuffer, Pixel, Rgba};

use super::{error::NishiokaNagatsuError, nishioka_nagatsu_2015::NO_DATA_RGBA_TRANSPARENT};

/// Vertical scale factor (`0.1` m) of Terrain-RGB tiles.
pub const TERRAIN_RGB_FACTOR: f64 = 0.1;

/// Base altitude offset (`-10,000.0` m) of Terrain-RGB tiles.
pub const TERRAIN_RGB_OFFSET: f64 = -10_000.0;

/// Maximum unsigned 24-bit raw value (`16,777,215`, corresponding to `+1,667,721.5` m).
pub const MAX_RAW_VALUE: u32 = (1 << 24) - 1;

const F64_I64_UPPER_BOUND: f64 = 9_223_372_036_854_775_808.0;

/// Decodes a single `[R, G, B]` Terrain-RGB pixel into an altitude in meters.
#[must_use]
pub const fn decode_rgb(rgb: [u8; 3]) -> f64 {
	let raw = ((rgb[0] as u32) << 16) | ((rgb[1] as u32) << 8) | (rgb[2] as u32);
	TERRAIN_RGB_OFFSET + (raw as f64) * TERRAIN_RGB_FACTOR
}

/// Decodes a single `[R, G, B, A]` Terrain-RGB pixel into an altitude in meters (`A == 0` → `f64::NAN`).
#[must_use]
pub const fn decode_rgba(rgba: [u8; 4]) -> f64 {
	if rgba[3] == 0 {
		return f64::NAN;
	}
	decode_rgb([rgba[0], rgba[1], rgba[2]])
}

/// Strictly encodes an altitude in meters into a Terrain-RGB `[R, G, B, A]` pixel
/// (`NaN` → `[0, 0, 0, 0]`, valid `[-10_000.0, +1_667_721.5]` m → `[R, G, B, 255]`).
///
/// # Errors
///
/// - [`NishiokaNagatsuError::NonFiniteAltitude`] if `altitude` is `±∞`.
/// - [`NishiokaNagatsuError::AltitudeOutOfRange`] if the rounded 24-bit unsigned integer is outside `0..=16_777_215`.
pub const fn encode_rgba(altitude: f64) -> Result<[u8; 4], NishiokaNagatsuError> {
	encode_rgba_at(altitude, None)
}

#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss, clippy::cast_sign_loss)]
const fn encode_rgba_at(altitude: f64, index: Option<usize>) -> Result<[u8; 4], NishiokaNagatsuError> {
	if altitude.is_nan() {
		return Ok(NO_DATA_RGBA_TRANSPARENT);
	}
	if !altitude.is_finite() {
		return Err(NishiokaNagatsuError::NonFiniteAltitude { index, value: altitude });
	}
	let scaled = (altitude - TERRAIN_RGB_OFFSET) / TERRAIN_RGB_FACTOR;
	if scaled >= F64_I64_UPPER_BOUND {
		return Err(NishiokaNagatsuError::AltitudeOutOfRange { index, raw: i64::MAX });
	}
	if scaled <= -F64_I64_UPPER_BOUND {
		return Err(NishiokaNagatsuError::AltitudeOutOfRange { index, raw: i64::MIN });
	}
	let trunc = scaled as i64;
	let frac = scaled - (trunc as f64);
	let raw = if frac >= 0.5 {
		trunc + 1
	} else if frac <= -0.5 {
		trunc - 1
	} else {
		trunc
	};
	if raw < 0 || raw > (MAX_RAW_VALUE as i64) {
		return Err(NishiokaNagatsuError::AltitudeOutOfRange { index, raw });
	}
	let u24 = raw as u32;
	Ok([((u24 >> 16) & 0xFF) as u8, ((u24 >> 8) & 0xFF) as u8, (u24 & 0xFF) as u8, 255])
}

/// Decodes a [`DynamicImage`] (`256 × 256` `terrainRGB` or `257 × 257` `terrainRGB257`) into a row-major `Vec<f64>`
/// of altitudes in meters, treating transparent pixels (`alpha == 0`) as `f64::NAN`.
#[cfg(feature = "image")]
#[cfg_attr(docsrs, doc(cfg(feature = "image")))]
#[must_use]
pub fn decode(source: &DynamicImage) -> Vec<f64> {
	if let Some(rgb8) = source.as_rgb8() {
		let chunks = rgb8.as_raw().as_chunks::<3>().0;
		let mut out = Vec::with_capacity(chunks.len());
		for &rgb in chunks {
			out.push(decode_rgb(rgb));
		}
		return out;
	}
	if let Some(rgba8) = source.as_rgba8() {
		let chunks = rgba8.as_raw().as_chunks::<4>().0;
		let mut out = Vec::with_capacity(chunks.len());
		for &rgba in chunks {
			out.push(decode_rgba(rgba));
		}
		return out;
	}
	let (width, height) = source.dimensions();
	let mut out = Vec::with_capacity((width as usize) * (height as usize));
	for (_, _, pixel) in source.pixels() {
		out.push(decode_rgba(pixel.to_rgba().0));
	}
	out
}

/// Strictly encodes a row-major altitude slice into an `Rgba8` Terrain-RGB [`DynamicImage`].
///
/// # Errors
///
/// Returns [`NishiokaNagatsuError`] if `width == 0`, `source.len()` is not a multiple of `width`,
/// or any sample is `±∞` or outside `[-10_000.0, +1_667_721.5]` m.
#[cfg(feature = "image")]
#[cfg_attr(docsrs, doc(cfg(feature = "image")))]
pub fn encode(source: &[f64], width: u32) -> Result<DynamicImage, NishiokaNagatsuError> {
	if width == 0 {
		return Err(NishiokaNagatsuError::InvalidWidth { width });
	}
	let width_usize = width as usize;
	if !source.len().is_multiple_of(width_usize) {
		return Err(NishiokaNagatsuError::InvalidBufferLength { len: source.len(), width });
	}
	let Ok(height) = u32::try_from(source.len() / width_usize) else {
		return Err(NishiokaNagatsuError::InvalidWidth { width });
	};
	let mut raw_rgba = Vec::with_capacity(source.len().saturating_mul(4));
	for (idx, &alt) in source.iter().enumerate() {
		raw_rgba.extend_from_slice(&encode_rgba_at(alt, Some(idx))?);
	}
	let Some(buffer) = ImageBuffer::<Rgba<u8>, Vec<u8>>::from_raw(width, height, raw_rgba) else {
		return Err(NishiokaNagatsuError::InvalidWidth { width });
	};
	Ok(DynamicImage::ImageRgba8(buffer))
}
