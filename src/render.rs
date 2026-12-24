//! Turns SVG bytes into an opaque bitmap. Knows nothing about Windows.

use std::borrow::Cow;
use std::sync::{LazyLock, mpsc};
use std::thread;
use std::time::Duration;

use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{FontdbResolver, ImageHrefResolver, Options, Resolvers, Tree};

/// Larger files show the normal file icon.
pub const MAX_BYTES: usize = 10 * 1024 * 1024;

/// Drawing is recursive, so deeply nested files need far more than the default.
const STACK_BYTES: usize = 64 * 1024 * 1024;

/// Tile colours behind transparent artwork, as RGB.
const LIGHT_TILE: [u8; 3] = [250, 250, 250];
const DARK_TILE: [u8; 3] = [43, 43, 43];

/// Space around transparent artwork, as a share of the longer side.
const TILE_MARGIN: f32 = 0.06;

/// Installed fonts. Loaded on first use, which only happens for SVGs with text.
static FONTS: LazyLock<FontdbResolver> = LazyLock::new(FontdbResolver::system);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderError {
    TooLarge,
    Invalid,
    /// The file is valid but draws nothing.
    Empty,
    TimedOut,
    Crashed,
}

/// Rows run top to bottom, four bytes per pixel (blue, green, red, 255).
#[derive(Debug)]
pub struct Thumbnail {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

/// Like [`render`], but on its own thread: panics become errors, and the caller
/// gets an answer within `limit`. A thread that runs over cannot be stopped, so
/// it finishes in the background or ends with the process.
pub fn render_with_timeout(
    data: Vec<u8>,
    size: u32,
    limit: Duration,
) -> Result<Thumbnail, RenderError> {
    let (sender, receiver) = mpsc::channel();
    thread::Builder::new()
        .stack_size(STACK_BYTES)
        .spawn(move || {
            let _ = sender.send(render(&data, size));
        })
        .map_err(|_| RenderError::Crashed)?;
    receiver.recv_timeout(limit).unwrap_or_else(|e| match e {
        mpsc::RecvTimeoutError::Timeout => Err(RenderError::TimedOut),
        // The thread panicked before it could send an answer.
        mpsc::RecvTimeoutError::Disconnected => Err(RenderError::Crashed),
    })
}

/// Draws the whole image so that its longer side is `size` pixels.
pub fn render(data: &[u8], size: u32) -> Result<Thumbnail, RenderError> {
    if data.len() > MAX_BYTES {
        return Err(RenderError::TooLarge);
    }

    let options = Options::default();
    let resolvers = Resolvers {
        image_href: ImageHrefResolver {
            // The default opens local and network paths. Embedded images still work.
            resolve_string: Box::new(|_, _, _| None),
            ..ImageHrefResolver::default()
        },
        font: &*FONTS,
    };
    let tree = Tree::from_str(&decode(data), &options, &resolvers)
        .map_err(|_| RenderError::Invalid)?;

    let longest = tree.size().width().max(tree.size().height());
    let pixels = |side: f32| ((side / longest * size as f32).round() as u32).max(1);
    let (width, height) = (pixels(tree.size().width()), pixels(tree.size().height()));

    let mut pixmap = draw(&tree, width, height, 0.0)?;
    let tile = match survey(&pixmap) {
        Coverage::Nothing => return Err(RenderError::Empty),
        Coverage::Opaque => LIGHT_TILE,
        Coverage::Transparent { mostly_white } => {
            pixmap = draw(&tree, width, height, TILE_MARGIN)?;
            if mostly_white { DARK_TILE } else { LIGHT_TILE }
        }
    };

    Ok(Thumbnail { width, height, bgra: flatten(&pixmap, tile) })
}

/// SVGs are normally UTF-8, but older design tools also wrote UTF-16 and Latin-1.
fn decode(data: &[u8]) -> Cow<'_, str> {
    let utf16 = |bytes: &[u8], unit: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = bytes.chunks_exact(2).map(|b| unit([b[0], b[1]])).collect();
        Cow::Owned(String::from_utf16_lossy(&units))
    };
    match data {
        [0xFF, 0xFE, rest @ ..] => utf16(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, u16::from_be_bytes),
        _ => {
            let text = data.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(data);
            match std::str::from_utf8(text) {
                Ok(text) => Cow::Borrowed(text),
                Err(_) => Cow::Owned(text.iter().map(|&b| b as char).collect()),
            }
        }
    }
}

/// Fills the bitmap with the image, less `margin` on each side. Each axis is
/// scaled separately so that rounding never leaves a see-through edge.
fn draw(tree: &Tree, width: u32, height: u32, margin: f32) -> Result<Pixmap, RenderError> {
    let mut pixmap = Pixmap::new(width, height).ok_or(RenderError::Invalid)?;
    let keep = 1.0 - 2.0 * margin;
    let (w, h) = (width as f32, height as f32);
    let transform = Transform::from_row(
        w * keep / tree.size().width(),
        0.0,
        0.0,
        h * keep / tree.size().height(),
        w * margin,
        h * margin,
    );
    resvg::render(tree, transform, &mut pixmap.as_mut());
    Ok(pixmap)
}

enum Coverage {
    Nothing,
    Opaque,
    Transparent { mostly_white: bool },
}

fn survey(pixmap: &Pixmap) -> Coverage {
    let (mut visible, mut white, mut see_through) = (0u64, 0u64, 0usize);
    for pixel in pixmap.pixels() {
        let alpha = u64::from(pixel.alpha());
        visible += alpha;
        if pixel.alpha() < 250 {
            see_through += 1;
        }
        let c = pixel.demultiply();
        let brightness =
            (u32::from(c.red()) * 299 + u32::from(c.green()) * 587 + u32::from(c.blue()) * 114) / 1000;
        if brightness > 215 {
            white += alpha;
        }
    }
    if visible == 0 {
        Coverage::Nothing
    } else if see_through * 200 <= pixmap.pixels().len() {
        Coverage::Opaque
    } else {
        Coverage::Transparent { mostly_white: white * 2 > visible }
    }
}

/// Puts the drawing on a solid colour and converts it to Windows byte order.
fn flatten(pixmap: &Pixmap, tile: [u8; 3]) -> Vec<u8> {
    let mut out = Vec::with_capacity(pixmap.data().len());
    for p in pixmap.pixels() {
        let behind = 255 - u32::from(p.alpha());
        let over = |c: u8, t: u8| (u32::from(c) + (u32::from(t) * behind + 127) / 255).min(255) as u8;
        out.extend([over(p.blue(), tile[2]), over(p.green(), tile[1]), over(p.red(), tile[0]), 255]);
    }
    out
}
