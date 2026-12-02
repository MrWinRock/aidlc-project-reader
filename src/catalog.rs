use std::{
    collections::BTreeMap,
    fs::{self, File, Metadata},
    io::{self, Read},
    path::{Component, Path, PathBuf},
};

use serde::Deserialize;

const MAX_DOCUMENT_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Format {
    Markdown,
    Json,
    Text,
}

impl Format {
    fn of(path: &Path) -> Option<Self> {
        match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "md" | "markdown" => Some(Self::Markdown),
            "json" => Some(Self::Json),
            "txt" | "log" => Some(Self::Text),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Markdown => "Markdown",
            Self::Json => "JSON",
            Self::Text => "Text",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Document {
    pub path: PathBuf,
    pub format: Format,
}

#[derive(Debug)]
pub struct Intent {
    pub id: String,
    pub name: String,
    pub status: Option<String>,
    pub active: bool,
    pub documents: Vec<Document>,
}

impl Intent {
    pub fn state_path(&self, space: &Space) -> PathBuf {
        let file = if space.path == Path::new("dlc") {
            "state.json"
        } else {
            "aidlc-state.md"
        };
        space.path.join("intents").join(&self.id).join(file)
    }
}

#[derive(Debug)]
pub struct Space {
    pub name: String,
    pub path: PathBuf,
    pub active: bool,
    pub intents: Vec<Intent>,
    pub memory: Vec<Document>,
    pub code_knowledge: Vec<Document>,
    pub audit: Vec<Document>,
}

#[derive(Debug)]
pub struct Catalog {
    root: PathBuf,
    pub spaces: Vec<Space>,
    pub legacy: Vec<Document>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RegistryEntry {
    dir_name: String,
    slug: Option<String>,
    status: Option<String>,
}

impl Catalog {
    pub fn scan(project_root: &Path) -> io::Result<Self> {
        let root = project_root.canonicalize()?;
        let storage = Path::new("aidlc/spaces");
        let legacy = Path::new("aidlc-docs");
        let has_spaces = directory_exists(&root, storage)?;
        let has_legacy = directory_exists(&root, legacy)?;
        let dlc = Path::new("dlc");
        let has_dlc = directory_exists(&root, dlc)?;
        if !has_spaces && !has_legacy && !has_dlc {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "Choose a project folder containing aidlc/spaces, dlc, or aidlc-docs.",
            ));
        }

        let active_space = read_optional(&root, Path::new("aidlc/active-space"));
        let mut spaces = Vec::new();
        if has_spaces {
            for (path, metadata) in children(&root, storage)? {
                if metadata.is_dir() {
                    spaces.push(scan_space(&root, path, active_space.as_deref())?);
                }
            }
        }

        if has_dlc {
            spaces.push(scan_space(&root, dlc.to_owned(), None)?);
        }
        Ok(Self {
            legacy: documents_under(&root, legacy)?,
            root,
            spaces,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn documents(&self) -> impl Iterator<Item = &Document> {
        self.spaces
            .iter()
            .flat_map(|space| {
                space
                    .intents
                    .iter()
                    .flat_map(|intent| &intent.documents)
                    .chain(&space.memory)
                    .chain(&space.code_knowledge)
                    .chain(&space.audit)
            })
            .chain(&self.legacy)
    }

    pub fn find(&self, path: &Path) -> Option<&Document> {
        self.documents().find(|document| document.path == path)
    }

    pub fn preferred_document(&self) -> Option<&Document> {
        let space = self
            .spaces
            .iter()
            .find(|space| space.active && space.intents.iter().any(|intent| intent.active))
            .or_else(|| self.spaces.iter().find(|space| space.active))
            .or_else(|| self.spaces.first());
        if let Some(space) = space {
            let intent = space
                .intents
                .iter()
                .find(|intent| intent.active && !intent.documents.is_empty())
                .or_else(|| {
                    space
                        .intents
                        .iter()
                        .find(|intent| !intent.documents.is_empty())
                });
            if let Some(intent) = intent {
                return intent
                    .documents
                    .iter()
                    .find(|document| document.path == intent.state_path(space))
                    .or_else(|| intent.documents.first());
            }
            if let Some(memory) = space
                .memory
                .iter()
                .find(|document| document.path.ends_with("project.md"))
                .or_else(|| space.memory.first())
            {
                return Some(memory);
            }
        }
        self.documents().next()
    }

    pub fn read(&self, document: &Document) -> io::Result<String> {
        if self.find(&document.path).is_none() || self.root.canonicalize()? != self.root {
            return Err(outside_catalog());
        }
        read_text(&self.root, &document.path, MAX_DOCUMENT_BYTES)
    }

    pub fn resolve_link(&self, from: &Document, destination: &str) -> Option<&Document> {
        let link = destination.split('#').next()?;
        if link.is_empty() || link.contains(':') || link.contains('\\') {
            return None;
        }
        let mut path = from.path.parent()?.to_owned();
        for component in Path::new(link).components() {
            match component {
                Component::Normal(name) => path.push(name),
                Component::CurDir => (),
                Component::ParentDir if path.pop() => (),
                _ => return None,
            }
        }
        self.find(&path)
    }
}

fn scan_space(root: &Path, path: PathBuf, active_space: Option<&str>) -> io::Result<Space> {
    let name = filename(&path);
    let records = path.join("intents");
    let team_dlc = path == Path::new("dlc");
    let active_path = if team_dlc {
        path.join(".local/active-intent")
    } else {
        records.join("active-intent")
    };
    let active_intent = read_optional(root, &active_path);
    let registry: BTreeMap<_, _> = read_optional(root, &records.join("intents.json"))
        .and_then(|text| serde_json::from_str::<Vec<RegistryEntry>>(&text).ok())
        .unwrap_or_default()
        .into_iter()
        .map(|entry| (entry.dir_name.clone(), entry))
        .collect();

    let mut intents = Vec::new();
    for (record, metadata) in children(root, &records)? {
        if !metadata.is_dir() {
            continue;
        }
        let id = filename(&record);
        let entry = registry.get(&id);
        let state: Option<serde_json::Value> = if team_dlc {
            read_optional(root, &record.join("state.json"))
                .and_then(|text| serde_json::from_str(&text).ok())
        } else {
            None
        };
        let slug = entry
            .and_then(|entry| entry.slug.as_deref())
            .or_else(|| state.as_ref()?["label"].as_str());
        intents.push(Intent {
            name: slug.unwrap_or(&id).to_owned(),
            status: entry
                .and_then(|entry| entry.status.clone())
                .or_else(|| Some(state.as_ref()?["status"].as_str()?.to_owned())),
            active: active_intent
                .as_deref()
                .map(str::trim)
                .is_some_and(|active| active == id || Some(active) == slug),
            id,
            documents: documents_under(root, &record)?,
        });
    }
    intents.reverse();

    Ok(Space {
        active: if team_dlc {
            intents.iter().any(|intent| intent.active)
        } else {
            active_space.map(str::trim) == Some(&name)
        },
        memory: documents_under(root, &path.join("memory"))?,
        code_knowledge: documents_under(root, &path.join("codekb"))?,
        audit: documents_under(root, &path.join("audit"))?,
        name,
        path,
        intents,
    })
}

fn filename(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

fn documents_under(root: &Path, directory: &Path) -> io::Result<Vec<Document>> {
    let mut pending = vec![directory.to_owned()];
    let mut documents = Vec::new();
    while let Some(directory) = pending.pop() {
        for (path, metadata) in children(root, &directory)? {
            if metadata.is_dir() {
                pending.push(path);
            } else if metadata.is_file()
                && let Some(format) = Format::of(&path)
            {
                documents.push(Document { path, format });
            }
        }
    }
    documents.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(documents)
}

fn directory_exists(root: &Path, directory: &Path) -> io::Result<bool> {
    match checked_path(root, directory) {
        Ok(path) => Ok(path.is_some_and(|(_, metadata)| metadata.is_dir())),
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) =>
        {
            Ok(false)
        }
        Err(error) => Err(error),
    }
}

fn children(root: &Path, directory: &Path) -> io::Result<Vec<(PathBuf, Metadata)>> {
    if !directory_exists(root, directory)? {
        return Ok(Vec::new());
    }

    let mut children = Vec::new();
    for entry in fs::read_dir(root.join(directory))? {
        let entry = entry?;
        let name = entry.file_name();
        let display_name = name.to_string_lossy();
        if display_name.starts_with('.') || display_name.eq_ignore_ascii_case("runtime-graph.json")
        {
            continue;
        }
        let metadata = match fs::symlink_metadata(entry.path()) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        if !is_link(&metadata) {
            children.push((directory.join(name), metadata));
        }
    }
    children.sort_by(|left, right| left.0.cmp(&right.0));
    Ok(children)
}

fn is_link(metadata: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const REPARSE_POINT: u32 = 0x400;
        metadata.file_attributes() & REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    {
        metadata.file_type().is_symlink()
    }
}

fn checked_path(root: &Path, relative: &Path) -> io::Result<Option<(PathBuf, Metadata)>> {
    let mut full = root.to_owned();
    let mut metadata = None;
    for part in relative.components() {
        let Component::Normal(part) = part else {
            return Err(outside_catalog());
        };
        full.push(part);
        let next = fs::symlink_metadata(&full)?;
        if is_link(&next) {
            return Ok(None);
        }
        metadata = Some(next);
    }
    Ok(metadata.map(|metadata| (full, metadata)))
}

fn read_optional(root: &Path, path: &Path) -> Option<String> {
    read_text(root, path, MAX_DOCUMENT_BYTES).ok()
}

fn read_text(root: &Path, path: &Path, max_bytes: u64) -> io::Result<String> {
    let (full, metadata) = checked_path(root, path)?.ok_or_else(outside_catalog)?;
    if !metadata.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Expected a regular text file.",
        ));
    }
    if metadata.len() > max_bytes {
        return Err(document_too_large());
    }
    let file = File::open(full)?;
    let mut bytes = Vec::new();
    file.take(max_bytes + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max_bytes {
        return Err(document_too_large());
    }
    let mut text = String::from_utf8(bytes).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "This file is not valid UTF-8 text.",
        )
    })?;
    if text.starts_with('\u{feff}') {
        text.drain(..'\u{feff}'.len_utf8());
    }
    Ok(text)
}

fn document_too_large() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "This file exceeds the 4 MiB reader limit.",
    )
}

fn outside_catalog() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "This path is outside the artifact catalog or uses a filesystem link.",
    )
}
