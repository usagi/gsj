//! Unified error type for GSJ codecs and Web API clients.

#[cfg(feature = "alloc")]
use alloc::string::String;
use core::fmt::{self, Display, Formatter};

use crate::altitude_tile::NishiokaNagatsuError;

/// Crate-wide error type encompassing tile codec errors, image decoding errors, JSON errors, and HTTP client errors.
#[derive(Debug)]
pub enum GsjError {
	/// Altitude / numerical tile validation, decoding, or encoding error.
	AltitudeTile(NishiokaNagatsuError),

	/// Image format decoding or encoding error from `image`.
	#[cfg(feature = "image")]
	#[cfg_attr(docsrs, doc(cfg(feature = "image")))]
	Image(image::ImageError),

	/// HTTP transport error from `reqwest`.
	#[cfg(feature = "http")]
	#[cfg_attr(docsrs, doc(cfg(feature = "http")))]
	Http(reqwest::Error),

	/// HTTP response returned a non-success status code (e.g. `404 Not Found` or `400 Bad Request`).
	#[cfg(feature = "alloc")]
	#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
	HttpStatus {
		/// HTTP status code (e.g. `404`).
		status: u16,
		/// Requested URL.
		url: String,
	},

	/// JSON deserialization or serialization error from `serde_json`.
	#[cfg(feature = "http")]
	#[cfg_attr(docsrs, doc(cfg(feature = "http")))]
	Json(serde_json::Error),
}

impl GsjError {
	/// Returns `true` if this error represents an HTTP `404 Not Found` response.
	#[cfg(feature = "alloc")]
	#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
	#[must_use]
	pub const fn is_not_found(&self) -> bool {
		matches!(self, Self::HttpStatus { status: 404, .. })
	}
}

impl Display for GsjError {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		match self {
			Self::AltitudeTile(err) => write!(f, "GSJ altitude tile error: {err}"),
			#[cfg(feature = "image")]
			Self::Image(err) => write!(f, "image decoding error: {err}"),
			#[cfg(feature = "http")]
			Self::Http(err) => write!(f, "HTTP request error: {err}"),
			#[cfg(feature = "alloc")]
			Self::HttpStatus { status, url } => write!(f, "HTTP request returned status {status} for {url}"),
			#[cfg(feature = "http")]
			Self::Json(err) => write!(f, "JSON error: {err}"),
		}
	}
}

impl core::error::Error for GsjError {
	fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
		match self {
			Self::AltitudeTile(err) => Some(err),
			#[cfg(feature = "image")]
			Self::Image(err) => Some(err),
			#[cfg(feature = "http")]
			Self::Http(err) => Some(err),
			#[cfg(feature = "alloc")]
			Self::HttpStatus { .. } => None,
			#[cfg(feature = "http")]
			Self::Json(err) => Some(err),
		}
	}
}

impl From<NishiokaNagatsuError> for GsjError {
	fn from(value: NishiokaNagatsuError) -> Self {
		Self::AltitudeTile(value)
	}
}

#[cfg(feature = "image")]
impl From<image::ImageError> for GsjError {
	fn from(value: image::ImageError) -> Self {
		Self::Image(value)
	}
}

#[cfg(feature = "http")]
impl From<reqwest::Error> for GsjError {
	fn from(value: reqwest::Error) -> Self {
		Self::Http(value)
	}
}

#[cfg(feature = "http")]
impl From<serde_json::Error> for GsjError {
	fn from(value: serde_json::Error) -> Self {
		Self::Json(value)
	}
}
