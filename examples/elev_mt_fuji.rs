use gsj::elev::{ElevSource, fetch_altitudes};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), gsj::GsjError> {
	// Mt. Fuji summit (Kengamine, 35.3606°N, 138.7274°E) tile at zoom 14: x = 14505, y = 6469
	let altitudes = fetch_altitudes(ElevSource::Land, 14, 14505, 6469).await?;
	let max_alt = altitudes.iter().copied().filter(|v| !v.is_nan()).fold(f64::NEG_INFINITY, f64::max);
	println!("GSJ Seamless Elevation Tile (land, z=14, x=14505, y=6469): max = {max_alt:.2} m");
	Ok(())
}
