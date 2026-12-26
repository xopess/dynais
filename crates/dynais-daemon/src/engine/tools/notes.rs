use super::*;
#[derive(Default)]
pub(super) struct Notes {
    loaded: bool,
    failed: bool,
    selected: u64,
    entries: BTreeMap<u64, String>,
    revision: u64,
    queue: Vec<(String, String)>,
}
impl Notes {
    pub fn view(&self) -> Value {
        let rows = self
            .entries
            .iter()
            .rev()
            .map(|(id, text)| json!({"id":id,"text":text}))
            .collect::<Vec<_>>();
        json!({"ready":self.loaded,"error":self.failed,"selected":self.selected,"rows":rows})
    }
    fn mutate(&mut self, op: &str, arg: &str) -> bool {
        match op {
            "show" => return true,
            "new" if self.entries.len() < 100 && arg.chars().count() <= 4096 => {
                self.selected = self.entries.keys().next_back().copied().unwrap_or_default() + 1;
                self.entries.insert(self.selected, arg.to_owned());
            }
            "select" => {
                let Some(id) = arg.parse().ok().filter(|id| self.entries.contains_key(id)) else {
                    return false;
                };
                self.selected = id;
                return true;
            }
            "edit" => {
                let Some((key, text)) = arg.split_once(':') else {
                    return false;
                };
                if key.parse() != Ok(self.selected) || text.chars().count() > 4096 {
                    return false;
                }
                let Some(current) = self.entries.get_mut(&self.selected) else {
                    return false;
                };
                if current == text {
                    return false;
                }
                *current = text.to_owned();
            }
            "delete" if arg.parse() == Ok(self.selected) => {
                self.entries.remove(&self.selected);
                self.selected = self.entries.keys().next_back().copied().unwrap_or_default();
            }
            _ => return false,
        }
        self.revision += 1;
        true
    }
}

impl DynaisEngine {
    pub(in crate::engine) fn note(self: &Arc<Self>, op: &str, arg: &str) {
        if !matches!(op, "show" | "new" | "edit" | "select" | "delete") {
            return;
        }
        let mut st = self.state.state_guard();
        let queue = &mut st.tools.notes.queue;
        // Merge adjacent changes to one note. Keep create/select/delete in order.
        if op == "edit" {
            if let Some((prev, value)) = queue.last_mut() {
                if prev == "edit"
                    && value.split_once(':').map(|p| p.0) == arg.split_once(':').map(|p| p.0)
                {
                    arg.clone_into(value);
                    return;
                }
            }
        }
        queue.push((op.to_owned(), arg.to_owned()));
        if queue.len() > 1 {
            return;
        }
        drop(st);
        let eng = self.clone();
        WRITES.run(move || {
            let path = config_dir().join("quick-notes.json");
            if !eng.state.state_guard().tools.notes.loaded {
                let data = read_private::<BTreeMap<u64, String>>(&path, 3_000_000);
                let mut st = eng.state.state_guard();
                let notes = &mut st.tools.notes;
                if let Some(entries) = data.filter(|rows| {
                    rows.len() <= 100
                        && rows.iter().all(|(n, s)| {
                            *n > 0 && *n < 9_000_000_000_000_000 && s.chars().count() <= 4096
                        })
                }) {
                    notes.entries = entries;
                    notes.selected = notes
                        .entries
                        .keys()
                        .next_back()
                        .copied()
                        .unwrap_or_default();
                    notes.loaded = true;
                    notes.failed = false;
                } else {
                    notes.queue.clear();
                    notes.failed = true;
                    drop(st);
                    eng.emit_groups(SIG_TOOLS, 0);
                    return;
                }
            }
            let mut st = eng.state.state_guard();
            let n = &mut st.tools.notes;
            let before = n.revision;
            let mut changed = false;
            for (op, arg) in std::mem::take(&mut n.queue) {
                changed |= n.mutate(&op, &arg);
            }
            if !changed {
                return;
            }
            let save = (n.revision != before).then(|| n.entries.clone());
            drop(st);
            if let Some(entries) = save {
                let failed = !write_private(&path, &entries);
                eng.state.state_guard().tools.notes.failed = failed;
            }
            eng.emit_groups(SIG_TOOLS, 0);
        });
    }
}
#[test]
fn quick_note_rejects_late_edits_and_limits_text() {
    let mut n = Notes::default();
    assert!(n.mutate("new", "Bir"));
    assert!(n.mutate("new", "İki"));
    assert!(!n.mutate("edit", "1:Geç"));
    assert!(n.mutate("edit", "2:İki:2"));
    assert!(!n.mutate("edit", &format!("2:{}", "a".repeat(4097))));
    assert_eq!(n.entries[&2], "İki:2");
    assert!(n.mutate("delete", "2"));
    assert_eq!(n.selected, 1);
}
