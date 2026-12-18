use std::cell::Cell;

use super::*;

/// A fresh folder with a launcher and these files in game\.
fn place(
	name: &str,
	files: &[(&str, &str)]
) -> Place {
	let d = std::env::temp_dir().join(format!("st-agnes-test-{}-{name}", std::process::id()));
	let _ = fs::remove_dir_all(&d);
	let p = Place {
		game: d.join("game"),
		me:   d.join("St. Agnes.exe")
	};
	fs::create_dir_all(&p.game).unwrap();
	fs::write(&p.me, "launcher one").unwrap();
	for (f, t) in files {
		let f = p.game.join(f);
		fs::create_dir_all(f.parent().unwrap()).unwrap();
		fs::write(f, t).unwrap();
	}
	p
}

fn read(
	p: &Place,
	f: &str
) -> Option<String> {
	fs::read_to_string(p.game.join(f)).ok()
}

fn holds(
	p: &Place,
	files: &[(&str, &str)]
) {
	for (f, t) in files {
		assert_eq!(read(p, f).as_deref(), Some(*t), "{f}");
	}
}

const ONE: &[(&str, &str)] = &[("g.exe", "game 1"), ("assets/a b.ogg", "same"), ("assets/old.ogg", "goes")];
const TWO: &[(&str, &str)] = &[
	("g.exe", "game 2!"),
	("assets/a b.ogg", "same"),
	("assets/new/x.ogg", "comes"),
	("assets/new/y.ogg", "comes")
];

type Packs = HashMap<String, Vec<u8>>;

/// The first and second releases, with their packs.
fn releases(name: &str) -> (Manifest, Manifest, Packs) {
	let (a, b) = (place(&format!("{name}-r1"), ONE), place(&format!("{name}-r2"), TWO));
	fs::write(&b.me, "launcher two").unwrap();
	let (m1, p1) = make(&a.game, &a.me, None, "v1", 10).unwrap();
	let (m2, p2) = make(&b.game, &b.me, Some(&m1), "v2", 20).unwrap();
	(m1, m2, [("v1".to_string(), p1), ("v2".to_string(), p2)].into())
}

fn serve(
	packs: &Packs,
	tag: &str,
	off: u64,
	len: u64
) -> Result<Vec<u8>, String> {
	packs[tag]
		.get(off as usize..(off + len) as usize)
		.map(<[u8]>::to_vec)
		.ok_or("range".into())
}

#[test]
fn the_list_reads_back_and_bad_ones_are_refused() {
	let (m, _, _) = releases("list");
	let t = m.text();
	assert_eq!(Manifest::parse(&t), Some(m));
	// Cut short, or pointing outside the folder.
	assert_eq!(Manifest::parse(&t[..t.len() / 2]), None);
	for bad in ["../x", "a/../../x", "C:/x", "/x", "a\\..\\x", "a//b", ".update/x", "... /x"] {
		assert_eq!(Manifest::parse(&t.replace("g.exe", bad)), None, "{bad}");
	}
	assert_eq!(Manifest::parse(&t.replace(" v1 ", " ../v1 ")), None);
	assert_eq!(Manifest::parse("<html>Not found</html>"), None);
}

#[test]
fn only_what_changed_is_fetched_and_everything_ends_up_right() {
	let (m1, m2, packs) = releases("delta");
	let p = place("delta", ONE);
	fs::write(p.game.join(INSTALLED), m1.text()).unwrap();
	fs::write(p.game.join("mine.txt"), "the player's own").unwrap();
	assert!(p.missing(&m1).is_empty());
	let asked = Cell::new(0);
	let fetch = |t: &str, o: u64, n: u64, _: &dyn Fn(u64)| {
		asked.set(asked.get() + n);
		serve(&packs, t, o, n)
	};
	p.update(&m2, p.missing(&m2), &fetch, &|_| {}).unwrap();
	assert_eq!(asked.get(), packs["v2"].len() as u64, "only the new pack");
	holds(&p, TWO);
	assert_eq!(read(&p, "assets/old.ogg"), None);
	holds(&p, &[("mine.txt", "the player's own")]);
	assert_eq!(fs::read_to_string(&p.me).unwrap(), "launcher two");
	assert!(!p.game.join(STAGE).exists());
	assert!(p.missing(&m2).is_empty());
	p.tidy();
	assert!(!p.old().exists());
}

#[test]
fn an_empty_folder_gets_the_whole_game() {
	let (_, m2, packs) = releases("fresh");
	let p = place("fresh", &[]);
	p.update(&m2, p.missing(&m2), &|t, o, n, _| serve(&packs, t, o, n), &|_| {})
		.unwrap();
	holds(&p, TWO);
}

#[test]
fn a_broken_file_is_put_right() {
	let (m1, _, packs) = releases("mend");
	let p = place("mend", ONE);
	fs::write(p.game.join(INSTALLED), m1.text()).unwrap();
	fs::write(p.game.join("g.exe"), "ga").unwrap();
	fs::remove_file(p.game.join("assets/old.ogg")).unwrap();
	let need = p.missing(&m1);
	assert_eq!(need.len(), 2);
	p.update(&m1, need, &|t, o, n, _| serve(&packs, t, o, n), &|_| {})
		.unwrap();
	holds(&p, ONE);
}

#[test]
fn a_damaged_or_cut_download_changes_nothing() {
	let (m1, m2, mut packs) = releases("bad");
	let p = place("bad", ONE);
	fs::write(p.game.join(INSTALLED), m1.text()).unwrap();
	let last = packs["v2"].len() - 12;
	packs.get_mut("v2").unwrap()[last] ^= 0x55;
	let no = |t: &str, o: u64, n: u64, _: &dyn Fn(u64)| serve(&packs, t, o, n);
	assert!(p.update(&m2, p.missing(&m2), &no, &|_| {}).is_err());
	let gone = |_: &str, _: u64, _: u64, _: &dyn Fn(u64)| Err("gone".into());
	assert!(p.update(&m2, p.missing(&m2), &gone, &|_| {}).is_err());
	let short = |_: &str, _: u64, _: u64, _: &dyn Fn(u64)| Ok(vec![1, 2]);
	assert!(p.update(&m2, p.missing(&m2), &short, &|_| {}).is_err());
	p.finish().unwrap();
	holds(&p, ONE);
	assert_eq!(p.installed(), Some(m1));
}

#[test]
fn a_swap_cut_short_is_finished_next_time_without_the_net() {
	let (m1, m2, _) = releases("cut");
	let p = place("cut", ONE);
	fs::write(p.game.join(INSTALLED), m1.text()).unwrap();
	// As if the power went after the first file was swapped.
	let stage = p.game.join(STAGE);
	fs::create_dir_all(&stage).unwrap();
	for (_, t) in TWO {
		fs::write(stage.join(sha256(t.as_bytes())), t).unwrap();
	}
	fs::write(stage.join(PENDING), m2.text()).unwrap();
	fs::write(p.game.join("g.exe"), "game 2!").unwrap();
	p.finish().unwrap();
	holds(&p, TWO);
	assert_eq!(read(&p, "assets/old.ogg"), None);
	assert_eq!(p.installed(), Some(m2));
}

#[test]
fn sha_is_sha() {
	assert_eq!(
		sha256(b"abc"),
		"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
	);
}

/// `cargo test -- --ignored`: GitHub's downloads redirect, and take ranges afterwards.
#[test]
#[ignore = "needs the internet"]
fn github_serves_parts_of_a_file() {
	let url = "https://github.com/cli/cli/releases/download/v2.60.0/gh_2.60.0_checksums.txt";
	let all = http::get(url, None, 1 << 20, &|_| true).unwrap();
	let part = http::get(url, Some((100, 50)), 50, &|_| true).unwrap();
	assert_eq!(part, all[100..150]);
	assert!(http::get(&format!("{url}.nothing"), None, 1 << 20, &|_| true).is_err());
}
