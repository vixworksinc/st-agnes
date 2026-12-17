//! Safe writing: a timestamped copy of the old file in a `.backups` folder next to it, and writes
//! that cannot leave a half-written file behind.

use std::{
	io,
	path::{Path, PathBuf}
};

/// Backups kept per file; older ones are removed.
const KEEP: usize = 200;

/// Seconds since 1970.
pub fn now() -> u64 {
	std::time::SystemTime::now()
		.duration_since(std::time::UNIX_EPOCH)
		.map(|d| d.as_secs())
		.unwrap_or(0)
}

/// `20260131-235959` (UTC) from Unix seconds.
pub fn stamp(secs: u64) -> String {
	let days = (secs / 86_400) as i64;
	let rem = secs % 86_400;
	// Civil date from days since 1970 (Howard Hinnant's algorithm).
	let z = days + 719_468;
	let era = z.div_euclid(146_097);
	let doe = z.rem_euclid(146_097);
	let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
	let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
	let mp = (5 * doy + 2) / 153;
	let d = doy - (153 * mp + 2) / 5 + 1;
	let m = if mp < 10 { mp + 3 } else { mp - 9 };
	let y = yoe + era * 400 + i64::from(m <= 2);
	format!(
		"{y:04}{m:02}{d:02}-{:02}{:02}{:02}",
		rem / 3600,
		rem % 3600 / 60,
		rem % 60
	)
}

/// Where the backup of `file` made at `secs` goes: `<dir>/.backups/<name>.<stamp>.bak`.
pub fn backup_path(
	file: &Path,
	secs: u64
) -> PathBuf {
	let name = file
		.file_name()
		.map(|n| n.to_string_lossy().to_string())
		.unwrap_or_default();
	file.parent()
		.unwrap_or(Path::new(""))
		.join(".backups")
		.join(format!("{name}.{}.bak", stamp(secs)))
}

/// Copy `file` into its backup folder (never overwriting an earlier backup from the same second).
pub fn copy(
	file: &Path,
	secs: u64
) -> io::Result<PathBuf> {
	let mut to = backup_path(file, secs);
	if let Some(d) = to.parent() {
		std::fs::create_dir_all(d)?;
	}
	let mut n = 1;
	while to.exists() {
		let base = backup_path(file, secs);
		to = base.with_extension(format!("{n}.bak"));
		n += 1;
	}
	std::fs::copy(file, &to)?;
	prune(file);
	Ok(to)
}

fn prune(file: &Path) {
	let (Some(dir), Some(name)) = (file.parent().map(|d| d.join(".backups")), file.file_name()) else {
		return;
	};
	let prefix = format!("{}.", name.to_string_lossy());
	let Ok(rd) = std::fs::read_dir(&dir) else { return };
	let mut mine: Vec<PathBuf> = rd
		.flatten()
		.map(|e| e.path())
		.filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&prefix)))
		.collect();
	mine.sort();
	while mine.len() > KEEP {
		let _ = std::fs::remove_file(mine.remove(0));
	}
}

/// Write to a side file and rename it over `path`, so a crash cannot leave half a file.
pub fn write_atomic(
	path: &Path,
	text: &str
) -> io::Result<()> {
	let tmp = path.with_extension("ron.saving");
	std::fs::write(&tmp, text)?;
	std::fs::rename(&tmp, path).inspect_err(|_| {
		let _ = std::fs::remove_file(&tmp);
	})
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn timestamps_read_as_dates() {
		assert_eq!(stamp(0), "19700101-000000");
		assert_eq!(stamp(951_782_400 + 3_661), "20000229-010101");
		assert_eq!(stamp(1_767_225_599), "20251231-235959");
	}

	#[test]
	fn the_backup_sits_in_a_hidden_folder_beside_the_file() {
		let p = backup_path(Path::new("/m/rooms/a.ron"), 0);
		assert_eq!(p, Path::new("/m/rooms/.backups/a.ron.19700101-000000.bak"));
	}

	#[test]
	fn copying_twice_in_a_second_keeps_both() {
		let d = std::env::temp_dir().join(format!("st-agnes-bak-{}", std::process::id()));
		std::fs::create_dir_all(&d).unwrap();
		let f = d.join("a.ron");
		std::fs::write(&f, "one").unwrap();
		let a = copy(&f, 5).unwrap();
		std::fs::write(&f, "two").unwrap();
		let b = copy(&f, 5).unwrap();
		assert_ne!(a, b);
		assert_eq!(std::fs::read_to_string(a).unwrap(), "one");
		assert_eq!(std::fs::read_to_string(b).unwrap(), "two");
		write_atomic(&f, "three").unwrap();
		assert_eq!(std::fs::read_to_string(&f).unwrap(), "three");
		assert!(!d.join("a.ron.saving").exists());
		std::fs::remove_dir_all(d).ok();
	}
}
