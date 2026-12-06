use crate::layout::{Kind, Line};
use std::collections::BTreeMap;

type Parents<'a> = Vec<&'a str>;

// A conditional can select any branch. Carry only the parents common to
// every exit, including the implicit empty branch of IF without ELSE.
struct Branch<'a> {
    entry: Parents<'a>,
    exits: Option<Parents<'a>>,
    has_else: bool,
}

impl<'a> Branch<'a> {
    fn record(&mut self, parents: &[&'a str]) {
        if let Some(common) = &mut self.exits {
            let shared = common
                .iter()
                .zip(parents)
                .take_while(|(a, b)| a == b)
                .count();
            common.truncate(shared);
        } else {
            self.exits = Some(parents.to_vec());
        }
    }
}

pub(crate) fn indent_members<'a>(lines: &mut [Line<'a>], rules: &BTreeMap<String, Vec<String>>) {
    if rules.is_empty() {
        return;
    }
    let mut parents: Parents<'a> = Vec::new();
    let mut branches: Vec<Branch<'a>> = Vec::new();
    let mut scopes = Vec::new();
    for row in lines {
        if !row.label.is_empty() {
            parents.clear();
        }
        if row.head.is_empty() || (row.scan.is_none() && row.kind != Kind::Macro) {
            continue;
        }
        match row.key.as_str() {
            "if" => branches.push(Branch {
                entry: parents.clone(),
                exits: None,
                has_else: false,
            }),
            "elif" | "else" => {
                if let Some(branch) = branches.last_mut() {
                    branch.record(&parents);
                    parents.clone_from(&branch.entry);
                    branch.has_else |= row.key == "else";
                }
            }
            "endc" => {
                if let Some(mut branch) = branches.pop() {
                    branch.record(&parents);
                    if !branch.has_else {
                        let entry = std::mem::take(&mut branch.entry);
                        branch.record(&entry);
                    }
                    parents = branch.exits.unwrap_or_default();
                }
            }
            "macro" | "macro?" => scopes.push(std::mem::take(&mut parents)),
            "rept" | "rept?" | "for" | "for?" => scopes.push(parents.clone()),
            "endr" | "endm" => parents = scopes.pop().unwrap_or_default(),
            _ if row.kind == Kind::Macro => {
                let name = row.head.trim_end_matches('?');
                let depth = parents
                    .iter()
                    .rposition(|parent| rules[*parent].iter().any(|child| child == name))
                    .map_or(0, |index| index + 1);
                parents.truncate(depth);
                row.level += depth;
                if rules.contains_key(name) {
                    parents.push(name);
                }
            }
            _ => parents.clear(),
        }
    }
}
