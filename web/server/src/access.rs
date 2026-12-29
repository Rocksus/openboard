//! What a person may touch. Everything in the store belongs to a project, so each request is traced to
//! its projects here and refused unless the person has them all. What can't be traced is refused as
//! not found, the same answer a wrong id gets.

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use openboard_core::{CoreError, Project, ProjectStore};
use rusqlite::{Connection, OpenFlags, OptionalExtension};

use crate::accounts::{Membership, User, invalid, not_found};

/// The kinds of things a request can name by id.
#[derive(Debug, Clone, Copy)]
pub enum Thing {
    Task,
    Lane,
    Label,
    Module,
    Pin,
    Attachment,
    LogEntry,
    /// A link counts as its source's; whoever sees the other end sees it there too.
    Link,
}

/// Reads which project a thing is in, straight from the store's file: the core's own calls go from a
/// project to its things, not back.
pub struct Trace(Mutex<Connection>);

impl Trace {
    /// After the core opened the store, so its tables are there.
    pub fn open(store_path: &Path) -> Result<Self, CoreError> {
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let db = Connection::open_with_flags(store_path, flags).map_err(failed)?;
        db.busy_timeout(std::time::Duration::from_secs(5)).map_err(failed)?;
        Ok(Self(Mutex::new(db)))
    }

    fn projects(&self, sql: &str, id: &str) -> Result<Vec<String>, CoreError> {
        let db = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let mut query = db.prepare_cached(sql).map_err(failed)?;
        query.query_map([id], |row| row.get(0)).and_then(Iterator::collect).map_err(failed)
    }

    /// The projects a thing is in: one, two for a link between projects, none when there's no such thing.
    fn of(&self, thing: Thing, id: &str) -> Result<Vec<String>, CoreError> {
        let sql = match thing {
            Thing::Task => "SELECT project_id FROM task WHERE id = ?1",
            Thing::Lane => "SELECT project_id FROM lane WHERE id = ?1",
            Thing::Label => "SELECT project_id FROM label WHERE id = ?1",
            Thing::Module => "SELECT project_id FROM module WHERE id = ?1",
            Thing::Pin => "SELECT project_id FROM pin WHERE id = ?1",
            Thing::Attachment => {
                "SELECT t.project_id FROM attachment a JOIN task t ON t.id = a.task_id WHERE a.id = ?1"
            }
            Thing::LogEntry => "SELECT t.project_id FROM task_log l JOIN task t ON t.id = l.task_id WHERE l.id = ?1",
            Thing::Link => {
                "SELECT t.project_id FROM item_link l JOIN task t ON t.id IN (l.source_item, l.target_item) WHERE l.id = ?1"
            }
        };
        self.projects(sql, id)
    }

    /// A History entry's project (`t12` a task's, `e12` one of a project's other things), and whether
    /// it changed the project itself.
    fn change(&self, change: &str) -> Result<Option<(String, bool)>, CoreError> {
        let sql = match change.get(..1) {
            Some("t") => "SELECT t.project_id, 0 FROM task_change c JOIN task t ON t.id = c.task_id WHERE c.seq = ?1",
            Some("e") => "SELECT project_id, entity = 'project' FROM entity_change WHERE seq = ?1",
            _ => return Ok(None),
        };
        let Ok(seq) = change[1..].parse::<i64>() else { return Ok(None) };
        let db = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        db.query_row(sql, [seq], |row| Ok((row.get(0)?, row.get(1)?))).optional().map_err(failed)
    }
}

fn failed(error: rusqlite::Error) -> CoreError {
    CoreError::Storage { message: error.to_string() }
}

/// One person's reach, read anew for each request so that sharing and unsharing count at once.
pub struct Access<'a> {
    pub user: &'a User,
    pub trace: &'a Trace,
    pub store: &'a Arc<ProjectStore>,
    pub memberships: Vec<Membership>,
}

impl Access<'_> {
    pub fn has(&self, project_id: &str) -> bool {
        self.memberships.iter().any(|membership| membership.project_id == project_id)
    }

    /// The person has this project.
    pub fn project(&self, id: &str) -> Result<(), CoreError> {
        if self.has(id) { Ok(()) } else { Err(not_found(id)) }
    }

    pub fn owner(&self, id: &str) -> Result<(), CoreError> {
        match self.memberships.iter().find(|membership| membership.project_id == id) {
            Some(membership) if membership.owner => Ok(()),
            Some(_) => Err(invalid("Only an owner of the project can do this.")),
            None => Err(not_found(id)),
        }
    }

    /// The person has the project (or for a link, one of the projects) this thing is in.
    pub fn thing(&self, thing: Thing, id: &str) -> Result<(), CoreError> {
        if self.trace.of(thing, id)?.iter().any(|project| self.has(project)) { Ok(()) } else { Err(not_found(id)) }
    }

    pub fn change(&self, change: &str) -> Result<(), CoreError> {
        match self.trace.change(change)? {
            Some((project, true)) => self.owner(&project),
            Some((project, false)) if self.has(&project) => Ok(()),
            _ => Err(not_found(change)),
        }
    }

    /// This person's projects, archived ones too, in their own order.
    pub fn projects(&self) -> Result<Vec<Project>, CoreError> {
        let mut projects = self.store.projects(true)?;
        projects.retain(|project| self.has(&project.id));
        projects.sort_by_key(|project| {
            let place = self.memberships.iter().position(|membership| membership.project_id == project.id);
            (project.archived, place)
        });
        Ok(projects)
    }

    /// A project by key or name, as the core's tools take it, looking only among this person's: the
    /// core would also find, and in its errors list, everyone else's.
    pub fn named(&self, name: &str) -> Result<Project, CoreError> {
        let projects = self.projects()?;
        let name = name.trim();
        let found = projects
            .iter()
            .find(|project| project.key.eq_ignore_ascii_case(name))
            .or_else(|| projects.iter().find(|project| project.name.eq_ignore_ascii_case(name)));
        found.cloned().ok_or_else(|| {
            let active = projects.iter().filter(|project| !project.archived);
            let keys: Vec<String> = active.map(|project| format!("{} ({})", project.key, project.name)).collect();
            let known = if keys.is_empty() { "none yet".to_string() } else { keys.join(", ") };
            invalid(format!("No project '{name}'. Projects: {known}."))
        })
    }

    /// `web-12` as `WEB-12`, once its project is one of this person's.
    pub fn task_name(&self, name: &str) -> Result<String, CoreError> {
        let (key, number) = name
            .trim()
            .rsplit_once('-')
            .and_then(|(key, number)| Some((key, number.parse::<i64>().ok()?)))
            .ok_or_else(|| invalid(format!("'{name}' is not a task id. Ids look like WEB-12.")))?;
        Ok(format!("{}-{number}", self.named(key)?.key))
    }

    /// The id of a task given as `WEB-12` or as its id.
    pub fn task_id(&self, name: &str) -> Result<String, CoreError> {
        if self.thing(Thing::Task, name).is_ok() {
            return Ok(name.to_string());
        }
        let name = self.task_name(name)?;
        let (key, number) = name.rsplit_once('-').unwrap_or_default();
        let project = self.named(key)?.id;
        let mut tasks = self.store.tasks(project.clone())?;
        tasks.extend(self.store.archived_tasks(project)?);
        let found = tasks.into_iter().find(|task| task.number.to_string() == number);
        found.map(|task| task.id).ok_or_else(|| not_found(&name))
    }
}
