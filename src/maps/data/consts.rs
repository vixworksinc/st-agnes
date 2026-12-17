//! Named numbers for map files. RON has no variables, so a pass over the text runs
//! before it is parsed:
//!
//! ```text
//! //@from consts.ron              pull in the constants of another file (path relative to this one)
//! //@const LEVEL = 4.95           define one (meters, degrees: any number)
//! //@const HALF = LEVEL / 2       later ones may use earlier ones; a trailing // comment is fine
//!
//! Wall(min: (0, $LEVEL, 0), max: (1, $(LEVEL * 2 - 0.35), 3), mat: "raw")
//! ```
//!
//! `$NAME` and `$(expression)` are replaced by the number before RON sees the text; the
//! expression takes `+ - * /`, unary minus, parentheses, numbers and constants. Lines stay
//! where they are, so syntax errors still name the right line. A file sees the constants it
//! defines and those of the files it `@from`s (and theirs); nothing leaks to other files.

use std::collections::HashMap;

use super::parse::{join, Source};

/// Replace every `$NAME` and `$(expr)` in `text` (the text of `file`). Errors say what and where.
pub fn expand(
	source: &dyn Source,
	file: &str,
	text: &str
) -> Result<String, String> {
	if !text.contains('$') && !text.contains("//@") {
		return Ok(text.to_string());
	}
	let mut vars = HashMap::new();
	let mut seen = vec![file.to_string()];
	collect(source, file, text, &mut vars, &mut seen, 0)?;
	let mut out = String::with_capacity(text.len());
	for (n, line) in text.lines().enumerate() {
		if line.trim_start().starts_with("//@") {
			out.push_str("//");
		} else {
			out.push_str(&substitute(line, &vars).map_err(|e| format!("line {}: {e}", n + 1))?);
		}
		out.push('\n');
	}
	Ok(out)
}

fn collect(
	source: &dyn Source,
	file: &str,
	text: &str,
	vars: &mut HashMap<String, f64>,
	seen: &mut Vec<String>,
	depth: u32
) -> Result<(), String> {
	if depth > 8 {
		return Err(format!("{file}: //@from nested deeper than 8 files"));
	}
	for (n, line) in text.lines().enumerate() {
		let Some(rest) = line.trim_start().strip_prefix("//@") else {
			continue;
		};
		let at = |m: String| format!("{file}: line {}: {m}", n + 1);
		if let Some(path) = rest.strip_prefix("from ") {
			let target = join(file, path.trim());
			if seen.contains(&target) {
				continue;
			}
			seen.push(target.clone());
			let body = source
				.read(&target)
				.map_err(|e| at(format!("cannot read {target:?}: {e}")))?;
			collect(source, &target, &body, vars, seen, depth + 1)?;
		} else if let Some(def) = rest.strip_prefix("const ") {
			let (name, expr) = def
				.split_once('=')
				.ok_or_else(|| at("expected `//@const NAME = value`".into()))?;
			let name = name.trim();
			if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
				return Err(at(format!("bad constant name {name:?}")));
			}
			let expr = expr.split("//").next().unwrap_or("");
			let value = eval(expr, vars).map_err(at)?;
			vars.insert(name.to_string(), value);
		} else {
			return Err(at(format!(
				"unknown directive `//@{}`",
				rest.split_whitespace().next().unwrap_or("")
			)));
		}
	}
	Ok(())
}

fn substitute(
	line: &str,
	vars: &HashMap<String, f64>
) -> Result<String, String> {
	let mut out = String::with_capacity(line.len());
	let mut rest = line;
	while let Some(i) = rest.find('$') {
		out.push_str(&rest[..i]);
		let tail = &rest[i + 1..];
		let (expr, after) = if let Some(inner) = tail.strip_prefix('(') {
			let mut depth = 1;
			let mut end = None;
			for (j, c) in inner.char_indices() {
				match c {
					'(' => depth += 1,
					')' => {
						depth -= 1;
						if depth == 0 {
							end = Some(j);
							break;
						}
					}
					_ => {}
				}
			}
			let end = end.ok_or("unclosed `$(`")?;
			(&inner[..end], &inner[end + 1..])
		} else {
			let len = tail
				.char_indices()
				.find(|(_, c)| !(c.is_alphanumeric() || *c == '_'))
				.map(|(j, _)| j)
				.unwrap_or(tail.len());
			(&tail[..len], &tail[len..])
		};
		out.push_str(&number(eval(expr, vars)?));
		rest = after;
	}
	out.push_str(rest);
	Ok(out)
}

/// A number the way RON reads it, without noise digits.
fn number(v: f64) -> String {
	let s = format!("{:.6}", (v * 1e6).round() / 1e6);
	let s = s.trim_end_matches('0').trim_end_matches('.');
	if s.is_empty() || s == "-0" {
		"0".into()
	} else {
		s.to_string()
	}
}

/// `+ - * /`, unary minus, parentheses, numbers and constants.
pub fn eval(
	expr: &str,
	vars: &HashMap<String, f64>
) -> Result<f64, String> {
	let mut p = Parser {
		s: expr.as_bytes(),
		i: 0,
		vars
	};
	let v = p.sum()?;
	p.skip();
	if p.i < p.s.len() {
		return Err(format!("unexpected {:?} in `{}`", p.s[p.i] as char, expr.trim()));
	}
	Ok(v)
}

struct Parser<'a> {
	s:    &'a [u8],
	i:    usize,
	vars: &'a HashMap<String, f64>
}

impl Parser<'_> {
	fn skip(&mut self) {
		while self.i < self.s.len() && self.s[self.i].is_ascii_whitespace() {
			self.i += 1;
		}
	}

	fn eat(
		&mut self,
		c: u8
	) -> bool {
		self.skip();
		if self.s.get(self.i) == Some(&c) {
			self.i += 1;
			true
		} else {
			false
		}
	}

	fn sum(&mut self) -> Result<f64, String> {
		let mut v = self.product()?;
		loop {
			if self.eat(b'+') {
				v += self.product()?;
			} else if self.eat(b'-') {
				v -= self.product()?;
			} else {
				return Ok(v);
			}
		}
	}

	fn product(&mut self) -> Result<f64, String> {
		let mut v = self.atom()?;
		loop {
			if self.eat(b'*') {
				v *= self.atom()?;
			} else if self.eat(b'/') {
				let d = self.atom()?;
				if d == 0.0 {
					return Err("division by zero".into());
				}
				v /= d;
			} else {
				return Ok(v);
			}
		}
	}

	fn atom(&mut self) -> Result<f64, String> {
		if self.eat(b'-') {
			return Ok(-self.atom()?);
		}
		if self.eat(b'(') {
			let v = self.sum()?;
			return if self.eat(b')') {
				Ok(v)
			} else {
				Err("missing `)`".into())
			};
		}
		self.skip();
		let start = self.i;
		while self.i < self.s.len() && (self.s[self.i].is_ascii_alphanumeric() || matches!(self.s[self.i], b'.' | b'_'))
		{
			self.i += 1;
		}
		let word = std::str::from_utf8(&self.s[start..self.i]).unwrap_or("");
		if word.is_empty() {
			return Err("expected a number or constant".into());
		}
		if word.as_bytes()[0].is_ascii_digit() || word.starts_with('.') {
			word.parse().map_err(|_| format!("bad number {word:?}"))
		} else {
			self.vars
				.get(word)
				.copied()
				.ok_or_else(|| format!("unknown constant {word:?}"))
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::maps::data::parse::MemSource;

	fn mem(files: &[(&str, &str)]) -> MemSource {
		MemSource(files.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect())
	}

	#[test]
	fn substitutes_names_and_expressions() {
		let src = mem(&[]);
		let text = "//@const A = 4.95 // storey\n//@const B = A * 2 - 0.35\nx: ($A, $(B / 2), $(-A), $B)\n";
		let out = expand(&src, "a.ron", text).unwrap();
		assert!(out.contains("x: (4.95, 4.775, -4.95, 9.55)"), "{out}");
		assert_eq!(out.lines().count(), 3, "line numbers survive");
	}

	#[test]
	fn constants_come_from_other_files_and_do_not_leak() {
		let src = mem(&[("d/c.ron", "//@const K = 3\n()"), ("d/other.ron", "(x: $K)")]);
		let ok = expand(&src, "d/a.ron", "//@from c.ron\n(x: $K)").unwrap();
		assert!(ok.contains("(x: 3)"));
		let e = expand(&src, "d/other.ron", "(x: $K)").unwrap_err();
		assert!(e.contains("unknown constant \"K\""), "{e}");
	}

	#[test]
	fn mistakes_are_named() {
		let src = mem(&[]);
		assert!(expand(&src, "a.ron", "//@const A 4\n").unwrap_err().contains("line 1"));
		assert!(expand(&src, "a.ron", "(x: $(1 +))").unwrap_err().contains("line 1"));
		assert!(expand(&src, "a.ron", "\n(x: $(1/0))").unwrap_err().contains("line 2"));
		assert!(expand(&src, "a.ron", "//@frm x\n")
			.unwrap_err()
			.contains("unknown directive"));
		assert!(expand(&src, "a.ron", "//@from gone.ron\n")
			.unwrap_err()
			.contains("cannot read"));
	}

	#[test]
	fn plain_text_is_left_alone() {
		assert_eq!(expand(&mem(&[]), "a.ron", "(items: [])").unwrap(), "(items: [])");
	}
}
