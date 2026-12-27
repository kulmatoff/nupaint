use std::{
    io::Write,
    process::{Command, Stdio},
};
pub(super) struct Gif {
    pub width: usize,
    pub height: usize,
    pub delays: Vec<usize>,
    pub pixels: Vec<u8>,
    pub frame: usize,
    pub elapsed: f64,
}
pub(super) type Decoded = Result<Gif, &'static str>;
const INVALID: &str = "Invalid or incomplete GIF.";
fn run(tool: &str, bytes: &[u8], args: &[&str]) -> Result<Vec<u8>, &'static str> {
    let mut child = Command::new(tool)
        .args([
            "-v",
            "error",
            "-protocol_whitelist",
            "pipe",
            "-ignore_loop",
            "1",
            "-min_delay",
            "1",
            "-f",
            "gif",
            "-i",
            "pipe:0",
        ])
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "GIF import requires ffmpeg and ffprobe on PATH.")?;
    let mut input = child.stdin.take().unwrap();
    let out = std::thread::scope(|scope| {
        scope.spawn(move || {
            let _ = input.write_all(bytes);
        });
        child.wait_with_output()
    })
    .map_err(|_| INVALID)?;
    if !out.status.success() {
        return Err(INVALID);
    }
    Ok(out.stdout)
}
pub(super) fn decode(bytes: Vec<u8>, cw: usize, ch: usize) -> Decoded {
    if bytes.len() < 13 {
        return Err(INVALID);
    }
    let w = u16::from_le_bytes([bytes[6], bytes[7]]) as usize;
    let h = u16::from_le_bytes([bytes[8], bytes[9]]) as usize;
    if w * h == 0 || w * h > 16_777_216 {
        return Err("Unsupported GIF dimensions.");
    }
    let scale = 1f64.min(cw as f64 / w as f64).min(ch as f64 / h as f64);
    let width = ((w as f64 * scale) as usize).max(1);
    let height = ((h as f64 * scale) as usize).max(1);
    let probe = run(
        "ffprobe",
        &bytes,
        &[
            "-show_entries",
            "packet=duration",
            "-of",
            "csv=p=0",
            "-read_intervals",
            "%+#601",
        ],
    )?;
    let delays: Vec<usize> = String::from_utf8_lossy(&probe)
        .lines()
        .map(|s| s.trim().parse::<usize>().unwrap_or(10).clamp(1, 65535))
        .collect();
    if delays.is_empty() {
        return Err(INVALID);
    }
    if delays.len() > 600 {
        return Err("GIF exceeds 600 drawings.");
    }
    if cw * height * delays.len() > 64 * 1024 * 1024 {
        return Err("GIF too large for this canvas (256 MiB limit).");
    }
    let pixels = run(
        "ffmpeg",
        &bytes,
        &[
            "-vf",
            &format!("scale={width}:{height}:flags=lanczos"),
            "-frames:v",
            &delays.len().to_string(),
            "-fps_mode",
            "passthrough",
            "-pix_fmt",
            "rgba",
            "-f",
            "rawvideo",
            "pipe:1",
        ],
    )?;
    if pixels.len() != width * height * 4 * delays.len() {
        return Err(INVALID);
    }
    Ok(Gif {
        width,
        height,
        delays,
        pixels,
        frame: 0,
        elapsed: 0.,
    })
}
