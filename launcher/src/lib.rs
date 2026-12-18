//! Bringing a folder of files up to date.
//!
//! A release has two files: `manifest.txt`, the list of every file in the game with its
//! SHA-256, and `pack.bin`, the files that are new in that release, one gzip after
//! another. The list says in which release's pack each file is and where, so only what
//! changed is fetched, with ranged requests. Nothing in the game is touched until every
//! new file has arrived and its hash is right; from then on the swap can be finished by
//! the next start if this one is cut short, online or not.

use std::{
	collections::HashMap,
	fs,
	io::{Read, Write},
	path::{Path, PathBuf}
};

pub mod http;
#[cfg(test)]
mod tests;

pub const LIST: &str = "manifest.txt";
pub const PACK: &str = "pack.bin";
/// Beside the game's files: what's installed, and where new files wait.
const INSTALLED: &str = "installed.txt";
const STAGE: &str = ".update";
const PENDING: &str = "pending.txt";
/// Neighbours in a pack are fetched together, up to this much at a time.
const CHUNK: u64 = 24 << 20;

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
	pub hash: String,
	pub size: u64,
	/// The release whose pack has it, and where in it.
	pub tag:  String,
	pub off:  u64,
	pub len:  u64,
	/// Under the game folder, with forward slashes.
	pub path: String
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Manifest {
	/// When it was built (Unix seconds): never go back to an older one.
	pub build:    u64,
	pub files:    Vec<Entry>,
	pub launcher: Option<Entry>
}

/// Only plain paths inside the folder.
fn safe_path(p: &str) -> bool {
	!p.is_empty()
		&& !p.contains(['\\', ':', '\0'])
		&& p.split('/')
			.all(|s| !s.trim_end_matches(['.', ' ']).is_empty() && s != STAGE)
}

fn safe_tag(t: &str) -> bool {
	!t.is_empty() && !t.starts_with('.') && t.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
}

fn entry(line: &str) -> Option<Entry> {
	let mut w = line.splitn(6, ' ');
	let mut next = || w.next();
	let e = Entry {
		hash: next()?.to_string(),
		size: next()?.parse().ok()?,
		tag:  next()?.to_string(),
		off:  next()?.parse().ok()?,
		len:  next()?.parse().ok()?,
		path: next()?.to_string()
	};
	let hex = e.hash.len() == 64 && e.hash.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
	(hex && safe_tag(&e.tag) && safe_path(&e.path) && e.off.checked_add(e.len).is_some()).then_some(e)
}

impl Manifest {
	/// None if any line of it is wrong, or it's cut short.
	pub fn parse(text: &str) -> Option<Manifest> {
		let mut m = Manifest::default();
		let mut lines = text.lines();
		if lines.next()? != "st-agnes 1" {
			return None;
		}
		let mut ended = false;
		for l in lines.filter(|l| !l.is_empty()) {
			match l.split_once(' ').unwrap_or((l, "")) {
				("build", n) => m.build = n.parse().ok()?,
				("file", e) => m.files.push(entry(e)?),
				("launcher", e) => m.launcher = Some(entry(e)?),
				("end", n) => ended = n.parse() == Ok(m.files.len()),
				_ => return None
			}
		}
		(ended && !m.files.is_empty()).then_some(m)
	}

	pub fn text(&self) -> String {
		let line = |k: &str, e: &Entry| {
			format!(
				"{k} {} {} {} {} {} {}\n",
				e.hash, e.size, e.tag, e.off, e.len, e.path
			)
		};
		let mut s = format!("st-agnes 1\nbuild {}\n", self.build);
		for e in &self.files {
			s += &line("file", e);
		}
		if let Some(e) = &self.launcher {
			s += &line("launcher", e);
		}
		s + &format!("end {}\n", self.files.len())
	}
}

pub fn sha256(b: &[u8]) -> String {
	use windows_sys::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE};
	// (Its length is a u32; nothing here comes near that.)
	assert!(b.len() < u32::MAX as usize);
	let mut out = [0u8; 32];
	let r = unsafe {
		BCryptHash(
			BCRYPT_SHA256_ALG_HANDLE,
			std::ptr::null(),
			0,
			b.as_ptr(),
			b.len() as u32,
			out.as_mut_ptr(),
			32
		)
	};
	assert!(r == 0, "BCryptHash {r}");
	out.iter().map(|b| format!("{b:02x}")).collect()
}

fn hash_file(p: &Path) -> Option<String> {
	fs::read(p).ok().map(|b| sha256(&b))
}

fn gzip(b: &[u8]) -> Vec<u8> {
	let mut w = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::new(6));
	w.write_all(b).expect("memory");
	w.finish().expect("memory")
}

/// The file back out of its gzip, if it's the right one.
fn unpack(
	z: &[u8],
	e: &Entry
) -> Result<Vec<u8>, String> {
	let mut b = Vec::with_capacity(e.size.min(1 << 28) as usize);
	flate2::read::GzDecoder::new(z)
		.take(e.size + 1)
		.read_to_end(&mut b)
		.map_err(|x| format!("{} arrived damaged: {x}", e.path))?;
	if b.len() as u64 != e.size || sha256(&b) != e.hash {
		return Err(format!("{} arrived damaged", e.path));
	}
	Ok(b)
}

/// Where everything is.
pub struct Place {
	/// The game's folder, and this launcher's own exe.
	pub game: PathBuf,
	pub me:   PathBuf
}

/// How far a download is, in bytes.
#[derive(Clone, Copy, Default, Debug)]
pub struct Progress {
	pub done:  u64,
	pub total: u64
}

/// Reads `len` bytes at `off` of a release's pack, telling how many have come so far.
pub type Fetch<'a> = dyn Fn(&str, u64, u64, &dyn Fn(u64)) -> Result<Vec<u8>, String> + 'a;

impl Place {
	fn stage(&self) -> PathBuf {
		self.game.join(STAGE)
	}

	fn at(
		&self,
		e: &Entry
	) -> PathBuf {
		self.game.join(&e.path)
	}

	pub fn installed(&self) -> Option<Manifest> {
		Manifest::parse(&fs::read_to_string(self.game.join(INSTALLED)).ok()?)
	}

	/// What has to be fetched to become `new`. Files that look right (same hash when
	/// installed, same size now) are taken as right; anything else is read and checked.
	pub fn missing(
		&self,
		new: &Manifest
	) -> Vec<Entry> {
		let old = self.installed().unwrap_or_default();
		let had: HashMap<&str, &str> = old
			.files
			.iter()
			.map(|e| (e.path.as_str(), e.hash.as_str()))
			.collect();
		let staged = |e: &Entry| hash_file(&self.stage().join(&e.hash)).as_ref() == Some(&e.hash);
		let mut out: Vec<Entry> = new
			.files
			.iter()
			.filter(|e| {
				let size = fs::metadata(self.at(e))
					.ok()
					.filter(|m| m.is_file())
					.map(|m| m.len());
				let same = size == Some(e.size)
					&& (had.get(e.path.as_str()) == Some(&e.hash.as_str())
						|| hash_file(&self.at(e)).as_ref() == Some(&e.hash));
				!same && !staged(e)
			})
			.cloned()
			.collect();
		if let Some(e) = &new.launcher {
			if hash_file(&self.me).as_ref() != Some(&e.hash) && !staged(e) {
				out.push(e.clone());
			}
		}
		out
	}

	/// Write a file into the waiting folder, whole or not at all.
	fn put(
		&self,
		name: &str,
		b: &[u8]
	) -> Result<(), String> {
		let tmp = self.stage().join("part");
		fs::write(&tmp, b)
			.and_then(|()| fs::rename(&tmp, self.stage().join(name)))
			.map_err(|x| format!("Can't save the update: {x}"))
	}

	/// Fetch what's needed, then swap it in. Fails without having changed the game,
	/// keeping what did arrive for next time.
	pub fn update(
		&self,
		new: &Manifest,
		mut need: Vec<Entry>,
		fetch: &Fetch,
		tell: &dyn Fn(Progress)
	) -> Result<(), String> {
		fs::create_dir_all(self.stage()).map_err(|e| format!("Can't write in the game's folder: {e}"))?;
		need.sort_by(|a, b| (&a.tag, a.off).cmp(&(&b.tag, b.off)));
		// (The same file in two places is in the pack once.)
		need.dedup_by(|a, b| a.hash == b.hash);
		let total = need.iter().map(|e| e.len).sum();
		let (mut done, mut i) = (0, 0);
		while i < need.len() {
			let (tag, from) = (&need[i].tag, need[i].off);
			let mut to = from + need[i].len;
			let mut j = i + 1;
			while j < need.len() && need[j].tag == *tag && need[j].off == to && to + need[j].len - from <= CHUNK {
				to += need[j].len;
				j += 1;
			}
			let b = fetch(tag, from, to - from, &|n| tell(Progress { done: done + n, total }))?;
			if b.len() as u64 != to - from {
				return Err("The download was cut short".into());
			}
			for e in &need[i..j] {
				let at = (e.off - from) as usize;
				self.put(&e.hash, &unpack(&b[at..at + e.len as usize], e)?)?;
			}
			done += to - from;
			tell(Progress { done, total });
			i = j;
		}
		// Everything's here. From this line on the swap will happen, now or next time.
		self.put(PENDING, new.text().as_bytes())?;
		self.finish()
	}

	/// Swap in an update that has fully arrived (nothing to do if there's none).
	pub fn finish(&self) -> Result<(), String> {
		let stage = self.stage();
		let Ok(text) = fs::read_to_string(stage.join(PENDING)) else {
			return Ok(());
		};
		let Some(new) = Manifest::parse(&text) else {
			let _ = fs::remove_file(stage.join(PENDING));
			return Ok(());
		};
		let fail = |p: &str, e: std::io::Error| format!("Can't replace {p}: {e}. Is the game still open?");
		let tmp = stage.join("part");
		for e in &new.files {
			let from = stage.join(&e.hash);
			if !from.is_file() {
				continue;
			}
			let to = self.at(e);
			if let Some(d) = to.parent() {
				fs::create_dir_all(d).map_err(|x| fail(&e.path, x))?;
			}
			// (Copied, then renamed over it: never half a file in the game. And copied,
			// not moved, as another path may want the same contents.)
			fs::copy(&from, &tmp)
				.and_then(|_| fs::rename(&tmp, &to))
				.map_err(|x| fail(&e.path, x))?;
		}
		// What the old version had and this one doesn't.
		for e in self.installed().unwrap_or_default().files {
			if !new.files.iter().any(|n| n.path.eq_ignore_ascii_case(&e.path)) {
				let _ = fs::remove_file(self.at(&e));
			}
		}
		fs::write(&tmp, &text)
			.and_then(|()| fs::rename(&tmp, self.game.join(INSTALLED)))
			.map_err(|x| fail(INSTALLED, x))?;
		if let Some(e) = &new.launcher {
			// A running exe can't be overwritten, but it can step aside.
			let from = stage.join(&e.hash);
			if from.is_file() && fs::rename(&self.me, self.old()).is_ok() && fs::copy(&from, &self.me).is_err() {
				let _ = fs::remove_file(&self.me);
				let _ = fs::rename(self.old(), &self.me);
			}
		}
		// (Nothing in there but what we fetched.)
		let _ = fs::remove_dir_all(&stage);
		Ok(())
	}

	fn old(&self) -> PathBuf {
		self.me.with_extension("old")
	}

	/// Clear away the launcher this one replaced.
	pub fn tidy(&self) {
		let _ = fs::remove_file(self.old());
	}
}

/// Every file under `dir`, as forward-slash paths, sorted.
fn walk(dir: &Path) -> Vec<String> {
	fn go(
		base: &Path,
		d: &Path,
		out: &mut Vec<String>
	) {
		for e in fs::read_dir(d).into_iter().flatten().flatten() {
			let p = e.path();
			if p.is_dir() {
				go(base, &p, out);
			} else if let Ok(r) = p.strip_prefix(base) {
				out.push(r.to_string_lossy().replace('\\', "/"));
			}
		}
	}
	let mut out = Vec::new();
	go(dir, dir, &mut out);
	out.sort();
	out
}

/// The list and the pack for a new release of `game` and `launcher`: whatever the last
/// release's list already has stays where it is, the rest goes in the pack.
pub fn make(
	game: &Path,
	launcher: &Path,
	last: Option<&Manifest>,
	tag: &str,
	build: u64
) -> Result<(Manifest, Vec<u8>), String> {
	let mut known: HashMap<String, Entry> = last
		.iter()
		.flat_map(|m| m.files.iter().chain(&m.launcher))
		.map(|e| (e.hash.clone(), e.clone()))
		.collect();
	let mut pack = Vec::new();
	let mut add = |file: &Path, path: String| -> Result<Entry, String> {
		if !safe_path(&path) {
			return Err(format!("{path}: not a name the launcher takes"));
		}
		let b = fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
		let hash = sha256(&b);
		if let Some(e) = known.get(&hash) {
			return Ok(Entry { path, ..e.clone() });
		}
		let z = gzip(&b);
		let e = Entry {
			hash: hash.clone(),
			size: b.len() as u64,
			tag: tag.into(),
			off: pack.len() as u64,
			len: z.len() as u64,
			path
		};
		pack.extend(z);
		known.insert(hash, e.clone());
		Ok(e)
	};
	let mut m = Manifest {
		build,
		..Default::default()
	};
	for p in walk(game) {
		if p != INSTALLED && !p.starts_with(STAGE) {
			m.files.push(add(&game.join(&p), p)?);
		}
	}
	m.launcher = Some(add(launcher, "launcher.exe".into())?);
	Ok((m, pack))
}
