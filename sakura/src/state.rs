//! sakura's state: the Wayland protocol states, the windows, the layout, and the bits the compositor draws
//! itself (title bars, lock screen, password prompts).

use std::{
    collections::HashMap,
    ffi::OsString,
    sync::Arc,
    time::{Duration, Instant},
};

use smithay::{
    desktop::{layer_map_for_output, PopupManager, Space, Window, WindowSurfaceType},
    input::{
        keyboard::XkbConfig,
        pointer::{CursorImageStatus, PointerHandle},
        Seat, SeatState,
    },
    output::Output,
    reexports::{
        calloop::{generic::Generic, Interest, LoopHandle, LoopSignal, Mode, PostAction},
        wayland_protocols::xdg::shell::server::xdg_toplevel,
        wayland_server::{
            backend::{ClientData, ClientId, DisconnectReason},
            protocol::wl_surface::WlSurface,
            Display, DisplayHandle, Resource,
        },
    },
    utils::{Logical, Point, Rectangle, Size, SERIAL_COUNTER},
    wayland::{
        compositor::{with_states, CompositorClientState, CompositorState},
        dmabuf::DmabufState,
        fractional_scale::FractionalScaleManagerState,
        output::OutputManagerState,
        pointer_constraints::PointerConstraintsState,
        relative_pointer::RelativePointerManagerState,
        selection::{
            data_device::DataDeviceState, primary_selection::PrimarySelectionState,
            wlr_data_control::DataControlState,
        },
        session_lock::SessionLockManagerState,
        shell::{
            wlr_layer::WlrLayerShellState,
            xdg::{decoration::XdgDecorationState, XdgShellState, XdgToplevelSurfaceData},
        },
        shm::ShmState,
        socket::ListeningSocketSource,
        viewporter::ViewporterState,
        xdg_activation::XdgActivationState,
    },
};

use crate::{
    config::Config,
    ipc::Ipc,
    layout::{Layout, Placed, Rect, WinId},
    lock::Lock,
    polkit::Prompt,
    render::Deco,
    text::Text,
};

pub enum Backend {
    Winit(crate::winit::WinitData),
    Udev(crate::udev::UdevData),
}

/// One screen that isn't the focused one: its own workspaces, layout and drawing state. The focused
/// screen's live in State itself (output, out_info, layout, placed, deco), so all single-screen code keeps
/// working; `with_mon` swaps another screen in for the length of a call.
pub struct Mon {
    pub output: Option<Output>,
    pub info: crate::output::Info,
    pub layout: Layout,
    pub placed: Vec<Placed>,
    pub deco: Deco,
}

pub struct WinData {
    pub window: Window,
    pub mapped: bool,
    pub size: Option<Size<i32, Logical>>,
    pub fullscreen_sent: bool,
    pub focus_ts: Option<Duration>,
    pub urgent: bool,
}

pub struct State {
    pub dh: DisplayHandle,
    pub lh: LoopHandle<'static, State>,
    pub signal: LoopSignal,
    pub start: Instant,
    pub socket_name: OsString,
    pub backend: Option<Backend>,

    pub space: Space<Window>,
    pub popups: PopupManager,

    pub compositor_state: CompositorState,
    pub xdg_shell_state: XdgShellState,
    pub xdg_decoration_state: XdgDecorationState,
    pub layer_shell_state: WlrLayerShellState,
    pub shm_state: ShmState,
    pub dmabuf_state: DmabufState,
    pub output_manager_state: OutputManagerState,
    pub seat_state: SeatState<State>,
    pub data_device_state: DataDeviceState,
    pub primary_selection_state: PrimarySelectionState,
    pub data_control_state: DataControlState,
    pub viewporter_state: ViewporterState,
    pub fractional_scale_state: FractionalScaleManagerState,
    pub xdg_activation_state: XdgActivationState,
    pub session_lock_state: SessionLockManagerState,
    pub relative_pointer_state: RelativePointerManagerState,
    pub pointer_constraints_state: PointerConstraintsState,

    pub seat: Seat<State>,
    pub pointer: PointerHandle<State>,
    pub cursor_status: CursorImageStatus,

    pub cfg: Config,
    pub layout: Layout,
    pub wins: HashMap<WinId, WinData>,
    /// toplevels that exist but have no buffer yet
    pub pending: HashMap<WinId, Window>,
    pub next_win: WinId,
    pub placed: Vec<Placed>,
    pub output: Option<Output>,
    /// the other screens (see Mon)
    pub others: Vec<Mon>,
    /// true while another screen is swapped in: keyboard focus and activation stay with the focused screen
    pub in_other: bool,
    /// the primary screen we last switched to (so a config reload doesn't keep pulling focus back)
    pub primary_done: Option<String>,
    pub layer_focus: Option<WlSurface>,
    pub shelf_order: Vec<WinId>,

    pub text: Text,
    pub deco: Deco,
    pub lock: Lock,
    pub prompt: Option<Prompt>,
    pub ipc: Ipc,

    /// keycodes whose press ran a bind: their release isn't sent to clients
    pub suppressed: Vec<u32>,
    pub redraw: bool,
    pub nested: bool,
    /// a floating window being dragged: (id, pointer at start, window position at start)
    pub moving: Option<(WinId, Point<f64, Logical>, (f64, f64))>,
    pub polkit_tx: Option<smithay::reexports::calloop::channel::Sender<crate::polkit::Msg>>,
    pub out_info: crate::output::Info,
    /// the config file's last change, to reload it when Settings rewrites it
    pub cfg_mtime: Option<std::time::SystemTime>,
}

#[derive(Default)]
pub struct ClientState {
    pub compositor_state: CompositorClientState,
}
impl ClientData for ClientState {
    fn initialized(&self, _: ClientId) {}
    fn disconnected(&self, _: ClientId, _: DisconnectReason) {}
}

impl State {
    pub fn new(display: Display<State>, lh: LoopHandle<'static, State>, signal: LoopSignal, nested: bool) -> Self {
        let dh = display.handle();
        let cfg = Config::load();

        let compositor_state = CompositorState::new::<Self>(&dh);
        let xdg_shell_state = XdgShellState::new::<Self>(&dh);
        let xdg_decoration_state = XdgDecorationState::new::<Self>(&dh);
        let layer_shell_state = WlrLayerShellState::new::<Self>(&dh);
        let shm_state = ShmState::new::<Self>(&dh, vec![]);
        let output_manager_state = OutputManagerState::new_with_xdg_output::<Self>(&dh);
        let data_device_state = DataDeviceState::new::<Self>(&dh);
        let primary_selection_state = PrimarySelectionState::new::<Self>(&dh);
        let data_control_state = DataControlState::new::<Self, _>(&dh, Some(&primary_selection_state), |_| true);
        let viewporter_state = ViewporterState::new::<Self>(&dh);
        let fractional_scale_state = FractionalScaleManagerState::new::<Self>(&dh);
        let xdg_activation_state = XdgActivationState::new::<Self>(&dh);
        let session_lock_state = SessionLockManagerState::new::<Self, _>(&dh, |_| true);
        let relative_pointer_state = RelativePointerManagerState::new::<Self>(&dh);
        let pointer_constraints_state = PointerConstraintsState::new::<Self>(&dh);

        let mut seat_state = SeatState::new();
        let mut seat: Seat<Self> = seat_state.new_wl_seat(&dh, "seat0");
        let k = &cfg.keyboard;
        let xkb = XkbConfig {
            layout: &k.layout,
            variant: &k.variant,
            options: if k.options.is_empty() { None } else { Some(k.options.clone()) },
            model: &k.model,
            ..Default::default()
        };
        if seat.add_keyboard(xkb, 400, 30).is_err() {
            tracing::warn!("keyboard layout from the config didn't load — using us");
            seat.add_keyboard(XkbConfig::default(), 400, 30).expect("keyboard");
        }
        let pointer = seat.add_pointer();

        // wayland socket
        let listening = ListeningSocketSource::new_auto().expect("wayland socket");
        let socket_name = listening.socket_name().to_os_string();
        lh.insert_source(listening, |stream, _, state| {
            if let Err(e) = state.dh.insert_client(stream, Arc::new(ClientState::default())) {
                tracing::warn!("client: {e}");
            }
        })
        .expect("socket source");
        lh.insert_source(Generic::new(display, Interest::READ, Mode::Level), |_, display, state| {
            // SAFETY: the display isn't dropped while the loop runs
            unsafe {
                display.get_mut().dispatch_clients(state).unwrap();
            }
            Ok(PostAction::Continue)
        })
        .expect("display source");

        let layout = Layout::new(cfg.layout.clone());
        Self {
            dh,
            lh,
            signal,
            start: Instant::now(),
            socket_name,
            backend: None,
            space: Space::default(),
            popups: PopupManager::default(),
            compositor_state,
            xdg_shell_state,
            xdg_decoration_state,
            layer_shell_state,
            shm_state,
            dmabuf_state: DmabufState::new(),
            output_manager_state,
            seat_state,
            data_device_state,
            primary_selection_state,
            data_control_state,
            viewporter_state,
            fractional_scale_state,
            xdg_activation_state,
            session_lock_state,
            relative_pointer_state,
            pointer_constraints_state,
            seat,
            pointer,
            cursor_status: CursorImageStatus::default_named(),
            cfg,
            layout,
            wins: HashMap::new(),
            pending: HashMap::new(),
            next_win: 1,
            placed: vec![],
            output: None,
            others: vec![],
            in_other: false,
            primary_done: None,
            layer_focus: None,
            shelf_order: vec![],
            text: Text::new(),
            deco: Deco::default(),
            lock: Lock::default(),
            prompt: None,
            ipc: Ipc::default(),
            suppressed: vec![],
            redraw: true,
            nested,
            moving: None,
            polkit_tx: None,
            out_info: Default::default(),
            cfg_mtime: None,
        }
    }

    // ------------------------------------------------------------------ screens
    fn swap_mon(&mut self, i: usize) {
        let m = &mut self.others[i];
        std::mem::swap(&mut self.output, &mut m.output);
        std::mem::swap(&mut self.out_info, &mut m.info);
        std::mem::swap(&mut self.layout, &mut m.layout);
        std::mem::swap(&mut self.placed, &mut m.placed);
        std::mem::swap(&mut self.deco, &mut m.deco);
    }

    /// Runs `f` with screen `i` of `others` swapped in as if it were the focused one.
    pub fn with_mon<R>(&mut self, i: usize, f: impl FnOnce(&mut Self) -> R) -> R {
        let was = self.in_other;
        self.swap_mon(i);
        self.in_other = true;
        let r = f(self);
        self.in_other = was;
        self.swap_mon(i);
        r
    }

    /// Runs `f` once for every screen (the focused one last).
    pub fn for_each_mon(&mut self, mut f: impl FnMut(&mut Self)) {
        for i in 0..self.others.len() {
            self.with_mon(i, &mut f);
        }
        f(self);
    }

    /// Makes screen `i` of `others` the focused one (keyboard, new windows, workspace keys).
    pub fn focus_mon(&mut self, i: usize) {
        if i >= self.others.len() {
            return;
        }
        self.swap_mon(i);
        self.layer_focus = None;
        self.relayout();
        self.ipc.dirty = true;
        self.redraw = true;
    }

    /// Which screen shows a window: None = not found, Some(None) = the focused screen, Some(Some(i)) = others[i].
    pub fn mon_of_win(&self, id: WinId) -> Option<Option<usize>> {
        if self.layout.ws_of(id).is_some() {
            return Some(None);
        }
        self.others.iter().position(|m| m.layout.ws_of(id).is_some()).map(Some)
    }

    /// Focus the screen a window is on (before acting on it by id).
    pub fn focus_mon_of_win(&mut self, id: WinId) {
        if let Some(Some(i)) = self.mon_of_win(id) {
            self.focus_mon(i);
        }
    }

    /// Runs `f` on the screen showing window `id` (the focused one if it isn't found).
    pub fn on_win_mon<R>(&mut self, id: WinId, f: impl FnOnce(&mut Self) -> R) -> R {
        match self.mon_of_win(id) {
            Some(Some(i)) => self.with_mon(i, f),
            _ => f(self),
        }
    }

    /// The output a layer surface (bar, drawer, wallpaper) sits on.
    pub fn output_of_layer(&self, surface: &WlSurface) -> Option<Output> {
        self.space.outputs().find(|o| layer_map_for_output(o).layer_for_surface(surface, WindowSurfaceType::TOPLEVEL).is_some()).cloned()
    }

    /// The screen under a point: None = none, Some(None) = focused, Some(Some(i)) = others[i].
    pub fn mon_at(&self, x: f64, y: f64) -> Option<Option<usize>> {
        let hit = |o: &Option<Output>| {
            o.as_ref().and_then(|o| self.space.output_geometry(o)).map(|g| g.to_f64().contains((x, y))).unwrap_or(false)
        };
        if hit(&self.output) {
            return Some(None);
        }
        self.others.iter().position(|m| hit(&m.output)).map(Some)
    }

    /// Every screen's rectangle, focused first.
    pub fn mon_rects(&self) -> Vec<(Option<usize>, Rect)> {
        let r = |o: &Option<Output>| {
            o.as_ref().and_then(|o| self.space.output_geometry(o)).map(|g| Rect::new(g.loc.x as f64, g.loc.y as f64, g.size.w as f64, g.size.h as f64))
        };
        let mut v = vec![];
        if let Some(x) = r(&self.output) {
            v.push((None, x));
        }
        for (i, m) in self.others.iter().enumerate() {
            if let Some(x) = r(&m.output) {
                v.push((Some(i), x));
            }
        }
        v
    }

    /// The screen next to the focused one in a direction (dx, dy), or the next / previous in order (dx = ±2).
    pub fn mon_dir(&self, dx: i32, dy: i32) -> Option<usize> {
        let rects = self.mon_rects();
        let cur = rects.iter().find(|(i, _)| i.is_none())?.1;
        let (cx, cy) = (cur.x + cur.w / 2.0, cur.y + cur.h / 2.0);
        if dx.abs() == 2 {
            // next / previous by position (left to right, top to bottom), wrapping
            let mut all: Vec<_> = rects.clone();
            all.sort_by(|a, b| (a.1.x, a.1.y).partial_cmp(&(b.1.x, b.1.y)).unwrap());
            let at = all.iter().position(|(i, _)| i.is_none())?;
            let n = all.len() as i32;
            let j = ((at as i32 + dx.signum()) % n + n) % n;
            return all[j as usize].0;
        }
        rects
            .iter()
            .filter_map(|(i, r)| {
                let i = (*i)?;
                let (x, y) = (r.x + r.w / 2.0 - cx, r.y + r.h / 2.0 - cy);
                let along = x * dx as f64 + y * dy as f64;
                (along > 0.0).then(|| (i, along + (x * dy as f64 + y * dx as f64).abs() * 2.0))
            })
            .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap())
            .map(|(i, _)| i)
    }

    /// Lays out every screen.
    pub fn relayout_all(&mut self) {
        self.for_each_mon(|s| s.relayout());
    }

    /// Moves a window (or the focused column) to another screen, optionally following it there.
    pub fn move_to_mon(&mut self, target: usize, whole_col: bool, follow: bool) {
        let Some(f) = self.layout.focused() else { return };
        let ids: Vec<WinId> = if whole_col {
            let ws = self.layout.cur();
            ws.cols.get(ws.active_col).filter(|_| !ws.focus_floating).map(|c| c.wins.clone()).unwrap_or_else(|| vec![f])
        } else {
            vec![f]
        };
        let mut moving = vec![];
        for id in ids {
            if let Some(fl) = self.layout.take(id) {
                moving.push((id, fl));
            }
        }
        self.relayout();
        self.with_mon(target, |s| {
            let area = s.work_area();
            for (id, fl) in &moving {
                s.layout.add(*id, *fl, area);
            }
            s.relayout();
        });
        if follow {
            self.focus_mon(target);
        }
        crate::output::send_scale_all(self);
    }

    // ------------------------------------------------------------------ geometry
    pub fn full_rect(&self) -> Rect {
        let Some(o) = &self.output else { return Rect::new(0.0, 0.0, 1280.0, 800.0) };
        let g = self.space.output_geometry(o).unwrap_or_else(|| Rectangle::from_size((1280, 800).into()));
        Rect::new(g.loc.x as f64, g.loc.y as f64, g.size.w as f64, g.size.h as f64)
    }

    /// The output minus what layer-shell bars reserve.
    pub fn work_area(&self) -> Rect {
        let Some(o) = &self.output else { return self.full_rect() };
        let full = self.full_rect();
        let z = layer_map_for_output(o).non_exclusive_zone();
        if z.size.w <= 0 || z.size.h <= 0 {
            return full;
        }
        Rect::new(full.x + z.loc.x as f64, full.y + z.loc.y as f64, z.size.w as f64, z.size.h as f64)
    }

    pub fn layer_arrange(&mut self) {
        if let Some(o) = &self.output {
            layer_map_for_output(o).arrange();
        }
    }

    // ------------------------------------------------------------------ windows
    pub fn win_id(&self, surface: &WlSurface) -> Option<WinId> {
        self.wins
            .iter()
            .find(|(_, d)| d.window.toplevel().map(|t| t.wl_surface() == surface).unwrap_or(false))
            .map(|(id, _)| *id)
    }

    pub fn app_id_title(window: &Window) -> (String, String) {
        let Some(t) = window.toplevel() else { return (String::new(), String::new()) };
        with_states(t.wl_surface(), |s| {
            let d = s.data_map.get::<XdgToplevelSurfaceData>().map(|d| d.lock().unwrap());
            (
                d.as_ref().and_then(|d| d.app_id.clone()).unwrap_or_default(),
                d.as_ref().and_then(|d| d.title.clone()).unwrap_or_default(),
            )
        })
    }

    pub fn pid_of(&self, window: &Window) -> Option<i32> {
        let t = window.toplevel()?;
        let client = t.wl_surface().client()?;
        client.get_credentials(&self.dh).ok().map(|c| c.pid)
    }

    /// Lay the windows out, tell them their sizes, map the visible ones, update focus.
    pub fn relayout(&mut self) {
        let area = self.work_area();
        let full = self.full_rect();
        let placed = self.layout.arrange(area, full);
        let visible: Vec<WinId> = placed.iter().map(|p| p.id).collect();
        // unmap this screen's windows that aren't on the workspace in view
        for id in self.layout.all_windows() {
            let Some(d) = self.wins.get(&id) else { continue };
            if !visible.contains(&id) && self.space.elements().any(|w| w == &d.window) {
                self.space.unmap_elem(&d.window);
            }
        }
        // floating windows go on top of tiled ones
        let mut order: Vec<&Placed> = placed.iter().filter(|p| !p.floating && !p.fullscreen).collect();
        order.extend(placed.iter().filter(|p| p.floating && !p.fullscreen));
        order.extend(placed.iter().filter(|p| p.fullscreen));
        for p in order {
            let Some(d) = self.wins.get_mut(&p.id) else { continue };
            let size: Size<i32, Logical> = (p.win.w.round() as i32, p.win.h.round() as i32).into();
            if let Some(t) = d.window.toplevel() {
                let fs = p.fullscreen;
                t.with_pending_state(|s| {
                    s.size = Some(size);
                    if fs {
                        s.states.set(xdg_toplevel::State::Fullscreen);
                    } else {
                        s.states.unset(xdg_toplevel::State::Fullscreen);
                    }
                    if p.floating {
                        s.states.unset(xdg_toplevel::State::TiledLeft);
                        s.states.unset(xdg_toplevel::State::TiledRight);
                        s.states.unset(xdg_toplevel::State::TiledTop);
                        s.states.unset(xdg_toplevel::State::TiledBottom);
                    } else {
                        s.states.set(xdg_toplevel::State::TiledLeft);
                        s.states.set(xdg_toplevel::State::TiledRight);
                        s.states.set(xdg_toplevel::State::TiledTop);
                        s.states.set(xdg_toplevel::State::TiledBottom);
                    }
                });
                d.window.set_activated(p.focused && !self.in_other);
                if t.is_initial_configure_sent() {
                    t.send_pending_configure();
                }
            }
            d.size = Some(size);
            // the content's place; the surface (with its CSD shadow) is drawn and hit-tested at this minus
            // geometry().loc — subtracting it here as well put the pointer a shadow's width off
            let loc: Point<i32, Logical> = (p.win.x.round() as i32, p.win.y.round() as i32).into();
            self.space.map_element(d.window.clone(), loc, false);
        }
        // the focused window on top
        if let Some(f) = self.layout.focused().and_then(|f| self.wins.get(&f)) {
            if self.layout.is_floating(self.layout.focused().unwrap()) || self.layout.fullscreen.is_some() {
                self.space.raise_element(&f.window, false);
            }
        }
        self.placed = placed;
        if !self.in_other {
            self.update_focus();
        }
        self.ipc.dirty = true;
        self.redraw = true;
    }

    /// Keyboard focus: lock > password prompt > exclusive layer > the focused window.
    pub fn update_focus(&mut self) {
        let serial = SERIAL_COUNTER.next_serial();
        let kb = self.seat.get_keyboard().unwrap();
        if self.lock.active() || self.prompt.is_some() {
            let target = self.lock.focus_surface();
            if kb.current_focus() != target {
                kb.set_focus(self, target, serial);
            }
            return;
        }
        if let Some(l) = self.layer_focus.clone() {
            if l.is_alive() {
                if kb.current_focus().as_ref() != Some(&l) {
                    kb.set_focus(self, Some(l), serial);
                }
                return;
            }
            self.layer_focus = None;
        }
        let target = self.layout.focused().and_then(|f| self.wins.get(&f)).and_then(|d| d.window.toplevel().map(|t| t.wl_surface().clone()));
        if kb.current_focus() != target {
            if let Some(f) = self.layout.focused() {
                if let Some(d) = self.wins.get_mut(&f) {
                    d.focus_ts = Some(self.start.elapsed());
                }
            }
            kb.set_focus(self, target, serial);
            self.ipc.dirty = true;
        }
    }

    pub fn map_window(&mut self, id: WinId, window: Window) {
        let (app, title) = Self::app_id_title(&window);
        let rule = self.cfg.rules_for(&app, &title);
        // dialogs (a parent, or a fixed size) float, like niri
        let is_dialog = window.toplevel().map(|t| t.parent().is_some()).unwrap_or(false);
        let fixed = window.toplevel().map(|t| {
            with_states(t.wl_surface(), |s| {
                let c = s.cached_state.get::<smithay::wayland::shell::xdg::SurfaceCachedState>().current().clone();
                c.min_size.w > 0 && c.min_size == c.max_size
            })
        });
        let floating = rule.floating.unwrap_or(is_dialog || fixed.unwrap_or(false));
        let area = self.work_area();
        let geo = window.geometry();
        let fl = floating.then(|| ((geo.size.w.max(400)) as f64, (geo.size.h.max(300)) as f64));
        self.wins.insert(
            id,
            WinData { window, mapped: true, size: None, fullscreen_sent: false, focus_ts: None, urgent: false },
        );
        let before = self.layout.focused();
        self.layout.add(id, fl, area);
        // open-focused false (the hybrid shelf): it opens, focus stays where it was
        if rule.focused == Some(false) {
            if let Some(b) = before {
                self.layout.focus_window(b);
            }
        }
        if let Some(w) = rule.width {
            let ws = self.layout.cur_mut();
            if let Some(c) = ws.cols.get_mut(ws.active_col) {
                c.width = w;
            }
        }
        // open-fullscreen rules, and apps that asked for full screen before their first frame
        let asked = self.wins.get(&id).and_then(|d| d.window.toplevel().cloned()).map(|t| {
            t.with_pending_state(|s| s.states.contains(xdg_toplevel::State::Fullscreen))
        });
        if rule.fullscreen == Some(true) || asked == Some(true) {
            self.layout.fullscreen = Some(id);
        }
        self.relayout();
    }

    pub fn unmap_window(&mut self, id: WinId) {
        if let Some(d) = self.wins.remove(&id) {
            self.space.unmap_elem(&d.window);
        }
        self.pending.remove(&id);
        self.shelf_order.retain(|w| *w != id);
        match self.mon_of_win(id) {
            Some(Some(i)) => self.with_mon(i, |s| {
                s.layout.remove(id);
                s.relayout();
            }),
            _ => {
                self.layout.remove(id);
            }
        }
        self.relayout();
    }

    pub fn surface_under(&self, pos: Point<f64, Logical>) -> Option<(WlSurface, Point<f64, Logical>)> {
        use smithay::wayland::shell::wlr_layer::Layer as L;
        // the bars and wallpaper of the screen under the pointer
        let o = self.space.outputs().find(|o| self.space.output_geometry(o).map(|g| g.to_f64().contains(pos)).unwrap_or(false)).or(self.output.as_ref())?;
        let map = layer_map_for_output(o);
        let og = self.space.output_geometry(o).unwrap_or_default();
        let layer_hit = |layer: L| {
            map.layer_under(layer, pos - og.loc.to_f64()).and_then(|l| {
                let lg = map.layer_geometry(l)?;
                l.surface_under(pos - og.loc.to_f64() - lg.loc.to_f64(), WindowSurfaceType::ALL)
                    .map(|(s, p)| (s, (p + lg.loc + og.loc).to_f64()))
            })
        };
        let fullscreen = self.layout.fullscreen.filter(|f| self.layout.cur().has(*f)).is_some();
        if let Some(h) = layer_hit(L::Overlay) {
            return Some(h);
        }
        if !fullscreen {
            if let Some(h) = layer_hit(L::Top) {
                return Some(h);
            }
        }
        if let Some((w, loc)) = self.space.element_under(pos) {
            if let Some((s, p)) = w.surface_under(pos - loc.to_f64(), WindowSurfaceType::ALL) {
                return Some((s, (p + loc).to_f64()));
            }
        }
        layer_hit(L::Bottom).or_else(|| layer_hit(L::Background))
    }

    pub fn spawn(&self, argv: &[String]) {
        let Some((cmd, args)) = argv.split_first() else { return };
        let mut c = std::process::Command::new(cmd);
        c.args(args).env("WAYLAND_DISPLAY", &self.socket_name).env_remove("LD_PRELOAD");
        unsafe {
            use std::os::unix::process::CommandExt;
            c.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }
        match c.spawn() {
            Ok(mut child) => {
                // reap it in the background
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
            }
            Err(e) => tracing::warn!("spawn {cmd}: {e}"),
        }
    }

    pub fn win_list(&self) -> Vec<(WinId, &WinData)> {
        let mut v: Vec<_> = self.wins.iter().map(|(i, d)| (*i, d)).collect();
        v.sort_by_key(|(i, _)| *i);
        v
    }
}
