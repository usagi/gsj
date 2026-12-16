use gsj::{
	altitude_tile::{
		NishiokaNagatsuError,
		nishioka_nagatsu_2015::{
			DEFAULT_RESOLUTION_FACTOR, EXPANDED_TILE_PIXELS, EXPANDED_TILE_SIZE, GEOID_RESOLUTION_FACTOR, MAX_RAW_VALUE, MIN_RAW_VALUE,
			NO_DATA_RGB, NO_DATA_RGBA_TRANSPARENT, TILE_PIXELS, TILE_SIZE, decode_rgb, decode_rgb_raw, decode_rgba, decode_rgba_raw,
			encode_rgb, encode_rgb_lossy, encode_rgb_raw, encode_rgba, encode_rgba_lossy, encode_rgba_raw, is_no_data_rgb, is_no_data_rgba,
		},
		terrain_rgb,
	},
	data_tile_map::{NumericalTileSpec, decode_palette_rgb, decode_palette_rgba},
};

#[test]
fn const_pixel_primitives_transparent_nodata_and_terrain_rgb() {
	const MT_FUJI_RGB: [u8; 3] = match encode_rgb(3776.24, DEFAULT_RESOLUTION_FACTOR) {
		Ok(rgb) => rgb,
		Err(_) => panic!("const encode failed"),
	};
	const MT_FUJI_ALT: f64 = decode_rgb(MT_FUJI_RGB, DEFAULT_RESOLUTION_FACTOR);

	assert_eq!(TILE_SIZE, 256);
	assert_eq!(TILE_PIXELS, 65_536);
	assert_eq!(EXPANDED_TILE_SIZE, 257);
	assert_eq!(EXPANDED_TILE_PIXELS, 66_049);
	assert!((GEOID_RESOLUTION_FACTOR - 1.0e-4).abs() < 1e-12);
	assert!((MT_FUJI_ALT - 3776.24).abs() < 1e-9);

	// Both GSI [128, 0, 0] and GSJ transparent [_, _, _, 0] must be recognized as no-data (NaN)!
	assert!(is_no_data_rgb(NO_DATA_RGB));
	assert!(is_no_data_rgba(NO_DATA_RGBA_TRANSPARENT));
	assert!(is_no_data_rgba([42, 99, 200, 0]));
	assert!(is_no_data_rgba([128, 0, 0, 255]));
	assert!(!is_no_data_rgba([0, 0, 0, 255])); // 0.00 m opaque is valid!

	assert_eq!(decode_rgb_raw(NO_DATA_RGB), None);
	assert_eq!(decode_rgba_raw(NO_DATA_RGBA_TRANSPARENT), None);
	assert_eq!(decode_rgba_raw([0, 0, 0, 255]), Some(0));
	assert!(decode_rgba(NO_DATA_RGBA_TRANSPARENT, DEFAULT_RESOLUTION_FACTOR).is_nan());
	assert!((decode_rgba([0, 0, 0, 255], DEFAULT_RESOLUTION_FACTOR) - 0.0).abs() < 1e-12);

	assert_eq!(encode_rgb_raw(None).unwrap(), NO_DATA_RGB);
	assert_eq!(encode_rgba_raw(None).unwrap(), NO_DATA_RGBA_TRANSPARENT);
	assert_eq!(encode_rgba(f64::NAN, DEFAULT_RESOLUTION_FACTOR).unwrap(), NO_DATA_RGBA_TRANSPARENT);
	assert_eq!(encode_rgba(0.0, DEFAULT_RESOLUTION_FACTOR).unwrap(), [0, 0, 0, 255]);

	// Boundary extremes
	assert_eq!(encode_rgb_raw(Some(MIN_RAW_VALUE)).unwrap(), [128, 0, 1]);
	assert_eq!(decode_rgb_raw([128, 0, 1]), Some(MIN_RAW_VALUE));
	assert_eq!(encode_rgb_raw(Some(MAX_RAW_VALUE)).unwrap(), [127, 255, 255]);
	assert_eq!(decode_rgb_raw([127, 255, 255]), Some(MAX_RAW_VALUE));

	// IEEE-754 ties-away-from-zero exactness around ±0.5
	for candidate in [
		0.0_f64,
		0.5_f64.next_down(),
		0.5_f64,
		-0.5_f64.next_down(),
		-0.5_f64,
		1.5_f64.next_down(),
		1.5_f64,
		-1.5_f64.next_down(),
		-1.5_f64,
	] {
		let rgb = encode_rgb(candidate, 1.0).unwrap();
		#[allow(clippy::cast_possible_truncation)]
		let expected = candidate.round() as i32;
		assert_eq!(decode_rgb_raw(rgb).unwrap(), expected);
	}

	// Range & non-finite checks
	assert_eq!(
		encode_rgb(-83_886.08, DEFAULT_RESOLUTION_FACTOR),
		Err(NishiokaNagatsuError::AltitudeOutOfRange {
			index: None,
			raw: -8_388_608,
		})
	);
	assert_eq!(encode_rgb_lossy(-83_886.08, DEFAULT_RESOLUTION_FACTOR), [128, 0, 1]);
	assert_eq!(
		encode_rgba_lossy(f64::INFINITY, DEFAULT_RESOLUTION_FACTOR),
		NO_DATA_RGBA_TRANSPARENT
	);

	// Terrain-RGB & Data Tile Map NumericalTileSpec + Palette
	let trgb = terrain_rgb::encode_rgba(3776.2).unwrap();
	assert!((terrain_rgb::decode_rgba(trgb) - 3776.2).abs() < 1e-9);
	assert!((NumericalTileSpec::TERRAIN_RGB.decode_rgba(trgb) - 3776.2).abs() < 1e-9);
	assert!(terrain_rgb::decode_rgba(NO_DATA_RGBA_TRANSPARENT).is_nan());

	assert_eq!(decode_palette_rgb([0x70, 0x65, 0x8F]), 0x0070_658F);
	assert_eq!(decode_palette_rgba([0x70, 0x65, 0x8F, 0]), None);
	assert_eq!(decode_palette_rgba([0x70, 0x65, 0x8F, 255]), Some(0x0070_658F));
}

#[cfg(feature = "alloc")]
#[test]
fn byte_slices_and_gsj_url_builders() {
	use gsj::{
		altitude_tile::nishioka_nagatsu_2015::{decode_rgba_bytes, encode_rgba_bytes},
		elev::{ElevSource, ElevTileVariant, ddmap_url, tile_url, tile_url_variant},
		seamless_v2::{DetailLevel, GeologyLayer, LatLonBox, MapFormat, legend_point_url, map_url, tile_url as geology_tile_url},
	};

	// Transparent [0, 0, 0, 0] MUST decode to NaN, whereas opaque [0, 0, 0, 255] MUST decode to 0.0 m!
	let samples = [-12.34, 0.0, f64::NAN, 3776.24];
	let rgba_bytes = encode_rgba_bytes(&samples, DEFAULT_RESOLUTION_FACTOR).unwrap();
	assert_eq!(&rgba_bytes[4..8], &[0, 0, 0, 255]);
	assert_eq!(&rgba_bytes[8..12], &[0, 0, 0, 0]);
	let decoded = decode_rgba_bytes(&rgba_bytes, DEFAULT_RESOLUTION_FACTOR).unwrap();
	assert!((decoded[0] - (-12.34)).abs() < 1e-9);
	assert!((decoded[1] - 0.0).abs() < 1e-9);
	assert!(decoded[2].is_nan());
	assert!((decoded[3] - 3776.24).abs() < 1e-9);

	// Verify GSJ {z}/{y}/{x} order (z=8, x=229, y=94 -> .../8/94/229.png)
	assert_eq!(
		tile_url(ElevSource::Mixed, 8, 229, 94),
		"https://tiles.gsj.jp/tiles/elev/mixed/8/94/229.png"
	);
	assert_eq!(
		tile_url_variant(ElevSource::GsiDem, ElevTileVariant::Webp, 7, 113, 50),
		"https://tiles.gsj.jp/tiles/elev/webp/gsidem/7/50/113.webp"
	);
	assert_eq!(
		tile_url_variant(ElevSource::Mixed, ElevTileVariant::Expanded257Png, 7, 113, 50),
		"https://gbank.gsj.jp/seamless/elev/tiles257/mixed/7/50/113.png"
	);
	assert_eq!(
		tile_url_variant(ElevSource::Mixed, ElevTileVariant::TerrainRgbPng, 7, 113, 50),
		"https://gbank.gsj.jp/seamless/elev/terrainRGB/mixed/7/50/113.png"
	);
	assert_eq!(ddmap_url(ElevSource::Land), "https://tiles.gsj.jp/tiles/elev/land/ddmap.json");
	assert!((ElevSource::GsiGeoid.resolution_factor() - 1.0e-4).abs() < 1e-12);
	assert!((ElevSource::Land.resolution_factor() - 1.0e-2).abs() < 1e-12);

	// Seamless Geological Map V2 URLs
	assert_eq!(
		geology_tile_url(11, 1827, 777, GeologyLayer::Geology, DetailLevel::Level4),
		"https://gbank.gsj.jp/seamless/v2/api/1.3.1/tiles/11/777/1827.png?layer=g&type=level4"
	);
	assert_eq!(
		legend_point_url(35.3606, 138.7274, None, DetailLevel::Original),
		"https://gbank.gsj.jp/seamless/v2/api/1.3.1/legend.json?point=35.3606,138.7274"
	);
	assert_eq!(
		map_url(
			MapFormat::Png,
			LatLonBox::new(35.0, 138.2, 35.46, 138.89),
			Some(10),
			GeologyLayer::All,
			DetailLevel::Original,
			None,
			None,
		),
		"https://gbank.gsj.jp/seamless/v2/api/1.3.1/map.png?box=35,138.2,35.46,138.89&z=10"
	);
}

#[cfg(feature = "serde")]
#[test]
fn serde_json_legend_and_ddmap_parsing() {
	use gsj::{data_tile_map::LegendDocument, elev::DdMapMetadata};

	// Verify Data Tile Map JSON Legend Format (including GSJ's spec typo alias `"itmes"`)
	let group_json = r#"{"title":"Sample","itmes":[{"r":112,"g":101,"b":143,"title":"Basalt","value":"70658f"}]}"#;
	let doc: LegendDocument = serde_json::from_str(group_json).unwrap();
	assert_eq!(doc.items().len(), 1);
	assert_eq!(doc.items()[0].pixel_value(), 0x0070_658F);

	let ddmap_json = r#"{
		"url": "https://tiles.gsj.jp/tiles/elev/land/{z}/{y}/{x}.png",
		"title": "シームレス標高タイル 陸域統合DEM",
		"minZoom": 0,
		"maxZoom": 17,
		"bounds": [[20.4, 122.9], [45.6, 154.0]],
		"attribution": "GSJ",
		"tileSize": 256
	}"#;
	let meta: DdMapMetadata = serde_json::from_str(ddmap_json).unwrap();
	assert_eq!(meta.max_zoom, 17);
	assert_eq!(meta.tile_size, 256);
}

#[cfg(feature = "image")]
mod image_tests {
	use super::*;
	use gsj::altitude_tile::nishioka_nagatsu_2015::{
		check, check_data_tile, decode, decode_checked, decode_data_tile_checked, encode, encode_rgba_image,
	};

	#[test]
	fn decode_gsi_fixture_png_matches_txt() {
		let png = gsj::image::open("tests/gsi-dem-z8-x229-y94.png").unwrap();
		check(&png).unwrap();
		let from_png = decode_checked(&png, DEFAULT_RESOLUTION_FACTOR).unwrap();
		let from_txt = load_txt();

		assert_eq!(from_png.len(), TILE_PIXELS);
		for (actual, expected) in from_png.iter().zip(from_txt.iter()) {
			assert_eq!(actual.is_nan(), expected.is_nan());
			if !actual.is_nan() {
				assert!((actual - expected).abs() <= DEFAULT_RESOLUTION_FACTOR + 1e-9);
			}
		}
	}

	#[test]
	fn encode_rgb_and_gsj_transparent_rgba_roundtrip_plus_257_tiles() {
		let from_txt = load_txt();

		// 1. GSI Rgb8 [128, 0, 0] roundtrip
		let encoded_rgb = encode(&from_txt, TILE_SIZE, DEFAULT_RESOLUTION_FACTOR).unwrap();
		let decoded_rgb = decode(&encoded_rgb, DEFAULT_RESOLUTION_FACTOR);

		// 2. GSJ Rgba8 transparent [0, 0, 0, 0] roundtrip
		let encoded_rgba = encode_rgba_image(&from_txt, TILE_SIZE, DEFAULT_RESOLUTION_FACTOR).unwrap();
		let decoded_rgba = decode_checked(&encoded_rgba, DEFAULT_RESOLUTION_FACTOR).unwrap();

		for idx in 0..from_txt.len() {
			assert_eq!(decoded_rgb[idx].is_nan(), from_txt[idx].is_nan());
			assert_eq!(decoded_rgba[idx].is_nan(), from_txt[idx].is_nan());
			if !from_txt[idx].is_nan() {
				assert!((decoded_rgb[idx] - from_txt[idx]).abs() <= 0.005 + 1e-9);
				assert!((decoded_rgba[idx] - decoded_rgb[idx]).abs() < 1e-12);
			}
		}

		// 3. Expanded 257x257 GSJ tile validation & roundtrip
		let grid_257 = vec![123.45_f64; EXPANDED_TILE_PIXELS];
		let img_257 = encode_rgba_image(&grid_257, EXPANDED_TILE_SIZE, DEFAULT_RESOLUTION_FACTOR).unwrap();
		assert!(check(&img_257).is_err());
		check_data_tile(&img_257).unwrap();
		let decoded_257 = decode_data_tile_checked(&img_257, DEFAULT_RESOLUTION_FACTOR).unwrap();
		assert_eq!(decoded_257.len(), EXPANDED_TILE_PIXELS);
		assert!((decoded_257[0] - 123.45).abs() < 1e-9);
	}

	fn load_txt() -> Vec<f64> {
		let from_text = std::fs::read_to_string("tests/gsi-dem-z8-x229-y94.txt").unwrap();
		from_text
			.lines()
			.flat_map(|line| line.split(','))
			.map(|token| token.parse::<f64>().unwrap_or(f64::NAN))
			.collect()
	}
}
