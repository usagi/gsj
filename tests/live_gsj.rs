#![cfg(feature = "http")]

use gsj::{
	altitude_tile::nishioka_nagatsu_2015::{EXPANDED_TILE_PIXELS, TILE_PIXELS},
	client::GsjClient,
	data_tile_map::decode_palette_image,
	elev::{ElevSource, ElevTileVariant},
	seamless_v2::{DetailLevel, GeologyLayer},
};

#[tokio::test]
async fn live_gsj_seamless_elevation_tiles_all_variants() {
	let client = GsjClient::new();

	// 1. ddmap.json metadata
	let meta = client.fetch_elev_ddmap(ElevSource::Land).await.unwrap();
	assert!(meta.url.contains("{z}/{y}/{x}.png"));
	assert_eq!(meta.tile_size, 256);

	// 2. Transparent no-data RGBA8 tile (`gsidem` z=8, x=229, y=94 around Hokkaido coast)
	let gsidem = client
		.fetch_elev_altitudes(ElevSource::GsiDem, ElevTileVariant::StandardPng, 8, 229, 94)
		.await
		.unwrap();
	assert_eq!(gsidem.len(), TILE_PIXELS);
	let nan_count = gsidem.iter().filter(|v| v.is_nan()).count();
	let finite_count = gsidem.len() - nan_count;
	assert!(nan_count > 10_000, "expected >10,000 transparent ocean NaN pixels, got {nan_count}");
	assert!(finite_count > 40_000, "expected >40,000 valid land pixels, got {finite_count}");

	// 3. Lossless WebP numerical tile (`gsidem` z=7, x=113, y=50) vs PNG
	let webp_dem = client
		.fetch_elev_altitudes(ElevSource::GsiDem, ElevTileVariant::Webp, 7, 113, 50)
		.await
		.unwrap();
	let png_dem = client
		.fetch_elev_altitudes(ElevSource::GsiDem, ElevTileVariant::StandardPng, 7, 113, 50)
		.await
		.unwrap();
	assert_eq!(webp_dem.len(), TILE_PIXELS);
	for (a, b) in webp_dem.iter().zip(png_dem.iter()) {
		assert_eq!(a.is_nan(), b.is_nan());
		if !a.is_nan() {
			assert!((a - b).abs() < 1e-9);
		}
	}

	// 4. Expanded 257x257 tile & Terrain-RGB tile (`mixed` z=7, x=113, y=50)
	let expanded = client
		.fetch_elev_altitudes(ElevSource::Mixed, ElevTileVariant::Expanded257Png, 7, 113, 50)
		.await
		.unwrap();
	assert_eq!(expanded.len(), EXPANDED_TILE_PIXELS);

	let terrain_rgb = client
		.fetch_elev_altitudes(ElevSource::Mixed, ElevTileVariant::TerrainRgbPng, 7, 113, 50)
		.await
		.unwrap();
	assert_eq!(terrain_rgb.len(), TILE_PIXELS);
	// Terrain-RGB has 0.1 m quantization vs 0.01 m on StandardPng/Expanded257Png (server floors to 0.1 m, so diff <= 0.1 m).
	for x in 0..256 {
		let diff = (expanded[x] - terrain_rgb[x]).abs();
		assert!(
			diff <= 0.1 + 1e-6,
			"x={x}: expanded={}, terrain_rgb={}, diff={diff}",
			expanded[x],
			terrain_rgb[x]
		);
	}

	// 5. Geoid tile (`gsigeoid` z=7, x=113, y=50, 0.0001 m resolution; Japan geoid height is ~25..45 m)
	let geoid = client
		.fetch_elev_altitudes(ElevSource::GsiGeoid, ElevTileVariant::StandardPng, 7, 113, 50)
		.await
		.unwrap();
	let sample_geoid = geoid[128 * 256 + 128];
	assert!(
		(15.0..=55.0).contains(&sample_geoid),
		"unexpected geoid height around central Japan: {sample_geoid}"
	);
}

#[tokio::test]
async fn live_gsj_seamless_geological_map_v2_tiles_and_legend() {
	let client = GsjClient::new();

	// 1. Mt. Fuji summit geology (`35.3606, 138.7274`)
	let fuji = client
		.fetch_geology_legend_at_point(35.3606, 138.7274, None, DetailLevel::Original)
		.await
		.unwrap()
		.expect("Mt. Fuji should map to a geological unit");
	assert_eq!(fuji.symbol, "H_vbs_al");
	assert_eq!(fuji.rgb(), [112, 101, 143]);

	// 2. Unmapped ocean point returns Ok(None) cleanly
	let ocean = client
		.fetch_geology_legend_at_point(30.0, 150.0, None, DetailLevel::Original)
		.await
		.unwrap();
	assert!(ocean.is_none());

	// 3. Fetch geology-only palette tile (`layer=g`) around Mt. Fuji (z=11, x=1813, y=809)
	let tile = client
		.fetch_geology_tile(11, 1813, 809, GeologyLayer::Geology, DetailLevel::Original)
		.await
		.unwrap();
	assert_eq!((tile.width(), tile.height()), (256, 256));
	let palette = decode_palette_image(&tile);
	assert!(palette.contains(&Some(fuji.pixel_value())));
}
