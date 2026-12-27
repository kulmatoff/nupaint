use super::*;
use std::time::Instant;

fn brush() -> Brush {
    Brush {
        diameter: 24.0,
        softness: 0.25,
        color: [80, 80, 80, 255],
        erase: false,
        buildup: true,
        effect: None,
    }
}

#[test]
fn blur_keeps_translucent_edges_saturated() {
    let mut pixels = vec![0; 9 * 9 * 4];
    pixels[160..164].copy_from_slice(&[255, 0, 0, 255]);
    let mut stroke = Stroke::new(9, 9);
    let tip = Brush {
        diameter: 6.0,
        effect: Some(Effect::Blur),
        ..brush()
    };
    stroke.begin(&mut pixels, Point::new(4.5, 4.5), tip);
    stroke.finish(&mut pixels);
    assert_eq!(&pixels[164..168], &[255, 0, 0, 28]);
    assert_eq!(stroke.take_dirty().area(), 9);
}

fn soft_pass(buildup: bool, retrace: bool, step: usize) -> Vec<u8> {
    let mut pixels = vec![0; 100 * 32 * 4];
    let mut stroke = Stroke::new(100, 32);
    let tip = Brush {
        diameter: 20.0,
        softness: 1.0,
        buildup,
        ..brush()
    };
    let point = |x: usize| Point::new(x as f32 + 0.5, 16.5);
    stroke.begin(&mut pixels, point(10), tip);
    for x in (10..=90).step_by(step) {
        stroke.push(&mut pixels, point(x));
    }
    if retrace {
        stroke.push(&mut pixels, point(10));
    }
    stroke.finish(&mut pixels);
    pixels
}

#[test]
fn only_brush_builds_up_when_retracing() {
    let edge = (22 * 100 + 50) * 4 + 3;
    assert_eq!(soft_pass(false, false, 80), soft_pass(false, true, 80));
    let once = soft_pass(true, false, 80);
    let twice = soft_pass(true, true, 80);
    assert!(once[edge] > 0 && twice[edge] > once[edge]);
}

#[test]
fn buildup_is_independent_of_straight_line_sampling() {
    assert_eq!(soft_pass(true, false, 80), soft_pass(true, false, 1));
}

#[test]
fn swab_blends_both_sides_without_dragging_a_solid_streak() {
    let mut pixels = [255, 0, 0, 255].repeat(32);
    pixels.extend([0, 0, 255, 255].repeat(32));
    let mut stroke = Stroke::new(64, 1);
    let tip = Brush {
        diameter: 16.0,
        effect: Some(Effect::Smear),
        ..brush()
    };
    stroke.begin(&mut pixels, Point::new(16.5, 0.5), tip);
    stroke.push(&mut pixels, Point::new(48.5, 0.5));
    stroke.finish(&mut pixels);
    assert!(pixels[31 * 4 + 2] > 0 && pixels[32 * 4] > 0);
    assert!(pixels[48 * 4] < 10, "red {}", pixels[48 * 4]);
    assert!(pixels.chunks_exact(4).all(|p| p[1] == 0 && p[3] == 255));
    stroke.begin(&mut pixels, Point::new(5.5, 0.5), tip);
    assert_eq!(&pixels[20..24], &[255, 0, 0, 255]);
}

#[test]
fn swab_preserves_pigment_at_transparent_edges() {
    let mut pixels = vec![0; 9 * 4];
    pixels[16..20].copy_from_slice(&[0, 255, 0, 255]);
    let mut stroke = Stroke::new(9, 1);
    let tip = Brush {
        diameter: 6.0,
        effect: Some(Effect::Smear),
        ..brush()
    };
    stroke.begin(&mut pixels, Point::new(4.5, 0.5), tip);
    assert_eq!(pixels[21], 255);
    assert!(pixels[23] > 0 && pixels[23] < pixels[19]);
    assert_eq!(pixels[0], 0);
}

#[test]
fn single_dot() {
    let mut stroke = Stroke::new(128, 128);
    let mut pixels = vec![0; 128 * 128 * 4];

    stroke.begin(&mut pixels, Point::new(64.5, 64.5), brush());

    stroke.finish(&mut pixels);

    let offset = (64 * 128 + 64) * 4;

    assert_eq!(&pixels[offset..offset + 4], &[80, 80, 80, 255]);
}

#[test]
fn stroke_endpoint_is_rendered() {
    let mut stroke = Stroke::new(128, 128);
    let mut pixels = vec![0; 128 * 128 * 4];

    stroke.begin(&mut pixels, Point::new(20.5, 20.5), brush());

    stroke.push(&mut pixels, Point::new(100.5, 100.5));

    stroke.finish(&mut pixels);

    let offset = (100 * 128 + 100) * 4;

    assert_eq!(pixels[offset + 3], 255);
}

#[test]
fn full_eraser_removes_pixel() {
    let result = blend([100, 100, 100, 255], [0, 0, 0, 255], 255, true);

    assert_eq!(result, [0; 4]);
}

#[test]
fn dirty_region_is_localized() {
    let mut stroke = Stroke::new(1024, 768);
    let mut pixels = vec![0; 1024 * 768 * 4];

    stroke.begin(&mut pixels, Point::new(500.5, 400.5), brush());

    stroke.finish(&mut pixels);

    let dirty = stroke.take_dirty();

    assert!(dirty.area() <= 26 * 26);
    assert!(!dirty.is_empty());
}

#[test]
fn benchmark_strokes() {
    const W: usize = 1024;
    const H: usize = 768;
    const STROKES: usize = 100;
    const SAMPLES: usize = 128;

    let mut stroke = Stroke::new(W, H);
    let mut pixels = vec![0; W * H * 4];

    let mut tested = 0u64;
    let mut modified = 0u64;
    let mut segments = 0u64;

    let start = Instant::now();

    for _ in 0..STROKES {
        stroke.begin(&mut pixels, Point::new(100.0, 384.0), brush());

        for i in 1..SAMPLES {
            let t = i as f32 / (SAMPLES - 1) as f32;

            stroke.push(
                &mut pixels,
                Point::new(100.0 + t * 824.0, 384.0 + (t * 12.0).sin() * 200.0),
            );
        }

        stroke.finish(&mut pixels);

        let stats = stroke.stats();

        tested += stats.tested_pixels;
        modified += stats.modified_pixels;
        segments += stats.segments;
    }

    let elapsed = start.elapsed();

    println!("Strokes: {STROKES}");
    println!("Curve segments: {segments}");
    println!("Tested pixels: {tested}");
    println!("Modified pixels: {modified}");
    println!("Elapsed: {elapsed:?}");

    println!(
        "Average stroke: {:.3} ms",
        elapsed.as_secs_f64() * 1000.0 / STROKES as f64
    );

    std::hint::black_box(&pixels);
}

#[test]
fn tiled_pencil_crosses_edges_without_partial_coverage() {
    let mut data = vec![0; 8 * 8 * 4];
    let mut s = Stroke::new(8, 8);
    s.wrap = true;
    s.pencil = true;
    s.begin(
        &mut data,
        Point::new(6.5, 4.5),
        Brush {
            diameter: 1.,
            ..brush()
        },
    );
    s.push(&mut data, Point::new(9.5, 4.5));
    s.finish(&mut data);
    let alpha: Vec<u8> = data.chunks_exact(4).map(|p| p[3]).collect();
    assert_eq!(&alpha[32..40], &[255, 255, 0, 0, 0, 0, 255, 255]);
    assert!(alpha.iter().all(|a| *a == 0 || *a == 255));
}

#[test]
fn preset_previews_are_distinct_and_cover_the_stroke() {
    let mut samples = Vec::new();
    for (tip, name) in TIPS {
        let rgba = tip.preview();
        assert!(
            rgba.chunks_exact(4).filter(|p| p[3] > 0).count() > 20,
            "{name}"
        );
        assert!(!samples.contains(&rgba), "{name}");
        samples.push(rgba);
    }
}

#[test]
fn only_pressure_ink_tracks_pressure() {
    for tip in [Tip::Round, Tip::PressureInk] {
        let mut pixels = vec![0; 256 * 40 * 4];
        let mut stroke = Stroke::new(256, 40);
        stroke.tip = tip.clone();
        stroke.begin(
            &mut pixels,
            Point::new(12., 20.),
            Brush {
                softness: 0.,
                ..brush()
            },
        );
        for x in (16..=244).step_by(4) {
            stroke.push_pressure(
                &mut pixels,
                Point::new(x as f32, 20.),
                if x < 110 { 1. } else { 0.22 },
            );
        }
        stroke.finish(&mut pixels);
        let width = |x: usize| {
            (0..40)
                .filter(|y| pixels[(y * 256 + x) * 4 + 3] >= 128)
                .count()
        };
        assert_eq!(width(90), 24);
        assert!((12..=244).all(|x| width(x) > 0));
        if tip == Tip::Round {
            assert_eq!(width(190), 24);
        } else {
            assert!(width(190) <= 6 && width(12) <= 6);
        }
    }
}

#[test]
fn pencil_grain_is_stable_and_builds_between_strokes() {
    let mut pixels = vec![0; 96 * 40 * 4];
    let draw = |pixels: &mut [u8]| {
        let mut s = Stroke::new(96, 40);
        s.tip = Tip::Pencil;
        s.begin(pixels, Point::new(12., 20.), brush());
        s.push_pressure(pixels, Point::new(84., 20.), 1.);
        s.finish(pixels);
    };
    draw(&mut pixels);
    let mut same = vec![0; pixels.len()];
    draw(&mut same);
    assert_eq!(pixels, same);
    let line = |buf: &[u8]| {
        (20..76)
            .map(|x| buf[(20 * 96 + x) * 4 + 3])
            .collect::<Vec<_>>()
    };
    let first = line(&pixels);
    assert!(first.iter().max().unwrap() - first.iter().min().unwrap() > 100);
    draw(&mut pixels);
    assert!(line(&pixels).iter().zip(first).any(|(&a, b)| a > b));
}
