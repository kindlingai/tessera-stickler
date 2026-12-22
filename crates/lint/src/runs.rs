//! Runs of lines whose shapes repeat in too many places.

use std::collections::{BTreeSet, HashMap, HashSet};

use crate::files::{Source, spec_places};
use crate::{LIMITS, Violation};
use stickler_shape::{mod_items, shape};

/// Shapes longer than this count as code.
const SUBSTANTIVE: usize = 3;

/// One file's non-blank lines, as shapes with their line numbers.
struct Shaped<'a> {
    src: &'a Source,
    ext: &'a str,
    line: Vec<usize>,
    shape: Vec<String>,
    hash: Vec<u64>,
    /// Lines of `mod x;`, when the check skips them.
    decl: Vec<bool>,
}

fn hash_str(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn hash_run(hashes: &[u64]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &x in hashes {
        h ^= x;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn shaped(src: &Source, skip_mods: bool) -> Shaped<'_> {
    let decl = skip_mods.then(|| mod_items(&src.path, &src.text));
    let mut out = Shaped {
        src,
        ext: src.path.rsplit_once('.').map_or("", |(_, e)| e),
        line: Vec::new(),
        shape: Vec::new(),
        hash: Vec::new(),
        decl: Vec::new(),
    };
    let mut fields = false;
    for (i, l) in src.text.lines().enumerate() {
        let t = l.trim();
        if t.is_empty() {
            continue;
        }
        fields &= !t.starts_with('}');
        out.line.push(i + 1);
        out.decl.push(decl.as_ref().is_some_and(|d| d[i]));
        let s = if fields { named(t) } else { shape(t) };
        out.hash.push(hash_str(&s));
        out.shape.push(s);
        fields |= t.ends_with('{') && (t.starts_with("struct ") || t.contains(" struct "));
    }
    out
}

/// A struct field keeps its name. Its type collapses.
fn named(line: &str) -> String {
    match line.split_once(':') {
        Some((name, ty)) if !ty.starts_with(':') && !line.starts_with(['/', '#']) => {
            format!("{name}:{}", shape(ty))
        }
        _ => shape(line),
    }
}

/// False for field lists, tables, braces and `mod x;` lists.
fn worth(run: &[String], decl: &[bool]) -> bool {
    let lines = run.iter().zip(decl);
    let code = lines.filter(|(s, d)| s.len() > SUBSTANTIVE && !**d).count();
    let repeats = run.windows(2).filter(|w| w[0] == w[1]).count();
    code * 2 >= run.len() && repeats * 2 < run.len()
}

/// Places by file and start. Overlaps in one file drop.
type Places = Vec<(usize, usize)>;
/// Runs grouped by extension and window hash.
type Buckets<'a> = HashMap<(&'a str, u64), Vec<(&'a [String], Places)>>;

fn places<'a>(
    files: &'a [Shaped<'a>],
    len: usize,
    touched: Option<&BTreeSet<String>>,
) -> Vec<Places> {
    let wanted: Option<HashSet<(&'a str, u64)>> = touched.map(|set| {
        let mut keys = HashSet::new();
        for file in files.iter().filter(|f| set.contains(&f.src.path)) {
            for s in 0..file.shape.len().saturating_sub(len - 1) {
                if worth(&file.shape[s..s + len], &file.decl[s..s + len]) {
                    keys.insert((file.ext, hash_run(&file.hash[s..s + len])));
                }
            }
        }
        keys
    });
    if wanted.as_ref().is_some_and(HashSet::is_empty) {
        return Vec::new();
    }
    let mut found = Buckets::new();
    for (f, file) in files.iter().enumerate() {
        for s in 0..file.shape.len().saturating_sub(len - 1) {
            let h = hash_run(&file.hash[s..s + len]);
            if wanted.as_ref().is_some_and(|w| !w.contains(&(file.ext, h))) {
                continue;
            }
            let run = &file.shape[s..s + len];
            if !worth(run, &file.decl[s..s + len]) {
                continue;
            }
            let bucket = found.entry((file.ext, h)).or_default();
            let at = match bucket.iter_mut().find(|(r, _)| *r == run) {
                Some((_, p)) => p,
                None => {
                    bucket.push((run, Vec::new()));
                    &mut bucket.last_mut().expect("pushed").1
                }
            };
            if at.last().is_none_or(|&(lf, ls)| lf != f || s >= ls + len) {
                at.push((f, s));
            }
        }
    }
    found
        .into_values()
        .flatten()
        .map(|(_, places)| places)
        .collect()
}

/// Reported regions: file, start and length.
type Done = Vec<(usize, usize, usize)>;

/// Longest steps go first. Each region reports once.
pub fn check(
    sources: &[Source],
    touched: Option<&BTreeSet<String>>,
    skip_mods: bool,
    out: &mut Vec<Violation>,
) {
    let exts: Option<HashSet<&str>> = touched.map(|set| {
        set.iter()
            .map(|p| p.rsplit_once('.').map_or("", |(_, e)| e))
            .collect()
    });
    // Both sides of a merge conflict match.
    let resolved = sources.iter().filter(|s| {
        let ext = s.path.rsplit_once('.').map_or("", |(_, e)| e);
        exts.as_ref().is_none_or(|e| e.contains(ext)) && stickler_shape::conflict(&s.text).is_none()
    });
    let files: Vec<Shaped> = resolved.map(|s| shaped(s, skip_mods)).collect();
    let mut steps = LIMITS.shape_steps.clone();
    steps.sort_by(|a, b| b.cmp(a));
    let mut done = Done::new();
    for (len, max) in steps {
        step(&files, len, max, touched, &mut done, out);
    }
}

fn step(
    files: &[Shaped],
    len: usize,
    max: usize,
    touched: Option<&BTreeSet<String>>,
    done: &mut Done,
    out: &mut Vec<Violation>,
) {
    let path = |&(f, _): &(usize, usize)| files[f].src.path.as_str();
    let mut hits: Vec<Places> = places(files, len, touched)
        .into_iter()
        .filter(|p| spec_places(&LIMITS.spec_paths, p.iter().map(path)) > max)
        .collect();
    hits.sort();
    for p in hits {
        // Shifted runs of one repeat: report the first only.
        let (f, s) = p[0];
        let near = |&(df, ds, dl): &(usize, usize, usize)| df == f && s < ds + dl && ds < s + len;
        if done.iter().any(near) {
            continue;
        }
        done.push((f, s, len));
        let at = |&(f, s): &(usize, usize)| format!("{}:{}", files[f].src.path, files[f].line[s]);
        let others: Vec<String> = p[1..].iter().map(at).collect();
        let msg = format!(
            "{len} lines share a shape with {} other places (max {max} in all): {}",
            others.len(),
            others.join(", ")
        );
        out.push(files[f].src.violation(files[f].line[s], "shape-runs", msg));
    }
}
