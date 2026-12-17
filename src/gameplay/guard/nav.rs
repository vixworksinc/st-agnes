//! The waypoint graph the guard walks, and angle wrapping.

use std::{collections::VecDeque, f32::consts::PI};

use bevy::prelude::*;

/// Waypoints and the straight walkable links between them.
#[derive(Resource)]
pub struct NavGraph {
	pub nodes:  Vec<Vec3>,
	pub adj:    Vec<Vec<usize>>,
	/// Where the spare batteries are.
	pub office: usize,
	#[allow(dead_code)]
	pub spawn:  usize
}

impl NavGraph {
	pub fn new(
		nodes: Vec<Vec3>,
		edges: Vec<(usize, usize)>,
		office: usize,
		spawn: usize
	) -> Self {
		let mut adj = vec![Vec::new(); nodes.len()];
		for (a, b) in edges {
			if a != b && !adj[a].contains(&b) {
				adj[a].push(b);
				adj[b].push(a);
			}
		}
		Self {
			nodes,
			adj,
			office,
			spawn
		}
	}

	pub fn nearest(
		&self,
		p: Vec3
	) -> usize {
		// Prefer the same floor: vertical distance counts triple.
		(0..self.nodes.len())
			.min_by(|a, b| {
				let d = |i: usize| {
					let v = self.nodes[i] - p;
					Vec2::new(v.x, v.z).length() + v.y.abs() * 3.0
				};
				d(*a).total_cmp(&d(*b))
			})
			.unwrap_or(0)
	}

	/// Shortest path by number of links (they're all short), excluding `from`.
	pub fn path(
		&self,
		from: usize,
		to: usize
	) -> VecDeque<usize> {
		let mut prev = vec![usize::MAX; self.nodes.len()];
		let mut queue = VecDeque::from([from]);
		prev[from] = from;
		while let Some(n) = queue.pop_front() {
			if n == to {
				break;
			}
			for &m in &self.adj[n] {
				if prev[m] == usize::MAX {
					prev[m] = n;
					queue.push_back(m);
				}
			}
		}
		let mut out = VecDeque::new();
		if prev[to] == usize::MAX {
			return out;
		}
		let mut n = to;
		while n != from {
			out.push_front(n);
			n = prev[n];
		}
		out
	}
}

pub(super) fn wrap(a: f32) -> f32 {
	(a + PI).rem_euclid(2.0 * PI) - PI
}
