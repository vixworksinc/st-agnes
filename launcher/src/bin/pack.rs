//! `pack GAME_DIR LAUNCHER_EXE OUT_DIR TAG [LAST_MANIFEST]`: writes OUT_DIR\manifest.txt and
//! OUT_DIR\pack.bin for a release, and GAME_DIR\installed.txt for the copy in the zip.

use std::path::{Path, PathBuf};

use update::{make, Manifest, LIST, PACK};

fn main() -> Result<(), String> {
	let a: Vec<String> = std::env::args().skip(1).collect();
	let [game, launcher, out, tag, last @ ..] = a.as_slice() else {
		return Err("pack GAME_DIR LAUNCHER_EXE OUT_DIR TAG [LAST_MANIFEST]".into());
	};
	let last = match last.first() {
		Some(p) => {
			let t = std::fs::read_to_string(p).map_err(|e| format!("{p}: {e}"))?;
			Some(Manifest::parse(&t).ok_or(format!("{p}: not a list"))?)
		}
		None => None
	};
	let now = std::time::SystemTime::now()
		.duration_since(std::time::UNIX_EPOCH)
		.map_err(|e| e.to_string())?
		.as_secs();
	let (m, pack) = make(Path::new(game), Path::new(launcher), last.as_ref(), tag, now)?;
	let text = m.text();
	Manifest::parse(&text).ok_or("made a list that doesn't read back")?;
	let put = |p: PathBuf, b: &[u8]| std::fs::write(&p, b).map_err(|e| format!("{}: {e}", p.display()));
	put(Path::new(out).join(LIST), text.as_bytes())?;
	put(Path::new(out).join(PACK), &pack)?;
	put(Path::new(game).join("installed.txt"), text.as_bytes())?;
	println!(
		"{tag}: {} files, {:.1} MB new",
		m.files.len(),
		pack.len() as f32 / 1e6
	);
	Ok(())
}
