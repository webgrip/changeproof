use image::{Rgb, RgbImage};

/// How far two screens of the same page differ, with a picture that marks where.
#[derive(Debug, Clone, PartialEq)]
pub struct Difference {
    /// Changed pixels as a share of the screen, from 0 to 1.
    pub changed: f64,
    /// Boxes around each changed area, as `(x, y, width, height)`.
    pub areas: Vec<(u32, u32, u32, u32)>,
    /// The after screen dimmed, the changed pixels red and each area framed.
    pub picture: RgbImage,
}

const CELL: u32 = 16;
const THRESHOLD: u32 = 48;
const RED: Rgb<u8> = Rgb([239, 68, 68]);

/// Compares two screens pixel by pixel. A pixel counts as changed when its colour moved more than a little,
/// so anti-aliasing noise does not. Changed pixels are gathered in cells, and neighbouring cells form one
/// area, which is what a person looks at.
#[must_use]
pub fn compare(before: &RgbImage, after: &RgbImage) -> Difference {
    let (w, h) = after.dimensions();
    let mut picture = RgbImage::new(w, h);
    let (cols, rows) = (w.div_ceil(CELL), h.div_ceil(CELL));
    let mut cells = vec![false; (cols * rows) as usize];
    let mut changed = 0_u64;
    for (x, y, pixel) in after.enumerate_pixels() {
        let differs = before.get_pixel_checked(x, y).is_none_or(|old| distance(*old, *pixel) > THRESHOLD);
        if differs {
            changed += 1;
            cells[((y / CELL) * cols + x / CELL) as usize] = true;
            picture.put_pixel(x, y, RED);
        } else {
            let Rgb([red, green, blue]) = *pixel;
            let grey = (u16::from(red) * 3 + u16::from(green) * 6 + u16::from(blue)) / 10;
            let dim = u8::try_from(40 + grey / 3).unwrap_or(u8::MAX);
            picture.put_pixel(x, y, Rgb([dim, dim, dim]));
        }
    }
    let areas = areas(&cells, cols, rows, w, h);
    for area in &areas {
        frame(&mut picture, *area);
    }
    let total = f64::from(w) * f64::from(h);
    #[allow(clippy::cast_precision_loss)]
    let share = if total > 0.0 { changed as f64 / total } else { 0.0 };
    Difference { changed: share, areas, picture }
}

fn distance(a: Rgb<u8>, b: Rgb<u8>) -> u32 {
    a.0.iter().zip(b.0.iter()).map(|(x, y)| u32::from(x.abs_diff(*y))).sum()
}

fn areas(cells: &[bool], cols: u32, rows: u32, w: u32, h: u32) -> Vec<(u32, u32, u32, u32)> {
    let mut seen = vec![false; cells.len()];
    let mut found = Vec::new();
    for start in 0..cells.len() {
        if !cells[start] || seen[start] {
            continue;
        }
        let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
        let mut stack = vec![start];
        seen[start] = true;
        while let Some(i) = stack.pop() {
            let (cx, cy) = (u32::try_from(i).unwrap_or(0) % cols, u32::try_from(i).unwrap_or(0) / cols);
            (x0, y0, x1, y1) = (x0.min(cx), y0.min(cy), x1.max(cx), y1.max(cy));
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, 1), (-1, 1), (1, -1)] {
                let (nx, ny) = (i64::from(cx) + dx, i64::from(cy) + dy);
                if nx < 0 || ny < 0 || nx >= i64::from(cols) || ny >= i64::from(rows) {
                    continue;
                }
                let n = usize::try_from(ny * i64::from(cols) + nx).unwrap_or(0);
                if cells[n] && !seen[n] {
                    seen[n] = true;
                    stack.push(n);
                }
            }
        }
        let pad = 6;
        let x = (x0 * CELL).saturating_sub(pad);
        let y = (y0 * CELL).saturating_sub(pad);
        let right = ((x1 + 1) * CELL + pad).min(w);
        let bottom = ((y1 + 1) * CELL + pad).min(h);
        found.push((x, y, right - x, bottom - y));
    }
    found.sort_unstable();
    found
}

fn frame(picture: &mut RgbImage, (x, y, w, h): (u32, u32, u32, u32)) {
    let (pw, ph) = picture.dimensions();
    for t in 0..3 {
        for i in x..(x + w).min(pw) {
            for j in [y + t, (y + h).saturating_sub(1 + t)] {
                if j < ph {
                    picture.put_pixel(i, j, RED);
                }
            }
        }
        for j in y..(y + h).min(ph) {
            for i in [x + t, (x + w).saturating_sub(1 + t)] {
                if i < pw {
                    picture.put_pixel(i, j, RED);
                }
            }
        }
    }
}

/// The part of both screens where most changed, small enough that a person can read it when two of them
/// stand next to each other. `None` when nothing changed.
#[must_use]
pub fn closeup(before: &RgbImage, after: &RgbImage) -> Option<(u32, u32, u32, u32)> {
    let (w, h) = after.dimensions();
    let changes: Vec<(u32, u32)> = after
        .enumerate_pixels()
        .filter(|(x, y, pixel)| before.get_pixel_checked(*x, *y).is_none_or(|old| distance(*old, **pixel) > THRESHOLD))
        .map(|(x, y, _)| (x, y))
        .collect();
    let left = changes.iter().map(|c| c.0).min()?;
    let right = changes.iter().map(|c| c.0).max()?;
    let wide = (right - left + 2 * CLOSE_PAD).clamp(CLOSE_LEAST, CLOSE_MOST).min(w);
    let tall = (wide * CLOSE_SHAPE.1 / CLOSE_SHAPE.0).min(h);
    let x = busiest(changes.iter().map(|c| c.0), wide, w);
    let y = busiest(changes.iter().filter(|c| c.0 >= x && c.0 < x + wide).map(|c| c.1), tall, h);
    Some((x, y, wide, tall))
}

/// Width and height of one of two pictures that stand next to each other in the film.
pub const CLOSE_SHAPE: (u32, u32) = (846, 620);
const CLOSE_LEAST: u32 = 480;
const CLOSE_MOST: u32 = 640;
const CLOSE_PAD: u32 = 24;

/// Where a window of `size` holds the most `places`: centred on them when they all fit, else the first best.
fn busiest(places: impl Iterator<Item = u32>, size: u32, whole: u32) -> u32 {
    let mut counts = vec![0_u64; whole as usize];
    for place in places {
        counts[place as usize] += 1;
    }
    let first = u32::try_from(counts.iter().position(|c| *c > 0).unwrap_or(0)).unwrap_or(0);
    let last = u32::try_from(counts.iter().rposition(|c| *c > 0).unwrap_or(0)).unwrap_or(0);
    let most = whole - size;
    if last - first + 2 * CLOSE_PAD <= size {
        return u32::midpoint(first, last).saturating_sub(size / 2).min(most);
    }
    let held = |from: u32| counts[from as usize..(from + size) as usize].iter().sum::<u64>();
    let best = (0..=most).map(held).max().unwrap_or(0);
    let start = (0..=most).rev().find(|from| *from <= first && held(*from) == best).or_else(|| (0..=most).find(|from| held(*from) == best));
    let start = start.unwrap_or(0);
    if start == first { start.saturating_sub(CLOSE_PAD) } else { start }
}

/// The part of the screen around every changed area, wide enough to see what is around it and shaped like
/// a 16:9 screen, so before and after can be shown large next to each other.
#[must_use]
pub fn focus(areas: &[(u32, u32, u32, u32)], w: u32, h: u32) -> (u32, u32, u32, u32) {
    if areas.is_empty() {
        return (0, 0, w, h);
    }
    let x0 = areas.iter().map(|a| a.0).min().unwrap_or(0);
    let y0 = areas.iter().map(|a| a.1).min().unwrap_or(0);
    let x1 = areas.iter().map(|a| a.0 + a.2).max().unwrap_or(w);
    let y1 = areas.iter().map(|a| a.1 + a.3).max().unwrap_or(h);
    let mut fw = (x1 - x0 + 160).max(w / 3).min(w);
    let mut fh = (y1 - y0 + 120).max(h / 3).min(h);
    if fw * 9 > fh * 16 {
        fh = (fw * 9 / 16).min(h);
    } else {
        fw = (fh * 16 / 9).min(w);
    }
    let cx = u32::midpoint(x0, x1);
    let cy = u32::midpoint(y0, y1);
    let x = cx.saturating_sub(fw / 2).min(w - fw);
    let y = cy.saturating_sub(fh / 2).min(h - fh);
    (x, y, fw, fh)
}

/// The part of a recording to show so that every changed area is in it, never zoomed further than
/// `1 / min_share` and shaped like the screen; `None` when that is nearly the whole screen anyway.
#[must_use]
pub fn frame_around(areas: &[(u32, u32, u32, u32)], w: u32, h: u32, min_share: f64) -> Option<(u32, u32, u32, u32)> {
    if areas.is_empty() || w == 0 || h == 0 {
        return None;
    }
    let x0 = areas.iter().map(|a| a.0).min().unwrap_or(0);
    let y0 = areas.iter().map(|a| a.1).min().unwrap_or(0);
    let x1 = areas.iter().map(|a| a.0 + a.2).max().unwrap_or(w).min(w);
    let y1 = areas.iter().map(|a| a.1 + a.3).max().unwrap_or(h).min(h);
    let pad = w / 20;
    let need_w = f64::from((x1 - x0 + 2 * pad).min(w));
    let need_h = f64::from((y1 - y0 + 2 * pad).min(h));
    let aspect = f64::from(w) / f64::from(h);
    let fw = need_w.max(need_h * aspect).max(f64::from(w) * min_share).min(f64::from(w));
    let fh = (fw / aspect).min(f64::from(h));
    if fw >= f64::from(w) * 0.9 {
        return None;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (fw, fh) = ((fw.round() as u32) & !1, (fh.round() as u32) & !1);
    let cx = u32::midpoint(x0, x1);
    let cy = u32::midpoint(y0, y1);
    let x = cx.saturating_sub(fw / 2).min(w - fw);
    let y = cy.saturating_sub(fh / 2).min(h - fh);
    Some((x, y, fw, fh))
}

/// The share of changed pixels in words.
#[must_use]
pub fn describe(changed: f64) -> String {
    if changed == 0.0 {
        "nothing on the screen changed".to_owned()
    } else if changed < 0.001 {
        "less than 0.1% of the screen changed".to_owned()
    } else {
        format!("{:.1}% of the screen changed", changed * 100.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(paint: impl Fn(u32, u32) -> bool) -> RgbImage {
        RgbImage::from_fn(200, 100, |x, y| if paint(x, y) { Rgb([0, 0, 0]) } else { Rgb([250, 250, 250]) })
    }

    #[test]
    fn a_closeup_holds_what_changed_and_stays_on_the_screen() {
        let blank = RgbImage::from_pixel(1280, 720, Rgb([250, 250, 250]));
        let dark = |boxes: &[(u32, u32, u32, u32)]| {
            let mut screen = blank.clone();
            for (left, top, wide, tall) in boxes {
                for (x, y) in (*left..left + wide).flat_map(|x| (*top..top + tall).map(move |y| (x, y))) {
                    screen.put_pixel(x, y, Rgb([0, 0, 0]));
                }
            }
            screen
        };
        assert_eq!(closeup(&blank, &blank), None);
        for (left, top, wide, tall) in [(0, 0, 20, 20), (1260, 700, 20, 20), (600, 300, 100, 40)] {
            let (x, y, w, h) = closeup(&blank, &dark(&[(left, top, wide, tall)])).unwrap();
            assert!(x <= left && y <= top && x + w >= left + wide && y + h >= top + tall, "{x} {y} {w} {h}");
            assert!(x + w <= 1280 && y + h <= 720 && w == CLOSE_LEAST, "{x} {y} {w} {h}");
        }
        let (x, _, w, _) = closeup(&blank, &dark(&[(10, 300, 10, 10), (900, 300, 200, 60)])).unwrap();
        assert!(x <= 900 && x + w >= 1100, "the larger change is in the picture");
    }

    #[test]
    fn two_changed_places_become_two_framed_areas_and_noise_does_not_count() {
        let before = screen(|_, _| false);
        let after = RgbImage::from_fn(200, 100, |x, y| {
            if (10..20).contains(&x) && (10..20).contains(&y) || (150..160).contains(&x) && (60..70).contains(&y) {
                Rgb([0, 0, 0])
            } else if x == 100 {
                Rgb([245, 248, 250])
            } else {
                Rgb([250, 250, 250])
            }
        });
        let difference = compare(&before, &after);
        assert_eq!(difference.areas.len(), 2);
        assert!((difference.changed - 200.0 / 20000.0).abs() < 1e-9);
        let (x, y, w, h) = difference.areas[0];
        assert!(x <= 10 && y <= 10 && x + w >= 20 && y + h >= 20);
        assert_eq!(*difference.picture.get_pixel(15, 15), RED);
        assert_ne!(*difference.picture.get_pixel(100, 50), RED);
    }

    #[test]
    fn the_focus_holds_every_area_inside_the_screen_at_16_by_9() {
        let (x, y, w, h) = focus(&[(1100, 150, 60, 30), (900, 160, 20, 20)], 1280, 720);
        assert!(x <= 900 && y <= 150 && x + w >= 1160 && y + h >= 180);
        assert!(x + w <= 1280 && y + h <= 720);
        assert!((w * 9).abs_diff(h * 16) <= 16);
        assert_eq!(focus(&[], 1280, 720), (0, 0, 1280, 720));
    }

    #[test]
    fn the_frame_around_a_change_zooms_at_most_so_far_and_keeps_the_shape() {
        let (x, y, w, h) = frame_around(&[(1000, 100, 80, 40)], 1280, 720, 0.6).unwrap();
        assert_eq!((w, h), (768, 432));
        assert!(x <= 1000 && x + w >= 1080 && y <= 100 && y + h >= 140 && x + w <= 1280 && y + h <= 720);
        assert_eq!(frame_around(&[(0, 0, 1200, 700)], 1280, 720, 0.6), None);
        assert_eq!(frame_around(&[], 1280, 720, 0.6), None);
    }

    #[test]
    fn the_same_screen_has_no_areas() {
        let same = screen(|x, _| x < 50);
        let difference = compare(&same, &same);
        assert_eq!((difference.changed, difference.areas.len()), (0.0, 0));
        assert_eq!(describe(0.0), "nothing on the screen changed");
        assert_eq!(describe(0.0123), "1.2% of the screen changed");
    }
}
