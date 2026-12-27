//! A fixed two-page desk. No filesystem, terminal or authorization service.
#[derive(Clone, Copy)]
pub struct File {
    pub hit: usize,
    pub total: usize,
    pub version: u8,
}
#[derive(Debug, PartialEq)]
pub enum Answer {
    Lines(usize, usize),
    Empty,
    Select,
    First,
    Last,
    Invalid,
    Page,
    Stop,
}
#[derive(Default)]
pub struct Desk {
    page: usize,
    selected: Option<(usize, usize, usize)>,
    versions: [Option<u8>; 4],
    pub reads: usize,
    stopped: bool,
}

impl Desk {
    pub fn enter(&mut self, key: &str, files: &[File; 4]) -> Answer {
        use Answer::*;
        if self.stopped {
            return Stop;
        }
        match key {
            "l" | "/needle" | "r" => {
                self.versions.fill(None);
                self.page = 0;
                self.selected = None;
                Page
            }
            "n" if self.page == 0 => self.change(2),
            "p" if self.page == 2 => self.change(0),
            "+" | "-" => self.move_by(key, files),
            _ => {
                let Some(id) = key.parse::<usize>().ok().and_then(|n| n.checked_sub(1)) else {
                    return Invalid;
                };
                if !(self.page..self.page + 2).contains(&id) {
                    return Invalid;
                }
                self.read(id, files[id].hit, files[id])
            }
        }
    }

    fn change(&mut self, page: usize) -> Answer {
        self.page = page;
        self.selected = None;
        Answer::Page
    }

    fn move_by(&mut self, key: &str, files: &[File; 4]) -> Answer {
        use Answer::*;
        let Some((id, start, total)) = self.selected else {
            return Select;
        };
        if total == 0 {
            return Empty;
        }
        let next = match key {
            "+" if total - start < 6 => return Last,
            "+" => start + 6,
            _ if start == 1 => return First,
            _ => start.saturating_sub(6).max(1),
        };
        self.read(id, next, files[id])
    }

    fn read(&mut self, id: usize, start: usize, file: File) -> Answer {
        self.reads += 1;
        // This mock version covers the entire original candidate.
        if self.versions[id].is_some_and(|v| v != file.version) {
            self.stopped = true;
            return Answer::Stop;
        }
        self.versions[id] = Some(file.version);
        self.selected = Some((id, start, file.total));
        if file.total == 0 {
            Answer::Empty
        } else {
            Answer::Lines(start, start.saturating_add(5).min(file.total))
        }
    }
}
