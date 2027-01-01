/*
 * Reading a settings file without losing it all to one bad part.
 *
 * A file written by a newer build (or edited by hand) can hold something
 * this build can't read: a node type it doesn't know, a number where it
 * wants a whole one. Instead of setting the whole file aside, `read` leaves
 * out only the part that fails, and says what it left out:
 * - something in a list (a toy's motor, a parameter) is left out whole,
 *   so nothing half-read runs;
 * - a setting outside any list goes back to its default.
 *
 * `back_up` keeps the file as it was under a name of its own
 * (`Config.json.bad-2027-01-01-120000`), so a second problem can't
 * overwrite the first one's backup.
 */

use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde_json::Value;
use serde_path_to_error::Segment;

/// What `read` made of a file.
#[derive(Debug)]
pub enum Read<T> {
    /// All of it.
    Whole(T),
    /// All but what's listed.
    Partly(T, Vec<LeftOut>),
    /// None of it: not JSON, or not settings at all.
    Unreadable(String),
}

/// A part of the file that couldn't be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeftOut {
    /// Where it was, as keys and list positions (`features/2`).
    pub path: String,
    /// In a list: the list's key (`features`), else None.
    pub list: Option<String>,
    /// In a list: the item's `name`, if it has one.
    pub name: Option<String>,
}

/// Most parts left out before the file counts as unreadable.
const MOST_LEFT_OUT: usize = 200;

/// Reads `text` as a `T`, leaving out what can't be read (see the top).
pub fn read<T: DeserializeOwned>(text: &str) -> Read<T> {
    if let Ok(whole) = serde_json::from_str::<T>(text) {
        return Read::Whole(whole);
    }
    let mut value: Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(e) => return Read::Unreadable(e.to_string()),
    };
    if !value.is_object() {
        return Read::Unreadable("not settings".to_owned());
    }
    let mut left_out = Vec::new();
    loop {
        let err = match serde_path_to_error::deserialize::<_, T>(&value) {
            Ok(read) => {
                return if left_out.is_empty() {
                    Read::Whole(read)
                } else {
                    Read::Partly(read, left_out)
                };
            }
            Err(err) => err,
        };
        if left_out.len() >= MOST_LEFT_OUT {
            return Read::Unreadable(err.to_string());
        }
        match leave_out(&mut value, err.path()) {
            Some(part) => left_out.push(part),
            None => return Read::Unreadable(err.into_inner().to_string()),
        }
    }
}

/// Takes the part at `path` out of `value`: the first list item on the
/// way, or else the deepest key there is. None if there's nothing to take
/// (the problem is the file as a whole).
fn leave_out(value: &mut Value, path: &serde_path_to_error::Path) -> Option<LeftOut> {
    // The keys and positions that are really in the file, up to the first
    // list item
    let mut steps: Vec<Step> = Vec::new();
    let mut at = &*value;
    for segment in path.iter() {
        let step = match segment {
            Segment::Map { key } => {
                let next = at.get(key.as_str())?;
                at = next;
                Step::Key(key.clone())
            }
            Segment::Seq { index } => {
                let next = at.get(*index)?;
                at = next;
                Step::Item(*index)
            }
            Segment::Enum { .. } | Segment::Unknown => break,
        };
        let item = matches!(step, Step::Item(_));
        steps.push(step);
        if item {
            break;
        }
    }
    let last = steps.pop()?;
    let parent = steps.iter().try_fold(&mut *value, |v, step| match step {
        Step::Key(k) => v.get_mut(k.as_str()),
        Step::Item(i) => v.get_mut(*i),
    })?;
    let mut path: Vec<String> = steps.iter().map(Step::to_string).collect();
    path.push(last.to_string());
    let path = path.join("/");
    match last {
        Step::Key(key) => {
            parent.as_object_mut()?.remove(&key)?;
            Some(LeftOut {
                path,
                list: None,
                name: None,
            })
        }
        Step::Item(index) => {
            let list = match steps.last() {
                Some(Step::Key(k)) => Some(k.clone()),
                _ => None,
            };
            let item = parent.as_array_mut()?.remove(index);
            let name = item.get("name").and_then(Value::as_str).map(str::to_owned);
            Some(LeftOut { path, list, name })
        }
    }
}

enum Step {
    Key(String),
    Item(usize),
}

impl std::fmt::Display for Step {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Step::Key(k) => f.write_str(k),
            Step::Item(i) => write!(f, "{i}"),
        }
    }
}

/// Keeps `text`, the file at `path` as it was, next to it under a name of
/// its own (`<name>.bad-<date>-<time>`), unless a backup with the same
/// text is already there. Returns where it is.
pub fn back_up(path: &Path, text: &str) -> std::io::Result<PathBuf> {
    let dir = path.parent().unwrap_or(Path::new("."));
    let file = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let prefix = format!("{file}.bad-");
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let named = entry.file_name().to_string_lossy().starts_with(&prefix);
            if named && std::fs::read_to_string(entry.path()).is_ok_and(|t| t == text) {
                return Ok(entry.path());
            }
        }
    }
    let stamp = chrono::Local::now().format("%Y-%m-%d-%H%M%S");
    let mut backup = dir.join(format!("{prefix}{stamp}"));
    let mut n = 2;
    while backup.exists() {
        backup = dir.join(format!("{prefix}{stamp}-{n}"));
        n += 1;
    }
    std::fs::write(&backup, text)?;
    Ok(backup)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Debug, Default, Deserialize, PartialEq)]
    #[serde(default)]
    struct Settings {
        volume: u8,
        name: String,
        items: Vec<Item>,
        inner: Inner,
    }

    #[derive(Debug, Default, Deserialize, PartialEq)]
    #[serde(default)]
    struct Inner {
        count: u32,
        on: bool,
    }

    #[derive(Debug, Deserialize, PartialEq)]
    struct Item {
        name: String,
        kind: Kind,
    }

    #[derive(Debug, Deserialize, PartialEq)]
    #[serde(tag = "type", rename_all = "snake_case")]
    enum Kind {
        Plain,
        Sized { size: u32 },
    }

    #[test]
    fn a_good_file_is_read_whole() {
        let read = read::<Settings>(
            r#"{"volume": 3, "items": [{"name": "a", "kind": {"type": "plain"}}]}"#,
        );
        let Read::Whole(s) = read else {
            panic!("{read:?}")
        };
        assert_eq!(s.volume, 3);
        assert_eq!(s.items.len(), 1);
    }

    #[test]
    fn an_item_that_fails_is_left_out_whole_and_the_rest_read() {
        let text = r#"{
            "volume": 3,
            "items": [
                {"name": "a", "kind": {"type": "plain"}},
                {"name": "new", "kind": {"type": "from_a_newer_build"}},
                {"name": "b", "kind": {"type": "sized", "size": 2.5}},
                {"name": "c", "kind": {"type": "sized", "size": 2}}
            ],
            "inner": {"count": 4, "on": true}
        }"#;
        let Read::Partly(s, left_out) = read::<Settings>(text) else {
            panic!()
        };
        let names: Vec<&str> = s.items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["a", "c"]);
        assert_eq!(s.volume, 3);
        assert_eq!(s.inner, Inner { count: 4, on: true });
        let gone: Vec<_> = left_out
            .iter()
            .map(|l| (l.list.as_deref(), l.name.as_deref()))
            .collect();
        assert_eq!(
            gone,
            [(Some("items"), Some("new")), (Some("items"), Some("b"))]
        );
    }

    #[test]
    fn a_setting_that_fails_goes_back_to_its_default() {
        let text = r#"{"volume": 300, "name": "x", "inner": {"count": 1.5, "on": true}}"#;
        let Read::Partly(s, left_out) = read::<Settings>(text) else {
            panic!()
        };
        assert_eq!(s.volume, 0);
        assert_eq!(s.name, "x");
        assert_eq!(s.inner, Inner { count: 0, on: true });
        let mut paths: Vec<&str> = left_out.iter().map(|l| l.path.as_str()).collect();
        paths.sort();
        assert_eq!(paths, ["inner/count", "volume"]);
        assert!(left_out.iter().all(|l| l.list.is_none()));
    }

    #[test]
    fn a_file_that_isnt_settings_is_unreadable() {
        assert!(matches!(
            read::<Settings>("{ not json"),
            Read::Unreadable(_)
        ));
        assert!(matches!(read::<Settings>("[1, 2]"), Read::Unreadable(_)));
    }

    #[test]
    fn backups_never_overwrite_each_other() {
        let dir = std::env::temp_dir().join(format!("hedon-backups-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("Config.json");
        let first = back_up(&path, "one").unwrap();
        let again = back_up(&path, "one").unwrap();
        assert_eq!(first, again, "the same text is kept once");
        let second = back_up(&path, "two").unwrap();
        assert_ne!(first, second);
        assert_eq!(std::fs::read_to_string(&first).unwrap(), "one");
        assert_eq!(std::fs::read_to_string(&second).unwrap(), "two");
        assert!(first
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("Config.json.bad-"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
