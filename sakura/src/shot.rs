//! Screenshots, built in: a screen or a window is drawn again into an offscreen buffer and saved as PNG
//! (~/Pictures/Screenshots, or the path asked for), then copied to the clipboard. `niri msg action
//! screenshot-screen --path …` works against sakura the same as against niri, which is what shadow-shot uses
//! for its region picker.

use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            damage::OutputDamageTracker,
            element::{surface::render_elements_from_surface_tree, surface::WaylandSurfaceRenderElement, Kind},
            gles::{GlesRenderer, GlesTexture},
            Bind, ExportMem, Offscreen, TextureMapping,
        },
    },
    utils::{Point, Rectangle, Scale, Transform},
};

use crate::{
    layout::WinId,
    render::Elem,
    state::{Backend, State},
};

fn with_renderer<R>(state: &mut State, f: impl FnOnce(&mut State, &mut GlesRenderer) -> R) -> Option<R> {
    let mut b = state.backend.take()?;
    let r = match &mut b {
        Backend::Udev(u) => f(state, &mut u.renderer),
        Backend::Winit(w) => f(state, w.backend.renderer()),
    };
    state.backend = Some(b);
    Some(r)
}

/// Draws `els` into a w×h buffer and returns its RGBA pixels, top row first.
fn draw(r: &mut GlesRenderer, els: &[Elem], w: i32, h: i32, scale: f64) -> Result<Vec<u8>, String> {
    let mut tex: GlesTexture = r.create_buffer(Fourcc::Abgr8888, (w, h).into()).map_err(|e| format!("buffer: {e:?}"))?;
    let data = {
        let mut fb = r.bind(&mut tex).map_err(|e| format!("bind: {e:?}"))?;
        let mut dt = OutputDamageTracker::new((w, h), Scale::from(scale), Transform::Normal);
        dt.render_output(r, &mut fb, 0, els, crate::render::rgba(crate::render::VOID, 1.0)).map_err(|e| format!("render: {e:?}"))?;
        let map = r.copy_framebuffer(&fb, Rectangle::from_size((w, h).into()), Fourcc::Abgr8888).map_err(|e| format!("read: {e:?}"))?;
        // GL reads rows bottom-up unless the mapping says it already flipped them
        let flipped = !map.flipped();
        let px = r.map_texture(&map).map_err(|e| format!("map: {e:?}"))?.to_vec();
        if flipped {
            let row = (w * 4) as usize;
            px.chunks(row).rev().flatten().copied().collect()
        } else {
            px
        }
    };
    Ok(data)
}

fn default_path() -> std::path::PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
    let pics = std::env::var("XDG_PICTURES_DIR").unwrap_or_else(|_| format!("{home}/Pictures"));
    let dir = std::path::PathBuf::from(pics).join("Screenshots");
    let mut t: libc::tm = unsafe { std::mem::zeroed() };
    let now = unsafe { libc::time(std::ptr::null_mut()) };
    unsafe { libc::localtime_r(&now, &mut t) };
    dir.join(format!(
        "shadow_{:04}-{:02}-{:02}_{:02}-{:02}-{:02}.png",
        t.tm_year + 1900,
        t.tm_mon + 1,
        t.tm_mday,
        t.tm_hour,
        t.tm_min,
        t.tm_sec
    ))
}

fn save(state: &State, px: &[u8], w: i32, h: i32, path: Option<String>) -> Result<std::path::PathBuf, String> {
    let asked = path.is_some();
    let p = path.map(std::path::PathBuf::from).unwrap_or_else(default_path);
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let f = std::fs::File::create(&p).map_err(|e| format!("{}: {e}", p.display()))?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), w as u32, h as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut wr = enc.write_header().map_err(|e| e.to_string())?;
    // the background is opaque: screenshots shouldn't come out see-through where a client drew alpha
    let opaque: Vec<u8> = px.chunks(4).flat_map(|c| [c[0], c[1], c[2], 255]).collect();
    wr.write_image_data(&opaque).map_err(|e| e.to_string())?;
    drop(wr);
    tracing::info!("screenshot {}", p.display());
    // like niri: on the clipboard too, and a notice (not when a tool asked for a file of its own)
    let q = p.display().to_string().replace('\'', "'\\''");
    let mut cmd = format!("command -v wl-copy >/dev/null && wl-copy --type image/png < '{q}'");
    if !asked {
        cmd.push_str(&format!("; command -v notify-send >/dev/null && notify-send -a 'shdntw//sakura' -i '{q}' '撮影 Screenshot saved' '{q}'"));
    }
    state.spawn(&["sh".into(), "-c".into(), cmd]);
    Ok(p)
}

/// The focused screen as it is now.
pub fn screen(state: &mut State, path: Option<String>, pointer: bool) -> Result<(), String> {
    let o = state.output.clone().ok_or("no screen")?;
    let sc = o.current_scale().fractional_scale();
    // the screen's real pixels (its mode, turned by its rotation); a virtual screen: logical × scale
    let (w, h) = match o.current_mode() {
        Some(m) => {
            let s = o.current_transform().transform_size(m.size);
            (s.w, s.h)
        }
        None => {
            let (lw, lh) = crate::output::logical_size(&o);
            ((lw as f64 * sc).round() as i32, (lh as f64 * sc).round() as i32)
        }
    };
    let px = with_renderer(state, |s, r| {
        s.deco.no_cursor = !pointer;
        let els = crate::render::build(s, r);
        s.deco.no_cursor = false;
        s.redraw = true;
        draw(r, &els, w, h, sc)
    })
    .ok_or("no renderer")??;
    save(state, &px, w, h, path).map(|_| ())
}

/// One window, without its title bar (the focused one, or `id`).
pub fn window(state: &mut State, id: Option<WinId>, path: Option<String>) -> Result<(), String> {
    let id = id.or_else(|| state.layout.focused()).ok_or("no window")?;
    let window = state.wins.get(&id).map(|d| d.window.clone()).ok_or("no such window")?;
    let sc = state.on_win_mon(id, |s| crate::output::scale(s));
    let geo = window.geometry();
    let (w, h) = ((geo.size.w as f64 * sc).round() as i32, (geo.size.h as f64 * sc).round() as i32);
    if w <= 0 || h <= 0 {
        return Err("the window has no size yet".into());
    }
    let surface = window.toplevel().map(|t| t.wl_surface().clone()).ok_or("not a window")?;
    let px = with_renderer(state, |_, r| {
        let at: Point<i32, smithay::utils::Physical> = Point::<i32, smithay::utils::Logical>::from((-geo.loc.x, -geo.loc.y)).to_physical_precise_round(sc);
        let els: Vec<WaylandSurfaceRenderElement<GlesRenderer>> =
            render_elements_from_surface_tree(r, &surface, at, Scale::from(sc), 1.0, Kind::Unspecified);
        let els: Vec<Elem> = els.into_iter().map(Elem::Surface).collect();
        draw(r, &els, w, h, sc)
    })
    .ok_or("no renderer")??;
    save(state, &px, w, h, path).map(|_| ())
}
