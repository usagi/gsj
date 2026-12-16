//! GSJ **Data Tile Map (データタイルマップ) ver. 2.2** specification types and codecs:
//!
//! - [`NumericalTileSpec`]: General linear `PNG数値タイル` (`v = factor * i + offset`, signed or unsigned 24-bit).
//! - [`decode_palette_rgb`] / [`decode_palette_rgba`] / [`decode_palette_image`]: `PNGパレットタイル` 24-bit pixel keys.
//! - [`LegendItem`] / [`LegendDocument`]: `JSON凡例フォーマット` legend structures.
//!
//! Reference: <https://gsj-seamless.jp/labs/datatilemap/datatilemap_22.html>

#[cfg(feature = "alloc")]
use alloc::{string::String, vec::Vec};

#[cfg(feature = "image")]
use image::{DynamicImage, GenericImageView, Pixel};

/// Linear decoding specification (`v = factor * i + offset`) for a GSJ **PNG Numerical Tile (PNG数値タイル)**.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NumericalTileSpec {
	/// Interpret the 24-bit RGB integer as two's-complement signed (`true`) or unsigned (`false`).
	pub signed: bool,
	/// Multiplicative scale factor `f`.
	pub factor: f64,
	/// Additive offset `o`.
	pub offset: f64,
	/// Optional additional 24-bit raw integer value treated as no-data (`NaN`) alongside `alpha == 0`
	/// (for example `Some(-8_388_608)` for GSI's `[128, 0, 0]`).
	pub extra_no_data_raw: Option<i32>,
}

impl NumericalTileSpec {
	/// Standard GSJ / GSI elevation PNG tile (`signed`, `factor = 0.01`, `offset = 0.0`, `[128, 0, 0]` also no-data).
	pub const ELEVATION_0_01M: Self = Self {
		signed: true,
		factor: 1.0e-2,
		offset: 0.0,
		extra_no_data_raw: Some(-(1 << 23)),
	};

	/// GSJ Geoid (`gsigeoid`, 日本のジオイド2011 Ver.2.2) numerical PNG tile (`signed`, `factor = 0.0001`, `offset = 0.0`).
	pub const GEOID_0_0001M: Self = Self {
		signed: true,
		factor: 1.0e-4,
		offset: 0.0,
		extra_no_data_raw: Some(-(1 << 23)),
	};

	/// Unsigned 24-bit Terrain-RGB tile (`unsigned`, `factor = 0.1`, `offset = -10000.0`).
	pub const TERRAIN_RGB: Self = Self {
		signed: false,
		factor: 0.1,
		offset: -10_000.0,
		extra_no_data_raw: None,
	};

	/// Decodes a single `[R, G, B, A]` pixel according to this numerical tile specification (`A == 0` → `f64::NAN`).
	#[must_use]
	pub const fn decode_rgba(&self, rgba: [u8; 4]) -> f64 {
		if rgba[3] == 0 {
			return f64::NAN;
		}
		let unsigned = ((rgba[0] as i32) << 16) | ((rgba[1] as i32) << 8) | (rgba[2] as i32);
		let raw = if self.signed && unsigned >= (1 << 23) {
			unsigned - (1 << 24)
		} else {
			unsigned
		};
		if let Some(sentinel) = self.extra_no_data_raw
			&& raw == sentinel
		{
			return f64::NAN;
		}
		self.factor * (raw as f64) + self.offset
	}

	/// Decodes a [`DynamicImage`] into a row-major `Vec<f64>` using this specification.
	#[cfg(feature = "image")]
	#[cfg_attr(docsrs, doc(cfg(feature = "image")))]
	#[must_use]
	pub fn decode_image(&self, source: &DynamicImage) -> Vec<f64> {
		if let Some(rgb8) = source.as_rgb8() {
			let chunks = rgb8.as_raw().as_chunks::<3>().0;
			let mut out = Vec::with_capacity(chunks.len());
			for &[r, g, b] in chunks {
				out.push(self.decode_rgba([r, g, b, 255]));
			}
			return out;
		}
		if let Some(rgba8) = source.as_rgba8() {
			let chunks = rgba8.as_raw().as_chunks::<4>().0;
			let mut out = Vec::with_capacity(chunks.len());
			for &rgba in chunks {
				out.push(self.decode_rgba(rgba));
			}
			return out;
		}
		let (w, h) = source.dimensions();
		let mut out = Vec::with_capacity((w as usize) * (h as usize));
		for (_, _, pixel) in source.pixels() {
			out.push(self.decode_rgba(pixel.to_rgba().0));
		}
		out
	}
}

/// Computes the 24-bit unsigned pixel value (`2^16 * R + 2^8 * G + B`) of a **PNG Palette Tile (PNGパレットタイル)** pixel.
#[must_use]
pub const fn decode_palette_rgb(rgb: [u8; 3]) -> u32 {
	((rgb[0] as u32) << 16) | ((rgb[1] as u32) << 8) | (rgb[2] as u32)
}

/// Computes the 24-bit unsigned pixel value of an RGBA **PNG Palette Tile** pixel, returning `None` if `A == 0` (no-data).
#[must_use]
pub const fn decode_palette_rgba(rgba: [u8; 4]) -> Option<u32> {
	if rgba[3] == 0 {
		None
	} else {
		Some(decode_palette_rgb([rgba[0], rgba[1], rgba[2]]))
	}
}

/// Decodes an entire [`DynamicImage`] as a **PNG Palette Tile** into row-major `Option<u32>` pixel values (`None` for transparent pixels).
#[cfg(feature = "image")]
#[cfg_attr(docsrs, doc(cfg(feature = "image")))]
#[must_use]
pub fn decode_palette_image(source: &DynamicImage) -> Vec<Option<u32>> {
	if let Some(rgb8) = source.as_rgb8() {
		let chunks = rgb8.as_raw().as_chunks::<3>().0;
		let mut out = Vec::with_capacity(chunks.len());
		for &rgb in chunks {
			out.push(Some(decode_palette_rgb(rgb)));
		}
		return out;
	}
	if let Some(rgba8) = source.as_rgba8() {
		let chunks = rgba8.as_raw().as_chunks::<4>().0;
		let mut out = Vec::with_capacity(chunks.len());
		for &rgba in chunks {
			out.push(decode_palette_rgba(rgba));
		}
		return out;
	}
	let (w, h) = source.dimensions();
	let mut out = Vec::with_capacity((w as usize) * (h as usize));
	for (_, _, pixel) in source.pixels() {
		out.push(decode_palette_rgba(pixel.to_rgba().0));
	}
	out
}

/// Legend entry in GSJ's **JSON Legend Format (JSON凡例フォーマット)** (Data Tile Map ver. 2.2).
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LegendItem {
	/// Red channel (`0..=255`).
	pub r: u8,
	/// Green channel (`0..=255`).
	pub g: u8,
	/// Blue channel (`0..=255`).
	pub b: u8,
	/// Short display title for this legend category.
	pub title: String,
	/// Optional 6-digit hex pixel value (`"RRGGBB"`).
	#[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
	pub value: Option<String>,
	/// Optional plain-text or HTML description.
	#[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
	pub description: Option<String>,
}

#[cfg(feature = "alloc")]
impl LegendItem {
	/// Returns `[self.r, self.g, self.b]`.
	#[must_use]
	pub const fn rgb(&self) -> [u8; 3] {
		[self.r, self.g, self.b]
	}

	/// Returns the 24-bit unsigned palette key (`2^16 * r + 2^8 * g + b`), matching [`decode_palette_rgb`].
	#[must_use]
	pub const fn pixel_value(&self) -> u32 {
		decode_palette_rgb([self.r, self.g, self.b])
	}
}

/// Named legend container object in GSJ's **JSON Legend Format** (`{ "title": ..., "items": [...] }`).
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LegendGroup {
	/// Overall legend title.
	pub title: String,
	/// Legend entries (accepts both `"items"` and `"itmes"`, which appears as a typo in the GSJ ver. 2.2 specification table).
	#[cfg_attr(feature = "serde", serde(alias = "itmes"))]
	pub items: Vec<LegendItem>,
}

/// Root JSON document of GSJ's **JSON Legend Format** (either a bare array of [`LegendItem`]s or a [`LegendGroup`]).
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(untagged))]
pub enum LegendDocument {
	/// Root array of legend items.
	Items(Vec<LegendItem>),
	/// Root legend object with a title and items array.
	Group(LegendGroup),
}

#[cfg(feature = "alloc")]
impl LegendDocument {
	/// Returns the slice of [`LegendItem`]s regardless of root representation.
	#[must_use]
	pub fn items(&self) -> &[LegendItem] {
		match self {
			Self::Items(items) => items,
			Self::Group(group) => &group.items,
		}
	}
}
