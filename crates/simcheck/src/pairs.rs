//! Window pairs whose embeddings are too close.

use crate::windows::{Window, overlap};
use anyhow::Result;
use rayon::prelude::*;
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

/// Two files' closest window pair, and how many pairs pass.
pub struct Hit {
    pub a: usize,
    pub b: usize,
    pub score: f32,
    pub count: usize,
}

/// File pairs allowed to hold near-copies, in either order.
#[derive(Deserialize)]
pub struct Allow {
    pairs: Vec<(String, String)>,
    /// Globs of files that may hold copies of each other.
    #[serde(skip)]
    spec: Vec<String>,
}

impl Allow {
    pub fn parse(text: &str) -> Result<Allow> {
        Ok(toml::from_str(text)?)
    }

    /// Also allows copies between two files `globs` match.
    pub fn with_spec(self, globs: Vec<String>) -> Allow {
        Allow {
            spec: globs,
            ..self
        }
    }

    /// Each allow pair's index, by the ids of its two files in either order.
    fn by_ids(&self, wins: &[Window], file: &[usize]) -> HashMap<(usize, usize), usize> {
        let mut id: HashMap<&str, usize> = HashMap::new();
        for (w, f) in wins.iter().zip(file) {
            id.insert(w.path.as_str(), *f);
        }
        let mut out = HashMap::new();
        for (p, (a, b)) in self.pairs.iter().enumerate() {
            if let (Some(&x), Some(&y)) = (id.get(a.as_str()), id.get(b.as_str())) {
                out.insert((x, y), p);
                out.insert((y, x), p);
            }
        }
        out
    }

    /// Pairs that allowed nothing, given which ones did.
    pub fn stale(&self, used: &[bool]) -> Vec<&(String, String)> {
        self.pairs
            .iter()
            .zip(used)
            .filter(|(_, u)| !**u)
            .map(|(p, _)| p)
            .collect()
    }
}

/// Separate sums in `dot` let the compiler vectorize.
const LANES: usize = 8;

fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut sums = [0.0f32; LANES];
    let ((ca, ra), (cb, rb)) = (a.as_chunks::<LANES>(), b.as_chunks::<LANES>());
    let tail: f32 = ra.iter().zip(rb).map(|(x, y)| x * y).sum();
    for (x, y) in ca.iter().zip(cb) {
        for k in 0..LANES {
            sums[k] += x[k] * y[k];
        }
    }
    sums.iter().sum::<f32>() + tail
}

/// Leading dimensions that screen pairs before the full product.
const PREFIX: usize = 128;
/// Prefix scores sit at or above full scores on tessera.
const PREFIX_SLACK: f32 = 0.03;

/// Each embedding's unit-length prefix, in one buffer.
fn prefixes(embs: &[Vec<f32>]) -> (usize, Vec<f32>) {
    let n = embs.first().map_or(0, |e| e.len().min(PREFIX));
    let mut out = Vec::with_capacity(n * embs.len());
    for e in embs {
        let p = &e[..n];
        let len = dot(p, p).sqrt().max(f32::MIN_POSITIVE);
        out.extend(p.iter().map(|x| x / len));
    }
    (n, out)
}

/// A small id for each distinct value of `of`.
fn ids<'a>(wins: &'a [Window], of: impl Fn(&'a Window) -> &'a str) -> Vec<usize> {
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    let mut out = Vec::with_capacity(wins.len());
    for w in wins {
        let next = seen.len();
        out.push(*seen.entry(of(w)).or_insert(next));
    }
    out
}

/// Hits at `min` or above, and which allow pairs matched.
pub fn near(
    wins: &[Window],
    embs: &[Vec<f32>],
    (window, min): (usize, f32),
    allow: &Allow,
    focus: Option<&[bool]>,
) -> (Vec<Hit>, Vec<bool>) {
    let file = ids(wins, |w| w.path.as_str());
    // Files in different languages may mirror each other.
    let kind = ids(wins, |w| {
        Path::new(&w.path)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
    });
    let spec: Vec<bool> = wins
        .iter()
        .map(|w| stickler_shape::matches(&allow.spec, &w.path))
        .collect();
    let wanted = |i: usize| focus.is_none_or(|f| f[i]);
    let (n, pre) = prefixes(embs);
    let screen = min - PREFIX_SLACK;
    // Allowed pairs drop inside the loop, so near-identical allowed files add no rows.
    let allowed = allow.by_ids(wins, &file);
    let used: Vec<AtomicBool> = allow.pairs.iter().map(|_| AtomicBool::new(false)).collect();
    let found: Vec<(usize, usize, f32)> = (0..wins.len())
        .into_par_iter()
        .flat_map_iter(|i| {
            let mut out = Vec::new();
            for j in i + 1..wins.len() {
                if kind[i] != kind[j] || !(wanted(i) || wanted(j)) {
                    continue;
                }
                if file[i] == file[j] && overlap(&wins[i], &wins[j], window) {
                    continue;
                }
                if file[i] != file[j] && spec[i] && spec[j] {
                    continue;
                }
                if dot(&pre[i * n..][..n], &pre[j * n..][..n]) < screen {
                    continue;
                }
                let s = dot(&embs[i], &embs[j]);
                if s < min {
                    continue;
                }
                match allowed.get(&(file[i], file[j])) {
                    Some(&p) => used[p].store(true, Ordering::Relaxed),
                    None => out.push((i, j, s)),
                }
            }
            out
        })
        .collect();
    let mut by_files: BTreeMap<(&str, &str), Hit> = BTreeMap::new();
    for (a, b, score) in found {
        let files = (wins[a].path.as_str(), wins[b].path.as_str());
        let hit = by_files.entry(files).or_insert(Hit {
            a,
            b,
            score,
            count: 0,
        });
        hit.count += 1;
        if score > hit.score {
            (hit.a, hit.b, hit.score) = (a, b, score);
        }
    }
    let used = used.into_iter().map(AtomicBool::into_inner).collect();
    (by_files.into_values().collect(), used)
}
