//! Read-only Git overview. Git is optional; no repository is created or modified.
use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

#[derive(Clone, Debug, Default)]
pub struct GitOverview {
    pub root: Option<PathBuf>,
    pub branch: String,
    pub upstream: Option<String>,
    pub ahead: usize,
    pub behind: usize,
    pub commits: Vec<String>,
    pub branches: Vec<String>,
    pub changes: Vec<GitChange>,
    pub message: String,
}

#[derive(Clone, Debug)]
pub struct GitChange {
    pub index: char,
    pub worktree: char,
    pub path: String,
}

impl GitChange {
    pub fn untracked(&self) -> bool {
        self.index == '?' && self.worktree == '?'
    }
    pub fn conflict(&self) -> bool {
        matches!(
            (self.index, self.worktree),
            ('D', 'D')
                | ('A', 'U')
                | ('U', 'D')
                | ('U', 'A')
                | ('D', 'U')
                | ('A', 'A')
                | ('U', 'U')
        )
    }
    pub fn staged(&self) -> bool {
        !self.untracked() && !self.conflict() && self.index != ' '
    }
    pub fn unstaged(&self) -> bool {
        !self.untracked() && !self.conflict() && self.worktree != ' '
    }
    pub fn label(&self) -> &'static str {
        if self.conflict() {
            "CONFLICT"
        } else if self.untracked() {
            "NEW"
        } else if self.staged() && self.unstaged() {
            "STAGED+EDITED"
        } else if self.staged() {
            "STAGED"
        } else {
            "EDITED"
        }
    }
}

fn git(root: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let output = Command::new("git")
        .args([
            "--no-pager",
            "--no-optional-locks",
            "-c",
            "core.fsmonitor=false",
        ])
        .args(args)
        .current_dir(root)
        .env("LC_ALL", "C")
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("Git unavailable: {e}"))?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(display(&String::from_utf8_lossy(&output.stderr))
            .trim()
            .to_string())
    }
}

fn display(text: &str) -> String {
    text.chars()
        .flat_map(|ch| {
            if ch.is_control() {
                ch.escape_default().collect::<Vec<_>>()
            } else {
                vec![ch]
            }
        })
        .collect()
}

pub fn read(root: &Path) -> GitOverview {
    let mut overview = GitOverview::default();
    let repository = match git(root, &["rev-parse", "--show-toplevel"]) {
        Ok(path) => String::from_utf8_lossy(&path).trim().to_string(),
        Err(error) => {
            overview.message = if error.contains("not a git repository") {
                "This directory is not in a Git repository. Git is optional for Skadi.".to_string()
            } else {
                error
            };
            return overview;
        }
    };
    overview.root = Some(PathBuf::from(repository));
    match git(
        root,
        &["status", "--porcelain=v1", "-z", "--untracked-files=normal"],
    ) {
        Ok(status) => overview.changes = parse_status(&status),
        Err(error) => {
            overview.message = error;
            return overview;
        }
    }
    overview.branch = git(root, &["symbolic-ref", "--quiet", "--short", "HEAD"])
        .map(|s| display(String::from_utf8_lossy(&s).trim()))
        .unwrap_or_else(|_| "Detached HEAD (no branch selected)".into());
    overview.commits = git(root, &["log", "-5", "--format=%h%x1f%s%x1e"])
        .map(|log| {
            String::from_utf8_lossy(&log)
                .split('\x1e')
                .filter_map(|entry| {
                    let entry = entry.trim();
                    entry
                        .split_once('\x1f')
                        .map(|(hash, title)| format!("{}  {}", display(hash), display(title)))
                })
                .collect()
        })
        .unwrap_or_default();
    overview.branches = git(
        root,
        &["for-each-ref", "--format=%(refname:short)", "refs/heads/"],
    )
    .map(|s| {
        String::from_utf8_lossy(&s)
            .lines()
            .take(100)
            .map(display)
            .collect()
    })
    .unwrap_or_default();
    if let Ok(upstream) = git(
        root,
        &[
            "rev-parse",
            "--abbrev-ref",
            "--symbolic-full-name",
            "@{upstream}",
        ],
    ) {
        overview.upstream = Some(display(String::from_utf8_lossy(&upstream).trim()));
        if let Ok(counts) = git(
            root,
            &["rev-list", "--left-right", "--count", "HEAD...@{upstream}"],
        ) {
            let text = String::from_utf8_lossy(&counts);
            let mut counts = text
                .split_whitespace()
                .filter_map(|n| n.parse::<usize>().ok());
            overview.ahead = counts.next().unwrap_or(0);
            overview.behind = counts.next().unwrap_or(0);
        }
    }
    overview.message = if overview.commits.is_empty() {
        "No commits yet.".into()
    } else if overview.changes.is_empty() {
        "Working tree clean.".into()
    } else {
        format!(
            "{} changed path(s) in this repository.",
            overview.changes.len()
        )
    };
    overview
}

fn parse_status(bytes: &[u8]) -> Vec<GitChange> {
    let mut entries = bytes.split(|b| *b == 0);
    let mut changes = Vec::new();
    while let Some(entry) = entries.next() {
        if entry.len() < 4 {
            continue;
        }
        let index = entry[0] as char;
        let worktree = entry[1] as char;
        let mut path = display(&String::from_utf8_lossy(&entry[3..]));
        if matches!(index, 'R' | 'C') || matches!(worktree, 'R' | 'C') {
            if let Some(original) = entries.next() {
                path = format!("{} -> {path}", display(&String::from_utf8_lossy(original)));
            }
        }
        changes.push(GitChange {
            index,
            worktree,
            path,
        });
    }
    changes
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_renames_conflicts_and_unicode_without_quoting_loss() {
        let changes = parse_status("R  новое имя.skd\0old name.skd\0 M edited.skd\0?? file\nname.skd\0UU conflict.skd\0AM mixed.skd\0".as_bytes());
        assert_eq!(changes.len(), 5);
        assert_eq!(changes[0].path, "old name.skd -> новое имя.skd");
        assert!(changes[0].staged());
        assert!(changes[1].unstaged());
        assert_eq!(changes[2].path, "file\\nname.skd");
        assert!(changes[2].untracked());
        assert!(changes[3].conflict());
        assert!(changes[4].staged() && changes[4].unstaged());
    }
    #[test]
    fn repository_without_commits_and_changes_is_reported_without_writes() {
        let path = std::env::temp_dir().join(format!("skadi_git_{}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        if git(&path, &["init", "--initial-branch=main"]).is_err() {
            return;
        }
        std::fs::write(path.join("hello.skd"), "output(\"hello\")\n").unwrap();
        let report = read(&path);
        assert_eq!(report.branch, "main");
        assert!(report.commits.is_empty());
        assert_eq!(report.changes.len(), 1);
        assert!(report.changes[0].untracked());
        assert!(!path.join(".git/index").exists());
        std::fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn committed_repository_handles_clean_staged_modified_and_detached_head() {
        let path = std::env::temp_dir().join(format!("skadi_git_committed_{}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        if git(&path, &["init", "--initial-branch=main"]).is_err() {
            return;
        }
        std::fs::write(path.join("main.skd"), "output(\"hello\")\n").unwrap();
        git(&path, &["add", "main.skd"]).unwrap();
        git(
            &path,
            &[
                "-c",
                "user.name=Skadi test",
                "-c",
                "user.email=test@example.invalid",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "-m",
                "First snapshot",
            ],
        )
        .unwrap();
        let clean = read(&path);
        assert_eq!(clean.branch, "main");
        assert!(clean.changes.is_empty());
        assert!(clean.commits[0].contains("First snapshot"));
        assert_eq!(clean.branches, vec!["main"]);
        std::fs::write(path.join("main.skd"), "output(\"changed\")\n").unwrap();
        git(&path, &["add", "main.skd"]).unwrap();
        std::fs::write(path.join("main.skd"), "output(\"newer edit\")\n").unwrap();
        let mixed = read(&path);
        assert!(mixed.changes[0].staged() && mixed.changes[0].unstaged());
        git(&path, &["checkout", "--detach", "HEAD"]).unwrap();
        assert!(read(&path).branch.contains("Detached HEAD"));
        std::fs::remove_dir_all(path).unwrap();
    }
}
