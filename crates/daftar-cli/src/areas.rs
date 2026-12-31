//! `daftar-cli areas` and `--area`: the vault's areas (`docs/specs/redesign.md`,
//! sections 2 and 16), each with its open tasks, what it has to do today and
//! its notes; and the files an `--area` keeps.

use std::path::Path;

use serde_json::{Value, json};

use daftar_core::{Areas, Day, ExcludedFiles, JobNotes, Scope, TaskStatuses, TodayGroups, Vault, VaultIndex, VaultTask};

/// What a person typed for `--area` was no area: the exit status.
pub const BAD_AREA: u8 = 2;

/// Whether [message] is the refusal of an `--area`, which exits with [BAD_AREA].
pub fn is_refusal(message: &str) -> bool {
    message == NO_AREAS || message.starts_with("no area \"")
}

const NO_AREAS: &str = "the vault has no [areas]";

/// [hidden] with every file outside the area [typed] names left out too;
/// the refusal when the vault has no such area.
pub fn narrowed(root: &Path, index: &VaultIndex, hidden: ExcludedFiles, typed: &str) -> Result<ExcludedFiles, String> {
    let areas = Areas::in_vault(root);
    let scope = areas.scope(typed)?;
    Ok(hidden.keeping_only(areas.files_in(&scope, index)))
}

/// The lines of `daftar-cli areas`: each area by order, then No area, as
/// `id`, a tab, the name, then its open tasks, its Do today and its notes;
/// [json] one array.
pub fn lines(root: &Path, index: &VaultIndex, hidden: &ExcludedFiles, today: Day, json: bool) -> Result<Vec<String>, String> {
    let areas = Areas::in_vault(root);
    if areas.is_empty() {
        return Err(NO_AREAS.into());
    }
    let statuses = TaskStatuses::load(root);
    let tasks = crate::life::listed(&crate::config(root), index, hidden);
    let (open, none_open) = areas.open_counts(&tasks, index, &statuses);
    let jobs = JobNotes::of(index);
    let in_scope = |scope: &Scope| -> (Vec<VaultTask>, usize) {
        let kept: Vec<VaultTask> = tasks.iter().filter(|t| areas.holds(scope, &t.path, &jobs)).cloned().collect();
        let notes = index.notes.keys().filter(|p| !hidden.contains(p) && areas.holds(scope, p, &jobs)).count();
        (kept, notes)
    };
    let do_today = |kept: &[VaultTask]| TodayGroups::new(kept, today, 7, &statuses).do_today(today).len();
    let mut rows: Vec<(Value, String)> = Vec::new();
    for (area, open) in areas.list().iter().zip(open) {
        let (kept, notes) = in_scope(&Scope::Area(area.id.clone()));
        let today = do_today(&kept);
        rows.push((
            json!({
                "id": area.id, "name": area.name, "tasks": area.tasks, "folders": area.folders, "jobs": area.jobs,
                "open": open, "do_today": today, "notes": notes,
            }),
            format!("{}\t{}\topen {open}\tdo today {today}\tnotes {notes}", area.id, area.name),
        ));
    }
    let (kept, notes) = in_scope(&Scope::NoArea);
    let today = do_today(&kept);
    rows.push((
        json!({
            "id": "none", "name": "No area", "tasks": [], "folders": [], "jobs": false,
            "open": none_open, "do_today": today, "notes": notes,
        }),
        format!("none\tNo area\topen {none_open}\tdo today {today}\tnotes {notes}"),
    ));
    if json {
        return Ok(vec![Value::Array(rows.into_iter().map(|(row, _)| row).collect()).to_string()]);
    }
    Ok(rows.into_iter().map(|(_, line)| line).collect())
}

/// What `doctor` says of the areas: one `warning` line each.
pub fn problems(root: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(root.join(".daftar.toml")).unwrap_or_default();
    if !text.contains("areas.") {
        return Vec::new();
    }
    let areas = Areas::of(&text);
    let index = Vault::index(root, None);
    areas.problems(&index).into_iter().map(|problem| format!("warning\tarea\t{problem}")).collect()
}
