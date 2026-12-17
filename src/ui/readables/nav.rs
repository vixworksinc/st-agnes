//! Turning pages. Pure logic, tested: a book opens as a two-page spread (pages 0-1,
//! 2-3, ...), everything else shows one page at a time.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageNav {
	pub count:  usize,
	pub spread: bool,
	/// The first page showing.
	pub cur:    usize
}

impl PageNav {
	pub fn new(
		count: usize,
		spread: bool
	) -> Self {
		Self {
			count:  count.max(1),
			spread: spread && count > 1,
			cur:    0
		}
	}

	fn step(&self) -> usize {
		if self.spread {
			2
		} else {
			1
		}
	}

	pub fn can_next(&self) -> bool {
		self.cur + self.step() < self.count
	}

	pub fn can_prev(&self) -> bool {
		self.cur > 0
	}

	pub fn next(&mut self) -> bool {
		if self.can_next() {
			self.cur += self.step();
			true
		} else {
			false
		}
	}

	pub fn prev(&mut self) -> bool {
		if self.can_prev() {
			self.cur -= self.step();
			true
		} else {
			false
		}
	}

	/// The pages on view: the left (or only) one, and the right one of a spread.
	pub fn visible(&self) -> (usize, Option<usize>) {
		let right = (self.spread && self.cur + 1 < self.count).then_some(self.cur + 1);
		(self.cur, right)
	}

	/// "3-4 / 6", "2 / 5" or "" for a single page.
	pub fn label(&self) -> String {
		if self.count <= 1 {
			return String::new();
		}
		match self.visible() {
			(l, Some(r)) => format!("{}-{} / {}", l + 1, r + 1, self.count),
			(l, None) => format!("{} / {}", l + 1, self.count)
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn single_pages_step_by_one_and_clamp() {
		let mut n = PageNav::new(3, false);
		assert!(!n.can_prev() && n.can_next());
		assert!(n.next() && n.next());
		assert_eq!(n.cur, 2);
		assert!(!n.next());
		assert!(n.prev() && n.prev() && !n.prev());
		assert_eq!(n.cur, 0);
	}

	#[test]
	fn spreads_step_by_two_and_end_on_a_single() {
		let mut n = PageNav::new(5, true);
		assert_eq!(n.visible(), (0, Some(1)));
		assert_eq!(n.label(), "1-2 / 5");
		n.next();
		assert_eq!(n.visible(), (2, Some(3)));
		n.next();
		assert_eq!(n.visible(), (4, None));
		assert_eq!(n.label(), "5 / 5");
		assert!(!n.next());
		n.prev();
		assert_eq!(n.cur, 2);
	}

	#[test]
	fn one_page_items_have_no_label_or_turns() {
		let mut n = PageNav::new(1, true);
		assert!(!n.spread && !n.next() && !n.prev());
		assert_eq!(n.label(), "");
		assert_eq!(PageNav::new(0, false).count, 1);
	}

	#[test]
	fn even_spread_has_no_dangling_page() {
		let mut n = PageNav::new(4, true);
		n.next();
		assert_eq!(n.visible(), (2, Some(3)));
		assert!(!n.can_next());
	}
}
