//! Line maps sent with a hot patch.
//!
//! A runtime that keys state by source location (`#[track_caller]` call
//! sites) sees every location below an edit move. The line map tells it how
//! lines moved between the code it runs and the patch, so it can move its
//! stored locations instead of dropping their state.

use dioxus_devtools_types::LineMap;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Tracks the source the running process was built from, per file.
#[derive(Default)]
pub(crate) struct LineTracker {
    /// File contents as of the last patch the process received (or the fat build).
    applied: HashMap<PathBuf, String>,
    /// Contents that the next patch is built from, for files changed since.
    pending: HashMap<PathBuf, String>,
}

impl LineTracker {
    /// Records a change to `path`. `base` is the file's contents as of the
    /// running build, used the first time a file changes.
    pub(crate) fn changed(&mut self, path: &Path, base: &str, new: &str) {
        self.applied
            .entry(path.to_path_buf())
            .or_insert_with(|| base.to_string());
        self.pending.insert(path.to_path_buf(), new.to_string());
    }

    /// The line maps for a patch that was just sent; its sources become the
    /// running build's.
    pub(crate) fn take_maps(&mut self, workspace_root: &Path) -> Vec<LineMap> {
        let mut maps = Vec::new();
        for (path, new) in self.pending.drain() {
            let old = self.applied.get(&path).map(String::as_str).unwrap_or("");
            let hunks = line_hunks(old, &new);
            if !hunks.is_empty() {
                let rel = path.strip_prefix(workspace_root).unwrap_or(&path);
                let file = rel
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("/");
                maps.push(LineMap { file, hunks });
            }
            self.applied.insert(path, new);
        }
        maps
    }

    /// A fresh build: the process restarts from the current sources.
    pub(crate) fn reset(&mut self) {
        self.applied.clear();
        self.pending.clear();
    }
}

/// Changed regions between `old` and `new`, 1-based:
/// `[old_start, old_len, new_start, new_len]`, in order.
pub(crate) fn line_hunks(old: &str, new: &str) -> Vec<[u32; 4]> {
    let a: Vec<&str> = old.lines().collect();
    let b: Vec<&str> = new.lines().collect();
    let pre = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let suf = a[pre..]
        .iter()
        .rev()
        .zip(b[pre..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let (am, bm) = (&a[pre..a.len() - suf], &b[pre..b.len() - suf]);
    if am.is_empty() && bm.is_empty() {
        return Vec::new();
    }

    // LCS over the differing middle; edits are local, so it is small.
    let (n, m) = (am.len(), bm.len());
    let mut lcs = vec![0u32; (n + 1) * (m + 1)];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            lcs[i * (m + 1) + j] = if am[i] == bm[j] {
                lcs[(i + 1) * (m + 1) + j + 1] + 1
            } else {
                lcs[(i + 1) * (m + 1) + j].max(lcs[i * (m + 1) + j + 1])
            };
        }
    }

    let mut hunks = Vec::new();
    let (mut i, mut j) = (0, 0);
    let mut open: Option<[u32; 4]> = None;
    let line = |k: usize| (pre + k + 1) as u32;
    while i < n || j < m {
        if i < n && j < m && am[i] == bm[j] {
            hunks.extend(open.take());
            i += 1;
            j += 1;
            continue;
        }
        let h = open.get_or_insert([line(i), 0, line(j), 0]);
        if j < m && (i == n || lcs[i * (m + 1) + j + 1] >= lcs[(i + 1) * (m + 1) + j]) {
            h[3] += 1;
            j += 1;
        } else {
            h[1] += 1;
            i += 1;
        }
    }
    hunks.extend(open);
    hunks
}

#[cfg(test)]
mod tests {
    use super::line_hunks;

    #[test]
    fn insertion_at_the_top_is_one_hunk() {
        assert_eq!(line_hunks("a\nb\nc\n", "x\ny\na\nb\nc\n"), vec![[1, 0, 1, 2]]);
    }

    #[test]
    fn a_changed_line_and_an_insertion_below() {
        let old = "a\nb\nc\nd\ne\n";
        let new = "a\nB\nc\nd\nnew\ne\n";
        assert_eq!(line_hunks(old, new), vec![[2, 1, 2, 1], [5, 0, 5, 1]]);
    }

    #[test]
    fn deletion_and_no_change() {
        assert_eq!(line_hunks("a\nb\nc\n", "a\nc\n"), vec![[2, 1, 2, 0]]);
        assert!(line_hunks("a\nb\n", "a\nb\n").is_empty());
    }
}
