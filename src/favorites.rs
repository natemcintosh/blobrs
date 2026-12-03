//! Durable, account-scoped bookmarks, ordered by when each was last opened.
//! The separate lock survives atomic replacement.
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet},
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

const VERSION: u32 = 2;

/// Container name to when it was last opened. `None` means it has not been
/// opened since it was favorited in a version 1 file, which had no times.
type LastUsed = BTreeMap<String, Option<Timestamp>>;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Favorites {
    version: u32,
    accounts: BTreeMap<String, LastUsed>,
}

/// Version 1 stored only the names, so it is upgraded on load.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FavoritesV1 {
    #[expect(dead_code, reason = "checked before parsing this shape")]
    version: u32,
    accounts: BTreeMap<String, BTreeSet<String>>,
}

#[derive(Deserialize)]
struct VersionOnly {
    version: u32,
}

impl Default for Favorites {
    fn default() -> Self {
        Self {
            version: VERSION,
            accounts: BTreeMap::new(),
        }
    }
}

impl Favorites {
    pub fn path() -> io::Result<PathBuf> {
        dirs::data_dir()
            .map(|dir| dir.join("blobrs/favorites.json"))
            .ok_or_else(|| io::Error::other("Cannot determine user data directory"))
    }

    pub fn load(path: &Path) -> io::Result<Self> {
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(error),
        };
        match serde_json::from_slice::<VersionOnly>(&bytes)?.version {
            1 => {
                let old: FavoritesV1 = serde_json::from_slice(&bytes)?;
                let accounts = old
                    .accounts
                    .into_iter()
                    .map(|(account, names)| {
                        (account, names.into_iter().map(|n| (n, None)).collect())
                    })
                    .collect();
                Ok(Self {
                    version: VERSION,
                    accounts,
                })
            }
            VERSION => Ok(serde_json::from_slice(&bytes)?),
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Unsupported favorites version",
            )),
        }
    }

    pub fn contains(&self, account: &str, container: &str) -> bool {
        self.accounts
            .get(account)
            .is_some_and(|names| names.contains_key(container))
    }

    /// Orders favorites first, most recently opened first, then by name.
    pub fn sort_key(&self, account: &str, container: &str) -> impl Ord + use<> {
        // `None < Some(None) < Some(Some(older)) < Some(Some(newer))`, reversed.
        let last_used = self
            .accounts
            .get(account)
            .and_then(|names| names.get(container).copied());
        (Reverse(last_used), container.to_owned())
    }

    /// Favoriting counts as a use, so a new favorite starts at the top.
    pub fn toggle(path: &Path, account: &str, container: &str) -> io::Result<Self> {
        Self::update(path, |favorites| {
            let names = favorites.accounts.entry(account.to_owned()).or_default();
            if names.remove(container).is_none() {
                names.insert(container.to_owned(), Some(Timestamp::now()));
            }
            if names.is_empty() {
                favorites.accounts.remove(account);
            }
            true
        })
    }

    /// Record that a container was opened. Non-favorites are not tracked.
    pub fn mark_used(
        path: &Path,
        account: &str,
        container: &str,
        at: Timestamp,
    ) -> io::Result<Self> {
        Self::update(path, |favorites| {
            let Some(last_used) = favorites
                .accounts
                .get_mut(account)
                .and_then(|names| names.get_mut(container))
            else {
                return false;
            };
            *last_used = Some(at);
            true
        })
    }

    /// Reload under the lock so concurrent instances preserve one another's edits.
    /// `change` returns whether it modified the favorites and a write is needed.
    fn update(path: &Path, change: impl FnOnce(&mut Self) -> bool) -> io::Result<Self> {
        let parent = path
            .parent()
            .ok_or_else(|| io::Error::other("Missing favorites directory"))?;
        fs::create_dir_all(parent)?;
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(path.with_extension("lock"))?;
        lock.lock()?;
        let mut favorites = Self::load(path)?;
        if change(&mut favorites) {
            let mut temp = tempfile::NamedTempFile::new_in(parent)?;
            serde_json::to_writer_pretty(&mut temp, &favorites)?;
            temp.write_all(b"\n")?;
            temp.as_file().sync_all()?;
            temp.persist(path).map_err(|error| error.error)?;
        }
        Ok(favorites)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggles_persist_and_accounts_are_independent() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested/favorites.json");
        assert!(!Favorites::load(&path).unwrap().contains("one", "reports"));
        Favorites::toggle(&path, "one", "reports").unwrap();
        Favorites::toggle(&path, "two", "reports").unwrap();
        let saved = Favorites::toggle(&path, "one", "reports").unwrap();
        assert!(!saved.contains("one", "reports"));
        assert!(Favorites::load(&path).unwrap().contains("two", "reports"));
    }

    #[test]
    fn invalid_or_future_files_are_never_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("favorites.json");
        for contents in ["broken", r#"{"version":3,"accounts":{}}"#] {
            fs::write(&path, contents).unwrap();
            assert!(Favorites::toggle(&path, "account", "reports").is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), contents);
        }
    }

    #[test]
    fn sorted_by_most_recent_use_after_upgrading_version_1() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("favorites.json");
        fs::write(
            &path,
            r#"{"version":1,"accounts":{"a":["old","used","zeta"]}}"#,
        )
        .unwrap();
        let at = |s: &str| s.parse::<Timestamp>().unwrap();
        Favorites::mark_used(&path, "a", "used", at("2026-01-01T00:00:00Z")).unwrap();
        Favorites::mark_used(&path, "a", "zeta", at("2026-02-01T00:00:00Z")).unwrap();
        // Opening a non-favorite does not make it one.
        let saved = Favorites::mark_used(&path, "a", "other", at("2026-03-01T00:00:00Z")).unwrap();
        assert!(!saved.contains("a", "other"));

        let favorites = Favorites::load(&path).unwrap();
        let mut names = ["aaa", "old", "used", "zeta", "other"];
        names.sort_by_key(|name| favorites.sort_key("a", name));
        assert_eq!(names, ["zeta", "used", "old", "aaa", "other"]);
        assert!(
            fs::read_to_string(&path)
                .unwrap()
                .contains(r#""version": 2"#)
        );
    }

    #[test]
    fn concurrent_writers_preserve_every_favorite() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("favorites.json");
        std::thread::scope(|scope| {
            for i in 0..16 {
                let path = &path;
                scope.spawn(move || {
                    Favorites::toggle(path, "account", &format!("container-{i}")).unwrap()
                });
            }
        });
        assert_eq!(
            Favorites::load(&path).unwrap().accounts["account"].len(),
            16
        );
    }
}
