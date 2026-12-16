use gsj::seamless_v2::{DetailLevel, fetch_legend_at_point};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), gsj::GsjError> {
	if let Some(unit) = fetch_legend_at_point(35.3606, 138.7274, None, DetailLevel::Original).await? {
		println!("Mt. Fuji Geology:");
		println!("  Symbol:    {} (#{})", unit.symbol, unit.value);
		println!("  Group:     {} / {}", unit.group_ja, unit.group_en);
		println!("  Age:       {} / {}", unit.formation_age_ja, unit.formation_age_en);
		println!("  Lithology: {} / {}", unit.lithology_ja, unit.lithology_en);
	}
	Ok(())
}
