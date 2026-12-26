//! The notes, each in a text file of its own.

use rustui::prelude::*;
use std::path::PathBuf;
use std::time::SystemTime;
use std::{fs, io};

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    /// The name of its file.
    pub id: String,
    pub text: String,
    pub edited: SystemTime,
}
impl Note {
    /// The first line with something on it.
    pub fn title(&self) -> Option<&str> {
        self.lines().next()
    }
    /// The next one.
    pub fn preview(&self) -> Option<&str> {
        self.lines().nth(1)
    }
    fn lines(&self) -> impl Iterator<Item = &str> {
        self.text.lines().map(str::trim).filter(|l| !l.is_empty())
    }
    pub fn matches(&self, query: &str) -> bool {
        self.text.to_lowercase().contains(&query.trim().to_lowercase())
    }
}

/// All notes, newest first. Views that show them run again when they change.
#[observable]
#[derive(Debug)]
pub struct Notes {
    #[observation_ignored]
    folder: PathBuf,
    pub all: Vec<Note>,
    /// Why the last note could not be saved.
    pub problem: Option<String>,
}
impl Notes {
    /// Reads the notes in a folder, which is made if it is not there yet.
    pub fn open(folder: PathBuf) -> Self {
        let (mut all, problem) = match read(&folder) {
            Ok(all) => (all, None),
            Err(e) => (Vec::new(), Some(e.to_string())),
        };
        all.sort_by_key(|n| std::cmp::Reverse(n.edited));
        Notes(folder, all, problem)
    }
    pub fn get(&self, id: &str) -> Option<Note> {
        self.all.with(|all| all.iter().find(|n| n.id == id).cloned())
    }
    /// Starts an empty note, and returns its id.
    pub fn add(&self) -> String {
        let now = SystemTime::now();
        let since = now.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default();
        let id = format!("{}.txt", since.as_micros());
        self.all.update(|all| all.insert(0, Note { id: id.clone(), text: String::new(), edited: now }));
        id
    }
    /// Changes the text, which is not on the disk before [`Notes::save`].
    pub fn edit(&self, id: &str, text: String) {
        self.all.update(|all| {
            if let Some(at) = all.iter().position(|n| n.id == id)
                && all[at].text != text
            {
                let note = all.remove(at);
                all.insert(0, Note { text, edited: SystemTime::now(), ..note });
            }
        });
    }
    /// Writes a note to its file. One without text is thrown away instead.
    pub fn save(&self, id: &str) {
        let Some(note) = self.get(id) else { return };
        if note.title().is_none() {
            return self.delete(id);
        }
        let file = self.folder.join(id);
        self.problem.set(fs::write(file, note.text).err().map(|e| e.to_string()));
    }
    /// For an alert, which forgets the problem when it closes.
    pub fn has_problem(&self) -> Binding<bool> {
        let (read, write) = (self.clone(), self.clone());
        Binding::new(move || read.problem.with(Option::is_some), move |_| write.problem.set(None))
    }
    pub fn delete(&self, id: &str) {
        self.all.update(|all| all.retain(|n| n.id != id));
        // It may never have been saved.
        _ = fs::remove_file(self.folder.join(id));
    }
}

fn read(folder: &PathBuf) -> io::Result<Vec<Note>> {
    fs::create_dir_all(folder)?;
    let mut all = Vec::new();
    for file in fs::read_dir(folder)? {
        let file = file?;
        let id = file.file_name().to_string_lossy().into_owned();
        // Whatever else is there is not a note.
        if id.ends_with(".txt")
            && let Ok(text) = fs::read_to_string(file.path())
        {
            all.push(Note { id, text, edited: file.metadata()?.modified()? });
        }
    }
    Ok(all)
}
