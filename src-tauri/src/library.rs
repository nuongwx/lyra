use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    path::{Path, PathBuf},
};

pub struct Kind {
    name: &'static str,
    schema: Option<(&'static str, &'static str)>,
    extensions: &'static [&'static str],
    built_in: &'static [(&'static str, &'static str)],
}

macro_rules! files {
    ($folder:literal, $extension:literal: $($name:literal),+) => {
        &[$(($name, include_str!(concat!("../../", $folder, "/", $name, ".", $extension)))),+]
    };
}

pub static LAYOUTS: Kind = Kind {
    name: "layout",
    schema: Some(("layout.schema.json", include_str!("../../layouts/layout.schema.json"))),
    extensions: &["jsonc", "json"],
    built_in: files!(
        "layouts", "jsonc":
        "two-lines", "song-and-line", "one-line", "remote", "cover-and-title", "record"
    ),
};
pub static STYLES: Kind = Kind {
    name: "lyrics style",
    schema: Some(("style.schema.json", include_str!("../../styles/style.schema.json"))),
    extensions: &["jsonc", "json"],
    built_in: files!(
        "styles", "jsonc":
        "simple", "roll", "karaoke", "glow", "ticker", "subtitles"
    ),
};
pub static BLOCKS: Kind = Kind {
    name: "block",
    schema: None,
    extensions: &["html"],
    built_in: files!("blocks", "html": "record", "waves", "starter"),
};
pub const DEFAULT_LAYOUT: &str = "two-lines";
pub const DEFAULT_STYLE: &str = "simple";

#[derive(Clone)]
pub struct Library {
    pub layouts: Folder,
    pub styles: Folder,
    pub blocks: Folder,
}

impl Library {
    pub fn open(dir: &Path) -> Self {
        Self {
            layouts: Folder::open(dir.join("layouts"), &LAYOUTS),
            styles: Folder::open(dir.join("styles"), &STYLES),
            blocks: Folder::open(dir.join("blocks"), &BLOCKS),
        }
    }
}

pub fn replace(path: &Path, text: &str) -> io::Result<()> {
    let new = path.with_extension("new");
    std::fs::write(&new, text)?;
    std::fs::rename(&new, path).or_else(|_| {
        let written = std::fs::write(path, text);
        written.and(std::fs::remove_file(&new))
    })
}

#[derive(Clone)]
pub struct Folder {
    dir: PathBuf,
    kind: &'static Kind,
}

impl Folder {
    fn open(dir: PathBuf, kind: &'static Kind) -> Self {
        let written = std::fs::create_dir_all(&dir).and_then(|()| match kind.schema {
            Some((name, schema)) => std::fs::write(dir.join(name), schema),
            None => Ok(()),
        });
        if let Err(error) = written {
            tracing::warn!(%error, "could not prepare {}", dir.display());
        }
        Self { dir, kind }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn names(&self) -> BTreeSet<String> {
        let own = std::fs::read_dir(&self.dir).into_iter().flatten().flatten().filter_map(|file| {
            let path = file.path();
            let extension = path.extension()?.to_str()?;
            let name = path.file_stem()?.to_str()?;
            (self.kind.extensions.contains(&extension) && !name.ends_with(".schema"))
                .then(|| name.to_owned())
        });
        self.kind.built_in.iter().map(|(name, _)| (*name).to_owned()).chain(own).collect()
    }

    pub fn read(&self, name: &str) -> Result<String, String> {
        if let Some(path) = self.own(name) {
            return std::fs::read_to_string(&path)
                .map(|text| text.trim_start_matches('\u{feff}').to_owned())
                .map_err(|error| format!("Can’t read the {} {name}: {error}", self.kind.name));
        }
        self.built_in(name).map(str::to_owned).ok_or_else(|| {
            let known = self.names().into_iter().collect::<Vec<_>>().join(", ");
            format!("There is no {} “{name}”. There is {known}", self.kind.name)
        })
    }

    pub fn read_all(&self, problems: &mut Vec<String>) -> BTreeMap<String, String> {
        let mut texts = BTreeMap::new();
        for name in self.names() {
            match self.read(&name) {
                Ok(text) => drop(texts.insert(name, text)),
                Err(problem) => problems.push(problem),
            }
        }
        texts
    }

    pub fn editable(&self, name: &str) -> io::Result<PathBuf> {
        if let Some(path) = self.own(name) {
            return Ok(path);
        }
        let path = self.new_path(name);
        let text = self.built_in(name).ok_or(io::ErrorKind::NotFound)?;
        std::fs::write(&path, text)?;
        Ok(path)
    }

    pub fn save(&self, name: &str, text: &str) -> Result<(), String> {
        let path = match self.own(name) {
            Some(path) => path,
            None if self.built_in(name).is_some() => self.new_path(name),
            None => return Err(format!("There is no {} “{name}”", self.kind.name)),
        };
        replace(&path, text).map_err(|error| format!("Can’t save “{name}”: {error}"))
    }

    pub fn create(&self, name: &str, text: &str) -> Result<(), String> {
        let fits = |c: char| c.is_alphanumeric() || " -_()".contains(c);
        if name.is_empty() || name.trim() != name || name.len() > 60 || !name.chars().all(fits) {
            return Err("A name can have letters, numbers, spaces, - and _".into());
        }
        let taken = |known: &String| known.to_lowercase() == name.to_lowercase();
        if self.names().iter().any(taken) {
            return Err(format!("There is already a {} “{name}”", self.kind.name));
        }
        replace(&self.new_path(name), text).map_err(|error| format!("Can’t save “{name}”: {error}"))
    }

    fn new_path(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{name}.{}", self.kind.extensions[0]))
    }

    pub fn built_in(&self, name: &str) -> Option<&'static str> {
        self.kind.built_in.iter().find(|(known, _)| *known == name).map(|(_, text)| *text)
    }

    fn own(&self, name: &str) -> Option<PathBuf> {
        if name.is_empty() || name.contains(['/', '\\', ':']) {
            return None;
        }
        self.kind
            .extensions
            .iter()
            .map(|extension| self.dir.join(format!("{name}.{extension}")))
            .find(|path| path.is_file())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_files_win_and_deleting_them_brings_the_original_back() {
        let dir = tempfile::tempdir().expect("dir");
        let layouts = Folder::open(dir.path().join("layouts"), &LAYOUTS);
        let original = layouts.read(DEFAULT_LAYOUT).expect("built in");

        let path = layouts.editable(DEFAULT_LAYOUT).expect("copy");
        assert_eq!(std::fs::read_to_string(&path).expect("read"), original);
        std::fs::write(&path, "mine").expect("write");
        assert_eq!(layouts.editable(DEFAULT_LAYOUT).expect("same file"), path);
        assert_eq!(layouts.read(DEFAULT_LAYOUT).as_deref(), Ok("mine"));

        std::fs::remove_file(path).expect("remove");
        assert_eq!(layouts.read(DEFAULT_LAYOUT), Ok(original));
    }

    #[test]
    fn saves_over_built_in_ones_but_makes_no_others() {
        let dir = tempfile::tempdir().expect("dir");
        let styles = Folder::open(dir.path().join("styles"), &STYLES);
        styles.save("karaoke", "one").expect("new file");
        styles.save("karaoke", "two").expect("same file");
        assert_eq!(styles.read("karaoke").as_deref(), Ok("two"));
        assert!(styles.built_in("karaoke").expect("original").contains("Karaoke"));
        for name in ["nope", "../karaoke", ""] {
            assert!(styles.save(name, "x").is_err(), "{name}");
        }
        let files = std::fs::read_dir(styles.dir()).expect("list").count();
        assert_eq!(files, 2, "the style and the schema, nothing left over");
    }

    #[test]
    fn new_ones_need_a_free_name_that_stays_in_the_folder() {
        let dir = tempfile::tempdir().expect("dir");
        let layouts = Folder::open(dir.path().join("layouts"), &LAYOUTS);
        layouts.create("Của tôi 2", "mine").expect("new file");
        assert_eq!(layouts.read("Của tôi 2").as_deref(), Ok("mine"));
        for name in ["của tôi 2", "Remote", "../up", "a.schema", " a", ""] {
            assert!(layouts.create(name, "x").is_err(), "{name}");
        }
    }

    #[test]
    fn lists_every_layout_but_not_the_schema() {
        let dir = tempfile::tempdir().expect("dir");
        let layouts = Folder::open(dir.path().to_owned(), &LAYOUTS);
        std::fs::write(dir.path().join("mine.json"), "{}").expect("write");
        std::fs::write(dir.path().join("logo.png"), "").expect("write");
        let names = layouts.names();
        assert_eq!(names.len(), LAYOUTS.built_in.len() + 1);
        assert!(names.contains("mine"));
    }

    #[test]
    fn explains_a_missing_layout_and_stays_in_its_folder() {
        let dir = tempfile::tempdir().expect("dir");
        std::fs::write(dir.path().join("secret.json"), "{}").expect("write");
        let layouts = Folder::open(dir.path().join("layouts"), &LAYOUTS);
        assert!(layouts.read("nope").expect_err("missing").contains("two-lines"));
        assert!(layouts.read("../secret").is_err());
    }
}
