use super::*;
use std::collections::HashSet;

pub struct Sweep {
    first: usize,
    last: usize,
    base: HashSet<PathBuf>,
    remove: bool,
    y: i32,
}
impl App {
    pub fn chosen(&self) -> Vec<PathBuf> {
        if self.loading {
            return Vec::new();
        }
        self.rows
            .iter()
            .map(|&i| &self.data[i].path)
            .filter(|p| self.t().selected.contains(*p))
            .cloned()
            .collect()
    }
    pub fn select_all(&mut self) {
        if self.loading {
            return;
        }
        let t = &mut self.tabs[self.active];
        t.selected = self
            .rows
            .iter()
            .map(|&i| self.data[i].path.clone())
            .collect();
        t.anchor = Some(0);
        t.lead = self.rows.len().checked_sub(1);
        self.repaint()
    }
    pub fn pick(&mut self, i: usize, ctrl: bool, shift: bool, drag: bool) {
        if i >= self.rows.len() {
            return;
        }
        let t = &mut self.tabs[self.active];
        let first = if shift {
            t.anchor.unwrap_or(0).min(self.rows.len() - 1)
        } else {
            i
        };
        let remove = ctrl && !shift && t.selected.contains(&self.data[self.rows[i]].path);
        if !ctrl {
            t.selected.clear()
        }
        if drag {
            self.sweep = Some(Sweep {
                first,
                last: i,
                base: if ctrl {
                    t.selected.clone()
                } else {
                    HashSet::new()
                },
                remove,
                y: 0,
            });
            unsafe {
                SetCapture(self.w);
            }
        }
        t.anchor = Some(first);
        t.lead = Some(i);
        for &idx in &self.rows[first.min(i)..=first.max(i)] {
            let p = &self.data[idx].path;
            if remove {
                t.selected.remove(p);
            } else {
                t.selected.insert(p.clone());
            }
        }
        self.repaint()
    }
    pub fn stop_sweep(&mut self) {
        if self.sweep.take().is_some() {
            unsafe {
                KillTimer(self.w, 56);
                if GetCapture() == self.w {
                    ReleaseCapture();
                }
            }
        }
    }
    pub fn sweep_to(&mut self, y: Option<i32>) {
        if self.rows.is_empty() || unsafe { GetCapture() } != self.w {
            self.stop_sweep();
            return;
        }
        let Some(s) = &self.sweep else { return };
        let pos = y.unwrap_or(s.y);
        let cap = self.capacity();
        let offset = (pos - 260).div_euclid(36);
        let direction = if offset < 0 {
            -1
        } else if offset >= cap as i32 {
            1
        } else {
            0
        };
        if y.is_some() {
            unsafe {
                KillTimer(self.w, 56);
                if direction != 0 {
                    SetTimer(self.w, 56, 65, None);
                }
            }
        } else {
            self.scroll(direction)
        }
        let i = (self.t().top + offset.clamp(0, cap as i32 - 1) as usize).min(self.rows.len() - 1);
        let s = self.sweep.as_mut().unwrap();
        s.y = pos;
        if s.last == i {
            return;
        }
        let t = &mut self.tabs[self.active];
        // Only update rows crossed since the previous pointer position.
        for n in s.last.min(i)..=s.last.max(i) {
            let p = &self.data[self.rows[n]].path;
            let inside = (s.first.min(i)..=s.first.max(i)).contains(&n);
            if if inside {
                !s.remove
            } else {
                s.base.contains(p)
            } {
                t.selected.insert(p.clone());
            } else {
                t.selected.remove(p);
            }
        }
        t.lead = Some(i);
        s.last = i;
        self.repaint()
    }
}

pub fn shell_list(paths: &[PathBuf]) -> Vec<u16> {
    let mut buf = Vec::new();
    for p in paths {
        buf.extend(wide(p));
    }
    buf.push(0);
    buf
}

#[cfg(test)]
pub fn batch(paths: Vec<PathBuf>, dir: &Path, cut: bool) -> Vec<(PathBuf, io::Error)> {
    paths
        .into_iter()
        .filter_map(|p| transfer(&p, dir, cut).err().map(|e| (p, e)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mixed_transfer_and_conflict() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!(
            "rf-multi-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root)?;
        let files = vec![root.join("a.txt"), root.join("b.txt"), root.join("thư mục")];
        let copy = root.join("copy");
        let moved = root.join("moved");
        for d in [&copy, &moved, &files[2]] {
            fs::create_dir(d)?;
        }
        for f in &files[..2] {
            fs::write(f, "new")?;
        }
        fs::write(files[2].join("child"), "nested")?;
        fs::write(copy.join("a.txt"), "old")?;
        let failures = batch(files.clone(), &copy, false);
        assert_eq!(failures.len(), 1);
        assert_eq!(failures[0].0, files[0]);
        assert_eq!(fs::read_to_string(copy.join("a.txt"))?, "old");
        assert_eq!(fs::read_to_string(copy.join("b.txt"))?, "new");
        assert_eq!(fs::read_to_string(copy.join("thư mục/child"))?, "nested");
        let mut expected = files.iter().flat_map(wide).collect::<Vec<_>>();
        expected.push(0);
        let list = shell_list(&files);
        assert_eq!(list, expected);
        assert!(list.ends_with(&[0, 0]));
        assert!(batch(files.clone(), &moved, true).is_empty());
        assert!(files
            .iter()
            .all(|p| !p.exists() && moved.join(p.file_name().unwrap()).exists()));
        fs::remove_dir_all(root)
    }
}
