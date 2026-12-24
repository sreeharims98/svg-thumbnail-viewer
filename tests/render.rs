use std::time::{Duration, Instant};
use svg_thumbnails::render::{MAX_BYTES, RenderError, Thumbnail, render, render_with_timeout};

const RED: [u8; 4] = [0, 0, 255, 255];

fn svg(attrs: &str, body: &str) -> Vec<u8> {
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" {attrs}>{body}</svg>"#).into_bytes()
}

fn px(t: &Thumbnail, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * t.width + x) * 4) as usize;
    t.bgra[i..i + 4].try_into().unwrap()
}

fn centre(t: &Thumbnail) -> [u8; 4] {
    px(t, t.width / 2, t.height / 2)
}

fn is_light(p: [u8; 4]) -> bool {
    p[..3].iter().all(|&c| c > 200)
}

fn is_dark(p: [u8; 4]) -> bool {
    p[..3].iter().all(|&c| c < 80)
}

fn count(t: &Thumbnail, f: impl Fn([u8; 4]) -> bool) -> usize {
    t.bgra.chunks_exact(4).filter(|p| f((*p).try_into().unwrap())).count()
}

const FULL_RED: &str = r#"<rect width="100%" height="100%" fill="red"/>"#;

#[test]
fn keeps_shape_and_fills_requested_size() {
    for (attrs, expected) in [
        (r#"width="50" height="50""#, (128, 128)),
        (r#"width="200" height="100""#, (128, 64)),
        (r#"width="100" height="200""#, (64, 128)),
        (r#"width="10000" height="1""#, (128, 1)),
        (r#"viewBox="0 0 30 10""#, (128, 43)),
    ] {
        let t = render(&svg(attrs, FULL_RED), 128).unwrap();
        assert_eq!((t.width, t.height), expected, "{attrs}");
        assert_eq!(t.bgra.len() as u32, t.width * t.height * 4);
    }
}

#[test]
fn opaque_image_reaches_every_edge_without_a_tile() {
    for attrs in [r#"width="50" height="50""#, r#"width="97" height="31""#] {
        let t = render(&svg(attrs, FULL_RED), 96).unwrap();
        assert_eq!(count(&t, |p| p == RED), (t.width * t.height) as usize, "{attrs}");
    }
}

#[test]
fn every_pixel_is_opaque() {
    let t = render(&svg(r#"viewBox="0 0 10 10""#, r#"<circle cx="5" cy="5" r="4" fill="red" opacity=".5"/>"#), 96).unwrap();
    assert_eq!(count(&t, |p| p[3] == 255), 96 * 96);
}

#[test]
fn black_artwork_gets_a_light_tile() {
    let t = render(&svg(r#"viewBox="0 0 10 10""#, r#"<circle cx="5" cy="5" r="4"/>"#), 96).unwrap();
    assert!(is_light(px(&t, 0, 0)));
    assert!(is_dark(centre(&t)));
}

#[test]
fn white_artwork_gets_a_dark_tile() {
    let t = render(&svg(r#"viewBox="0 0 10 10""#, r##"<circle cx="5" cy="5" r="4" fill="#fff"/>"##), 96).unwrap();
    assert!(is_dark(px(&t, 0, 0)));
    assert!(is_light(centre(&t)));
}

#[test]
fn draws_text() {
    let t = render(&svg(r#"viewBox="0 0 100 40""#, r#"<text x="5" y="30" font-size="30">Hello</text>"#), 128).unwrap();
    assert!(count(&t, is_dark) > 50);
}

#[test]
fn draws_artwork_when_no_size_is_given() {
    let t = render(&svg("", r#"<circle cx="300" cy="300" r="50" fill="red"/>"#), 96).unwrap();
    assert!(count(&t, |p| p == RED) > 50);
}

#[test]
fn reads_older_text_encodings() {
    let body = r#"<title>Café</title><rect width="100%" height="100%" fill="red"/>"#;
    let text = |enc: &str| {
        format!(r#"<?xml version="1.0" encoding="{enc}"?><svg xmlns="http://www.w3.org/2000/svg" width="9" height="9">{body}</svg>"#)
    };
    let utf16 = text("UTF-16");
    let le: Vec<u8> = [0xFF, 0xFE].into_iter().chain(utf16.encode_utf16().flat_map(u16::to_le_bytes)).collect();
    let be: Vec<u8> = [0xFE, 0xFF].into_iter().chain(utf16.encode_utf16().flat_map(u16::to_be_bytes)).collect();
    let latin1: Vec<u8> = text("ISO-8859-1").chars().map(|c| c as u8).collect();
    let utf8_bom: Vec<u8> = [0xEF, 0xBB, 0xBF].into_iter().chain(text("UTF-8").into_bytes()).collect();
    for (name, data) in [("utf16le", le), ("utf16be", be), ("latin1", latin1), ("utf8 bom", utf8_bom)] {
        let t = render(&data, 32).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert_eq!(centre(&t), RED, "{name}");
    }
}

#[test]
fn never_opens_linked_files() {
    let path = std::env::temp_dir().join(format!("svg_thumbnails_linked_{}.svg", std::process::id()));
    std::fs::write(&path, svg(r#"width="10" height="10""#, FULL_RED)).unwrap();
    let body = format!(
        r#"<rect width="2" height="2" fill="blue"/><image href="{}" width="10" height="10"/>"#,
        path.display()
    );
    let t = render(&svg(r#"width="10" height="10""#, &body), 64);
    std::fs::remove_file(&path).unwrap();
    assert_eq!(count(&t.unwrap(), |p| p == RED), 0);
}

#[test]
fn draws_embedded_images() {
    let inner = "data:image/svg+xml;utf8,&lt;svg xmlns='http://www.w3.org/2000/svg' width='10' height='10'>&lt;rect width='10' height='10' fill='red'/>&lt;/svg>";
    let t = render(&svg(r#"width="10" height="10""#, &format!(r#"<image href="{inner}" width="10" height="10"/>"#)), 64).unwrap();
    assert_eq!(centre(&t), RED);
}

#[test]
fn unusable_files_give_no_thumbnail() {
    for (name, data, expected) in [
        ("empty", vec![], RenderError::Invalid),
        ("not xml", b"hello".to_vec(), RenderError::Invalid),
        ("cut off", b"<svg xmlns=\"http://www.w3.org/2000/svg\"><rect".to_vec(), RenderError::Invalid),
        ("gzip", vec![0x1f, 0x8b, 8, 0, 0], RenderError::Invalid),
        ("nothing visible", svg(r#"width="10" height="10""#, ""), RenderError::Empty),
        ("over the limit", vec![b' '; MAX_BYTES + 1], RenderError::TooLarge),
    ] {
        assert_eq!(render(&data, 64).unwrap_err(), expected, "{name}");
    }
}

#[test]
fn deep_nesting_does_not_crash() {
    let nested = |depth: usize| {
        let body = format!("{}{FULL_RED}{}", "<g opacity='.99'>".repeat(depth), "</g>".repeat(depth));
        render_with_timeout(svg(r#"width="10" height="10""#, &body), 32, Duration::from_secs(20))
    };
    assert!(nested(200).is_ok());
    assert_eq!(nested(100_000).unwrap_err(), RenderError::Invalid);
}

#[test]
fn gives_up_when_time_runs_out() {
    let mut defs = String::from(r#"<g id="a0"><rect width="9" height="9"/></g>"#);
    for i in 1..12 {
        let uses = format!(r##"<use href="#a{}"/>"##, i - 1).repeat(10);
        defs += &format!(r#"<g id="a{i}">{uses}</g>"#);
    }
    let bomb = svg(r#"width="10" height="10""#, &format!(r##"<defs>{defs}</defs><use href="#a11"/>"##));
    let start = Instant::now();
    let result = render_with_timeout(bomb, 64, Duration::from_millis(300));
    assert!(result.is_err());
    assert!(start.elapsed() < Duration::from_secs(2));

    let ok = svg(r#"width="10" height="10""#, FULL_RED);
    assert_eq!(render_with_timeout(ok.clone(), 64, Duration::ZERO).unwrap_err(), RenderError::TimedOut);
    assert!(render_with_timeout(ok, 64, Duration::from_secs(5)).is_ok());
}
