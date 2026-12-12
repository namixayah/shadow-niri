//! The Wayland protocols sakura speaks: core surfaces, xdg-shell windows and popups, server-side decoration,
//! layer-shell (bars, notifications, launchers), clipboard (incl. data-control for clipboard managers),
//! dmabuf, viewporter, fractional scale, xdg-activation, session lock, relative pointer + constraints.

use smithay::{
    backend::{allocator::dmabuf::Dmabuf, renderer::utils::on_commit_buffer_handler},
    delegate_compositor, delegate_data_control, delegate_data_device, delegate_dmabuf, delegate_fractional_scale,
    delegate_layer_shell, delegate_output, delegate_pointer_constraints, delegate_primary_selection,
    delegate_relative_pointer, delegate_seat, delegate_session_lock, delegate_shm, delegate_viewporter,
    delegate_xdg_activation, delegate_xdg_decoration, delegate_xdg_shell,
    desktop::{
        find_popup_root_surface, get_popup_toplevel_coords, layer_map_for_output, LayerSurface, PopupKind, Window,
        WindowSurfaceType,
    },
    input::{
        dnd::{DnDGrab, DndGrabHandler, GrabType, Source},
        pointer::{CursorImageStatus, Focus, PointerHandle},
        Seat, SeatHandler, SeatState,
    },
    output::Output,
    reexports::{
        wayland_protocols::xdg::decoration::zv1::server::zxdg_toplevel_decoration_v1::Mode as DecoMode,
        wayland_server::{
            protocol::{wl_buffer::WlBuffer, wl_output::WlOutput, wl_seat::WlSeat, wl_surface::WlSurface},
            Client, Resource,
        },
    },
    utils::{Logical, Point, Serial},
    wayland::{
        buffer::BufferHandler,
        compositor::{get_parent, is_sync_subsurface, with_states, CompositorClientState, CompositorHandler, CompositorState},
        dmabuf::{DmabufGlobal, DmabufHandler, DmabufState, ImportNotifier},
        fractional_scale::{with_fractional_scale, FractionalScaleHandler},
        output::OutputHandler,
        pointer_constraints::{with_pointer_constraint, PointerConstraintsHandler},
        seat::WaylandFocus,
        selection::{
            data_device::{set_data_device_focus, DataDeviceHandler, DataDeviceState, WaylandDndGrabHandler},
            primary_selection::{set_primary_focus, PrimarySelectionHandler, PrimarySelectionState},
            wlr_data_control::{DataControlHandler, DataControlState},
            SelectionHandler,
        },
        session_lock::{LockSurface, SessionLockHandler, SessionLockManagerState, SessionLocker},
        shell::{
            wlr_layer::{Layer, LayerSurface as WlrLayerSurface, LayerSurfaceData, WlrLayerShellHandler, WlrLayerShellState, KeyboardInteractivity},
            xdg::{
                decoration::XdgDecorationHandler, PopupSurface, PositionerState, ToplevelSurface, XdgShellHandler,
                XdgShellState,
            },
        },
        shm::{ShmHandler, ShmState},
        xdg_activation::{XdgActivationHandler, XdgActivationState, XdgActivationToken, XdgActivationTokenData},
    },
};

use crate::state::{ClientState, State};

// ---------------------------------------------------------------------- compositor
impl CompositorHandler for State {
    fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.compositor_state
    }
    fn client_compositor_state<'a>(&self, client: &'a Client) -> &'a CompositorClientState {
        &client.get_data::<ClientState>().unwrap().compositor_state
    }

    fn commit(&mut self, surface: &WlSurface) {
        on_commit_buffer_handler::<Self>(surface);
        self.redraw = true;
        // the scale to draw at, for new surfaces (cached: only sent when it changes)
        {
            let mut root = surface.clone();
            while let Some(p) = get_parent(&root) {
                root = p;
            }
            if let Some((sc, tf)) = crate::output::client_state_for(self, &root) {
                crate::output::send_scale(&root, sc, tf);
            }
        }
        if !is_sync_subsurface(surface) {
            let mut root = surface.clone();
            while let Some(p) = get_parent(&root) {
                root = p;
            }
            if let Some(id) = self.win_id(&root) {
                let w = self.wins[&id].window.clone();
                w.on_commit();
                // keep it in its tile. The space holds where the window's *content* goes (its geometry, without
                // the CSD shadow); smithay draws and hit-tests the surface at that minus geometry().loc itself.
                if let Some(p) = self.placed.iter().find(|p| p.id == id) {
                    let loc: smithay::utils::Point<i32, smithay::utils::Logical> =
                        (p.win.x.round() as i32, p.win.y.round() as i32).into();
                    if self.space.element_location(&w) != Some(loc) && self.space.elements().any(|e| e == &w) {
                        self.space.map_element(w.clone(), loc, false);
                    }
                }
            }
        }
        // a toplevel that isn't mapped yet: first configure, then map once it has a buffer
        let pend = self
            .pending
            .iter()
            .find(|(_, w)| w.toplevel().map(|t| t.wl_surface() == surface).unwrap_or(false))
            .map(|(i, w)| (*i, w.clone()));
        if let Some((id, w)) = pend {
            let t = w.toplevel().unwrap().clone();
            if !t.is_initial_configure_sent() {
                // a size hint from the layout before the first frame: half the working area, like a new column
                let a = self.work_area();
                let (app, title) = State::app_id_title(&w);
                let rule = self.cfg.rules_for(&app, &title);
                let width = rule.width.unwrap_or(self.cfg.layout.default_width);
                let g = self.cfg.layout.gaps;
                if rule.floating != Some(true) && t.parent().is_none() {
                    t.with_pending_state(|s| {
                        s.size = Some((((a.w - g) * width - g).max(200.0) as i32, (a.h - 2.0 * g - self.cfg.layout.bar_h) as i32).into());
                    });
                }
                t.send_configure();
            } else if has_buffer(surface) {
                w.on_commit();
                self.pending.remove(&id);
                self.map_window(id, w);
            }
        }
        self.popups.commit(surface);
        if let Some(PopupKind::Xdg(p)) = self.popups.find_popup(surface) {
            if !p.is_initial_configure_sent() {
                let _ = p.send_configure();
            }
        }
        // layer surfaces: arrange + initial configure (on whichever screen the bar asked for)
        if let Some(o) = self.output_of_layer(surface) {
            let mut map = layer_map_for_output(&o);
            if let Some(layer) = map.layer_for_surface(surface, WindowSurfaceType::TOPLEVEL).cloned() {
                let initial = with_states(surface, |s| {
                    s.data_map.get::<LayerSurfaceData>().map(|d| d.lock().unwrap().initial_configure_sent).unwrap_or(true)
                });
                map.arrange();
                if !initial {
                    layer.layer_surface().send_configure();
                }
                drop(map);
                // keyboard-interactive layers (launchers, our own apps) get the keyboard
                let ki = layer.cached_state().keyboard_interactivity;
                if ki == KeyboardInteractivity::Exclusive && matches!(layer.layer(), Layer::Top | Layer::Overlay) {
                    if self.layer_focus.as_ref() != Some(surface) && has_buffer(surface) {
                        self.layer_focus = Some(surface.clone());
                        self.update_focus();
                    }
                }
                self.relayout_all();
            }
        }
        self.lock.commit(surface);
    }
}

fn has_buffer(surface: &WlSurface) -> bool {
    use smithay::backend::renderer::utils::with_renderer_surface_state;
    with_renderer_surface_state(surface, |s| s.buffer().is_some()).unwrap_or(false)
}

impl BufferHandler for State {
    fn buffer_destroyed(&mut self, _: &WlBuffer) {}
}
impl ShmHandler for State {
    fn shm_state(&self) -> &ShmState {
        &self.shm_state
    }
}
delegate_compositor!(State);
delegate_shm!(State);

impl DmabufHandler for State {
    fn dmabuf_state(&mut self) -> &mut DmabufState {
        &mut self.dmabuf_state
    }
    fn dmabuf_imported(&mut self, _: &DmabufGlobal, dmabuf: Dmabuf, notifier: ImportNotifier) {
        if crate::backend_import_dmabuf(self, &dmabuf) {
            let _ = notifier.successful::<State>();
        } else {
            notifier.failed();
        }
    }
}
delegate_dmabuf!(State);

// ---------------------------------------------------------------------- xdg-shell
impl XdgShellHandler for State {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.xdg_shell_state
    }

    fn new_toplevel(&mut self, surface: ToplevelSurface) {
        surface.with_pending_state(|s| s.decoration_mode = Some(DecoMode::ServerSide));
        let id = self.next_win;
        self.next_win += 1;
        self.pending.insert(id, Window::new_wayland_window(surface));
    }

    fn toplevel_destroyed(&mut self, surface: ToplevelSurface) {
        if let Some(id) = self.win_id(surface.wl_surface()) {
            self.unmap_window(id);
        } else {
            self.pending.retain(|_, w| w.toplevel().map(|t| t != &surface).unwrap_or(true));
        }
    }

    fn new_popup(&mut self, surface: PopupSurface, _positioner: PositionerState) {
        self.unconstrain_popup(&surface);
        let _ = self.popups.track_popup(PopupKind::Xdg(surface));
    }

    fn reposition_request(&mut self, surface: PopupSurface, positioner: PositionerState, token: u32) {
        surface.with_pending_state(|s| {
            s.geometry = positioner.get_geometry();
            s.positioner = positioner;
        });
        self.unconstrain_popup(&surface);
        surface.send_repositioned(token);
    }

    /// A menu closed by the app itself (Esc, an item chosen): hand the pointer and keyboard back now. Until
    /// the next event they still pointed at the gone menu, and the first click after it was lost.
    fn popup_destroyed(&mut self, _surface: PopupSurface) {
        let pos = self.pointer.current_location();
        let under = self.surface_under(pos);
        let mut ts = libc::timespec { tv_sec: 0, tv_nsec: 0 };
        unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts) };
        let time = (ts.tv_sec as u64 * 1000 + ts.tv_nsec as u64 / 1_000_000) as u32;
        let serial = smithay::utils::SERIAL_COUNTER.next_serial();
        let pointer = self.pointer.clone();
        pointer.motion(self, under, &smithay::input::pointer::MotionEvent { location: pos, serial, time });
        pointer.frame(self);
        self.update_focus();
        self.redraw = true;
    }

    /// A menu / popover that wants the pointer and keyboard while it is open (GTK popovers, right-click
    /// menus): grab both, so a click outside closes it and the keys reach it. Without this GTK's popovers
    /// never opened in sakura.
    fn grab(&mut self, surface: PopupSurface, _seat: WlSeat, serial: Serial) {
        use smithay::desktop::{PopupKeyboardGrab, PopupPointerGrab, PopupUngrabStrategy};
        use smithay::input::pointer::Focus;
        let kind = PopupKind::Xdg(surface);
        let Ok(root) = find_popup_root_surface(&kind) else { return };
        let seat = self.seat.clone();
        let Ok(mut grab) = self.popups.grab_popup(root, kind, &seat, serial) else { return };
        if let Some(keyboard) = seat.get_keyboard() {
            if keyboard.is_grabbed()
                && !(keyboard.has_grab(serial) || keyboard.has_grab(grab.previous_serial().unwrap_or(serial)))
            {
                grab.ungrab(PopupUngrabStrategy::All);
                return;
            }
            keyboard.set_focus(self, grab.current_grab(), serial);
            keyboard.set_grab(self, PopupKeyboardGrab::new(&grab), serial);
        }
        if let Some(pointer) = seat.get_pointer() {
            if pointer.is_grabbed()
                && !(pointer.has_grab(serial) || pointer.has_grab(grab.previous_serial().unwrap_or_else(|| grab.serial())))
            {
                grab.ungrab(PopupUngrabStrategy::All);
                return;
            }
            pointer.set_grab(self, PopupPointerGrab::new(&grab), serial, Focus::Keep);
        }
    }

    fn fullscreen_request(&mut self, surface: ToplevelSurface, _output: Option<WlOutput>) {
        if let Some(id) = self.win_id(surface.wl_surface()) {
            self.on_win_mon(id, |s| {
                if s.layout.fullscreen != Some(id) {
                    s.layout.toggle_fullscreen(id);
                    s.relayout();
                }
            });
        } else {
            surface.with_pending_state(|s| s.states.set(smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel::State::Fullscreen));
        }
    }

    fn unfullscreen_request(&mut self, surface: ToplevelSurface) {
        if let Some(id) = self.win_id(surface.wl_surface()) {
            self.on_win_mon(id, |s| {
                if s.layout.fullscreen == Some(id) {
                    s.layout.fullscreen = None;
                    s.relayout();
                }
            });
        }
    }

    fn maximize_request(&mut self, surface: ToplevelSurface) {
        if let Some(id) = self.win_id(surface.wl_surface()) {
            self.focus_mon_of_win(id);
            self.layout.focus_window(id);
            self.layout.maximize_col();
            self.relayout();
        } else {
            surface.send_configure();
        }
    }

    fn minimize_request(&mut self, surface: ToplevelSurface) {
        if let Some(id) = self.win_id(surface.wl_surface()) {
            crate::actions::minimize(self, Some(id));
        }
    }

    fn move_request(&mut self, surface: ToplevelSurface, _seat: WlSeat, _serial: Serial) {
        if let Some(id) = self.win_id(surface.wl_surface()) {
            if self.layout.is_floating(id) {
                crate::input::start_move(self, id);
            }
        }
    }

    fn app_id_changed(&mut self, _surface: ToplevelSurface) {
        self.ipc.dirty = true;
        self.redraw = true;
    }
    fn title_changed(&mut self, _surface: ToplevelSurface) {
        self.ipc.dirty = true;
        self.redraw = true;
    }
}
delegate_xdg_shell!(State);

impl State {
    fn unconstrain_popup(&self, popup: &PopupSurface) {
        let Ok(root) = find_popup_root_surface(&PopupKind::Xdg(popup.clone())) else { return };
        // the parent: a window, or a layer surface (waybar menus); popups stay on the parent's screen
        let win = self.space.elements().find(|w| w.toplevel().map(|t| t.wl_surface() == &root).unwrap_or(false)).cloned();
        let (parent_loc, screen): (Option<Point<i32, Logical>>, Option<smithay::utils::Rectangle<i32, Logical>>) = match &win {
            Some(w) => {
                let loc = self.space.element_location(w);
                let scr = loc.and_then(|l| self.space.outputs().find_map(|o| self.space.output_geometry(o).filter(|g| g.contains(l))));
                (loc, scr)
            }
            None => match self.output_of_layer(&root) {
                Some(o) => {
                    let og = self.space.output_geometry(&o).unwrap_or_default();
                    let map = layer_map_for_output(&o);
                    let loc = map.layer_for_surface(&root, WindowSurfaceType::TOPLEVEL).and_then(|l| map.layer_geometry(l)).map(|g| g.loc + og.loc);
                    (loc, Some(og))
                }
                None => (None, None),
            },
        };
        let full = self.full_rect();
        let mut target = screen.unwrap_or_else(|| {
            smithay::utils::Rectangle::<i32, Logical>::new((full.x as i32, full.y as i32).into(), (full.w as i32, full.h as i32).into())
        });
        let Some(parent_loc) = parent_loc else { return };
        target.loc -= get_popup_toplevel_coords(&PopupKind::Xdg(popup.clone()));
        target.loc -= parent_loc;
        popup.with_pending_state(|s| {
            s.geometry = s.positioner.get_unconstrained_geometry(target);
        });
    }
}

// ---------------------------------------------------------------------- decorations: sakura draws its own bar
impl XdgDecorationHandler for State {
    fn new_decoration(&mut self, toplevel: ToplevelSurface) {
        toplevel.with_pending_state(|s| s.decoration_mode = Some(DecoMode::ServerSide));
    }
    fn request_mode(&mut self, toplevel: ToplevelSurface, _mode: DecoMode) {
        toplevel.with_pending_state(|s| s.decoration_mode = Some(DecoMode::ServerSide));
        if toplevel.is_initial_configure_sent() {
            toplevel.send_pending_configure();
        }
    }
    fn unset_mode(&mut self, toplevel: ToplevelSurface) {
        toplevel.with_pending_state(|s| s.decoration_mode = Some(DecoMode::ServerSide));
        if toplevel.is_initial_configure_sent() {
            toplevel.send_pending_configure();
        }
    }
}
delegate_xdg_decoration!(State);

// ---------------------------------------------------------------------- layer shell
impl WlrLayerShellHandler for State {
    fn shell_state(&mut self) -> &mut WlrLayerShellState {
        &mut self.layer_shell_state
    }
    fn new_layer_surface(&mut self, surface: WlrLayerSurface, wl_output: Option<WlOutput>, _layer: Layer, namespace: String) {
        let output = wl_output.as_ref().and_then(Output::from_resource).or_else(|| self.output.clone());
        let Some(output) = output else { return };
        let mut map = layer_map_for_output(&output);
        if let Err(e) = map.map_layer(&LayerSurface::new(surface, namespace)) {
            tracing::warn!("layer surface: {e}");
        }
    }
    fn layer_destroyed(&mut self, surface: WlrLayerSurface) {
        if self.layer_focus.as_ref() == Some(surface.wl_surface()) {
            self.layer_focus = None;
        }
        for o in self.space.outputs().cloned().collect::<Vec<_>>() {
            let mut map = layer_map_for_output(&o);
            let found = map.layers().find(|l| l.layer_surface() == &surface).cloned();
            if let Some(l) = found {
                map.unmap_layer(&l);
            }
        }
        self.relayout_all();
    }
    fn new_popup(&mut self, _parent: WlrLayerSurface, popup: PopupSurface) {
        self.unconstrain_popup(&popup);
        let _ = self.popups.track_popup(PopupKind::Xdg(popup));
    }
}
delegate_layer_shell!(State);

// ---------------------------------------------------------------------- seat, clipboard
impl SeatHandler for State {
    type KeyboardFocus = WlSurface;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;
    fn seat_state(&mut self) -> &mut SeatState<State> {
        &mut self.seat_state
    }
    fn cursor_image(&mut self, _seat: &Seat<Self>, image: CursorImageStatus) {
        self.cursor_status = image;
        self.redraw = true;
    }
    fn focus_changed(&mut self, seat: &Seat<Self>, focused: Option<&WlSurface>) {
        let client = focused.and_then(|s| self.dh.get_client(s.id()).ok());
        set_data_device_focus(&self.dh, seat, client.clone());
        set_primary_focus(&self.dh, seat, client);
    }
}
delegate_seat!(State);

impl SelectionHandler for State {
    type SelectionUserData = ();
}
impl DataDeviceHandler for State {
    fn data_device_state(&mut self) -> &mut DataDeviceState {
        &mut self.data_device_state
    }
}
impl DndGrabHandler for State {}
impl WaylandDndGrabHandler for State {
    fn dnd_requested<S: Source>(&mut self, source: S, _icon: Option<WlSurface>, seat: Seat<Self>, serial: Serial, type_: GrabType) {
        match type_ {
            GrabType::Pointer => {
                let ptr = seat.get_pointer().unwrap();
                if let Some(start) = ptr.grab_start_data() {
                    let grab = DnDGrab::new_pointer(&self.dh, start, source, seat);
                    ptr.set_grab(self, grab, serial, Focus::Keep);
                }
            }
            GrabType::Touch => source.cancel(),
        }
    }
}
delegate_data_device!(State);
impl PrimarySelectionHandler for State {
    fn primary_selection_state(&mut self) -> &mut PrimarySelectionState {
        &mut self.primary_selection_state
    }
}
delegate_primary_selection!(State);
impl DataControlHandler for State {
    fn data_control_state(&mut self) -> &mut DataControlState {
        &mut self.data_control_state
    }
}
delegate_data_control!(State);

impl OutputHandler for State {}
delegate_output!(State);
delegate_viewporter!(State);

impl FractionalScaleHandler for State {
    fn new_fractional_scale(&mut self, surface: WlSurface) {
        let scale = crate::output::client_state_for(self, &surface).map(|c| c.0).unwrap_or(1.0);
        with_states(&surface, |s| with_fractional_scale(s, |f| f.set_preferred_scale(scale)));
    }
}
delegate_fractional_scale!(State);

impl XdgActivationHandler for State {
    fn activation_state(&mut self) -> &mut XdgActivationState {
        &mut self.xdg_activation_state
    }
    fn request_activation(&mut self, _token: XdgActivationToken, data: XdgActivationTokenData, surface: WlSurface) {
        if data.timestamp.elapsed().as_secs() < 10 {
            if let Some(id) = self.win_id(&surface) {
                self.focus_mon_of_win(id);
                self.layout.focus_window(id);
                self.relayout();
            }
        } else if let Some(id) = self.win_id(&surface) {
            if let Some(d) = self.wins.get_mut(&id) {
                d.urgent = true;
                self.ipc.dirty = true;
            }
        }
    }
}
delegate_xdg_activation!(State);

// ---------------------------------------------------------------------- session lock (swaylock & co.)
impl SessionLockHandler for State {
    fn lock_state(&mut self) -> &mut SessionLockManagerState {
        &mut self.session_lock_state
    }
    fn lock(&mut self, confirmation: SessionLocker) {
        self.lock.ext_lock(confirmation);
        self.update_focus();
        self.redraw = true;
    }
    fn unlock(&mut self) {
        self.lock.ext_unlock();
        self.update_focus();
        self.redraw = true;
    }
    fn new_surface(&mut self, surface: LockSurface, output: WlOutput) {
        // one lock surface per screen, sized to that screen
        let o = Output::from_resource(&output).or_else(|| self.output.clone());
        let g = o.as_ref().and_then(|o| self.space.output_geometry(o));
        let full = self.full_rect();
        let (w, h) = g.map(|g| (g.size.w as u32, g.size.h as u32)).unwrap_or((full.w as u32, full.h as u32));
        surface.with_pending_state(|s| s.size = Some((w, h).into()));
        surface.send_configure();
        self.lock.ext_surface(surface, o.map(|o| o.name()).unwrap_or_default());
        self.update_focus();
    }
}
delegate_session_lock!(State);

// ---------------------------------------------------------------------- games: relative pointer, constraints
delegate_relative_pointer!(State);
impl PointerConstraintsHandler for State {
    fn new_constraint(&mut self, surface: &WlSurface, pointer: &PointerHandle<Self>) {
        if pointer.current_focus().as_ref() == Some(surface) {
            with_pointer_constraint(surface, pointer, |c| {
                if let Some(c) = c {
                    c.activate();
                }
            });
        }
    }
    fn cursor_position_hint(&mut self, _surface: &WlSurface, _pointer: &PointerHandle<Self>, _location: Point<f64, Logical>) {}
}
delegate_pointer_constraints!(State);

#[allow(unused)]
fn _wayland_focus_is_used(w: &WlSurface) -> bool {
    w.wl_surface().is_some()
}
