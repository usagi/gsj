//! Error types for GSJ altitude tile encoding and decoding.

use core::fmt::{self, Display, Formatter};

/// Errors returned when validating, decoding, or encoding a GSJ / GSI altitude tile.
#[derive(Debug, Clone, PartialEq)]
pub enum NishiokaNagatsuError {
	/// Image dimensions do not match the strict `256 × 256` pixel tile specification.
	SizeIsNot256x256Pixels {
		/// Actual image width in pixels.
		w: u32,
		/// Actual image height in pixels.
		h: u32,
	},

	/// Image dimensions are neither standard `256 × 256` nor expanded `257 × 257` pixels.
	SizeIsNot256Or257Pixels {
		/// Actual image width in pixels.
		w: u32,
		/// Actual image height in pixels.
		h: u32,
	},

	/// Image color type is neither `Rgb8` nor `Rgba8`.
	#[cfg(feature = "image")]
	#[cfg_attr(docsrs, doc(cfg(feature = "image")))]
	ColorTypeIsNotRgb8OrRgba8(image::ColorType),

	/// Target image width is zero, or causes an arithmetic overflow.
	InvalidWidth {
		/// Provided width in pixels.
		width: u32,
	},

	/// Altitude slice length is not an exact multiple of `width`.
	InvalidBufferLength {
		/// Number of altitude samples provided.
		len: usize,
		/// Target width in pixels.
		width: u32,
	},

	/// Raw byte slice length is not an exact multiple of the pixel channel count (`3` for RGB, `4` for RGBA).
	InvalidByteSliceLength {
		/// Byte length of the input slice.
		len: usize,
		/// Expected bytes per pixel (`3` or `4`).
		channels: usize,
	},

	/// Vertical `resolution_factor` is non-positive, zero, or non-finite.
	InvalidResolutionFactor(f64),

	/// Altitude sample is infinite (`+∞` or `-∞`; note that `NaN` is valid and encodes to a no-data pixel).
	NonFiniteAltitude {
		/// Optional sample index within a slice or tile.
		index: Option<usize>,
		/// Offending non-finite value.
		value: f64,
	},

	/// Scaled 24-bit integer value falls outside the valid codec payload range.
	AltitudeOutOfRange {
		/// Optional sample index within a slice or tile.
		index: Option<usize>,
		/// Rounded integer value (clamped to `i64` if extreme) that exceeded the 24-bit range.
		raw: i64,
	},
}

impl Display for NishiokaNagatsuError {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		match self {
			Self::SizeIsNot256x256Pixels { w, h } => {
				write!(f, "the width or height is not 256 pixels (width = {w}, height = {h})")
			}
			Self::SizeIsNot256Or257Pixels { w, h } => {
				write!(
					f,
					"the image size is neither 256x256 nor 257x257 pixels (width = {w}, height = {h})"
				)
			}
			#[cfg(feature = "image")]
			Self::ColorTypeIsNotRgb8OrRgba8(color) => {
				write!(f, "the color type is not Rgb8 or Rgba8 (color = {color:?})")
			}
			Self::InvalidWidth { width } => {
				write!(f, "invalid image width: {width} (must be greater than 0)")
			}
			Self::InvalidBufferLength { len, width } => {
				write!(f, "altitude buffer length ({len}) is not a multiple of width ({width})")
			}
			Self::InvalidByteSliceLength { len, channels } => {
				write!(f, "byte slice length ({len}) is not a multiple of {channels} channels")
			}
			Self::InvalidResolutionFactor(factor) => {
				write!(f, "invalid vertical resolution factor: {factor} (must be finite and > 0)")
			}
			Self::NonFiniteAltitude { index: Some(idx), value } => {
				write!(f, "non-finite altitude ({value}) at index {idx}")
			}
			Self::NonFiniteAltitude { index: None, value } => {
				write!(f, "non-finite altitude ({value})")
			}
			Self::AltitudeOutOfRange { index: Some(idx), raw } => {
				write!(f, "scaled altitude ({raw}) at index {idx} exceeds 24-bit codec range")
			}
			Self::AltitudeOutOfRange { index: None, raw } => {
				write!(f, "scaled altitude ({raw}) exceeds 24-bit codec range")
			}
		}
	}
}

impl core::error::Error for NishiokaNagatsuError {}
