use super::*;
use std::collections::HashSet;

#[derive(Default)]
pub(super) struct ProcessTree {
    rows: HashMap<u32, (u32, String)>,
    children: HashMap<u32, Vec<u32>>,
}
impl ProcessTree {
    pub fn add(&mut self, pid: u32, ppid: u32, comm: &str) {
        self.rows
            .insert(pid, (ppid, comm.replace(['\n', '\r'], " ")));
        self.children.entry(ppid).or_default().push(pid);
    }
    pub fn matches(&self, pids: &[u32], query: &str) -> bool {
        pids.iter()
            .any(|id| id.to_string() == query || self.rows[id].1.to_lowercase().contains(query))
    }
    pub fn describe(&self, pids: &[u32]) -> String {
        let mut stack: Vec<_> = pids
            .iter()
            .rev()
            .filter(|id| pids.binary_search(&self.rows[id].0).is_err())
            .map(|&id| (id, 0))
            .collect();
        let mut seen = HashSet::new();
        let mut lines = Vec::new();
        while let Some((pid, depth)) = stack.pop() {
            if !seen.insert(pid) {
                continue;
            }
            if lines.len() == 128 {
                lines.push("…".into());
                break;
            }
            lines.push(format!(
                "{}{} · {}",
                "  ".repeat(depth.min(12)),
                pid,
                self.rows[&pid].1
            ));
            if let Some(kids) = self.children.get(&pid) {
                let mut sorted = kids.clone();
                sorted.sort_unstable();
                stack.extend(sorted.into_iter().rev().map(|id| (id, depth + 1)));
            }
        }
        lines.join("\n")
    }
}

fn metrics(
    label: &str,
    load: Option<u64>,
    used: Option<u64>,
    total: Option<u64>,
) -> Option<String> {
    let mut values = Vec::new();
    if let Some(pct) = load.filter(|&v| v <= 100) {
        values.push(format!("GPU {pct}%"));
    }
    if let (Some(used), Some(total)) = (used, total) {
        if total > 0 && used <= total {
            values.push(format!("VRAM {used}/{total} MiB"));
        }
    }
    (!values.is_empty()).then(|| format!("{label} · {}", values.join(" · ")))
}
fn nvidia(csv: &str) -> Vec<String> {
    csv.lines()
        .take(8)
        .filter_map(|line| {
            let mut cells = line.split(',').map(|s| s.trim().parse().ok());
            metrics("NVIDIA", cells.next()?, cells.next()?, cells.next()?)
        })
        .collect()
}
fn amd(device: &Path) -> Option<String> {
    let read = |name: &str| fs::read_to_string(device.join(name)).ok();
    if read("vendor")?.trim() != "0x1002" {
        return None;
    }
    let number = |name| read(name)?.trim().parse::<u64>().ok();
    metrics(
        "AMD",
        number("gpu_busy_percent"),
        number("mem_info_vram_used").map(|n| n >> 20),
        number("mem_info_vram_total").map(|n| n >> 20),
    )
}
pub(super) fn gpu() -> String {
    let mut values = Vec::new();
    for entry in fs::read_dir("/sys/class/drm")
        .into_iter()
        .flatten()
        .flatten()
    {
        if entry
            .file_name()
            .to_string_lossy()
            .strip_prefix("card")
            .is_some_and(|n| n.parse::<u32>().is_ok())
        {
            values.extend(amd(&entry.path().join("device")));
        }
    }
    if Path::new("/proc/driver/nvidia/gpus").is_dir() {
        if let Some(tool) = which_bin("nvidia-smi") {
            if let Ok(buf) = crate::engine::timed_output(
                &tool,
                &[
                    "--query-gpu=utilization.gpu,memory.used,memory.total",
                    "--format=csv,noheader,nounits",
                ],
                Duration::from_millis(800),
            ) {
                values.extend(nvidia(&String::from_utf8_lossy(&buf)));
            }
        }
    }
    values.join("\n")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn descendants_include_other_app_groups_once() {
        let mut tree = ProcessTree::default();
        tree.add(2, 1, "worker");
        tree.add(5, 2, "other");
        tree.add(8, 5, "leaf");
        assert_eq!(
            tree.describe(&[2, 5]),
            "2 · worker\n  5 · other\n    8 · leaf"
        );
        assert!(tree.matches(&[2], "work") && tree.matches(&[5], "5"));
    }
    #[test]
    fn metrics_reject_unknown_load_and_bad_totals() {
        assert_eq!(
            nvidia("7, 12, 32\nN/A, 1, 4\n999, 1, 0"),
            ["NVIDIA · GPU 7% · VRAM 12/32 MiB", "NVIDIA · VRAM 1/4 MiB"]
        );
        assert_eq!(
            metrics("AMD", Some(40), Some(6), Some(5)).unwrap(),
            "AMD · GPU 40%"
        );
    }
}
