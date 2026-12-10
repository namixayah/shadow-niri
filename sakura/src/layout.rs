//! The layout, independent of Wayland: workspaces stacked vertically, each a strip of columns that scrolls
//! sideways (like niri), floating windows on top, one full-screen window, and the 箱 shelf workspace
//! where minimized windows wait. Everything is in logical pixels of the output's working area.

pub type WinId = u64;
pub const SHELF: &str = "箱";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }
    pub fn contains(&self, px: f64, py: f64) -> bool {
        px >= self.x && py >= self.y && px < self.x + self.w && py < self.y + self.h
    }
}

#[derive(Debug, Clone)]
pub struct Column {
    pub wins: Vec<WinId>,
    pub active: usize,
    /// fraction of the working width
    pub width: f64,
    pub maximized: bool,
}

#[derive(Debug, Clone)]
pub struct Floating {
    pub id: WinId,
    pub rect: Rect,
}

#[derive(Debug, Clone)]
pub struct Workspace {
    pub id: u64,
    pub name: Option<String>,
    pub cols: Vec<Column>,
    pub active_col: usize,
    pub floating: Vec<Floating>,
    pub focus_floating: bool,
    /// horizontal scroll of the strip
    pub view_x: f64,
}

impl Workspace {
    fn new(id: u64) -> Self {
        Self { id, name: None, cols: vec![], active_col: 0, floating: vec![], focus_floating: false, view_x: 0.0 }
    }
    pub fn is_empty(&self) -> bool {
        self.cols.is_empty() && self.floating.is_empty()
    }
    pub fn is_shelf(&self) -> bool {
        self.name.as_deref() == Some(SHELF)
    }
    pub fn has(&self, w: WinId) -> bool {
        self.cols.iter().any(|c| c.wins.contains(&w)) || self.floating.iter().any(|f| f.id == w)
    }
    pub fn windows(&self) -> Vec<WinId> {
        let mut v: Vec<WinId> = self.cols.iter().flat_map(|c| c.wins.iter().copied()).collect();
        v.extend(self.floating.iter().map(|f| f.id));
        v
    }
    pub fn active_window(&self) -> Option<WinId> {
        if self.focus_floating {
            if let Some(f) = self.floating.last() {
                return Some(f.id);
            }
        }
        let c = self.cols.get(self.active_col)?;
        c.wins.get(c.active).copied().or_else(|| self.floating.last().map(|f| f.id))
    }
    fn pos_of(&self, w: WinId) -> Option<(usize, usize)> {
        self.cols.iter().enumerate().find_map(|(ci, c)| c.wins.iter().position(|x| *x == w).map(|wi| (ci, wi)))
    }
    fn remove(&mut self, w: WinId) -> bool {
        if let Some(i) = self.floating.iter().position(|f| f.id == w) {
            self.floating.remove(i);
            if self.floating.is_empty() {
                self.focus_floating = false;
            }
            return true;
        }
        if let Some((ci, wi)) = self.pos_of(w) {
            let c = &mut self.cols[ci];
            c.wins.remove(wi);
            if c.active >= c.wins.len() && c.active > 0 {
                c.active -= 1;
            }
            if c.wins.is_empty() {
                self.cols.remove(ci);
                if self.active_col >= self.cols.len() && self.active_col > 0 {
                    self.active_col -= 1;
                } else if ci < self.active_col {
                    self.active_col -= 1;
                }
            }
            return true;
        }
        false
    }
}

#[derive(Debug, Clone)]
pub struct Config {
    pub gaps: f64,
    pub bar_h: f64,
    pub default_width: f64,
    pub presets: Vec<f64>,
    pub center_single: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self { gaps: 12.0, bar_h: 24.0, default_width: 0.5, presets: vec![1.0 / 3.0, 0.5, 2.0 / 3.0], center_single: true }
    }
}

/// Where a tiled window was when it was floated (TUI mode floats every GUI window; Mod+V floats one), so
/// tiling it again puts it back in its slot instead of next to whatever has focus. Neighbours, not
/// indices: they stay right whatever order the windows come back in.
#[derive(Debug, Clone)]
pub struct Home {
    pub ws_id: u64,
    pub col: usize,
    pub row: usize,
    pub width: f64,
    pub maximized: bool,
    /// the others in its column, top to bottom
    pub mates: Vec<WinId>,
    /// windows of the columns to its left, nearest column first
    pub lefts: Vec<WinId>,
    /// windows of the columns to its right, nearest column first
    pub rights: Vec<WinId>,
}

#[derive(Debug, Clone)]
pub struct Layout {
    pub ws: Vec<Workspace>,
    pub active: usize,
    pub previous: usize,
    pub fullscreen: Option<WinId>,
    next_ws: u64,
    pub cfg: Config,
    /// tiled slots of floated windows
    pub homes: std::collections::HashMap<WinId, Home>,
    /// where each window last floated (relative to the working area)
    pub float_mem: std::collections::HashMap<WinId, Rect>,
}

/// Where one window ends up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed {
    pub id: WinId,
    /// the whole tile: title bar + window
    pub tile: Rect,
    /// the client area
    pub win: Rect,
    pub floating: bool,
    pub fullscreen: bool,
    pub focused: bool,
}

impl Layout {
    pub fn new(cfg: Config) -> Self {
        let mut l = Self {
            ws: vec![], active: 0, previous: 0, fullscreen: None, next_ws: 1, cfg,
            homes: Default::default(), float_mem: Default::default(),
        };
        l.push_ws();
        l
    }

    fn push_ws(&mut self) -> usize {
        // ids are unique across every screen's workspaces (waybar and `niri msg` key on them)
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.next_ws = id + 1;
        self.ws.push(Workspace::new(id));
        self.ws.len() - 1
    }

    /// niri's rule: always exactly one empty workspace at the end (after the shelf, the shelf sits second to
    /// last); empty unnamed workspaces that aren't in view go away.
    pub fn tidy(&mut self) {
        let cur = self.ws[self.active].id;
        let prev = self.ws.get(self.previous).map(|w| w.id);
        let last = self.ws.len() - 1;
        let mut keep = vec![];
        for (i, w) in self.ws.iter().enumerate() {
            let empty_unnamed = w.is_empty() && w.name.is_none();
            if !empty_unnamed || w.id == cur || i == last {
                keep.push(w.clone());
            }
        }
        self.ws = keep;
        if !self.ws.last().map(|w| w.is_empty() && w.name.is_none()).unwrap_or(false) {
            self.push_ws();
        }
        // the shelf goes just before the trailing empty workspace
        if let Some(si) = self.ws.iter().position(|w| w.is_shelf()) {
            let target = self.ws.len() - 2;
            if si != target && self.ws.len() >= 2 {
                let s = self.ws.remove(si);
                self.ws.insert(target.min(self.ws.len()), s);
            }
        }
        self.active = self.ws.iter().position(|w| w.id == cur).unwrap_or(0);
        self.previous = prev.and_then(|p| self.ws.iter().position(|w| w.id == p)).unwrap_or(self.active);
    }

    pub fn cur(&self) -> &Workspace {
        &self.ws[self.active]
    }
    pub fn cur_mut(&mut self) -> &mut Workspace {
        &mut self.ws[self.active]
    }

    pub fn ws_of(&self, w: WinId) -> Option<usize> {
        self.ws.iter().position(|x| x.has(w))
    }

    pub fn focused(&self) -> Option<WinId> {
        if let Some(f) = self.fullscreen {
            if self.cur().has(f) {
                return Some(f);
            }
        }
        self.cur().active_window()
    }

    pub fn all_windows(&self) -> Vec<WinId> {
        self.ws.iter().flat_map(|w| w.windows()).collect()
    }

    // ------------------------------------------------------------------ adding / removing
    pub fn add(&mut self, w: WinId, floating: Option<(f64, f64)>, area: Rect) {
        let i = self.active;
        self.insert(i, w, floating, area);
        self.tidy();
    }

    /// Puts a window on workspace i without tidying (so the workspace it came from survives until the
    /// caller has decided where the view goes).
    fn insert(&mut self, i: usize, w: WinId, floating: Option<(f64, f64)>, area: Rect) {
        let width = self.cfg.default_width;
        let ws = &mut self.ws[i];
        if let Some((fw, fh)) = floating {
            let fw = fw.min(area.w - 40.0).max(120.0);
            let fh = fh.min(area.h - 40.0).max(80.0);
            ws.floating.push(Floating { id: w, rect: Rect::new((area.w - fw) / 2.0, (area.h - fh) / 2.0, fw, fh) });
            ws.focus_floating = true;
        } else {
            let at = if ws.cols.is_empty() { 0 } else { ws.active_col + 1 };
            ws.cols.insert(at, Column { wins: vec![w], active: 0, width, maximized: false });
            ws.active_col = at;
            ws.focus_floating = false;
        }
    }

    pub fn remove(&mut self, w: WinId) {
        for ws in &mut self.ws {
            ws.remove(w);
        }
        self.homes.remove(&w);
        self.float_mem.remove(&w);
        if self.fullscreen == Some(w) {
            self.fullscreen = None;
        }
        self.tidy();
    }

    // ------------------------------------------------------------------ focus
    pub fn focus_window(&mut self, w: WinId) {
        let Some(i) = self.ws_of(w) else { return };
        if i != self.active {
            self.previous = self.active;
            self.active = i;
        }
        let ws = &mut self.ws[i];
        if let Some(fi) = ws.floating.iter().position(|f| f.id == w) {
            let f = ws.floating.remove(fi);
            ws.floating.push(f);
            ws.focus_floating = true;
        } else if let Some((ci, wi)) = ws.pos_of(w) {
            ws.active_col = ci;
            ws.cols[ci].active = wi;
            ws.focus_floating = false;
        }
        self.tidy();
    }

    pub fn focus_col(&mut self, d: i32) -> bool {
        let ws = self.cur_mut();
        if ws.cols.is_empty() {
            return false;
        }
        ws.focus_floating = false;
        let n = ws.active_col as i32 + d;
        if n < 0 || n >= ws.cols.len() as i32 {
            return false;
        }
        ws.active_col = n as usize;
        true
    }

    pub fn focus_col_edge(&mut self, last: bool) {
        let ws = self.cur_mut();
        if !ws.cols.is_empty() {
            ws.active_col = if last { ws.cols.len() - 1 } else { 0 };
            ws.focus_floating = false;
        }
    }

    pub fn focus_win_in_col(&mut self, d: i32) -> bool {
        let ws = self.cur_mut();
        let Some(c) = ws.cols.get_mut(ws.active_col) else { return false };
        let n = c.active as i32 + d;
        if n < 0 || n >= c.wins.len() as i32 {
            return false;
        }
        c.active = n as usize;
        true
    }

    pub fn toggle_focus_floating(&mut self) {
        let ws = self.cur_mut();
        if ws.focus_floating {
            ws.focus_floating = false;
        } else if !ws.floating.is_empty() {
            ws.focus_floating = true;
        }
    }

    // ------------------------------------------------------------------ workspaces
    /// Index of the next workspace in direction d, skipping the 箱 shelf.
    fn step_ws(&self, d: i32) -> usize {
        let mut i = self.active as i32;
        loop {
            i += d;
            if i < 0 {
                return self.active;
            }
            if i >= self.ws.len() as i32 {
                return self.active;
            }
            if !self.ws[i as usize].is_shelf() {
                return i as usize;
            }
        }
    }

    pub fn focus_ws_rel(&mut self, d: i32) -> bool {
        let n = self.step_ws(d);
        if n == self.active {
            return false;
        }
        self.previous = self.active;
        self.active = n;
        self.tidy();
        true
    }

    /// 1-based index, like niri's `focus-workspace 3`; a name works too.
    pub fn ws_index(&self, r: &str) -> Option<usize> {
        if let Ok(n) = r.parse::<usize>() {
            if n == 0 {
                return None;
            }
            return Some((n - 1).min(self.ws.len() - 1));
        }
        self.ws.iter().position(|w| w.name.as_deref() == Some(r))
    }

    pub fn focus_ws(&mut self, i: usize) {
        if i < self.ws.len() && i != self.active {
            self.previous = self.active;
            self.active = i;
            self.tidy();
        }
    }

    pub fn focus_ws_previous(&mut self) {
        let p = self.previous;
        self.focus_ws(p);
    }

    /// Move a window to workspace i (keeps floating/tiled), optionally following it.
    pub fn move_to_ws(&mut self, w: WinId, i: usize, follow: bool, area: Rect) {
        let Some(from) = self.ws_of(w) else { return };
        if from == i || i >= self.ws.len() {
            return;
        }
        let tid = self.ws[i].id;
        let floating = self.ws[from].floating.iter().find(|f| f.id == w).map(|f| (f.rect.w, f.rect.h));
        self.ws[from].remove(w);
        if self.fullscreen == Some(w) {
            self.fullscreen = None;
        }
        let cur = self.ws[self.active].id;
        // add into target (no tidy yet: the workspace it left, now maybe empty, is still the one in view)
        let ti = self.ws.iter().position(|x| x.id == tid).unwrap();
        self.insert(ti, w, floating, area);
        if follow {
            self.previous = self.ws.iter().position(|x| x.id == cur).unwrap_or(0);
            self.active = ti;
        } else {
            self.active = self.ws.iter().position(|x| x.id == cur).unwrap_or(0);
        }
        self.tidy();
    }

    pub fn move_col_to_ws(&mut self, i: usize, follow: bool, area: Rect) {
        let ws = self.cur();
        let Some(c) = ws.cols.get(ws.active_col) else {
            if let Some(w) = ws.active_window() {
                self.move_to_ws(w, i, follow, area);
            }
            return;
        };
        let wins = c.wins.clone();
        for w in wins {
            self.move_to_ws(w, i, follow, area);
        }
    }

    pub fn move_col_to_ws_rel(&mut self, d: i32, area: Rect) {
        let n = self.step_ws(d);
        if n != self.active {
            self.move_col_to_ws(n, true, area);
        }
    }

    pub fn set_ws_name(&mut self, name: Option<String>, i: usize) {
        if let Some(n) = &name {
            for w in &mut self.ws {
                if w.name.as_deref() == Some(n) {
                    w.name = None;
                }
            }
        }
        if let Some(w) = self.ws.get_mut(i) {
            w.name = name;
        }
        self.tidy();
    }

    // ------------------------------------------------------------------ the 箱 shelf (minimize)
    pub fn shelf_index(&mut self) -> usize {
        if let Some(i) = self.ws.iter().position(|w| w.is_shelf()) {
            return i;
        }
        let i = self.push_ws();
        self.ws[i].name = Some(SHELF.into());
        self.tidy();
        self.ws.iter().position(|w| w.is_shelf()).unwrap()
    }

    pub fn is_shelved(&self, w: WinId) -> bool {
        self.ws.iter().any(|x| x.is_shelf() && x.has(w))
    }

    pub fn minimize(&mut self, w: WinId, area: Rect) -> bool {
        if self.is_shelved(w) || self.ws_of(w).is_none() {
            return false;
        }
        let s = self.shelf_index();
        self.move_to_ws(w, s, false, area);
        true
    }

    pub fn restore(&mut self, w: WinId, area: Rect) -> bool {
        if !self.is_shelved(w) {
            return false;
        }
        let here = self.active;
        self.move_to_ws(w, here, true, area);
        if let Some(s) = self.ws.iter().position(|x| x.is_shelf()) {
            if self.ws[s].is_empty() {
                self.ws[s].name = None;
            }
        }
        self.focus_window(w);
        true
    }

    // ------------------------------------------------------------------ column operations
    pub fn move_col(&mut self, d: i32) {
        let ws = self.cur_mut();
        let n = ws.active_col as i32 + d;
        if ws.cols.is_empty() || n < 0 || n >= ws.cols.len() as i32 {
            return;
        }
        ws.cols.swap(ws.active_col, n as usize);
        ws.active_col = n as usize;
    }

    /// Move the focused window up/down inside its column; false at the edge (caller may go to a workspace).
    pub fn move_win_in_col(&mut self, d: i32) -> bool {
        let ws = self.cur_mut();
        let Some(c) = ws.cols.get_mut(ws.active_col) else { return false };
        let n = c.active as i32 + d;
        if n < 0 || n >= c.wins.len() as i32 {
            return false;
        }
        c.wins.swap(c.active, n as usize);
        c.active = n as usize;
        true
    }

    /// consume-or-expel: put the window into the neighbouring column, or out into its own column.
    pub fn consume_or_expel(&mut self, d: i32) {
        let ws = self.cur_mut();
        if ws.cols.is_empty() {
            return;
        }
        let ci = ws.active_col;
        if ws.cols[ci].wins.len() > 1 {
            // expel
            let c = &mut ws.cols[ci];
            let w = c.wins.remove(c.active);
            if c.active >= c.wins.len() {
                c.active = c.wins.len() - 1;
            }
            let width = c.width;
            let at = if d < 0 { ci } else { ci + 1 };
            ws.cols.insert(at, Column { wins: vec![w], active: 0, width, maximized: false });
            ws.active_col = at;
        } else {
            let n = ci as i32 + d;
            if n < 0 || n >= ws.cols.len() as i32 {
                return;
            }
            let w = ws.cols[ci].wins[0];
            ws.cols.remove(ci);
            let n = if (n as usize) > ci { n as usize - 1 } else { n as usize };
            ws.cols[n].wins.push(w);
            ws.cols[n].active = ws.cols[n].wins.len() - 1;
            ws.active_col = n;
        }
    }

    pub fn expel(&mut self) {
        let ws = self.cur();
        if ws.cols.get(ws.active_col).map(|c| c.wins.len() > 1).unwrap_or(false) {
            self.consume_or_expel(1);
        }
    }

    pub fn maximize_col(&mut self) {
        let ws = self.cur_mut();
        if let Some(c) = ws.cols.get_mut(ws.active_col) {
            c.maximized = !c.maximized;
        }
    }

    pub fn set_col_width(&mut self, spec: &str) {
        let presets = self.cfg.presets.clone();
        let ws = self.cur_mut();
        let Some(c) = ws.cols.get_mut(ws.active_col) else { return };
        c.maximized = false;
        let s = spec.trim();
        if let Some(p) = s.strip_suffix('%') {
            if let Ok(v) = p.trim_start_matches(['+', '-']).parse::<f64>() {
                let v = v / 100.0;
                c.width = if s.starts_with('+') {
                    c.width + v
                } else if s.starts_with('-') {
                    c.width - v
                } else {
                    v
                };
            }
        } else if s == "cycle" {
            let i = presets.iter().position(|p| (*p - c.width).abs() < 0.01).map(|i| (i + 1) % presets.len()).unwrap_or(0);
            c.width = presets.get(i).copied().unwrap_or(0.5);
        }
        c.width = c.width.clamp(0.1, 1.0);
    }

    pub fn center_col(&mut self, area_w: f64) {
        let gaps = self.cfg.gaps;
        let ws = self.cur_mut();
        let xs = col_xs(ws, area_w, gaps);
        if let Some((x, w)) = xs.get(ws.active_col) {
            ws.view_x = x + w / 2.0 - area_w / 2.0;
        }
    }

    pub fn toggle_floating(&mut self, w: WinId, area: Rect) {
        let Some(i) = self.ws_of(w) else { return };
        let default_width = self.cfg.default_width;
        let ws = &mut self.ws[i];
        if let Some(fi) = ws.floating.iter().position(|f| f.id == w) {
            // floating → tiled: back to the slot it floated from, when that workspace is this one
            let f = ws.floating.remove(fi);
            self.float_mem.insert(w, f.rect);
            let home = self.homes.remove(&w).filter(|h| h.ws_id == ws.id);
            let col_of = |ws: &Workspace, x: WinId| ws.cols.iter().position(|c| c.wins.contains(&x));
            let mut placed = false;
            if let Some(h) = &home {
                // a window that shared its column is back already: join it, in the old order
                if let Some(ci) = h.mates.iter().find_map(|m| col_of(ws, *m)) {
                    let c = &mut ws.cols[ci];
                    let at = c.wins.iter().position(|x| {
                        h.mates.iter().position(|m| m == x).map(|mi| mi >= h.row).unwrap_or(false)
                    }).unwrap_or(c.wins.len());
                    c.wins.insert(at, w);
                    c.active = at;
                    ws.active_col = ci;
                    placed = true;
                } else {
                    // its own column again: after the nearest left neighbour still tiled, or before the
                    // nearest right one, or at its old index
                    let at = h.lefts.iter().find_map(|x| col_of(ws, *x)).map(|ci| ci + 1)
                        .or_else(|| h.rights.iter().find_map(|x| col_of(ws, *x)))
                        .unwrap_or(h.col.min(ws.cols.len()));
                    ws.cols.insert(at, Column { wins: vec![w], active: 0, width: h.width, maximized: h.maximized });
                    ws.active_col = at;
                    placed = true;
                }
            }
            if !placed {
                let at = if ws.cols.is_empty() { 0 } else { ws.active_col + 1 };
                ws.cols.insert(at, Column { wins: vec![w], active: 0, width: default_width, maximized: false });
                ws.active_col = at;
            }
            ws.focus_floating = false;
        } else {
            // tiled → floating: remember the slot, float where it floated last time (else cascade from the centre)
            if let Some((ci, wi)) = ws.pos_of(w) {
                let firsts = |r: &mut dyn Iterator<Item = &Column>| -> Vec<WinId> { r.flat_map(|c| c.wins.iter().copied()).collect() };
                let c = &ws.cols[ci];
                self.homes.insert(w, Home {
                    ws_id: ws.id,
                    col: ci,
                    row: wi,
                    width: c.width,
                    maximized: c.maximized,
                    mates: c.wins.clone(),
                    lefts: firsts(&mut ws.cols[..ci].iter().rev()),
                    rights: firsts(&mut ws.cols[ci + 1..].iter()),
                });
            }
            ws.remove(w);
            let rect = self.float_mem.get(&w).copied().unwrap_or_else(|| {
                let k = ws.floating.len() as f64;
                let (fw, fh) = (area.w * 0.5, area.h * 0.6);
                Rect::new(((area.w - fw) / 2.0 + 32.0 * k).min(area.w - fw), ((area.h - fh) / 2.0 + 28.0 * k).min(area.h - fh), fw, fh)
            });
            ws.floating.push(Floating { id: w, rect });
            ws.focus_floating = true;
        }
        self.tidy();
    }

    pub fn set_floating(&mut self, w: WinId, floating: bool, area: Rect) {
        let is = self.ws_of(w).map(|i| self.ws[i].floating.iter().any(|f| f.id == w)).unwrap_or(false);
        if is != floating {
            self.toggle_floating(w, area);
        }
    }

    /// A floating window's rectangle, relative to its screen's working area (what move_floating sets).
    pub fn floating_rect(&self, w: WinId) -> Option<Rect> {
        self.ws.iter().flat_map(|ws| ws.floating.iter()).find(|f| f.id == w).map(|f| f.rect)
    }

    /// Takes a window out of this screen's layout, keeping whether it floated (for moving it to another screen).
    pub fn take(&mut self, w: WinId) -> Option<Option<(f64, f64)>> {
        let i = self.ws_of(w)?;
        let fl = self.ws[i].floating.iter().find(|f| f.id == w).map(|f| (f.rect.w, f.rect.h));
        self.remove(w);
        Some(fl)
    }

    /// Workspaces of a screen that went away: appended here (before the trailing empty one).
    pub fn adopt(&mut self, mut other: Layout) {
        let cur = self.ws[self.active].id;
        let at = self.ws.len().saturating_sub(1);
        let moved: Vec<Workspace> = other.ws.drain(..).filter(|w| !w.is_empty()).map(|mut w| {
            if w.is_shelf() && self.ws.iter().any(|x| x.is_shelf()) {
                w.name = None;
            }
            w
        }).collect();
        for (k, w) in moved.into_iter().enumerate() {
            self.ws.insert(at + k, w);
        }
        self.active = self.ws.iter().position(|w| w.id == cur).unwrap_or(0);
        self.tidy();
    }

    pub fn move_floating(&mut self, w: WinId, x: f64, y: f64) {
        for ws in &mut self.ws {
            if let Some(f) = ws.floating.iter_mut().find(|f| f.id == w) {
                f.rect.x = x;
                f.rect.y = y;
            }
        }
    }

    pub fn is_floating(&self, w: WinId) -> bool {
        self.ws.iter().any(|ws| ws.floating.iter().any(|f| f.id == w))
    }

    pub fn toggle_fullscreen(&mut self, w: WinId) {
        self.fullscreen = if self.fullscreen == Some(w) { None } else { Some(w) };
    }

    pub fn pos_in_scrolling(&self, w: WinId) -> Option<(usize, usize)> {
        let ws = &self.ws[self.ws_of(w)?];
        ws.pos_of(w).map(|(c, r)| (c + 1, r + 1))
    }

    // ------------------------------------------------------------------ geometry
    /// Places the windows of the workspace in view. `area` is the output's working area (without the bar).
    pub fn arrange(&mut self, area: Rect, full: Rect) -> Vec<Placed> {
        let cfg = self.cfg.clone();
        let focused = self.focused();
        let fs = self.fullscreen.filter(|f| self.cur().has(*f));
        let ws = &mut self.ws[self.active];
        let g = cfg.gaps;
        let mut out = vec![];
        let xs = col_xs(ws, area.w, g);
        // keep the active column in view
        if let Some((x, w)) = xs.get(ws.active_col).copied() {
            let total: f64 = xs.last().map(|(x, w)| x + w + g).unwrap_or(0.0);
            if ws.cols.len() == 1 && cfg.center_single {
                ws.view_x = x + w / 2.0 - area.w / 2.0;
            } else if total <= area.w {
                ws.view_x = 0.0;
            } else if x - g < ws.view_x {
                ws.view_x = x - g;
            } else if x + w + g > ws.view_x + area.w {
                ws.view_x = x + w + g - area.w;
            }
        }
        for (ci, c) in ws.cols.iter().enumerate() {
            let (cx, cw) = xs[ci];
            let n = c.wins.len().max(1) as f64;
            let th = (area.h - g * (n + 1.0)) / n;
            for (wi, w) in c.wins.iter().enumerate() {
                let tile = Rect::new(area.x + cx - ws.view_x, area.y + g + wi as f64 * (th + g), cw, th);
                out.push(Placed {
                    id: *w,
                    tile,
                    win: Rect::new(tile.x, tile.y + cfg.bar_h, tile.w, (tile.h - cfg.bar_h).max(1.0)),
                    floating: false,
                    fullscreen: false,
                    focused: focused == Some(*w),
                });
            }
        }
        for f in &ws.floating {
            let tile = Rect::new(area.x + f.rect.x, area.y + f.rect.y - cfg.bar_h, f.rect.w, f.rect.h + cfg.bar_h);
            out.push(Placed {
                id: f.id,
                tile,
                win: Rect::new(tile.x, tile.y + cfg.bar_h, tile.w, f.rect.h),
                floating: true,
                fullscreen: false,
                focused: focused == Some(f.id),
            });
        }
        if let Some(fw) = fs {
            for p in out.iter_mut().filter(|p| p.id == fw) {
                p.tile = full;
                p.win = full;
                p.fullscreen = true;
            }
        }
        out
    }
}

/// x offset and width of each column of a workspace.
fn col_xs(ws: &Workspace, area_w: f64, g: f64) -> Vec<(f64, f64)> {
    let mut x = g;
    ws.cols
        .iter()
        .map(|c| {
            let w = if c.maximized { area_w - 2.0 * g } else { (c.width * (area_w - g) - g).max(80.0) };
            let r = (x, w);
            x += w + g;
            r
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn area() -> Rect {
        Rect::new(0.0, 30.0, 1600.0, 870.0)
    }

    #[test]
    fn add_focus_remove() {
        let mut l = Layout::new(Config::default());
        l.add(1, None, area());
        l.add(2, None, area());
        assert_eq!(l.focused(), Some(2));
        assert_eq!(l.ws.len(), 2); // one empty trailing
        l.focus_col(-1);
        assert_eq!(l.focused(), Some(1));
        l.remove(1);
        assert_eq!(l.focused(), Some(2));
    }

    #[test]
    fn shelf_minimize_restore_and_skip() {
        let mut l = Layout::new(Config::default());
        l.add(1, None, area());
        l.add(2, None, area());
        assert!(l.minimize(2, area()));
        assert!(l.is_shelved(2));
        assert_eq!(l.focused(), Some(1));
        let names: Vec<_> = l.ws.iter().map(|w| w.name.clone()).collect();
        assert_eq!(names, vec![None, Some(SHELF.to_string()), None]);
        // workspace down skips the shelf
        assert!(l.focus_ws_rel(1));
        assert!(!l.ws[l.active].is_shelf());
        l.focus_ws(0);
        assert!(l.restore(2, area()));
        assert_eq!(l.focused(), Some(2));
        assert!(!l.ws.iter().any(|w| w.is_shelf()));
    }

    #[test]
    fn float_and_tile_back_keeps_the_slot() {
        // columns: [1] [2 over 3] [4], widths differ; float 2, 3 and 4 (TUI mode), then tile in any order
        let mut l = Layout::new(Config::default());
        for w in 1..=4 {
            l.add(w, None, area());
        }
        l.focus_window(3);
        l.consume_or_expel(-1); // 3 under 2
        l.focus_window(4);
        l.set_col_width("80%");
        let before: Vec<(Vec<WinId>, f64)> = l.cur().cols.iter().map(|c| (c.wins.clone(), c.width)).collect();
        for w in [2, 3, 4] {
            l.toggle_floating(w, area());
        }
        assert_eq!(l.cur().cols.len(), 1);
        for w in [4, 3, 2] {
            l.toggle_floating(w, area());
        }
        let after: Vec<(Vec<WinId>, f64)> = l.cur().cols.iter().map(|c| (c.wins.clone(), c.width)).collect();
        assert_eq!(before, after);
        // a second float goes back where it floated
        l.toggle_floating(4, area());
        l.move_floating(4, 50.0, 60.0);
        l.toggle_floating(4, area());
        l.toggle_floating(4, area());
        let r = l.floating_rect(4).unwrap();
        assert_eq!((r.x, r.y), (50.0, 60.0));
    }

    #[test]
    fn move_and_consume() {
        let mut l = Layout::new(Config::default());
        l.add(1, None, area());
        l.add(2, None, area());
        l.consume_or_expel(-1);
        assert_eq!(l.cur().cols.len(), 1);
        assert_eq!(l.cur().cols[0].wins, vec![1, 2]);
        l.consume_or_expel(1);
        assert_eq!(l.cur().cols.len(), 2);
        l.move_col_to_ws(1, true, area());
        assert_eq!(l.active, 1);
        assert_eq!(l.focused(), Some(2));
    }

    #[test]
    fn arrange_keeps_focus_visible() {
        let mut l = Layout::new(Config::default());
        for i in 1..=5 {
            l.add(i, None, area());
        }
        let p = l.arrange(area(), Rect::new(0.0, 0.0, 1600.0, 900.0));
        let f = p.iter().find(|p| p.focused).unwrap();
        assert!(f.tile.x >= 0.0 && f.tile.x + f.tile.w <= 1600.0);
    }
}
