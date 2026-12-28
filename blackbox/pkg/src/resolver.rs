//! Dependency resolution.
//!
//! Depth-first search with backtracking over candidate packages. An installed
//! package that satisfies a requirement is preferred, then the highest-priority
//! repository, then the newest version.
use crate::format::Info;
use blackbox_core::version::{compare, Dep};
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[derive(Clone, Debug)]
pub struct Candidate { pub info: Info, pub priority: i32, pub source: Source }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source { Installed, Repo(usize, usize), Local(usize) }

#[derive(Default)]
pub struct Universe { all: Vec<Candidate>, by_name: HashMap<String, Vec<usize>>, by_provide: HashMap<String, Vec<usize>> }

pub type Selection = BTreeMap<String, usize>;

impl Universe {
    pub fn add(&mut self, c: Candidate) {
        let i = self.all.len();
        self.by_name.entry(c.info.name.clone()).or_default().push(i);
        for p in &c.info.provides { self.by_provide.entry(Dep::parse(p).name).or_default().push(i); }
        self.all.push(c);
    }
    pub fn get(&self, i: usize) -> &Candidate { &self.all[i] }

    fn satisfies(&self, i: usize, d: &Dep) -> bool {
        let p = &self.all[i].info;
        (p.name == d.name && d.accepts(&p.version))
            || p.provides.iter().map(|x| Dep::parse(x)).any(|x| x.name == d.name && match (&d.constraint, &x.constraint) {
                (None, _) => true,
                (Some(_), Some((_, v))) => d.accepts(v),
                (Some(_), None) => false,
            })
    }
    fn candidates(&self, d: &Dep) -> Vec<usize> {
        let mut v: Vec<usize> = self.by_name.get(&d.name).into_iter().chain(self.by_provide.get(&d.name)).flatten().copied().filter(|i| self.satisfies(*i, d)).collect();
        v.sort_unstable();
        v.dedup();
        v
    }
    fn conflict(&self, a: usize, b: usize) -> bool {
        a != b && [(a, b), (b, a)].iter().any(|(x, y)| self.all[*x].info.conflicts.iter().any(|c| self.satisfies(*y, &Dep::parse(c))))
    }

    /// Newest replacement for an installed package, following `replaces`.
    pub fn best_upgrade(&self, name: &str) -> Option<usize> {
        self.all.iter().enumerate().filter(|(_, c)| c.source != Source::Installed && (c.info.name == name || c.info.replaces.iter().any(|r| r == name)))
            .max_by(|(_, a), (_, b)| a.priority.cmp(&b.priority).then_with(|| compare(&a.info.version, &b.info.version))).map(|(i, _)| i)
    }
}

pub struct Request {
    /// Requirements the user asked for.
    pub want: Vec<Dep>,
    /// Exact candidates that must be used (upgrades, local files).
    pub pinned: Vec<usize>,
    /// Installed packages that must not remain.
    pub remove: BTreeSet<String>,
}

/// Work out the complete set of packages that should be installed afterwards.
pub fn resolve(u: &Universe, installed: &BTreeSet<String>, rq: &Request) -> Result<Selection, String> {
    let mut sel = Selection::new();
    let mut replaced = BTreeSet::new();
    for i in &rq.pinned {
        let c = &u.all[*i];
        replaced.extend(c.info.replaces.iter().filter(|r| **r != c.info.name).cloned());
        sel.insert(c.info.name.clone(), *i);
    }
    // Everything installed stays unless something says otherwise.
    for (i, c) in u.all.iter().enumerate() {
        if c.source == Source::Installed && installed.contains(&c.info.name) && !rq.remove.contains(&c.info.name) && !replaced.contains(&c.info.name) {
            sel.entry(c.info.name.clone()).or_insert(i);
        }
    }
    let mut todo: Vec<(Dep, String)> = rq.want.iter().rev().map(|d| (d.clone(), String::new())).collect();
    for i in sel.values() { todo.extend(u.all[*i].info.depends.iter().map(|d| (Dep::parse(d), u.all[*i].info.name.clone()))); }
    // Requested packages are resolved first so their versions win.
    todo.rotate_left(rq.want.len());
    let mut s = Search { u, rq, steps: 0, error: None };
    match s.go(sel, todo) {
        Some(sel) => Ok(sel),
        None => Err(s.error.unwrap_or_else(|| "no combination of packages satisfies the request".into())),
    }
}

struct Search<'a> { u: &'a Universe, rq: &'a Request, steps: u32, error: Option<String> }

impl Search<'_> {
    fn fail(&mut self, m: String) { self.error.get_or_insert(m); }

    fn go(&mut self, sel: Selection, mut todo: Vec<(Dep, String)>) -> Option<Selection> {
        while let Some((d, by)) = todo.pop() {
            // A package dropped while searching no longer needs anything.
            if !by.is_empty() && !sel.contains_key(&by) { continue; }
            if sel.values().any(|i| self.u.satisfies(*i, &d)) { continue; }
            self.steps += 1;
            if self.steps > 200_000 { self.fail("the request is too complex to resolve".into()); return None; }
            let mut c = self.u.candidates(&d);
            c.retain(|i| !self.rq.remove.contains(&self.u.all[*i].info.name));
            c.sort_by(|a, b| {
                let (a, b) = (&self.u.all[*a], &self.u.all[*b]);
                (b.info.name == d.name).cmp(&(a.info.name == d.name))
                    .then((b.source == Source::Installed).cmp(&(a.source == Source::Installed)))
                    .then(b.priority.cmp(&a.priority))
                    .then_with(|| if a.info.name == b.info.name { compare(&b.info.version, &a.info.version) } else { a.info.name.cmp(&b.info.name) })
            });
            if c.is_empty() {
                let gone = self.u.candidates(&d).into_iter().map(|i| &self.u.all[i].info.name).find(|n| self.rq.remove.contains(*n)).cloned();
                self.fail(match (gone, by.is_empty()) {
                    (Some(n), false) => format!("{n} is still needed by {by}"),
                    (_, true) => format!("no package provides {d}"),
                    (_, false) => format!("no package provides {d}, needed by {by}"),
                });
                return None;
            }
            for i in c {
                let info = &self.u.all[i].info;
                if self.rq.pinned.iter().any(|p| self.u.all[*p].info.name == info.name && *p != i) { self.fail(format!("{} conflicts with {} {}", d, info.name, info.version)); continue; }
                if let Some(x) = sel.iter().find(|(n, j)| **n != info.name && self.u.conflict(i, **j) && !info.replaces.contains(n)) { self.fail(format!("{} cannot be installed together with {}", info.name, x.0)); continue; }
                let mut s2 = sel.clone();
                for r in &info.replaces { if *r != info.name { s2.remove(r); } }
                s2.insert(info.name.clone(), i);
                let mut t2 = todo.clone();
                t2.extend(info.depends.iter().map(|x| (Dep::parse(x), info.name.clone())));
                // Swapping a version can break packages that relied on the old one.
                if sel.contains_key(&info.name) { for j in s2.values() { t2.extend(self.u.all[*j].info.depends.iter().map(|x| (Dep::parse(x), self.u.all[*j].info.name.clone()))); } }
                if let Some(r) = self.go(s2, t2) { return Some(r); }
            }
            return None;
        }
        // Final check for conflicts among pinned and installed packages.
        let v: Vec<_> = sel.values().copied().collect();
        for (k, a) in v.iter().enumerate() {
            if self.u.all[*a].info.conflicts.is_empty() { continue; }
            for (m, b) in v.iter().enumerate() {
                if k != m && self.u.all[*a].info.conflicts.iter().any(|c| self.u.satisfies(*b, &Dep::parse(c))) {
                    self.fail(format!("{} conflicts with {}", self.u.all[*a].info.name, self.u.all[*b].info.name));
                    return None;
                }
            }
        }
        Some(sel)
    }
}

/// Packages pulled in as dependencies that nothing needs any more.
pub fn orphans(u: &Universe, sel: &Selection, explicit: &BTreeSet<String>) -> BTreeSet<String> {
    let mut keep = BTreeSet::new();
    let mut todo: Vec<&String> = sel.keys().filter(|n| explicit.contains(*n)).collect();
    // Index providers once; this runs over whole systems.
    let mut prov: HashMap<String, Vec<&String>> = HashMap::new();
    for (n, i) in sel { for p in &u.all[*i].info.provides { prov.entry(Dep::parse(p).name).or_default().push(n); } }
    while let Some(n) = todo.pop() {
        if !keep.insert(n.clone()) { continue; }
        for d in &u.all[sel[n]].info.depends {
            let d = Dep::parse(d);
            if let Some((k, _)) = sel.get_key_value(&d.name) { todo.push(k); }
            if let Some(v) = prov.get(&d.name) { todo.extend(v.iter().copied()); }
        }
    }
    sel.keys().filter(|n| !keep.contains(*n)).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(n: &str, v: &str, dep: &[&str], prov: &[&str], conf: &[&str], src: Source) -> Candidate {
        let s = |x: &[&str]| x.iter().map(|y| y.to_string()).collect();
        Candidate { info: Info { name: n.into(), version: v.into(), depends: s(dep), provides: s(prov), conflicts: s(conf), ..Default::default() }, priority: 0, source: src }
    }
    fn uni(v: Vec<Candidate>) -> (Universe, BTreeSet<String>) {
        let inst = v.iter().filter(|c| c.source == Source::Installed).map(|c| c.info.name.clone()).collect();
        let mut u = Universe::default();
        for c in v { u.add(c); }
        (u, inst)
    }
    const R: Source = Source::Repo(0, 0);
    const I: Source = Source::Installed;
    fn want(s: &[&str]) -> Request { Request { want: s.iter().map(|x| Dep::parse(x)).collect(), pinned: vec![], remove: BTreeSet::new() } }
    fn show(u: &Universe, s: &Selection) -> Vec<String> { s.values().map(|i| format!("{}-{}", u.get(*i).info.name, u.get(*i).info.version)).collect() }

    #[test]
    fn pulls_in_dependencies_and_libraries() {
        let (u, i) = uni(vec![p("app", "1", &["so:libz.so.1", "data"], &[], &[], R), p("zlib", "1.3", &[], &["so:libz.so.1"], &[], R), p("data", "1", &[], &[], &[], R), p("data", "2", &[], &[], &[], R)]);
        assert_eq!(show(&u, &resolve(&u, &i, &want(&["app"])).unwrap()), ["app-1", "data-2", "zlib-1.3"]);
    }
    #[test]
    fn backtracks() {
        // The newest "a" needs an unavailable library, so the older one must be chosen.
        let (u, i) = uni(vec![p("a", "2", &["missing"], &[], &[], R), p("a", "1", &["b"], &[], &[], R), p("b", "1", &[], &[], &[], R)]);
        assert_eq!(show(&u, &resolve(&u, &i, &want(&["a"])).unwrap()), ["a-1", "b-1"]);
    }
    #[test]
    fn explains_failure() {
        let (u, i) = uni(vec![p("a", "1", &["ghost >= 2"], &[], &[], R)]);
        assert_eq!(resolve(&u, &i, &want(&["a"])).unwrap_err(), "no package provides ghost >= 2, needed by a");
    }
    #[test]
    fn refuses_conflicts_and_removals() {
        let (u, i) = uni(vec![p("x", "1", &[], &[], &["y"], R), p("y", "1", &[], &[], &[], I)]);
        assert!(resolve(&u, &i, &want(&["x"])).unwrap_err().contains("cannot be installed together with y"));
        let (u, i) = uni(vec![p("lib", "1", &[], &[], &[], I), p("app", "1", &["lib"], &[], &[], I)]);
        let rq = Request { want: vec![], pinned: vec![], remove: ["lib".to_string()].into() };
        assert_eq!(resolve(&u, &i, &rq).unwrap_err(), "lib is still needed by app");
    }
    #[test]
    fn upgrade_keeps_dependants_working() {
        // lib 2 drops the soname that app 1 needs; app 2 uses the new one.
        let (u, i) = uni(vec![p("lib", "1", &[], &["so:l.1"], &[], I), p("app", "1", &["so:l.1"], &[], &[], I), p("lib", "2", &[], &["so:l.2"], &[], R), p("app", "2", &["so:l.2"], &[], &[], R)]);
        let pin = |n: &[&str]| Request { want: vec![], pinned: n.iter().map(|x| u.best_upgrade(x).unwrap()).collect(), remove: BTreeSet::new() };
        assert_eq!(show(&u, &resolve(&u, &i, &pin(&["lib", "app"])).unwrap()), ["app-2", "lib-2"]);
        assert!(resolve(&u, &i, &pin(&["lib"])).is_err());
    }
    #[test]
    fn finds_orphans() {
        let (u, i) = uni(vec![p("app", "1", &["so:l"], &[], &[], I), p("lib", "1", &[], &["so:l"], &[], I), p("old", "1", &[], &[], &[], I)]);
        let s = resolve(&u, &i, &want(&[])).unwrap();
        assert_eq!(orphans(&u, &s, &["app".to_string()].into()), ["old".to_string()].into());
    }
}
