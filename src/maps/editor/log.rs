//! The visible list of edits ("Moved Wall", "Deleted Solid") that sits beside the undo stack.

#[derive(Debug, Default)]
pub struct HistoryLog {
	done:   Vec<String>,
	undone: Vec<String>
}

impl HistoryLog {
	pub fn push(
		&mut self,
		what: impl Into<String>
	) {
		self.done.push(what.into());
		self.undone.clear();
	}

	pub fn undo(&mut self) -> Option<String> {
		let w = self.done.pop()?;
		self.undone.push(w.clone());
		Some(w)
	}

	pub fn redo(&mut self) -> Option<String> {
		let w = self.undone.pop()?;
		self.done.push(w.clone());
		Some(w)
	}

	pub fn clear(&mut self) {
		self.done.clear();
		self.undone.clear();
	}

	pub fn len(&self) -> usize {
		self.done.len()
	}

	pub fn depth(&self) -> (usize, usize) {
		(self.done.len(), self.undone.len())
	}

	/// Forget entries after the first `n` without adding any.
	pub fn truncate(
		&mut self,
		n: usize
	) {
		self.done.truncate(n);
	}

	/// Fold everything after the first `n` entries into one.
	pub fn fold_after(
		&mut self,
		n: usize,
		what: impl Into<String>
	) {
		if self.done.len() > n {
			self.done.truncate(n);
			self.push(what);
		}
	}

	/// Oldest first: (text, still applied).
	pub fn entries(&self) -> Vec<(String, bool)> {
		self.done
			.iter()
			.map(|s| (s.clone(), true))
			.chain(self.undone.iter().rev().map(|s| (s.clone(), false)))
			.collect()
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn entries_show_what_is_applied_and_what_can_come_back() {
		let mut l = HistoryLog::default();
		l.push("a");
		l.push("b");
		l.push("c");
		l.undo();
		assert_eq!(
			l.entries(),
			[("a".into(), true), ("b".into(), true), ("c".into(), false)]
		);
		l.push("d");
		assert_eq!(l.depth(), (3, 0));
	}

	#[test]
	fn a_drag_folds_into_one_entry() {
		let mut l = HistoryLog::default();
		l.push("x");
		let mark = l.len();
		for _ in 0..5 {
			l.push("moved");
		}
		l.fold_after(mark, "Moved Wall");
		assert_eq!(l.entries(), [("x".into(), true), ("Moved Wall".into(), true)]);
	}
}
