use puredub_core::Project;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct History {
    current: Project,
    undo: Vec<Project>,
    redo: Vec<Project>,
    typing: Option<(eframe::egui::Id, Instant)>,
}
impl History {
    pub fn reset(&mut self, project: &Project) {
        *self = Self {
            current: project.clone(),
            ..Default::default()
        };
    }
    pub fn observe(&mut self, project: &Project, text_field: Option<eframe::egui::Id>) {
        if self.current.to_json() == project.to_json() {
            return;
        }
        let coalesce = text_field.is_some_and(|id| {
            self.typing.is_some_and(|(last, time)| {
                id == last && time.elapsed() < Duration::from_millis(700)
            })
        });
        if !coalesce {
            self.undo.push(self.current.clone());
            if self.undo.len() > 100 {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
        self.current = project.clone();
        self.typing = text_field.map(|id| (id, Instant::now()));
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn undo(&mut self, project: &mut Project) {
        if let Some(previous) = self.undo.pop() {
            self.redo.push(self.current.clone());
            self.current = previous;
            *project = self.current.clone();
            self.typing = None;
        }
    }
    pub fn redo(&mut self, project: &mut Project) {
        if let Some(next) = self.redo.pop() {
            self.undo.push(self.current.clone());
            self.current = next;
            *project = self.current.clone();
            self.typing = None;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replacements_typing_and_redo_preserve_the_project() {
        let mut project = Project::default();
        let mut history = History::default();
        history.reset(&project);
        let field = eframe::egui::Id::new("album");
        project.album = "A".into();
        history.observe(&project, Some(field));
        project.album = "Album".into();
        history.observe(&project, Some(field));
        project.end = "2:00.000".into();
        history.observe(&project, None);
        history.undo(&mut project);
        assert_eq!(project.album, "Album");
        assert!(project.end.is_empty());
        history.undo(&mut project);
        assert!(project.album.is_empty());
        history.redo(&mut project);
        assert_eq!(project.album, "Album");
        project.artist = "Another".into();
        history.observe(&project, None);
        assert!(!history.can_redo());
        history.reset(&project);
        assert!(!history.can_undo());
        project.tracks.push(puredub_core::Track {
            title: "Reviewed track".into(),
            side: "B".into(),
            start: "1:02.345".into(),
            ..Default::default()
        });
        history.reset(&project);
        let before = project.to_json();
        project.tracks.clear();
        history.observe(&project, None);
        history.undo(&mut project);
        assert_eq!(project.to_json(), before);
        project.tracks = vec![puredub_core::Track {
            title: "Replacement list".into(),
            ..Default::default()
        }];
        history.observe(&project, None);
        history.undo(&mut project);
        assert_eq!(project.to_json(), before);
    }
}
