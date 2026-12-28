//! The roles of the files of a group and its `samples/1` list: the role and the time the user gave (`Facts`), else the one the name gives.

use super::auto::{split, Facts, Role};
use crate::readers::label::{labels, Member};
use crate::samples;

/// One sample of a container with several.
fn is_sample(f: &Facts) -> bool {
    f.samples > 1 && split(&f.name).1 > 0
}

/// The name each file has in the tables of the run: the label of its sample (`readers::label`, as `flow run` names the columns), else its own name.
fn columns(files: &[&Facts]) -> Vec<String> {
    let members: Vec<Member> = files
        .iter()
        .filter(|f| is_sample(f))
        .map(|f| Member {
            file: split(&f.name).0,
            id: split(&f.name).1,
            sample: &f.sample,
        })
        .collect();
    let mut made = labels(&members).into_iter().map(|(l, _)| l);
    let mut name = |f: &&Facts| {
        let label = if is_sample(f) { made.next() } else { None };
        label.unwrap_or_else(|| f.name.clone())
    };
    files.iter().map(&mut name).collect()
}

/// The roles of the files, never from the position: a name with no role word is a sample, marked doubtful. The samples of one container share its SHA-256,
/// which tells none of them, so `samples/1` finds them by name alone.
pub(super) fn roles(files: &[&Facts]) -> (Vec<samples::Sample>, Vec<Role>) {
    let named: Vec<(String, String, String)> = files
        .iter()
        .zip(columns(files))
        .map(|(f, column)| {
            let sha = if is_sample(f) { "" } else { &f.sha256 };
            (column, sha.to_string(), String::new())
        })
        .collect();
    let given: Vec<&str> = files.iter().map(|f| f.role.as_str()).collect();
    let mut list = Vec::new();
    let mut roles = Vec::new();
    for (f, mut p) in files
        .iter()
        .zip(samples::propose_with_roles(&named, &given))
    {
        if let Some(t) = f.time_min {
            samples::give_time(&mut p.sample, t);
        }
        let chosen = !f.role.is_empty() || f.time_min.is_some();
        let decided = chosen
            || p.positions
                .iter()
                .any(|x| matches!(x.field, "kind" | "blank_kind" | "time" | "concentration"));
        let role = p.sample.role().to_string();
        roles.push(Role {
            file: f.name.clone(),
            doubtful: role == "sample" && !decided,
            chosen,
            role,
        });
        list.push(p.sample);
    }
    (list, roles)
}

pub(super) fn role_notes(files: &[&Facts], roles: &[Role], notes: &mut Vec<String>) {
    if roles.iter().any(|r| r.doubtful) {
        notes.push(
            "some roles are doubtful: no word of the name decided them, those files are samples"
                .to_string(),
        );
    }
    for (name, role) in columns(files).iter().zip(roles) {
        if let Some(signs) = samples::dose_signals(name) {
            let source = if role.chosen { "user input" } else { "name" };
            notes.push(format!(
                "{name}: saw {signs}, chose {} ({source})",
                role.role
            ));
        }
    }
}

#[cfg(test)]
#[path = "auto_name_tests.rs"]
mod tests;
