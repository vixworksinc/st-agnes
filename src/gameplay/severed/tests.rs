use super::{
	crowd::{seat, Person, Route, ACROSS, ROWS},
	*
};

fn desks() -> Vec<Aabb> {
	(0..ROWS)
		.flat_map(|r| (0..ACROSS).map(move |a| seat(r, a)))
		.map(|s| Aabb::new(s + Vec3::new(0.42, 0.0, -0.75), s + Vec3::new(1.16, 1.2, 0.75)))
		.collect()
}

#[test]
fn there_are_twenty_of_them_all_inside_the_room() {
	assert_eq!(ROWS * ACROSS, 20);
	for r in 0..ROWS {
		for a in 0..ACROSS {
			let s = seat(r, a);
			assert!(s.x > -51.5 && s.x < -34.0 && s.z.abs() < 7.2, "{s}");
		}
	}
}

#[test]
fn the_route_goes_down_exactly_one_floor() {
	let r = Route::new();
	assert_eq!(r.at(0.0).0.y, TOP);
	assert!((r.at(r.length()).0.y - (TOP - LEVEL)).abs() < 0.01);
	let mut last = f32::MAX;
	for i in 0..=400 {
		let y = r.at(r.length() * i as f32 / 400.0).0.y;
		assert!(y <= last + 0.001);
		last = y;
	}
}

#[test]
fn the_nearest_spot_on_the_route_is_where_you_are() {
	let r = Route::new();
	for i in 1..60 {
		let s = r.length() * i as f32 / 60.0;
		let (got, off) = r.nearest(r.at(s).0);
		assert!(off < 0.01);
		assert!(r.at(got).0.distance(r.at(s).0) < 0.05);
	}
}

/// Every one of them gets out of the room and down the stairs after someone who ran; and not
/// a step further, wherever on the floor below they went.
#[test]
fn they_all_come_down_the_stairs_and_stop_at_the_bottom() {
	let (route, desks, mut rng) = (Route::new(), desks(), Rng::new(3));
	for r in 0..ROWS {
		for a in 0..ACROSS {
			let you = [Vec3::new(-40.0, TOP - LEVEL, 0.0), Vec3::new(-15.3, TOP - LEVEL, 0.5), Vec3::new(-20.0, TOP - LEVEL, -5.0)][a % 3];
			let mut p = Person::new(r, a, &mut rng);
			for _ in 0..60 * 25 {
				p.chase(you, &route, None, &desks, 1.0 / 60.0);
				let at = p.pos;
				assert!(at.y > TOP - 0.5 || (at.z < -1.2 && at.x > -18.3), "row {r} place {a} off the stairs at {at}");
			}
			assert!(p.pos.y < TOP - LEVEL + 0.7, "row {r} place {a} got to {}", p.pos);
		}
	}
}

#[test]
fn a_sprint_outruns_them_but_a_walk_does_not() {
	let mut rng = Rng::new(3);
	let (route, desks) = (Route::new(), desks());
	let mut gained = |speed: f32| {
		let mut p = Person::new(0, 2, &mut rng);
		let mut s = route.door + 3.0;
		for _ in 0..60 * 7 {
			s += speed / 60.0;
			p.chase(route.at(s).0, &route, None, &desks, 1.0 / 60.0);
		}
		p.pos.distance(route.at(s).0)
	};
	assert!(gained(7.7) > 4.0);
	assert!(gained(3.0) < 2.0);
}

/// The filing cabinets go in listed rooms, and nothing up here is listed.
#[test]
fn no_filing_cabinet_can_be_up_here() {
	let src = include_str!("build.rs");
	assert!(!src.contains("RoomList") && !src.contains("Cabinet"));
	// And the ones there are go on the floors below.
	let spawn = include_str!("../archives/spawn.rs");
	assert!(spawn.contains("RoomList"));
}
