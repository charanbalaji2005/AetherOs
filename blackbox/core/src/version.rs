//! Version ordering and dependency expressions.
use std::cmp::Ordering;
use std::fmt;

/// Compare two `version-release` strings. Digits compare numerically, letters
/// alphabetically, `~` sorts before everything (pre-releases) and a longer
/// version wins when one is a prefix of the other.
pub fn compare(a: &str, b: &str) -> Ordering {
    let (av, ar) = split_release(a);
    let (bv, br) = split_release(b);
    segments(av, bv).then_with(|| match (ar, br) {
        (Some(x), Some(y)) => segments(x, y),
        _ => Ordering::Equal, // a constraint without a release matches any release
    })
}

fn split_release(v: &str) -> (&str, Option<&str>) {
    match v.rsplit_once('-') {
        Some((v, r)) if r.chars().all(|c| c.is_ascii_digit()) && !r.is_empty() => (v, Some(r)),
        _ => (v, None),
    }
}

fn segments(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.as_bytes(), b.as_bytes());
    let sep = |c: &u8| !c.is_ascii_alphanumeric() && *c != b'~';
    loop {
        a = &a[a.iter().position(|c| !sep(c)).unwrap_or(a.len())..];
        b = &b[b.iter().position(|c| !sep(c)).unwrap_or(b.len())..];
        match (a.first() == Some(&b'~'), b.first() == Some(&b'~')) {
            (true, true) => {
                (a, b) = (&a[1..], &b[1..]);
                continue;
            }
            (true, false) => return Ordering::Less,
            (false, true) => return Ordering::Greater,
            _ => {}
        }
        match (a.is_empty(), b.is_empty()) {
            (true, true) => return Ordering::Equal,
            // "1.0rc1" is older than "1.0"; "1.0.1" is newer.
            (true, false) => return if b[0].is_ascii_alphabetic() { Ordering::Greater } else { Ordering::Less },
            (false, true) => return if a[0].is_ascii_alphabetic() { Ordering::Less } else { Ordering::Greater },
            _ => {}
        }
        let digits = a[0].is_ascii_digit();
        if digits != b[0].is_ascii_digit() {
            return if digits { Ordering::Greater } else { Ordering::Less };
        }
        let run = |s: &[u8]| {
            s.iter()
                .position(|c| !c.is_ascii_alphanumeric() || c.is_ascii_digit() != digits)
                .unwrap_or(s.len())
        };
        let (x, y) = (&a[..run(a)], &b[..run(b)]);
        (a, b) = (&a[x.len()..], &b[y.len()..]);
        let ord = if digits {
            let trim = |s: &'_ [u8]| s.iter().position(|c| *c != b'0').unwrap_or(s.len());
            let (x, y) = (&x[trim(x)..], &y[trim(y)..]);
            x.len().cmp(&y.len()).then_with(|| x.cmp(y))
        } else {
            x.cmp(y)
        };
        if ord != Ordering::Equal {
            return ord;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Op { Lt, Le, Eq, Ge, Gt }

/// `name`, or `name >= version`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Dep {
    pub name: String,
    pub constraint: Option<(Op, String)>,
}

impl Dep {
    pub fn parse(s: &str) -> Dep {
        let mut it = s.split_whitespace();
        let name = it.next().unwrap_or_default().to_string();
        let op = match it.next() {
            Some("<") => Some(Op::Lt),
            Some("<=") => Some(Op::Le),
            Some("=") => Some(Op::Eq),
            Some(">=") => Some(Op::Ge),
            Some(">") => Some(Op::Gt),
            _ => None,
        };
        Dep { name, constraint: op.zip(it.next().map(str::to_string)) }
    }

    pub fn accepts(&self, version: &str) -> bool {
        let Some((op, want)) = &self.constraint else { return true };
        let o = compare(version, want);
        match op {
            Op::Lt => o == Ordering::Less,
            Op::Le => o != Ordering::Greater,
            Op::Eq => o == Ordering::Equal,
            Op::Ge => o != Ordering::Less,
            Op::Gt => o == Ordering::Greater,
        }
    }
}

impl fmt::Display for Dep {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.name)?;
        if let Some((op, v)) = &self.constraint {
            let op = match op { Op::Lt => "<", Op::Le => "<=", Op::Eq => "=", Op::Ge => ">=", Op::Gt => ">" };
            write!(f, " {op} {v}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ordering() {
        let less = [("1.9", "1.10"), ("1.0", "1.0.1"), ("1.0~rc1", "1.0"), ("1.0rc1", "1.0"), ("2.0-1", "2.0-2"),
                    ("1.0-9", "1.0-10"), ("2026a", "2026b"), ("9p1", "9p2"), ("0.9", "1.0~beta"), ("1.0a", "1.0.1")];
        for (a, b) in less {
            assert_eq!(compare(a, b), Ordering::Less, "{a} < {b}");
            assert_eq!(compare(b, a), Ordering::Greater, "{b} > {a}");
        }
        for (a, b) in [("1.0", "1.0"), ("1.00", "1.0"), ("1.0", "1.0-5"), ("1_0", "1.0")] {
            assert_eq!(compare(a, b), Ordering::Equal, "{a} = {b}");
        }
    }
    #[test]
    fn constraints() {
        assert!(Dep::parse("glibc >= 2.40").accepts("2.43-1"));
        assert!(!Dep::parse("glibc < 2.40").accepts("2.43-1"));
        assert!(Dep::parse("so:libc.so.6").accepts("anything"));
        assert!(!Dep::parse("foo = 1.0-1").accepts("1.0-2"));
        assert_eq!(Dep::parse("foo >= 1.0").to_string(), "foo >= 1.0");
    }
}
