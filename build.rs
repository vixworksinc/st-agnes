//! Puts assets/icon.ico into the Windows exe, using the Windows SDK's resource
//! compiler. Without the SDK the game still builds, just with the default icon.

use std::path::PathBuf;

fn main() {
	println!("cargo:rerun-if-changed=assets/icon.ico");
	println!("cargo:rerun-if-changed=build.rs");
	if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
		return;
	}
	let here = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
	// (The launcher, a folder down, builds with this too.)
	let ico = [here.join("assets"), here.join("..").join("assets")]
		.map(|d| d.join("icon.ico"))
		.into_iter()
		.find(|p| p.is_file())
		.unwrap_or_default();
	if !ico.is_file() {
		return;
	}
	let Some(rc) = find_rc() else {
		println!("cargo:warning=rc.exe not found (Windows SDK): the exe gets no icon");
		return;
	};
	let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
	let script = out.join("icon.rc");
	std::fs::write(
		&script,
		format!("1 ICON \"{}\"\n", ico.display().to_string().replace('\\', "\\\\"))
	)
	.unwrap();
	let res = out.join("icon.res");
	let ok = std::process::Command::new(rc)
		.arg("/nologo")
		.arg("/fo")
		.arg(&res)
		.arg(&script)
		.status()
		.map(|s| s.success())
		.unwrap_or(false);
	if ok {
		println!("cargo:rustc-link-arg-bins={}", res.display());
	} else {
		println!("cargo:warning=rc.exe failed: the exe gets no icon");
	}
}

fn find_rc() -> Option<PathBuf> {
	let root = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
	let mut versions: Vec<PathBuf> = std::fs::read_dir(&root)
		.ok()?
		.flatten()
		.map(|e| e.path())
		.filter(|p| p.join("x64").join("rc.exe").is_file())
		.collect();
	versions.sort();
	versions.pop().map(|p| p.join("x64").join("rc.exe"))
}
