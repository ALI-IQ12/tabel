//! Atomic local state. Keep a separate recovery point when a school is replaced.
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
pub struct LocalStore {
    path: PathBuf,
}
impl LocalStore {
    pub fn new(dir: &Path) -> Self {
        Self {
            path: dir.join("school.json"),
        }
    }
    fn recovery(&self) -> PathBuf {
        self.path.with_file_name("before-restore.json")
    }
    pub fn read(&self) -> io::Result<String> {
        fs::read_to_string(&self.path)
    }
    pub fn previous(&self) -> io::Result<String> {
        fs::read_to_string(self.recovery())
    }
    fn replace(path: &Path, text: &str) -> io::Result<()> {
        let tmp = path.with_extension("tmp");
        let mut f = fs::File::create(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        drop(f);
        fs::rename(tmp, path)?;
        if let Some(parent) = path.parent() {
            fs::File::open(parent)?.sync_all()?
        }
        Ok(())
    }
    pub fn save(&self, now: &str, previous: Option<&str>) -> io::Result<()> {
        if let Some(old) = previous {
            Self::replace(&self.recovery(), old)?
        }
        Self::replace(&self.path, now)
    }
}
