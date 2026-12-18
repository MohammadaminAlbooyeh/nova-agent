//! File operations confined to one workspace directory.

use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};

use cap_fs_ext::MetadataExt;
use cap_std::ambient_authority;
use cap_std::fs::{Dir, OpenOptions};

pub struct Workspace {
    dir: Dir,
    /// The root as configured and with symlinks resolved; absolute paths may
    /// use either spelling (on macOS `/var` is a link to `/private/var`).
    roots: [PathBuf; 2],
}

fn denied(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, message.to_string())
}

impl Workspace {
    pub fn open(root: &str) -> io::Result<Self> {
        let configured = std::path::absolute(root)?;
        let canonical = std::fs::canonicalize(root)?;
        let dir = Dir::open_ambient_dir(&canonical, ambient_authority())?;
        Ok(Self {
            dir,
            roots: [configured, canonical],
        })
    }

    /// Turn a caller's path into one relative to the workspace. Relative paths
    /// are relative to the workspace, not to the process working directory.
    fn relative(&self, path: &str) -> io::Result<PathBuf> {
        if path.is_empty() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "empty path"));
        }
        let path = Path::new(path);
        if !path.is_absolute() {
            return Ok(path.to_path_buf());
        }
        for root in &self.roots {
            if let Ok(rest) = path.strip_prefix(root) {
                return Ok(if rest.as_os_str().is_empty() {
                    PathBuf::from(".")
                } else {
                    rest.to_path_buf()
                });
            }
        }
        Err(denied("path is outside the workspace"))
    }

    fn is_root(&self, path: &Path) -> io::Result<bool> {
        let root = self.dir.dir_metadata()?;
        let other = self.dir.metadata(path)?;
        Ok(root.dev() == other.dev() && root.ino() == other.ino())
    }

    /// The final path for a copy or move: inside `dst` if it is a directory.
    fn destination(&self, src: &Path, dst: &str) -> io::Result<PathBuf> {
        let dst = self.relative(dst)?;
        match (self.dir.metadata(&dst), src.components().next_back()) {
            (Ok(meta), Some(Component::Normal(name))) if meta.is_dir() => Ok(dst.join(name)),
            _ => Ok(dst),
        }
    }

    fn require_file(&self, path: &Path) -> io::Result<()> {
        // Opening a FIFO or device could block forever.
        if self.dir.metadata(path)?.is_file() {
            Ok(())
        } else {
            Err(io::Error::new(io::ErrorKind::InvalidInput, "not a regular file"))
        }
    }

    pub fn read(&self, path: &str) -> io::Result<Vec<u8>> {
        let path = self.relative(path)?;
        self.require_file(&path)?;
        let mut data = Vec::new();
        self.dir.open(&path)?.read_to_end(&mut data)?;
        Ok(data)
    }

    pub fn write(&self, path: &str, data: &[u8], append: bool) -> io::Result<()> {
        let path = self.relative(path)?;
        if self.dir.metadata(&path).is_ok() {
            self.require_file(&path)?;
        }
        let mut options = OpenOptions::new();
        options.create(true);
        if append {
            options.append(true);
        } else {
            options.write(true).truncate(true);
        }
        self.dir.open_with(&path, &options)?.write_all(data)
    }

    pub fn list(&self, path: &str) -> io::Result<Vec<String>> {
        let path = self.relative(path)?;
        self.dir
            .read_dir(path)?
            .map(|entry| Ok(entry?.file_name().to_string_lossy().into_owned()))
            .collect()
    }

    pub fn copy(&self, src: &str, dst: &str) -> io::Result<()> {
        let src = self.relative(src)?;
        self.require_file(&src)?;
        let dst = self.destination(&src, dst)?;
        if let Ok(target) = self.dir.metadata(&dst) {
            let source = self.dir.metadata(&src)?;
            // Copying a file onto itself would truncate it.
            if source.dev() == target.dev() && source.ino() == target.ino() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "source and destination are the same file",
                ));
            }
        }
        if self.dir.symlink_metadata(&dst).is_ok() {
            self.require_file(&dst)?;
        }
        // Not `Dir::copy`: on some platforms it resolves the destination outside
        // the directory handle, so `../x` or a symlinked directory escaped the
        // workspace. Opening both ends through the handle keeps them inside.
        let mut input = self.dir.open(&src)?;
        let permissions = input.metadata()?.permissions();
        let mut options = OpenOptions::new();
        options.write(true).create(true).truncate(true);
        let mut output = self.dir.open_with(&dst, &options)?;
        io::copy(&mut input, &mut output)?;
        output.set_permissions(permissions)
    }

    pub fn rename(&self, src: &str, dst: &str) -> io::Result<()> {
        let src = self.relative(src)?;
        let dst = self.destination(&src, dst)?;
        self.dir.rename(&src, &self.dir, &dst)
    }

    /// Delete a file, a symlink (not its target) or a directory tree.
    pub fn remove(&self, path: &str) -> io::Result<()> {
        let path = self.relative(path)?;
        if !self.dir.symlink_metadata(&path)?.is_dir() {
            return self.dir.remove_file(&path);
        }
        if self.is_root(&path)? {
            return Err(denied("the workspace directory itself cannot be deleted"));
        }
        self.dir.remove_dir_all(&path)
    }

    pub fn mkdir(&self, path: &str) -> io::Result<()> {
        let path = self.relative(path)?;
        self.dir.create_dir_all(path)
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::symlink;

    /// A temp dir holding `ws/` (the workspace) and `secret` outside it.
    fn setup() -> (tempfile::TempDir, Workspace) {
        let tmp = tempfile::tempdir().unwrap();
        fs::create_dir(tmp.path().join("ws")).unwrap();
        fs::write(tmp.path().join("secret"), "top secret").unwrap();
        let ws = Workspace::open(tmp.path().join("ws").to_str().unwrap()).unwrap();
        (tmp, ws)
    }

    #[test]
    fn relative_paths_resolve_inside_the_workspace() {
        let (tmp, ws) = setup();
        ws.write("a.txt", b"one", false).unwrap();
        ws.write("a.txt", b"two", true).unwrap();
        assert_eq!(fs::read(tmp.path().join("ws/a.txt")).unwrap(), b"onetwo");
        let absolute = tmp.path().join("ws/a.txt");
        assert_eq!(ws.read(absolute.to_str().unwrap()).unwrap(), b"onetwo");
    }

    #[test]
    fn escapes_are_rejected() {
        let (tmp, ws) = setup();
        let secret = tmp.path().join("secret");
        symlink(&secret, tmp.path().join("ws/abs_link")).unwrap();
        symlink("../secret", tmp.path().join("ws/rel_link")).unwrap();
        symlink(tmp.path(), tmp.path().join("ws/dir_link")).unwrap();

        for path in [
            "../secret",
            secret.to_str().unwrap(),
            "abs_link",
            "rel_link",
            "dir_link/secret",
        ] {
            assert!(ws.read(path).is_err(), "read {path}");
            assert!(ws.write(path, b"x", false).is_err(), "write {path}");
            assert!(ws.copy(path, "stolen").is_err(), "copy {path}");
        }
        assert!(ws.list("..").is_err());
        assert!(ws.list("dir_link").is_err());
        assert!(ws.mkdir("../new").is_err());
        assert_eq!(fs::read(&secret).unwrap(), b"top secret");
        assert!(!tmp.path().join("new").exists());
    }

    #[test]
    fn copy_and_move_destinations_cannot_escape() {
        let (tmp, ws) = setup();
        ws.write("a", b"data", false).unwrap();
        symlink(tmp.path(), tmp.path().join("ws/dir_link")).unwrap();
        symlink(tmp.path().join("secret"), tmp.path().join("ws/file_link")).unwrap();
        let outside = tmp.path().join("abs_out");

        for dst in ["../out", "dir_link/out", "dir_link", "file_link", outside.to_str().unwrap()] {
            assert!(ws.copy("a", dst).is_err(), "copy to {dst}");
        }
        // Moving onto a link replaces the link itself (inside the workspace);
        // moving *through* a link or out by path must fail.
        for dst in ["../out", "dir_link/out", outside.to_str().unwrap()] {
            assert!(ws.rename("a", dst).is_err(), "move to {dst}");
        }
        assert!(!tmp.path().join("out").exists());
        assert!(!outside.exists());
        assert_eq!(fs::read(tmp.path().join("secret")).unwrap(), b"top secret");
        assert_eq!(fs::read(tmp.path().join("ws/a")).unwrap(), b"data");
    }

    #[test]
    fn copy_keeps_content_and_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let (tmp, ws) = setup();
        ws.write("a", b"data", false).unwrap();
        fs::set_permissions(tmp.path().join("ws/a"), fs::Permissions::from_mode(0o640)).unwrap();
        ws.copy("a", "b").unwrap();
        assert_eq!(fs::read(tmp.path().join("ws/b")).unwrap(), b"data");
        let mode = fs::metadata(tmp.path().join("ws/b")).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o640);
    }

    #[test]
    fn remove_keeps_link_targets_and_the_root() {
        let (tmp, ws) = setup();
        symlink(tmp.path().join("secret"), tmp.path().join("ws/link")).unwrap();
        ws.remove("link").unwrap();
        assert!(tmp.path().join("secret").exists());
        ws.mkdir("sub").unwrap();
        for path in [".", "sub/.."] {
            assert!(ws.remove(path).is_err(), "remove {path}");
        }
        ws.remove("sub").unwrap();
        assert!(tmp.path().join("ws").exists());
    }

    #[test]
    fn copy_and_move_into_directories() {
        let (tmp, ws) = setup();
        ws.write("a", b"data", false).unwrap();
        ws.mkdir("d").unwrap();
        ws.copy("a", "d").unwrap();
        assert!(ws.copy("a", "a").is_err());
        ws.rename("a", "b").unwrap();
        assert_eq!(fs::read(tmp.path().join("ws/d/a")).unwrap(), b"data");
        assert_eq!(fs::read(tmp.path().join("ws/b")).unwrap(), b"data");
        assert!(ws.rename("b", "../b").is_err());
    }
}
