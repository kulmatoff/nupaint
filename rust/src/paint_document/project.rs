use super::*;
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::Path;

const MAGIC: &[u8; 8] = b"GDPAINT\x09";

#[derive(Clone)]
pub(crate) struct Project {
    export_settings: String,
    pub width: usize,
    pub height: usize,
    pub color: Color,
    pub sizes: crate::tools::ToolSizes,
    pub softness: f32,
    pub tolerance: f32,
    pub tool: i32,
    pub mode: i32,
    pub harmony: i32,
    pub mask: Arc<Vec<u8>>,
    pub guides: (Option<crate::paint_canvas::guides::Axis>, u8),
    pub view: (bool, f32, Vector2),
    state: State,
}

impl PaintDocument {
    pub(crate) fn snapshot(&self) -> Project {
        Project {
            export_settings: self.export_settings.to_string(),
            width: self.width,
            height: self.height,
            state: self.pending.as_ref().unwrap_or(&self.state).clone(),
            color: Color::BLACK,
            sizes: crate::tools::DEFAULT_SIZES,
            softness: 0.25,
            tolerance: 12.,
            tool: 0,
            guides: (None, 0),
            view: (true, 1., Vector2::ZERO),
            mode: 1,
            harmony: 0,
            mask: Arc::default(),
        }
    }
    pub(crate) fn restore(&mut self, project: Project) {
        self.render_cache.get_mut().clear();
        self.export_settings = project.export_settings.as_str().into();
        self.selection_mask = project.mask;
        self.state = project.state;
        self.checkpoint = None;
        self.width = project.width;
        self.height = project.height;
        self.pending = None;
        self.undo.clear();
        self.redo.clear();
    }
}

fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "Invalid or unsupported NuPaint project",
    )
}
fn number(r: &mut impl Read, max: usize) -> io::Result<usize> {
    let mut bytes = [0; 4];
    r.read_exact(&mut bytes)?;
    let n = u32::from_le_bytes(bytes) as usize;
    if n > max {
        return Err(invalid());
    }
    Ok(n)
}
fn scalar(r: &mut impl Read, min: f32, max: f32) -> io::Result<f32> {
    let mut bytes = [0; 4];
    r.read_exact(&mut bytes)?;
    let n = f32::from_le_bytes(bytes);
    if !(min..=max).contains(&n) {
        return Err(invalid());
    }
    Ok(n)
}
fn put(w: &mut impl Write, n: usize) -> io::Result<()> {
    w.write_all(&u32::try_from(n).map_err(|_| invalid())?.to_le_bytes())
}

fn write_rows(w: &mut impl Write, rows: &Rows) -> io::Result<()> {
    // Consecutive identical rows are stored once, including empty layers.
    let mut y = 0;
    while y < rows.len() {
        let row = &rows[y];
        let mut end = y + 1;
        while end < rows.len() && (Arc::ptr_eq(row, &rows[end]) || row == &rows[end]) {
            end += 1;
        }
        put(w, end - y)?;
        w.write_all(row)?;
        y = end;
    }
    Ok(())
}
fn read_rows(r: &mut impl Read, width: usize, height: usize) -> io::Result<Rows> {
    let mut pixels = Vec::with_capacity(height);
    while pixels.len() < height {
        let copies = number(r, height - pixels.len())?;
        if copies == 0 {
            return Err(invalid());
        }
        let mut row = vec![0; width * 4];
        r.read_exact(&mut row)?;
        pixels.resize(pixels.len() + copies, Arc::<[u8]>::from(row));
    }
    Ok(Arc::new(pixels))
}
impl Project {
    pub fn save(&self, path: &Path) -> io::Result<()> {
        // Only replace the destination once the entire snapshot is on disk.
        let tmp = path.with_extension(format!("nupaint.{}.tmp", std::process::id()));
        let mut out = BufWriter::new(File::create_new(&tmp)?);
        let result = (|| {
            self.encode(&mut out)?;
            out.flush()?;
            out.get_ref().sync_all()?;
            drop(out);
            fs::rename(&tmp, path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result
    }

    fn encode(&self, w: &mut impl Write) -> io::Result<()> {
        if self.state.layers.len() * self.height > 16_777_216 || self.state.layers.len() > 65536 {
            return Err(invalid());
        }
        let mut magic = *MAGIC;
        if !self.state.mod_data.is_empty() {
            magic[7] = 10;
        }
        if self.state.time != animation::Timing::default()
            || self
                .state
                .layers
                .iter()
                .any(|l| l.options.track != Default::default())
        {
            magic[7] = 11;
        }
        if self.state.layers.iter().any(|l| {
            let t = &l.options.track;
            t.ease > 2 || !t.curves.is_empty() || !t.shaders.is_empty()
        }) {
            magic[7] = 12;
        }
        if self.state.layers.iter().any(|l| {
            let t = &l.options.track;
            l.options.source.as_ref() == "O"
                || t.poses
                    .values()
                    .chain(std::iter::once(&t.base))
                    .any(|k| k[2] < 0. || k[3] < 0.)
        }) {
            magic[7] = 13;
        }
        if !self.export_settings.is_empty() {
            if self.export_settings.len() > 16384 {
                return Err(invalid());
            }
            magic[7] = 14;
        }
        if self
            .state
            .layers
            .iter()
            .any(|l| !l.filters.gradient.is_empty())
            || self.tool == crate::tools::GRADIENT
        {
            magic[7] = 16;
        }
        if self
            .state
            .layers
            .iter()
            .any(|l| l.options.mask_disabled || l.options.mask_unlinked)
        {
            magic[7] = 17;
        }
        if self.state.layers.iter().any(|l| {
            l.filters.passes.iter().any(|p| p.id == 24)
                || l.options
                    .track
                    .shaders
                    .keys()
                    .any(|id| (216..224).contains(id))
        }) {
            magic[7] = 18;
        }
        if self.state.layers.iter().any(|l| {
            l.filters.program.is_some()
                || l.options
                    .track
                    .shaders
                    .keys()
                    .any(|id| (224..228).contains(id))
        }) {
            magic[7] = 19;
        }
        if !self.state.groups.is_empty() {
            magic[7] = 20;
        }
        if self.state.layers.iter().any(|l| {
            l.filters.passes.iter().any(|p| p.id == 26)
                || l.options.track.shaders.keys().any(|id| (232..240).contains(id))
        }) {
            magic[7] = 21;
        }
        w.write_all(&magic)?;
        for n in [
            self.width,
            self.height,
            self.state.layers.len(),
            self.state.selected,
            self.tool as usize,
            self.mode as usize,
            self.harmony as usize,
        ] {
            put(w, n)?;
        }
        for f in [
            self.color.r,
            self.color.g,
            self.color.b,
            self.color.a,
            self.sizes[self.tool as usize],
            self.softness,
            self.tolerance,
        ] {
            w.write_all(&f.to_le_bytes())?;
        }
        let (fit, scale, offset) = self.view;
        put(w, fit as usize)?;
        for value in [scale, offset.x, offset.y] {
            w.write_all(&value.to_le_bytes())?;
        }
        put(w, self.mask.len())?;
        w.write_all(&self.mask)?;

        for n in [
            0,
            self.state.time.frame,
            self.state.time.count,
            self.state.time.fps,
            self.guides.1 as usize,
            self.guides.0.is_some() as usize,
        ] {
            put(w, n)?;
        }
        if let Some(axis) = self.guides.0 {
            for v in [axis.center.x, axis.center.y, axis.angle] {
                w.write_all(&v.to_le_bytes())?;
            }
        }
        put(w, 0)?;
        for layer in &self.state.layers {
            if layer.name.len() > 1048576 {
                return Err(invalid());
            }
            put(w, layer.name.len())?;
            w.write_all(layer.name.as_bytes())?;
            put(w, layer.visible as usize)?;
            w.write_all(&layer.opacity.to_le_bytes())?;
            put(w, layer.depth)?;
            put(w, layer.folder as usize)?;
            put(w, layer.collapsed as usize)?;
            put(w, layer.clipped as usize)?;
            put(w, layer.blend)?;
            {
                let fx = layer.fx;
                put(w, fx.block)?;
                put(w, fx.sharp as usize)?;
                put(w, fx.threshold)?;
                put(w, fx.radius)?;
                put(w, fx.placement)?;
                w.write_all(&fx.rgba)?;
            }
            let f = &layer.filters;
            put(w, f.basic as usize)?;
            put(w, f.passes.len())?;
            for p in &f.passes {
                put(w, p.id)?;
                put(w, p.animate as usize)?;
                for v in p.values {
                    w.write_all(&v.to_le_bytes())?;
                }
            }
            put(w, f.palette.len())?;
            for color in &f.palette {
                w.write_all(color)?;
            }
            if magic[7] >= 15 {
                put(w, f.gradient.len())?;
                w.write_all(&f.gradient)?;
            }
            if magic[7] >= 19 {
                let bytes = f.program.as_ref().map_or(&[][..], |s| s.source.as_bytes());
                put(w, bytes.len())?;
                w.write_all(bytes)?;
            }
            let o = &layer.options;
            for n in [0, 0, o.bypass as usize, o.source.len()] {
                put(w, n)?;
            }
            w.write_all(o.source.as_bytes())?;
            put(w, o.open as usize)?;
            put(w, o.params.len())?;
            for v in &o.params {
                w.write_all(&v.to_le_bytes())?;
            }
            for _ in 0..4 {
                put(w, 0)?;
            }
            put(w, o.mask.len())?;
            w.write_all(&o.mask)?;
            if magic[7] >= 17 {
                put(
                    w,
                    o.mask_disabled as usize | ((o.mask_unlinked as usize) << 1),
                )?;
            }
            let t = &o.track;
            if magic[7] >= 11 {
                put(w, t.ease)?;
                for v in t.wave {
                    w.write_all(&v.to_le_bytes())?;
                }
                put(w, t.rect.is_some() as usize)?;
                if let Some(r) = t.rect {
                    for x in [r.position.x, r.position.y, r.size.x, r.size.y]
                        .into_iter()
                        .chain(t.base)
                    {
                        w.write_all(&x.to_le_bytes())?;
                    }
                }
                put(w, t.poses.len())?;
                for (k, v) in &t.poses {
                    put(w, *k)?;
                    for x in v {
                        w.write_all(&x.to_le_bytes())?;
                    }
                }
                put(w, t.alpha.len())?;
                for (k, v) in &t.alpha {
                    put(w, *k)?;
                    w.write_all(&v[0].to_le_bytes())?;
                }
            }
            if magic[7] >= 12 {
                put(w, t.shaders.len())?;
                for (&id, keys) in &t.shaders {
                    put(w, id)?;
                    put(w, keys.len())?;
                    for (&f, v) in keys {
                        put(w, f)?;
                        w.write_all(&v[0].to_le_bytes())?;
                    }
                }
                put(w, t.curves.len())?;
                for (&(id, f), &curve) in &t.curves {
                    put(w, id)?;
                    put(w, f)?;
                    put(w, curve)?;
                }
            }
            if layer.folder {
                continue;
            }
            put(w, 0)?;
            if magic[7] >= 13 {
                let saved = if layer.options.source.as_ref() == "O" {
                    &layer.options.unwarped
                } else {
                    &std::collections::BTreeMap::new()
                };
                put(w, saved.len())?;
                for (&k, rows) in saved {
                    put(w, k)?;
                    write_rows(w, rows)?;
                }
            }
            put(w, t.cels.len())?;
            if t.cels.is_empty() {
                write_rows(w, &layer.pixels)?;
            }
            for (k, rows) in &t.cels {
                put(w, *k)?;
                write_rows(w, rows)?;
            }
        }
        if magic[7] >= 10 {
            put(w, self.state.mod_data.len())?;
            for (key, bytes) in &self.state.mod_data {
                put(w, key.len())?;
                w.write_all(key.as_bytes())?;
                put(w, bytes.len())?;
                w.write_all(bytes)?;
            }
        }
        if magic[7] >= 14 {
            put(w, self.export_settings.len())?;
            w.write_all(self.export_settings.as_bytes())?;
        }
        if magic[7] >= 20 {
            put(w, self.state.groups.len())?;
            for g in &self.state.groups {
                put(w, g.start)?;
                put(w, g.end)?;
                put(w, g.name.len())?;
                w.write_all(g.name.as_bytes())?;
            }
        }
        w.write_all(b"END!")
    }

    pub fn load(path: &Path) -> io::Result<Self> {
        Self::decode(&mut BufReader::new(File::open(path)?))
    }

    fn decode(r: &mut impl Read) -> io::Result<Self> {
        let mut header = [0; 8];
        r.read_exact(&mut header)?;
        if header[..7] != MAGIC[..7] || !(1..=21).contains(&header[7]) {
            return Err(invalid());
        }
        let width = number(r, crate::MAX_DIMENSION as usize)?;
        let height = number(r, crate::MAX_DIMENSION as usize)?;
        let count = number(r, 65536)?;
        if width == 0 || height == 0 || count == 0 || count * height > 16_777_216 {
            return Err(invalid());
        }
        let mut selected = number(r, count - 1)?;
        let tool = number(r, i32::MAX as usize)? as i32;
        let tool = if tool == 7 { crate::tools::BRUSH } else { tool };
        if !crate::tools::valid(tool) {
            return Err(invalid());
        }
        let mode = number(r, crate::lab_picker::MODES.len() - 1)? as i32;
        let harmony = number(r, 4)? as i32;
        let color = Color::from_rgba(
            scalar(r, 0., 1.)?,
            scalar(r, 0., 1.)?,
            scalar(r, 0., 1.)?,
            scalar(r, 0., 1.)?,
        );
        // The file stores only the active tool's diameter.
        let mut sizes = crate::tools::DEFAULT_SIZES;
        sizes[tool as usize] = scalar(r, 1., 512.)?;
        let softness = scalar(r, 0., 1.)?;
        let tolerance = scalar(r, 0., 300.)?;
        let fit = number(r, 1)? != 0;
        let scale = scalar(r, 0.00001, 65536.)?;
        let offset = Vector2::new(scalar(r, -1.0e8, 1.0e8)?, scalar(r, -1.0e8, 1.0e8)?);
        let view = (fit, scale, offset);
        let len = number(r, width * height)?;
        if len != 0 && len != width * height {
            return Err(invalid());
        }
        let mut mask = vec![0; len];
        r.read_exact(&mut mask)?;
        if mask.iter().any(|v| *v > 1) {
            return Err(invalid());
        }
        let mut saved_frame = 0;
        let mut saved_fps = 12;
        let mut saved_count = 1;
        let mut guides = (None, 0);
        if header[7] >= 6 {
            number(r, 1)?;
            saved_frame = number(r, 599)?;
            saved_count = number(r, 600)?;
            saved_fps = number(r, 60)?;
            if saved_frame >= saved_count || saved_fps == 0 {
                return Err(invalid());
            }
            guides.1 = number(r, 255)? as u8;
            if number(r, 1)? != 0 {
                guides.0 = Some(crate::paint_canvas::guides::Axis {
                    center: Vector2::new(
                        scalar(r, 0., width as f32)?,
                        scalar(r, 0., height as f32)?,
                    ),
                    angle: scalar(r, -10000., 10000.)?,
                });
            }
        }
        let mut layers = Vec::new();

        if header[7] >= 8 {
            for _ in 0..number(r, 600)? {
                number(r, 600)?;
            }
        }
        let mut legacy = Vec::new();
        for _ in 0..count {
            let mut name = vec![0; number(r, 1048576)?];
            r.read_exact(&mut name)?;
            let name = String::from_utf8(name).map_err(|_| invalid())?;
            let visible = number(r, 1)? != 0;
            let opacity = scalar(r, 0., 1.)?;
            let group = if header[7] >= 2 { number(r, 65536)? } else { 0 };
            let (depth, folder, collapsed) = if header[7] >= 5 {
                (group, number(r, 1)? != 0, number(r, 1)? != 0)
            } else {
                (0, false, false)
            };
            let clipped = header[7] >= 5 && number(r, 1)? != 0;
            if depth + usize::from(folder) > folders::MAX_DEPTH || collapsed && !folder {
                return Err(invalid());
            }
            let blend = if header[7] >= 2 {
                number(r, BLENDS.len() - 1)?
            } else {
                0
            };
            let mut read_fx = || -> io::Result<Effects> {
                if header[7] < 3 {
                    return Ok(Effects::default());
                }
                let mut fx = Effects {
                    block: number(r, 128)?,
                    sharp: header[7] >= 4 && number(r, 1)? != 0,
                    threshold: if header[7] >= 4 { number(r, 100)? } else { 0 },
                    radius: number(r, 64)?,
                    placement: number(r, 2)?,
                    rgba: [0; 4],
                };
                r.read_exact(&mut fx.rgba)?;
                Ok(fx)
            };
            let fx = read_fx()?;
            if header[7] < 5 {
                legacy.push((group, read_fx()?));
            }
            let mut filters = Filters::default();
            if header[7] >= 6 {
                number(r, 15)?;
                for _ in 0..number(r, filters::COUNT)? {
                    let id = number(r, filters::COUNT - 1)?;
                    number(r, 15)?;
                    let mut values = [0.; 4];
                    for v in &mut values {
                        *v = scalar(r, -10000., 10000.)?;
                    }
                    filters.passes.push(filters::Pass {
                        id,
                        animate: 0,
                        values,
                    });
                }
                for _ in 0..number(r, 64)? {
                    let mut rgb = [0; 3];
                    r.read_exact(&mut rgb)?;
                    filters.palette.push(rgb);
                }
            }
            if header[7] >= 15 {
                let mut bytes = vec![0; number(r, 65536)?];
                r.read_exact(&mut bytes)?;
                if !bytes.is_empty() && !super::gradient::valid(&bytes) {
                    return Err(invalid());
                }
                filters.gradient = bytes.into();
            }
            if header[7] >= 19 {
                let mut bytes = vec![0; number(r, 8192)?];
                r.read_exact(&mut bytes)?;
                if !bytes.is_empty() {
                    let s = std::str::from_utf8(&bytes).map_err(|_| invalid())?;
                    filters.program = Some(Arc::new(
                        crate::formula::Shader::compile(s).ok_or_else(invalid)?,
                    ));
                }
            }
            if filters.program.is_none() && filters.passes.iter().any(|p| p.id == 25) {
                return Err(invalid());
            }
            let mut options = studio::Options::default();
            let mut rate = 0;
            let mut local_count = 0;
            if header[7] >= 8 {
                rate = number(r, 60)?;
                local_count = number(r, 600)?;
                options.bypass = number(r, 1)? != 0;
                let mut bytes = vec![0; number(r, studio::MAX_CONFIG)?];
                r.read_exact(&mut bytes)?;
                options.source = Arc::from(std::str::from_utf8(&bytes).map_err(|_| invalid())?);
                options.open = number(r, 0x7fffffff)? as u32;
                for _ in 0..number(r, 4096)? {
                    let mut b = [0; 4];
                    r.read_exact(&mut b)?;
                    let v = f32::from_le_bytes(b);
                    if !v.is_finite() || v.abs() > 10000. {
                        return Err(invalid());
                    }
                    options.params.push(v);
                }
                // Version 15 rendered a standalone gradient after every other pass.
                if header[7] == 15 && !filters.gradient.is_empty() {
                    let g = &filters.gradient;
                    filters.passes.push(filters::Pass {
                        id: 23,
                        animate: 0,
                        values: [2, 6, 10, 14].map(|i| super::gradient::coord(g, i) * 100.),
                    });
                    if options.params.is_empty() {
                        options.params = vec![-1.; 32];
                        options.params[..5].copy_from_slice(&[511., 0., 100., 150., 15.]);
                    }
                    options.params.resize(32, -1.);
                    options.params[30] = -1.;
                    options.params.extend([g[0] as f32, g[1] as f32, 0., 100.]);
                }
                if header[7] >= 9 {
                    number(r, 60)?;
                    for _ in 0..number(r, 109)? {
                        number(r, 108)?;
                        for _ in 0..number(r, 1337)? {
                            scalar(r, -100000., 100000.)?;
                        }
                    }
                }
                for _ in 0..number(r, 131072)? {
                    scalar(r, -100000., 100000.)?;
                }
                for _ in 0..number(r, 600)? {
                    scalar(r, -1e12, 1e12)?;
                    scalar(r, -1e12, 1e12)?;
                }
                let n = number(r, width * height)?;
                if n != 0 && n != width * height {
                    return Err(invalid());
                }
                let mut mask = vec![0; n];
                r.read_exact(&mut mask)?;
                options.mask = mask.into();
                if header[7] >= 17 {
                    let flags = number(r, 3)?;
                    options.mask_disabled = flags & 1 != 0;
                    options.mask_unlinked = flags & 2 != 0;
                }
            }
            if header[7] >= 11 {
                let t = &mut options.track;
                t.ease = number(r, if header[7] >= 12 { 46 } else { 2 })?;
                for v in &mut t.wave {
                    *v = scalar(r, -1e6, 1e6)?;
                }
                if t.wave[3] < 1. {
                    return Err(invalid());
                }
                if number(r, 1)? != 0 {
                    t.rect = Some(Rect2::from_components(
                        scalar(r, -1e6, 1e6)?,
                        scalar(r, -1e6, 1e6)?,
                        scalar(r, 1., 1e6)?,
                        scalar(r, 1., 1e6)?,
                    ));
                    for x in &mut t.base {
                        *x = scalar(r, -1e6, 1e6)?;
                    }
                    if t.base[2] == 0. || t.base[3] == 0. {
                        return Err(invalid());
                    }
                }
                for _ in 0..number(r, 600)? {
                    let k = number(r, 599)?;
                    let mut pose = REST;
                    for x in &mut pose {
                        *x = scalar(r, -1e6, 1e6)?;
                    }
                    if pose[2] == 0.
                        || pose[3] == 0.
                        || t.rect.is_none()
                        || t.poses.insert(k, pose).is_some()
                    {
                        return Err(invalid());
                    }
                }
                for _ in 0..number(r, 600)? {
                    let k = number(r, 599)?;
                    if t.alpha.insert(k, [scalar(r, 0., 1.)?]).is_some() {
                        return Err(invalid());
                    }
                }
            }
            if header[7] >= 12 {
                let t = &mut options.track;
                for _ in 0..number(r, 128)? {
                    let id = number(r, 256)?;
                    let (_, lo, hi) = crate::shaders::property_spec(id).ok_or_else(invalid)?;
                    let mut keys = std::collections::BTreeMap::new();
                    for _ in 0..number(r, 600)? {
                        let f = number(r, 599)?;
                        if keys.insert(f, [scalar(r, lo, hi)?]).is_some() {
                            return Err(invalid());
                        }
                    }
                    if keys.is_empty() || t.shaders.insert(id, keys).is_some() {
                        return Err(invalid());
                    }
                }
                for _ in 0..number(r, (t.shaders.len() + 2) * 600)? {
                    let id = number(r, 256)?;
                    let f = number(r, 599)?;
                    let curve = number(r, 46)?;
                    if !t.keyed(id, f) || t.curves.insert((id, f), curve).is_some() {
                        return Err(invalid());
                    }
                }
            }
            if folder {
                let mut f = layer(name, false, width, height);
                f.options = options;
                f.folder = true;
                f.depth = depth;
                f.collapsed = collapsed;
                f.clipped = clipped;
                f.fx = fx;
                f.filters = filters;
                f.visible = visible;
                f.blend = blend;
                f.opacity = opacity;
                layers.push(f);
                continue;
            }
            if header[7] >= 7 {
                let mut bytes = vec![0; number(r, studio::MAX_CONFIG)?];
                r.read_exact(&mut bytes)?;
            }
            let mut keys = std::collections::BTreeMap::new();
            if header[7] >= 13 {
                for _ in 0..number(r, 600)? {
                    let k = number(r, 599)?;
                    if options.source.as_ref() != "O"
                        || options
                            .unwarped
                            .insert(k, read_rows(r, width, height)?)
                            .is_some()
                    {
                        return Err(invalid());
                    }
                }
            }
            let nkeys = if header[7] >= 6 { number(r, 600)? } else { 0 };
            for _ in 0..nkeys {
                let k = number(r, 599)?;
                if keys.insert(k, read_rows(r, width, height)?).is_some() {
                    return Err(invalid());
                }
            }
            let pixels = if keys.is_empty() {
                read_rows(r, width, height)?
            } else {
                if !keys.contains_key(&0) {
                    return Err(invalid());
                }
                keys.range(
                    ..=if rate == 0 && local_count == 0 {
                        saved_frame
                    } else {
                        saved_frame * if rate == 0 { saved_fps } else { rate } / saved_fps
                            % if local_count == 0 {
                                saved_count
                            } else {
                                local_count
                            }
                    },
                )
                .next_back()
                .unwrap()
                .1
                .clone()
            };
            options.track.cels = keys;
            layers.push(Layer {
                options,

                filters,
                fx,
                folder,
                collapsed,
                clipped,
                extra: false,
                depth,
                blend,
                name,
                visible,
                opacity,
                pixels,
            });
        }
        if !legacy.is_empty() {
            // Migrate linked sets to real folders at their topmost member.
            let mut groups = std::collections::HashMap::<usize, Vec<(usize, Layer)>>::new();
            let mut last = std::collections::HashMap::new();
            for (i, &(g, _)) in legacy.iter().enumerate() {
                last.insert(g, i);
            }
            let mut migrated = Vec::new();
            let old = selected;
            for (i, mut l) in layers.into_iter().enumerate() {
                let (g, fx) = legacy[i];
                if g == 0 {
                    if old == i {
                        selected = migrated.len();
                    }
                    migrated.push(l);
                    continue;
                }
                l.depth = 1;
                groups.entry(g).or_default().push((i, l));
                if last[&g] == i {
                    for (j, m) in groups.remove(&g).unwrap() {
                        if old == j {
                            selected = migrated.len();
                        }
                        migrated.push(m);
                    }
                    let mut f = layer(format!("Group {g}"), false, width, height);
                    f.folder = true;
                    f.fx = fx;
                    migrated.push(f);
                }
            }
            layers = migrated;
        }
        let mut available = 0;
        for l in layers.iter().rev() {
            if l.depth > available {
                return Err(invalid());
            }
            available = l.depth + usize::from(l.folder);
        }
        let mut mod_data = std::collections::BTreeMap::new();
        if header[7] >= 10 {
            let mut remaining = plugins::MAX_BYTES;
            for _ in 0..number(r, plugins::MAX_KEYS)? {
                let mut name = vec![0; number(r, 128)?];
                r.read_exact(&mut name)?;
                let key = String::from_utf8(name).map_err(|_| invalid())?;
                let len = number(r, remaining)?;
                if !plugins::valid_key(&key) || len == 0 || mod_data.contains_key(&key) {
                    return Err(invalid());
                }
                remaining -= len;
                let mut bytes = Vec::new();
                r.take(len as u64).read_to_end(&mut bytes)?;
                if bytes.len() != len {
                    return Err(invalid());
                }
                mod_data.insert(key, Arc::from(bytes));
            }
        }
        let export_settings = if header[7] >= 14 {
            let mut bytes = vec![0; number(r, 16384)?];
            r.read_exact(&mut bytes)?;
            String::from_utf8(bytes).map_err(|_| invalid())?
        } else {
            String::new()
        };
        let mut groups = Vec::new();
        if header[7] >= 20 {
            for _ in 0..number(r, 600)? {
                let start = number(r, 599)?;
                let end = number(r, 599)?;
                let mut bytes = vec![0; number(r, 192)?];
                r.read_exact(&mut bytes)?;
                let g = animation::FrameGroup {
                    start,
                    end,
                    name: String::from_utf8(bytes).map_err(|_| invalid())?,
                };
                if !g.valid(saved_count)
                    || groups
                        .last()
                        .is_some_and(|prev: &animation::FrameGroup| prev.end >= start)
                {
                    return Err(invalid());
                }
                groups.push(g);
            }
        }
        let mut end = [0; 4];
        r.read_exact(&mut end)?;
        if &end != b"END!" || r.read(&mut [0])? != 0 {
            return Err(invalid());
        }
        Ok(Self {
            export_settings,
            width,
            height,
            view,
            guides,
            state: State {
                groups,
                time: animation::Timing {
                    frame: saved_frame,
                    count: if header[7] < 11 && saved_count == 1 {
                        48
                    } else {
                        saved_count
                    },
                    fps: saved_fps,
                },
                mod_data,
                layers,
                selected,
                revision: 0,
            },
            color,
            sizes,
            softness,
            tolerance,
            tool,
            mode,
            harmony,
            mask: Arc::new(mask),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Project {
        let mut paint = layer("Ink 🎨".into(), false, 3, 4);
        paint.fx.block = 12;
        paint.fx.sharp = true;
        paint.fx.threshold = 37;
        let mut folder = layer("Folder".into(), false, 3, 4);
        folder.folder = true;
        folder.collapsed = true;
        folder.clipped = true;
        folder.fx = Effects {
            sharp: false,
            threshold: 0,
            block: 0,
            radius: 4,
            placement: 1,
            rgba: [10, 20, 30, 255],
        };
        paint.depth = 1;
        paint.blend = 3;
        paint.opacity = 0.42;
        paint.visible = false;
        Arc::make_mut(Arc::make_mut(&mut paint.pixels).get_mut(1).unwrap())[3] = 150;
        Project {
            export_settings: String::new(),
            width: 3,
            height: 4,
            state: State {
                groups: vec![],
                time: Default::default(),
                mod_data: Default::default(),
                revision: 0,
                layers: vec![layer("White".into(), true, 3, 4), paint, folder],
                selected: 1,
            },
            color: Color::from_rgba(0.2, 0.4, 0.6, 1.),
            sizes: [35.; crate::tools::DEFAULT_SIZES.len()],
            softness: 0.67,
            tolerance: 15.,
            tool: 18,
            mode: 5,
            harmony: 3,
            mask: Arc::new(vec![1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0]),
            guides: (None, 0),
            view: (false, 2.5, Vector2::new(12., -5.)),
        }
    }

    #[test]
    fn group_roundtrip() {
        let mut project = sample();
        project.state.groups.push(animation::FrameGroup {
            name: "Walk 🐈".into(),
            start: 1,
            end: 3,
        });
        let mut bytes = vec![];
        project.encode(&mut bytes).unwrap();
        assert_eq!(
            Project::decode(&mut bytes.as_slice()).unwrap().state.groups,
            project.state.groups
        );
        project.state.groups.push(project.state.groups[0].clone());
        bytes.clear();
        project.encode(&mut bytes).unwrap();
        assert!(Project::decode(&mut bytes.as_slice()).is_err());
    }
    #[test]
    fn export_preferences_are_optional() {
        let mut project = sample();
        let mut bytes = Vec::new();
        project.encode(&mut bytes).unwrap();
        assert!(
            Project::decode(&mut bytes.as_slice())
                .unwrap()
                .export_settings
                .is_empty()
        );
        project.export_settings = r#"{"gif":{"colors":3}}"#.into();
        bytes.clear();
        project.encode(&mut bytes).unwrap();
        assert_eq!(bytes[7], 14);
        assert_eq!(
            Project::decode(&mut bytes.as_slice())
                .unwrap()
                .export_settings,
            project.export_settings
        );
    }

    #[test]
    fn plugin_blobs_roundtrip_and_reject_truncation() {
        let mut project = sample();
        let mut data = Vec::new();
        project.encode(&mut data).unwrap();
        assert_eq!(data[7], 9);
        data.clear();
        project
            .state
            .mod_data
            .insert("timeline".into(), Arc::from([0, 255, 2]));
        project.encode(&mut data).unwrap();
        assert_eq!(data[7], 10);
        assert!(Project::decode(&mut data.as_slice()).unwrap().state == project.state);
        data.truncate(data.len() - 5);
        assert!(Project::decode(&mut data.as_slice()).is_err());
    }

    #[test]
    fn project_roundtrip_preserves_pixels_layers_picker_and_view() {
        let before = sample();
        let mut data = Vec::new();
        before.encode(&mut data).unwrap();
        let after = Project::decode(&mut data.as_slice()).unwrap();
        assert!(after.state == before.state);
        assert_eq!(after.mask, before.mask);
        assert_eq!(after.color, before.color);
        assert_eq!(after.view, before.view);
        assert_eq!(
            (
                after.sizes[after.tool as usize],
                after.softness,
                after.tolerance,
                after.tool,
                after.mode,
                after.harmony
            ),
            (35., 0.67, 15., 18, 5, 3)
        );
    }

    #[test]
    fn legacy_links_become_folders_and_retired_tool_becomes_brush() {
        let mut bytes = b"GDPAINT\x02".to_vec();
        for n in [1, 1, 3, 2, 7, 1, 0] {
            put(&mut bytes, n).unwrap();
        }
        for f in [0f32, 0., 0., 1., 20., 0.5, 0.] {
            bytes.extend(f.to_le_bytes());
        }
        put(&mut bytes, 1).unwrap();
        for f in [1f32, 0., 0.] {
            bytes.extend(f.to_le_bytes());
        }
        put(&mut bytes, 0).unwrap();
        for (name, group) in [("A", 3), ("B", 0), ("C", 3)] {
            put(&mut bytes, 1).unwrap();
            bytes.extend(name.as_bytes());
            put(&mut bytes, 1).unwrap();
            bytes.extend(1f32.to_le_bytes());
            for n in [group, 0, 1] {
                put(&mut bytes, n).unwrap();
            }
            bytes.extend([0, 0, 0, 0]);
        }
        bytes.extend(b"END!");
        let p = Project::decode(&mut bytes.as_slice()).unwrap();
        assert_eq!(p.tool, crate::tools::BRUSH);
        let layers = &p.state.layers;
        assert_eq!(layers.len(), 4);
        assert!(layers[3].folder);
        assert_eq!(layers[p.state.selected].name, "C");
        assert_eq!(
            (layers[0].depth, layers[1].depth, layers[2].depth),
            (0, 1, 1)
        );
    }

    #[test]
    fn animation_roundtrip_preserves_sources_and_tracks() {
        let mut p = sample();
        p.state.time = animation::Timing {
            frame: 3,
            count: 24,
            fps: 8,
        };
        let l = &mut p.state.layers[1];
        let t = &mut l.options.track;
        t.rect = Some(Rect2::from_components(0., 0., 3., 4.));
        t.poses.insert(0, REST);
        let mut end = REST;
        end[5] = 1.;
        t.poses.insert(9, end);
        t.ease = 1;
        t.wave = [2., 3., 90., 10., 45.];
        t.alpha.insert(3, [l.opacity]);
        t.cels.insert(0, l.pixels.clone());
        t.cels.insert(8, layer("second".into(), true, 3, 4).pixels);
        let mut bytes = Vec::new();
        p.encode(&mut bytes).unwrap();
        assert_eq!(bytes[7], 11);
        assert!(Project::decode(&mut bytes.as_slice()).unwrap().state == p.state);
        assert!(Project::decode(&mut &bytes[..bytes.len() - 10]).is_err());
    }

    #[test]
    fn shader_and_key_curves_roundtrip() {
        let mut p = sample();
        let track = &mut p.state.layers[1].options.track;
        track.shaders.entry(8).or_default().insert(0, [8.]);
        track.shaders.entry(8).or_default().insert(12, [32.]);
        track.curves.insert((8, 0), 46);
        track.ease = 5;
        let mut bytes = vec![];
        p.encode(&mut bytes).unwrap();
        assert_eq!(bytes[7], 12);
        assert!(Project::decode(&mut bytes.as_slice()).unwrap().state == p.state);
        assert!(Project::decode(&mut &bytes[..bytes.len() - 24]).is_err());
    }
    #[test]
    fn rejects_truncated_or_invalid_projects() {
        let mut data = Vec::new();
        sample().encode(&mut data).unwrap();
        for len in 0..data.len() {
            assert!(Project::decode(&mut &data[..len]).is_err());
        }
        data[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(Project::decode(&mut data.as_slice()).is_err());
    }
}
