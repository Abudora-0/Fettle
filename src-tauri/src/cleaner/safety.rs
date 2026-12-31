//! Rules every path must pass before fettle deletes it. Checked when scanning and again right
//! before deleting, because the disk can change in between.

use std::fs::Metadata;
use std::os::windows::fs::MetadataExt;
use std::path::{Component, Path, PathBuf, Prefix};

const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

/// Junctions, symlinks, mount points, and cloud or dedup placeholders all carry this attribute.
pub fn is_reparse(meta: &Metadata) -> bool {
    meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

/// What a target must look like for its group. A scanner bug can never turn into deleting
/// something of another shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// A directory named node_modules.
    NodeModules,
    /// A file ending in .save.
    RenpySave,
    /// Any regular file, never a directory.
    File,
    /// A directory named target next to a Cargo.toml.
    CargoTarget,
    /// A file in one of the cache folders fettle knows, which may sit inside app data.
    Cache,
}

/// Lowercased components of a plain absolute path on a drive letter. None for relative paths,
/// "." or "..", UNC shares and \\?\ paths.
fn parts(p: &Path) -> Option<Vec<String>> {
    let mut comps = p.components();
    let drive = match comps.next()? {
        Component::Prefix(pre) => match pre.kind() {
            Prefix::Disk(letter) => (letter as char).to_ascii_lowercase().to_string() + ":",
            _ => return None,
        },
        _ => return None,
    };
    if comps.next()? != Component::RootDir {
        return None;
    }
    let mut out = vec![drive];
    for c in comps {
        match c {
            Component::Normal(s) => out.push(s.to_str()?.to_lowercase()),
            _ => return None,
        }
    }
    Some(out)
}

/// True when `child` is `parent` or below it. Case insensitive, component by component.
pub fn within(child: &Path, parent: &Path) -> bool {
    match (parts(child), parts(parent)) {
        (Some(c), Some(p)) => c.len() >= p.len() && c[..p.len()] == p[..],
        _ => false,
    }
}

fn strictly_within(child: &Path, parent: &Path) -> bool {
    within(child, parent) && !within(parent, child)
}

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from).filter(|p| parts(p).is_some())
}

#[derive(Debug, Clone)]
pub struct Guard {
    /// Nothing inside these is ever touched.
    system: Vec<PathBuf>,
    /// These, and anything that contains them, are never deleted.
    protected: Vec<PathBuf>,
}

impl Guard {
    pub fn from_env() -> Self {
        let system = ["WINDIR", "ProgramFiles", "ProgramFiles(x86)", "ProgramW6432", "ProgramData"]
            .iter()
            .filter_map(|v| env_path(v))
            .collect();
        let protected = ["USERPROFILE", "APPDATA", "LOCALAPPDATA", "PUBLIC", "TEMP"].iter().filter_map(|v| env_path(v)).collect();
        Self { system, protected }
    }

    #[cfg(test)]
    pub fn new(system: Vec<PathBuf>, protected: Vec<PathBuf>) -> Self {
        Self { system, protected }
    }

    /// Whether a folder may be scanned for deletable things at all.
    pub fn check_root(&self, root: &Path) -> Result<(), String> {
        let p = parts(root).ok_or("not a plain local folder path")?;
        if p.len() == 1 {
            return Err("a whole drive cannot be a cleanup folder".into());
        }
        if self.system.iter().any(|s| within(root, s) || within(s, root)) {
            return Err("this folder belongs to Windows or installed programs".into());
        }
        if self.protected.iter().any(|s| within(s, root)) {
            return Err("this folder contains your user profile or app data".into());
        }
        Ok(())
    }

    /// Like `check_root`, for the cache folders fettle picks itself. They live in app data, which
    /// is otherwise off limits.
    pub fn check_cache_root(&self, root: &Path) -> Result<(), String> {
        let p = parts(root).ok_or("not a plain local folder path")?;
        if p.len() < 3 {
            return Err("too close to the top of the drive".into());
        }
        if self.system.iter().any(|s| within(root, s) || within(s, root)) {
            return Err("this folder belongs to Windows or installed programs".into());
        }
        if self.protected.iter().any(|s| strictly_within(s, root)) {
            return Err("this folder contains your user profile or app data".into());
        }
        if std::fs::symlink_metadata(root).is_ok_and(|m| is_reparse(&m)) {
            return Err("this folder is a link, fettle does not follow those".into());
        }
        Ok(())
    }

    /// The full check for one deletion target that was found under `root`.
    pub fn check(&self, target: &Path, root: &Path, shape: Shape) -> Result<(), String> {
        if shape == Shape::Cache {
            self.check_cache_root(root)?;
        } else {
            self.check_root(root)?;
        }
        if parts(target).is_none() {
            return Err("not a plain local path".into());
        }
        if !strictly_within(target, root) {
            return Err("outside the folder it was found in".into());
        }
        if self.system.iter().any(|s| within(target, s)) {
            return Err("inside a Windows or program folder".into());
        }
        if self.protected.iter().any(|s| within(s, target)) {
            return Err("contains a protected folder".into());
        }

        // Walk down from the root: no step may be a junction or link, so we never leave the root.
        let rel = target.strip_prefix(root).ok().map(Path::to_path_buf).or_else(|| relative(target, root));
        let rel = rel.ok_or("cannot relate the path to its folder")?;
        let mut cur = root.to_path_buf();
        let mut meta = None;
        for c in rel.components() {
            cur.push(c);
            let m = std::fs::symlink_metadata(&cur).map_err(|e| format!("cannot read {}: {e}", cur.display()))?;
            if is_reparse(&m) {
                return Err(format!("{} is a link or placeholder, fettle does not follow those", cur.display()));
            }
            meta = Some(m);
        }
        let meta = meta.ok_or("empty path")?;

        let name = target.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_ascii_lowercase();
        let shape_ok = match shape {
            Shape::NodeModules => meta.is_dir() && name == "node_modules",
            Shape::RenpySave => meta.is_file() && name.ends_with(".save"),
            Shape::File | Shape::Cache => meta.is_file(),
            Shape::CargoTarget => meta.is_dir() && name == "target" && target.with_file_name("Cargo.toml").is_file(),
        };
        if !shape_ok {
            return Err("not the kind of item this group deletes".into());
        }
        Ok(())
    }
}

/// strip_prefix is case sensitive; Windows paths are not.
fn relative(target: &Path, root: &Path) -> Option<PathBuf> {
    let skip = parts(root)?.len();
    let mut comps = target.components();
    // Prefix and RootDir count as the first part ("c:").
    comps.next()?;
    comps.next()?;
    Some(comps.skip(skip - 1).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn guard() -> Guard {
        Guard::new(
            vec![PathBuf::from(r"C:\Windows"), PathBuf::from(r"C:\Program Files")],
            vec![PathBuf::from(r"C:\Users\me"), PathBuf::from(r"C:\Users\me\AppData\Roaming")],
        )
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fettle-safety-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Tests run with TEMP inside the user profile, so they use a guard without profile rules.
    fn loose() -> Guard {
        Guard::new(vec![PathBuf::from(r"C:\Windows")], vec![])
    }

    #[test]
    fn within_is_case_insensitive_and_component_wise() {
        assert!(within(Path::new(r"c:\dev\App\node_modules"), Path::new(r"C:\Dev")));
        assert!(!within(Path::new(r"C:\devtools\x"), Path::new(r"C:\dev")));
        assert!(!within(Path::new(r"C:\dev\..\Windows"), Path::new(r"C:\dev")));
        assert!(!within(Path::new(r"\\server\share\dev"), Path::new(r"\\server\share")));
        assert!(!within(Path::new(r"\\?\C:\dev\x"), Path::new(r"C:\dev")));
    }

    #[test]
    fn roots_must_be_ordinary_folders() {
        let g = guard();
        assert!(g.check_root(Path::new(r"C:\")).is_err());
        assert!(g.check_root(Path::new(r"D:\")).is_err());
        assert!(g.check_root(Path::new(r"C:\Windows\Temp")).is_err());
        assert!(g.check_root(Path::new(r"C:\Program Files\App")).is_err());
        assert!(g.check_root(Path::new(r"C:\Users")).is_err());
        assert!(g.check_root(Path::new(r"C:\Users\me")).is_err());
        assert!(g.check_root(Path::new(r"dev")).is_err());
        assert!(g.check_root(Path::new(r"C:\dev")).is_ok());
        assert!(g.check_root(Path::new(r"C:\Users\me\Downloads")).is_ok());
    }

    #[test]
    fn target_must_sit_strictly_inside_its_root() {
        let g = guard();
        let root = Path::new(r"C:\dev");
        assert!(g.check(root, root, Shape::File).unwrap_err().contains("outside"));
        assert!(g.check(Path::new(r"C:\other\node_modules"), root, Shape::NodeModules).unwrap_err().contains("outside"));
    }

    #[test]
    fn real_node_modules_passes_and_wrong_shapes_fail() {
        let root = tmp("shape");
        let nm = root.join("app").join("node_modules");
        std::fs::create_dir_all(&nm).unwrap();
        std::fs::write(root.join("app").join("package.json"), "{}").unwrap();
        let g = loose();
        assert_eq!(g.check(&nm, &root, Shape::NodeModules), Ok(()));
        assert!(g.check(&root.join("app"), &root, Shape::NodeModules).is_err());
        assert!(g.check(&nm, &root, Shape::File).is_err());
        assert!(g.check(&root.join("app").join("package.json"), &root, Shape::RenpySave).is_err());
        assert_eq!(g.check(&root.join("app").join("package.json"), &root, Shape::File), Ok(()));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn case_differences_do_not_break_the_walk() {
        let root = tmp("case");
        let nm = root.join("App").join("node_modules");
        std::fs::create_dir_all(&nm).unwrap();
        let upper = PathBuf::from(root.to_string_lossy().to_uppercase());
        assert_eq!(loose().check(&nm, &upper, Shape::NodeModules), Ok(()));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn junctions_are_never_crossed() {
        let root = tmp("junction");
        let outside = tmp("junction-target");
        std::fs::create_dir_all(outside.join("node_modules")).unwrap();
        let link = root.join("linked");
        let ok = Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(&outside)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        assert!(ok, "mklink /J failed");

        let g = loose();
        let err = g.check(&link.join("node_modules"), &root, Shape::NodeModules).unwrap_err();
        assert!(err.contains("link"), "{err}");

        let _ = std::fs::remove_dir(&link);
        let _ = std::fs::remove_dir_all(root);
        assert!(outside.join("node_modules").exists(), "junction target must survive");
        let _ = std::fs::remove_dir_all(outside);
    }

    #[test]
    fn protected_folders_cannot_be_targets() {
        let g = guard();
        let err = g.check(Path::new(r"C:\Users\me"), Path::new(r"C:\Users"), Shape::File).unwrap_err();
        assert!(err.contains("profile") || err.contains("protected"), "{err}");
    }
}
