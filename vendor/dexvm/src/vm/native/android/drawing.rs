//! More of android.graphics, for extensions that put scrambled pages together: rectangles with fields, matrices, cropping, scaling
//! and the smaller calls of Bitmap, Canvas, Paint and Color. The drawing itself is in graphics.rs.

use super::graphics::*;
use super::*;

const SIDES: [&str; 4] = ["left", "top", "right", "bottom"];
type Sides = [f32; 4];

fn object(vm: &mut Vm, v: JValue) -> Result<u32, NatErr> {
    match v {
        JValue::Obj(id) => Ok(id),
        _ => Err(npe(vm)),
    }
}

/// The sides of a Rect or RectF, from its fields: extensions read and write those directly.
pub(crate) fn sides(vm: &mut Vm, rect: JValue) -> Result<Sides, NatErr> {
    let id = object(vm, rect)?;
    let mut found = [0.0; 4];
    for (side, name) in found.iter_mut().zip(SIDES) {
        let value = vm.instance_field(id, name).ok_or_else(|| npe(vm))?;
        *side = float_of(vm, value);
    }
    Ok(found)
}

/// None for null, which means "all of it".
pub(crate) fn sides_or_all(vm: &mut Vm, rect: JValue) -> Result<Option<Sides>, NatErr> {
    if matches!(rect, JValue::Null | JValue::Int(0)) {
        return Ok(None);
    }
    sides(vm, rect).map(Some)
}

fn whole_numbers(vm: &Vm, id: u32) -> bool {
    !matches!(vm.instance_field(id, "left"), Some(JValue::Float(_)))
}

fn set_sides(vm: &mut Vm, rect: JValue, to: Sides) -> R {
    let id = object(vm, rect)?;
    let whole = whole_numbers(vm, id);
    for (side, name) in to.into_iter().zip(SIDES) {
        vm.instance_field_set(id, name, if whole { JValue::Int(side as i32) } else { JValue::Float(side) });
    }
    Ok(JValue::Null)
}

fn number(vm: &Vm, rect: JValue, value: f32) -> JValue {
    match rect {
        JValue::Obj(id) if whole_numbers(vm, id) => JValue::Int(value as i32),
        _ => JValue::Float(value),
    }
}

/// `Rect()`, `Rect(l, t, r, b)`, `set(l, t, r, b)`, and the same of RectF. Whole numbers stay exact up to 16 million.
fn rect_from_numbers(vm: &mut Vm, args: &[JValue]) -> R {
    let to = [1, 2, 3, 4].map(|i| args.get(i).map_or(0.0, |v| float_of(vm, *v)));
    set_sides(vm, args[0], to)
}

fn rect_from_rect(vm: &mut Vm, args: &[JValue]) -> R {
    let to = sides_or_all(vm, args[1])?.unwrap_or_default();
    set_sides(vm, args[0], to)
}

fn rect_width(vm: &mut Vm, args: &[JValue]) -> R {
    let [l, _, r, _] = sides(vm, args[0])?;
    Ok(number(vm, args[0], r - l))
}

fn rect_height(vm: &mut Vm, args: &[JValue]) -> R {
    let [_, t, _, b] = sides(vm, args[0])?;
    Ok(number(vm, args[0], b - t))
}

fn rect_center_x(vm: &mut Vm, args: &[JValue]) -> R {
    let [l, _, r, _] = sides(vm, args[0])?;
    Ok(number(vm, args[0], ((l + r) / 2.0).floor_if(whole(vm, args[0]))))
}

fn rect_center_y(vm: &mut Vm, args: &[JValue]) -> R {
    let [_, t, _, b] = sides(vm, args[0])?;
    Ok(number(vm, args[0], ((t + b) / 2.0).floor_if(whole(vm, args[0]))))
}

fn whole(vm: &Vm, rect: JValue) -> bool {
    matches!(rect, JValue::Obj(id) if whole_numbers(vm, id))
}

trait FloorIf {
    fn floor_if(self, yes: bool) -> Self;
}
impl FloorIf for f32 {
    fn floor_if(self, yes: bool) -> f32 {
        if yes { self.floor() } else { self }
    }
}

fn rect_is_empty(vm: &mut Vm, args: &[JValue]) -> R {
    let [l, t, r, b] = sides(vm, args[0])?;
    Ok(JValue::Int(i32::from(l >= r || t >= b)))
}

fn rect_set_empty(vm: &mut Vm, args: &[JValue]) -> R {
    set_sides(vm, args[0], [0.0; 4])
}

fn rect_offset(vm: &mut Vm, args: &[JValue]) -> R {
    let [l, t, r, b] = sides(vm, args[0])?;
    let (x, y) = (float_of(vm, args[1]), float_of(vm, args[2]));
    set_sides(vm, args[0], [l + x, t + y, r + x, b + y])
}

fn rect_offset_to(vm: &mut Vm, args: &[JValue]) -> R {
    let [l, t, r, b] = sides(vm, args[0])?;
    let (x, y) = (float_of(vm, args[1]), float_of(vm, args[2]));
    set_sides(vm, args[0], [x, y, x + r - l, y + b - t])
}

fn rect_inset(vm: &mut Vm, args: &[JValue]) -> R {
    let [l, t, r, b] = sides(vm, args[0])?;
    let (x, y) = (float_of(vm, args[1]), float_of(vm, args[2]));
    set_sides(vm, args[0], [l + x, t + y, r - x, b - y])
}

fn rect_contains(vm: &mut Vm, args: &[JValue]) -> R {
    let [l, t, r, b] = sides(vm, args[0])?;
    let (x, y) = (float_of(vm, args[1]), float_of(vm, args[2]));
    Ok(JValue::Int(i32::from(l < r && t < b && x >= l && x < r && y >= t && y < b)))
}

fn rect_equals(vm: &mut Vm, args: &[JValue]) -> R {
    let (JValue::Obj(a), JValue::Obj(b)) = (args[0], args[1]) else { return Ok(JValue::Int(0)) };
    let same = vm.arena.objects[a as usize].class == vm.arena.objects[b as usize].class;
    Ok(JValue::Int(i32::from(same && sides(vm, args[0])? == sides(vm, args[1])?)))
}

fn rect_hash(vm: &mut Vm, args: &[JValue]) -> R {
    let hash = sides(vm, args[0])?.iter().fold(0i32, |h, side| h.wrapping_mul(31).wrapping_add(side.to_bits() as i32));
    Ok(JValue::Int(hash))
}

// ---- Matrix: x' = a x + c y + tx, y' = b x + d y + ty, kept in fields in the order of `Transform`. ----

const PLACES: [&str; 6] = ["a", "b", "c", "d", "tx", "ty"];
const NOTHING: Transform = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// Does `second` first and `first` after it, as Android's `setConcat(first, second)`.
fn concat(first: Transform, second: Transform) -> Transform {
    let [a, b, c, d, tx, ty] = first;
    let [e, f, g, h, ux, uy] = second;
    [a * e + c * f, b * e + d * f, a * g + c * h, b * g + d * h, a * ux + c * uy + tx, b * ux + d * uy + ty]
}

fn matrix_of(vm: &mut Vm, v: JValue) -> Result<Transform, NatErr> {
    let id = object(vm, v)?;
    let mut found = NOTHING;
    for (place, name) in found.iter_mut().zip(PLACES) {
        let value = vm.instance_field(id, name).ok_or_else(|| npe(vm))?;
        *place = float_of(vm, value);
    }
    Ok(found)
}

fn set_matrix(vm: &mut Vm, v: JValue, to: Transform) -> R {
    let id = object(vm, v)?;
    for (value, name) in to.into_iter().zip(PLACES) {
        vm.instance_field_set(id, name, JValue::Float(value));
    }
    Ok(JValue::Null)
}

fn matrix_reset(vm: &mut Vm, args: &[JValue]) -> R {
    set_matrix(vm, args[0], NOTHING)
}

fn matrix_copy(vm: &mut Vm, args: &[JValue]) -> R {
    let to = if matches!(args[1], JValue::Null) { NOTHING } else { matrix_of(vm, args[1])? };
    set_matrix(vm, args[0], to)
}

fn floats(vm: &Vm, args: &[JValue]) -> Vec<f32> {
    args.iter().map(|v| float_of(vm, *v)).collect()
}

/// Numbers after the first three (x, y) name the point that stays where it is.
fn around(change: Transform, point: &[f32]) -> Transform {
    let &[x, y] = point else { return change };
    concat(concat([1.0, 0.0, 0.0, 1.0, x, y], change), [1.0, 0.0, 0.0, 1.0, -x, -y])
}

fn moved(n: &[f32]) -> Transform {
    [1.0, 0.0, 0.0, 1.0, n[0], n[1]]
}

fn scaled(n: &[f32]) -> Transform {
    around([n[0], 0.0, 0.0, n[1], 0.0, 0.0], &n[2..])
}

fn turned(n: &[f32]) -> Transform {
    // Quarter turns exactly, so that no pixel is lost at the edges.
    let quarters = n[0] / 90.0;
    let (sin, cos) = match quarters.rem_euclid(4.0) {
        q if q == 0.0 => (0.0, 1.0),
        q if q == 1.0 => (1.0, 0.0),
        q if q == 2.0 => (0.0, -1.0),
        q if q == 3.0 => (-1.0, 0.0),
        _ => n[0].to_radians().sin_cos(),
    };
    around([cos, sin, -sin, cos, 0.0, 0.0], &n[1..])
}

macro_rules! matrix_change {
    ($set:ident, $pre:ident, $post:ident, $make:ident) => {
        fn $set(vm: &mut Vm, args: &[JValue]) -> R {
            let change = $make(&floats(vm, &args[1..]));
            set_matrix(vm, args[0], change)
        }
        fn $pre(vm: &mut Vm, args: &[JValue]) -> R {
            let change = $make(&floats(vm, &args[1..]));
            let to = concat(matrix_of(vm, args[0])?, change);
            set_matrix(vm, args[0], to)?;
            Ok(JValue::Int(1))
        }
        fn $post(vm: &mut Vm, args: &[JValue]) -> R {
            let change = $make(&floats(vm, &args[1..]));
            let to = concat(change, matrix_of(vm, args[0])?);
            set_matrix(vm, args[0], to)?;
            Ok(JValue::Int(1))
        }
    };
}
matrix_change!(matrix_set_translate, matrix_pre_translate, matrix_post_translate, moved);
matrix_change!(matrix_set_scale, matrix_pre_scale, matrix_post_scale, scaled);
matrix_change!(matrix_set_rotate, matrix_pre_rotate, matrix_post_rotate, turned);

fn matrix_pre_concat(vm: &mut Vm, args: &[JValue]) -> R {
    let to = concat(matrix_of(vm, args[0])?, matrix_of(vm, args[1])?);
    set_matrix(vm, args[0], to)?;
    Ok(JValue::Int(1))
}

fn matrix_post_concat(vm: &mut Vm, args: &[JValue]) -> R {
    let to = concat(matrix_of(vm, args[1])?, matrix_of(vm, args[0])?);
    set_matrix(vm, args[0], to)?;
    Ok(JValue::Int(1))
}

fn matrix_is_identity(vm: &mut Vm, args: &[JValue]) -> R {
    Ok(JValue::Int(i32::from(matrix_of(vm, args[0])? == NOTHING)))
}

// ---- Bitmap ----

fn color_model(_vm: &mut Vm, _args: &[JValue]) -> R {
    // Bitmap.Config.ARGB_8888: every bitmap is one.
    Ok(JValue::Int(0))
}

fn yes(_vm: &mut Vm, _args: &[JValue]) -> R {
    Ok(JValue::Int(1))
}

fn no(_vm: &mut Vm, _args: &[JValue]) -> R {
    Ok(JValue::Int(0))
}

fn nothing(_vm: &mut Vm, _args: &[JValue]) -> R {
    Ok(JValue::Null)
}

fn bitmap_row_bytes(vm: &mut Vm, args: &[JValue]) -> R {
    Ok(JValue::Int(bitmap_size(vm, args[0])?.0 * 4))
}

fn bitmap_byte_count(vm: &mut Vm, args: &[JValue]) -> R {
    let (w, h) = bitmap_size(vm, args[0])?;
    Ok(JValue::Int(w * h * 4))
}

fn bitmap_set_pixel(vm: &mut Vm, args: &[JValue]) -> R {
    let (x, y, color) = (int_of(vm, args[1]), int_of(vm, args[2]), int_of(vm, args[3]) as u32);
    let (w, h) = bitmap_size(vm, args[0])?;
    if x < 0 || y < 0 || x >= w || y >= h {
        return Err(iae(vm, "x and y must be inside the bitmap"));
    }
    if let Native::Bitmap { pixels, .. } = bitmap_mut(vm, args[0])? {
        pixels[(y * w + x) as usize] = color;
    }
    Ok(JValue::Null)
}

/// `createBitmap(bitmap)` and `createBitmap(display, w, h, config)` need nothing new; this one is `createBitmap(colors, w, h, config)`.
fn bitmap_from_colors(vm: &mut Vm, args: &[JValue]) -> R {
    let (w, h) = (int_of(vm, args[1]), int_of(vm, args[2]));
    let pixels: Vec<u32> = match payload(vm, args[0]) {
        Some(Native::Array(ArrayData::Int(colors))) => colors.iter().map(|&c| c as u32).collect(),
        _ => return Err(npe(vm)),
    };
    if w <= 0 || h <= 0 || pixels.len() < (w as usize) * (h as usize) {
        return Err(iae(vm, "too few colors for this size"));
    }
    bitmap_alloc(vm, w, h, pixels[..(w * h) as usize].to_vec())
}

/// Shrinking takes the average of what falls on a pixel, growing takes the nearest.
fn resized(w: i32, h: i32, pixels: &[u32], to_w: i32, to_h: i32) -> Vec<u32> {
    let span = |at: i32, from: i32, to: i32| {
        let start = (i64::from(at) * i64::from(from) / i64::from(to)) as i32;
        let end = ((i64::from(at) + 1) * i64::from(from) / i64::from(to)) as i32;
        start..end.max(start + 1)
    };
    let mut out = Vec::with_capacity((to_w * to_h) as usize);
    for y in 0..to_h {
        let rows = span(y, h, to_h);
        for x in 0..to_w {
            let columns = span(x, w, to_w);
            let (mut sum, mut count) = ([0u64; 4], 0u64);
            for row in rows.clone() {
                for px in &pixels[(row * w + columns.start) as usize..(row * w + columns.end) as usize] {
                    for (part, total) in sum.iter_mut().enumerate() {
                        *total += u64::from(px >> (8 * part) & 0xff);
                    }
                    count += 1;
                }
            }
            out.push((0..4).fold(0, |px, part| px | (((sum[part] + count / 2) / count) as u32) << (8 * part)));
        }
    }
    out
}

fn bitmap_create_scaled(vm: &mut Vm, args: &[JValue]) -> R {
    let (to_w, to_h) = (int_of(vm, args[1]), int_of(vm, args[2]));
    if to_w <= 0 || to_h <= 0 {
        return Err(iae(vm, "width and height must be > 0"));
    }
    let (w, h, pixels) = bitmap_parts(vm, args[0])?;
    bitmap_alloc(vm, to_w, to_h, resized(w, h, &pixels, to_w, to_h))
}

/// `createBitmap(bitmap, x, y, w, h, matrix, filter)`: the part, turned or scaled, in a bitmap that just holds it.
fn bitmap_create_changed(vm: &mut Vm, args: &[JValue]) -> R {
    let part = bitmap_crop(vm, &args[..5])?;
    if matches!(args[5], JValue::Null) {
        return Ok(part);
    }
    let matrix = matrix_of(vm, args[5])?;
    let (w, h) = bitmap_size(vm, part)?;
    let bounds = bounds(matrix, [0.0, 0.0, w as f32, h as f32]);
    let (out_w, out_h) = ((bounds[2] - bounds[0]).round() as i32, (bounds[3] - bounds[1]).round() as i32);
    if out_w <= 0 || out_h <= 0 {
        return Err(iae(vm, "width and height must be > 0"));
    }
    if matrix[1] == 0.0 && matrix[2] == 0.0 && matrix[0] > 0.0 && matrix[3] > 0.0 {
        let (w, h, pixels) = bitmap_parts(vm, part)?;
        return bitmap_alloc(vm, out_w, out_h, resized(w, h, &pixels, out_w, out_h));
    }
    let made = bitmap_alloc(vm, out_w, out_h, vec![0; (out_w * out_h) as usize])?;
    let transform = concat([1.0, 0.0, 0.0, 1.0, -bounds[0], -bounds[1]], matrix);
    let native = Native::Canvas { bitmap: made.as_obj(), transform, clip: NO_CLIP, stack: Vec::new() };
    let canvas = alloc(vm, "Landroid/graphics/Canvas;", native)?;
    canvas_draw_part(vm, canvas, part, (0, 0, w, h), (0.0, 0.0, w as f32, h as f32))?;
    Ok(made)
}

/// The smallest upright rectangle around a changed one.
fn bounds(t: Transform, [l, top, r, b]: Sides) -> Sides {
    let mut found = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for (x, y) in [(l, top), (r, top), (l, b), (r, b)] {
        let (x, y) = (t[0] * x + t[2] * y + t[4], t[1] * x + t[3] * y + t[5]);
        found = [found[0].min(x), found[1].min(y), found[2].max(x), found[3].max(y)];
    }
    found
}

/// BitmapRegionDecoder: the whole picture is decoded once, and parts are cut from it.
fn region_decoder(vm: &mut Vm, bitmap: JValue) -> R {
    if !matches!(bitmap, JValue::Obj(_)) {
        let e = vm.throwable_of("Ljava/io/IOException;", "Image format not supported".to_string());
        return Err(NatErr::Throw(e));
    }
    let (width, height, pixels) = bitmap_parts(vm, bitmap)?;
    alloc(vm, "Landroid/graphics/BitmapRegionDecoder;", Native::Bitmap { width, height, pixels })
}

fn region_decoder_of_stream(vm: &mut Vm, args: &[JValue]) -> R {
    let bitmap = bitmap_factory_decode_stream(vm, args)?;
    region_decoder(vm, bitmap)
}

fn region_decoder_of_bytes(vm: &mut Vm, args: &[JValue]) -> R {
    let bitmap = bitmap_factory_decode_array(vm, args)?;
    region_decoder(vm, bitmap)
}

fn region_decode(vm: &mut Vm, args: &[JValue]) -> R {
    let (w, h) = bitmap_size(vm, args[0])?;
    let [l, t, r, b] = sides(vm, args[1])?;
    let (l, t) = ((l as i32).clamp(0, w), (t as i32).clamp(0, h));
    let (r, b) = ((r as i32).clamp(l, w), (b as i32).clamp(t, h));
    if l == r || t == b {
        return Err(iae(vm, "rectangle is outside the image"));
    }
    let part = bitmap_crop(vm, &[args[0], JValue::Int(l), JValue::Int(t), JValue::Int(r - l), JValue::Int(b - t)])?;
    with_options(vm, part, args[2])
}

/// What `BitmapFactory.Options` asks for: the size only, or every second, fourth ... pixel.
pub(crate) fn with_options(vm: &mut Vm, bitmap: JValue, options: JValue) -> R {
    let (JValue::Obj(_), JValue::Obj(id)) = (bitmap, options) else { return Ok(bitmap) };
    let (w, h) = bitmap_size(vm, bitmap)?;
    let step = vm.instance_field(id, "inSampleSize").map_or(1, |v| int_of(vm, v)).max(1);
    let (to_w, to_h) = ((w / step).max(1), (h / step).max(1));
    vm.instance_field_set(id, "outWidth", JValue::Int(to_w));
    vm.instance_field_set(id, "outHeight", JValue::Int(to_h));
    if vm.instance_field(id, "inJustDecodeBounds").is_some_and(|v| int_of(vm, v) != 0) {
        return Ok(JValue::Null);
    }
    if step == 1 {
        return Ok(bitmap);
    }
    let (w, h, pixels) = bitmap_parts(vm, bitmap)?;
    bitmap_alloc(vm, to_w, to_h, resized(w, h, &pixels, to_w, to_h))
}

fn decode_with_options(vm: &mut Vm, args: &[JValue]) -> R {
    let bitmap = bitmap_factory_decode_array(vm, &args[..3])?;
    with_options(vm, bitmap, args[3])
}

fn decode_stream_with_options(vm: &mut Vm, args: &[JValue]) -> R {
    let bitmap = bitmap_factory_decode_stream(vm, &args[..1])?;
    with_options(vm, bitmap, args[2])
}

// ---- Canvas ----

fn canvas_size(vm: &mut Vm, canvas: JValue) -> Result<(i32, i32), NatErr> {
    let bitmap = canvas_bitmap_id(vm, canvas)?;
    bitmap_size(vm, JValue::Obj(bitmap))
}

fn canvas_width(vm: &mut Vm, args: &[JValue]) -> R {
    Ok(JValue::Int(canvas_size(vm, args[0])?.0))
}

fn canvas_height(vm: &mut Vm, args: &[JValue]) -> R {
    Ok(JValue::Int(canvas_size(vm, args[0])?.1))
}

fn canvas_draw_bitmap_matrix(vm: &mut Vm, args: &[JValue]) -> R {
    let (w, h) = bitmap_size(vm, args[1])?;
    let matrix = if matches!(args[2], JValue::Null) { NOTHING } else { matrix_of(vm, args[2])? };
    let before = canvas_transform(vm, args[0])?;
    set_canvas(vm, args[0], concat(before, matrix))?;
    let drawn = canvas_draw_part(vm, args[0], args[1], (0, 0, w, h), (0.0, 0.0, w as f32, h as f32));
    set_canvas(vm, args[0], before)?;
    drawn
}

fn set_canvas(vm: &mut Vm, canvas: JValue, to: Transform) -> R {
    let Some(Native::Canvas { transform, .. }) = payload_mut(vm, canvas) else {
        return Err(npe(vm));
    };
    *transform = to;
    Ok(JValue::Null)
}

fn canvas_change(vm: &mut Vm, canvas: JValue, change: Transform) -> R {
    let to = concat(canvas_transform(vm, canvas)?, change);
    set_canvas(vm, canvas, to)
}

fn canvas_concat(vm: &mut Vm, args: &[JValue]) -> R {
    if matches!(args[1], JValue::Null) {
        return Ok(JValue::Null);
    }
    let change = matrix_of(vm, args[1])?;
    canvas_change(vm, args[0], change)
}

fn canvas_set_matrix(vm: &mut Vm, args: &[JValue]) -> R {
    let to = if matches!(args[1], JValue::Null) { NOTHING } else { matrix_of(vm, args[1])? };
    set_canvas(vm, args[0], to)
}

fn canvas_rotate(vm: &mut Vm, args: &[JValue]) -> R {
    let change = turned(&floats(vm, &args[1..]));
    canvas_change(vm, args[0], change)
}

fn canvas_scale_around(vm: &mut Vm, args: &[JValue]) -> R {
    let change = scaled(&floats(vm, &args[1..]));
    canvas_change(vm, args[0], change)
}

/// Nothing is drawn outside until `restore`. A turned rectangle counts as the upright one around it.
fn clip_to(vm: &mut Vm, canvas: JValue, to: Sides) -> R {
    let [l, t, r, b] = bounds(canvas_transform(vm, canvas)?, to).map(|side| side.round() as i32);
    let Some(Native::Canvas { clip, .. }) = payload_mut(vm, canvas) else {
        return Err(npe(vm));
    };
    *clip = [clip[0].max(l), clip[1].max(t), clip[2].min(r), clip[3].min(b)];
    Ok(JValue::Int(i32::from(clip[0] < clip[2] && clip[1] < clip[3])))
}

fn canvas_clip_rect(vm: &mut Vm, args: &[JValue]) -> R {
    let to = sides(vm, args[1])?;
    clip_to(vm, args[0], to)
}

fn canvas_clip_numbers(vm: &mut Vm, args: &[JValue]) -> R {
    let to = [1, 2, 3, 4].map(|i| float_of(vm, args[i]));
    clip_to(vm, args[0], to)
}

fn canvas_save_count(vm: &mut Vm, args: &[JValue]) -> R {
    match payload(vm, args[0]) {
        Some(Native::Canvas { stack, .. }) => Ok(JValue::Int(stack.len() as i32 + 1)),
        _ => Err(npe(vm)),
    }
}

fn canvas_restore_to(vm: &mut Vm, args: &[JValue]) -> R {
    let to = int_of(vm, args[1]).max(1);
    loop {
        let count = canvas_save_count(vm, args)?;
        if int_of(vm, count) <= to {
            return Ok(JValue::Null);
        }
        canvas_restore(vm, args)?;
    }
}

fn canvas_draw_paint(vm: &mut Vm, args: &[JValue]) -> R {
    let color = paint_color(vm, args[1]);
    canvas_draw_color(vm, &[args[0], JValue::Int(color as i32)])
}

fn canvas_draw_rgb(vm: &mut Vm, args: &[JValue]) -> R {
    let numbers: Vec<u32> = args[1..].iter().map(|v| int_of(vm, *v) as u32 & 0xff).collect();
    let start = if numbers.len() == 3 { 0xff } else { 0 };
    let color = numbers.iter().fold(start, |color, part| color << 8 | part);
    canvas_draw_color(vm, &[args[0], JValue::Int(color as i32)])
}

// ---- Paint and Color ----

fn paint_set_alpha(vm: &mut Vm, args: &[JValue]) -> R {
    let alpha = int_of(vm, args[1]) & 0xff;
    let Some(Native::Paint { color, .. }) = payload_mut(vm, args[0]) else {
        return Err(npe(vm));
    };
    *color = *color & 0xff_ffff | alpha << 24;
    Ok(JValue::Null)
}

fn paint_get_alpha(vm: &mut Vm, args: &[JValue]) -> R {
    Ok(JValue::Int((paint_color(vm, args[0]) >> 24) as i32))
}

macro_rules! color_part {
    ($name:ident, $shift:expr) => {
        fn $name(vm: &mut Vm, args: &[JValue]) -> R {
            Ok(JValue::Int((int_of(vm, args[0]) as u32 >> $shift & 0xff) as i32))
        }
    };
}
color_part!(color_alpha, 24);
color_part!(color_red, 16);
color_part!(color_green, 8);
color_part!(color_blue, 0);

const RECT: &str = "Landroid/graphics/Rect;";
const RECT_F: &str = "Landroid/graphics/RectF;";
const MATRIX: &str = "Landroid/graphics/Matrix;";
const BITMAP: &str = "Landroid/graphics/Bitmap;";
const CANVAS: &str = "Landroid/graphics/Canvas;";
const PAINT: &str = "Landroid/graphics/Paint;";
const COLOR: &str = "Landroid/graphics/Color;";
const FACTORY: &str = "Landroid/graphics/BitmapFactory;";
const REGION: &str = "Landroid/graphics/BitmapRegionDecoder;";

pub(crate) const DRAWING_TABLE: &[NativeEntry] = &[
    ne!(RECT, "<init>", "()V", true, rect_from_numbers),
    ne!(RECT, "<init>", "(IIII)V", true, rect_from_numbers),
    ne!(RECT, "<init>", "(Landroid/graphics/Rect;)V", true, rect_from_rect),
    ne!(RECT, "set", "(IIII)V", true, rect_from_numbers),
    ne!(RECT, "set", "(Landroid/graphics/Rect;)V", true, rect_from_rect),
    ne!(RECT, "setEmpty", "()V", true, rect_set_empty),
    ne!(RECT, "width", "()I", true, rect_width),
    ne!(RECT, "height", "()I", true, rect_height),
    ne!(RECT, "centerX", "()I", true, rect_center_x),
    ne!(RECT, "centerY", "()I", true, rect_center_y),
    ne!(RECT, "isEmpty", "()Z", true, rect_is_empty),
    ne!(RECT, "offset", "(II)V", true, rect_offset),
    ne!(RECT, "offsetTo", "(II)V", true, rect_offset_to),
    ne!(RECT, "inset", "(II)V", true, rect_inset),
    ne!(RECT, "contains", "(II)Z", true, rect_contains),
    ne!(RECT, "equals", "(Ljava/lang/Object;)Z", true, rect_equals),
    ne!(RECT, "hashCode", "()I", true, rect_hash),
    ne!(RECT_F, "<init>", "()V", true, rect_from_numbers),
    ne!(RECT_F, "<init>", "(FFFF)V", true, rect_from_numbers),
    ne!(RECT_F, "<init>", "(Landroid/graphics/Rect;)V", true, rect_from_rect),
    ne!(RECT_F, "<init>", "(Landroid/graphics/RectF;)V", true, rect_from_rect),
    ne!(RECT_F, "set", "(FFFF)V", true, rect_from_numbers),
    ne!(RECT_F, "set", "(Landroid/graphics/Rect;)V", true, rect_from_rect),
    ne!(RECT_F, "set", "(Landroid/graphics/RectF;)V", true, rect_from_rect),
    ne!(RECT_F, "setEmpty", "()V", true, rect_set_empty),
    ne!(RECT_F, "width", "()F", true, rect_width),
    ne!(RECT_F, "height", "()F", true, rect_height),
    ne!(RECT_F, "centerX", "()F", true, rect_center_x),
    ne!(RECT_F, "centerY", "()F", true, rect_center_y),
    ne!(RECT_F, "isEmpty", "()Z", true, rect_is_empty),
    ne!(RECT_F, "offset", "(FF)V", true, rect_offset),
    ne!(RECT_F, "offsetTo", "(FF)V", true, rect_offset_to),
    ne!(RECT_F, "inset", "(FF)V", true, rect_inset),
    ne!(RECT_F, "contains", "(FF)Z", true, rect_contains),
    ne!(RECT_F, "equals", "(Ljava/lang/Object;)Z", true, rect_equals),
    ne!(RECT_F, "hashCode", "()I", true, rect_hash),
    ne!(MATRIX, "<init>", "()V", true, matrix_reset),
    ne!(MATRIX, "<init>", "(Landroid/graphics/Matrix;)V", true, matrix_copy),
    ne!(MATRIX, "set", "(Landroid/graphics/Matrix;)V", true, matrix_copy),
    ne!(MATRIX, "reset", "()V", true, matrix_reset),
    ne!(MATRIX, "isIdentity", "()Z", true, matrix_is_identity),
    ne!(MATRIX, "setTranslate", "(FF)V", true, matrix_set_translate),
    ne!(MATRIX, "preTranslate", "(FF)Z", true, matrix_pre_translate),
    ne!(MATRIX, "postTranslate", "(FF)Z", true, matrix_post_translate),
    ne!(MATRIX, "setScale", "(FF)V", true, matrix_set_scale),
    ne!(MATRIX, "preScale", "(FF)Z", true, matrix_pre_scale),
    ne!(MATRIX, "postScale", "(FF)Z", true, matrix_post_scale),
    ne!(MATRIX, "setScale", "(FFFF)V", true, matrix_set_scale),
    ne!(MATRIX, "preScale", "(FFFF)Z", true, matrix_pre_scale),
    ne!(MATRIX, "postScale", "(FFFF)Z", true, matrix_post_scale),
    ne!(MATRIX, "setRotate", "(F)V", true, matrix_set_rotate),
    ne!(MATRIX, "preRotate", "(F)Z", true, matrix_pre_rotate),
    ne!(MATRIX, "postRotate", "(F)Z", true, matrix_post_rotate),
    ne!(MATRIX, "setRotate", "(FFF)V", true, matrix_set_rotate),
    ne!(MATRIX, "preRotate", "(FFF)Z", true, matrix_pre_rotate),
    ne!(MATRIX, "postRotate", "(FFF)Z", true, matrix_post_rotate),
    ne!(MATRIX, "preConcat", "(Landroid/graphics/Matrix;)Z", true, matrix_pre_concat),
    ne!(MATRIX, "postConcat", "(Landroid/graphics/Matrix;)Z", true, matrix_post_concat),
    ne!(BITMAP, "getConfig", "()Landroid/graphics/Bitmap$Config;", true, color_model),
    ne!(BITMAP, "isRecycled", "()Z", true, no),
    ne!(BITMAP, "isMutable", "()Z", true, yes),
    ne!(BITMAP, "hasAlpha", "()Z", true, yes),
    ne!(BITMAP, "setHasAlpha", "(Z)V", true, nothing),
    ne!(BITMAP, "setDensity", "(I)V", true, nothing),
    ne!(BITMAP, "prepareToDraw", "()V", true, nothing),
    ne!(BITMAP, "getRowBytes", "()I", true, bitmap_row_bytes),
    ne!(BITMAP, "getByteCount", "()I", true, bitmap_byte_count),
    ne!(BITMAP, "getAllocationByteCount", "()I", true, bitmap_byte_count),
    ne!(BITMAP, "setPixel", "(III)V", true, bitmap_set_pixel),
    ne!(BITMAP, "createBitmap", "(Landroid/graphics/Bitmap;)Landroid/graphics/Bitmap;", false, bitmap_copy),
    ne!(BITMAP, "createBitmap", "([IIILandroid/graphics/Bitmap$Config;)Landroid/graphics/Bitmap;", false, bitmap_from_colors),
    ne!(BITMAP, "createBitmap", "(IILandroid/graphics/Bitmap$Config;Z)Landroid/graphics/Bitmap;", false, bitmap_create_empty),
    ne!(BITMAP, "createBitmap", "(Landroid/graphics/Bitmap;IIIILandroid/graphics/Matrix;Z)Landroid/graphics/Bitmap;", false, bitmap_create_changed),
    ne!(BITMAP, "createScaledBitmap", "(Landroid/graphics/Bitmap;IIZ)Landroid/graphics/Bitmap;", false, bitmap_create_scaled),
    ne!(FACTORY, "decodeByteArray", "([BIILandroid/graphics/BitmapFactory$Options;)Landroid/graphics/Bitmap;", false, decode_with_options),
    ne!(FACTORY, "decodeStream", "(Ljava/io/InputStream;Landroid/graphics/Rect;Landroid/graphics/BitmapFactory$Options;)Landroid/graphics/Bitmap;", false, decode_stream_with_options),
    ne!(REGION, "newInstance", "(Ljava/io/InputStream;Z)Landroid/graphics/BitmapRegionDecoder;", false, region_decoder_of_stream),
    ne!(REGION, "newInstance", "(Ljava/io/InputStream;)Landroid/graphics/BitmapRegionDecoder;", false, region_decoder_of_stream),
    ne!(REGION, "newInstance", "([BIIZ)Landroid/graphics/BitmapRegionDecoder;", false, region_decoder_of_bytes),
    ne!(REGION, "newInstance", "([BII)Landroid/graphics/BitmapRegionDecoder;", false, region_decoder_of_bytes),
    ne!(REGION, "decodeRegion", "(Landroid/graphics/Rect;Landroid/graphics/BitmapFactory$Options;)Landroid/graphics/Bitmap;", true, region_decode),
    ne!(REGION, "getWidth", "()I", true, bitmap_get_width),
    ne!(REGION, "getHeight", "()I", true, bitmap_get_height),
    ne!(REGION, "recycle", "()V", true, nothing),
    ne!(REGION, "isRecycled", "()Z", true, no),
    ne!(CANVAS, "drawBitmap", "(Landroid/graphics/Bitmap;Landroid/graphics/Rect;Landroid/graphics/RectF;Landroid/graphics/Paint;)V", true, canvas_draw_bitmap_rect),
    ne!(CANVAS, "drawBitmap", "(Landroid/graphics/Bitmap;Landroid/graphics/Matrix;Landroid/graphics/Paint;)V", true, canvas_draw_bitmap_matrix),
    ne!(CANVAS, "getWidth", "()I", true, canvas_width),
    ne!(CANVAS, "getHeight", "()I", true, canvas_height),
    ne!(CANVAS, "setBitmap", "(Landroid/graphics/Bitmap;)V", true, canvas_init),
    ne!(CANVAS, "concat", "(Landroid/graphics/Matrix;)V", true, canvas_concat),
    ne!(CANVAS, "setMatrix", "(Landroid/graphics/Matrix;)V", true, canvas_set_matrix),
    ne!(CANVAS, "rotate", "(F)V", true, canvas_rotate),
    ne!(CANVAS, "rotate", "(FFF)V", true, canvas_rotate),
    ne!(CANVAS, "scale", "(FFFF)V", true, canvas_scale_around),
    ne!(CANVAS, "clipRect", "(Landroid/graphics/Rect;)Z", true, canvas_clip_rect),
    ne!(CANVAS, "clipRect", "(Landroid/graphics/RectF;)Z", true, canvas_clip_rect),
    ne!(CANVAS, "clipRect", "(IIII)Z", true, canvas_clip_numbers),
    ne!(CANVAS, "clipRect", "(FFFF)Z", true, canvas_clip_numbers),
    ne!(CANVAS, "getSaveCount", "()I", true, canvas_save_count),
    ne!(CANVAS, "restoreToCount", "(I)V", true, canvas_restore_to),
    ne!(CANVAS, "drawPaint", "(Landroid/graphics/Paint;)V", true, canvas_draw_paint),
    ne!(CANVAS, "drawRGB", "(III)V", true, canvas_draw_rgb),
    ne!(CANVAS, "drawARGB", "(IIII)V", true, canvas_draw_rgb),
    ne!(PAINT, "setFilterBitmap", "(Z)V", true, nothing),
    ne!(PAINT, "setDither", "(Z)V", true, nothing),
    ne!(PAINT, "setFlags", "(I)V", true, nothing),
    ne!(PAINT, "setAlpha", "(I)V", true, paint_set_alpha),
    ne!(PAINT, "getAlpha", "()I", true, paint_get_alpha),
    ne!(COLOR, "alpha", "(I)I", false, color_alpha),
    ne!(COLOR, "red", "(I)I", false, color_red),
    ne!(COLOR, "green", "(I)I", false, color_green),
    ne!(COLOR, "blue", "(I)I", false, color_blue),
];

#[cfg(test)]
mod tests {
    use super::*;

    const DRAW: &str = "(Landroid/graphics/Bitmap;Landroid/graphics/Rect;Landroid/graphics/RectF;Landroid/graphics/Paint;)V";

    fn made(vm: &mut Vm, class: &str, signature: &str, args: Vec<JValue>) -> JValue {
        let id = vm.ensure_class_by_desc(class).unwrap();
        let object = JValue::Obj(vm.alloc_instance(id).unwrap());
        vm.invoke_virtual_args(object, "<init>", signature, args).unwrap();
        object
    }

    fn picture(vm: &mut Vm, w: i32, h: i32) -> JValue {
        let pixels = (0..w * h).map(|i| 0xff00_0000 | i as u32).collect();
        bitmap_alloc(vm, w, h, pixels).ok().unwrap()
    }

    fn pixels(vm: &mut Vm, bitmap: JValue) -> Vec<u32> {
        bitmap_parts(vm, bitmap).ok().unwrap().2.iter().map(|p| p & 0xff_ffff).collect()
    }

    fn f(numbers: &[f32]) -> Vec<JValue> {
        numbers.iter().map(|n| JValue::Float(*n)).collect()
    }

    fn i(numbers: &[i32]) -> Vec<JValue> {
        numbers.iter().map(|n| JValue::Int(*n)).collect()
    }

    fn vm() -> Vm {
        Vm::new(Vec::new(), Box::new(std::io::sink())).unwrap()
    }

    /// The way of an extension whose pages failed: one RectF, set anew for each part.
    #[test]
    fn swaps_the_halves_of_a_page() {
        let vm = &mut vm();
        let page = picture(vm, 4, 2);
        let out = bitmap_alloc(vm, 4, 2, vec![0; 8]).ok().unwrap();
        let canvas = made(vm, CANVAS, "(Landroid/graphics/Bitmap;)V", vec![out]);
        let (from, to) = (made(vm, RECT, "()V", vec![]), made(vm, RECT_F, "()V", vec![]));
        for (x, new) in [(0, 2), (2, 0)] {
            vm.invoke_virtual_args(from, "set", "(IIII)V", i(&[x, 0, x + 2, 2])).unwrap();
            vm.invoke_virtual_args(to, "set", "(FFFF)V", f(&[new as f32, 0.0, new as f32 + 2.0, 2.0])).unwrap();
            vm.invoke_virtual_args(canvas, "drawBitmap", DRAW, vec![page, from, to, JValue::Null]).unwrap();
        }
        assert_eq!(pixels(vm, out), [2, 3, 0, 1, 6, 7, 4, 5]);
        assert!(matches!(vm.instance_field(to.as_obj(), "right"), Some(JValue::Float(r)) if r == 2.0));
    }

    #[test]
    fn turns_mirrors_and_shrinks() {
        let vm = &mut vm();
        let page = picture(vm, 2, 2);
        const CHANGED: &str = "(Landroid/graphics/Bitmap;IIIILandroid/graphics/Matrix;Z)Landroid/graphics/Bitmap;";
        let with = |vm: &mut Vm, change: &str, signature: &str, numbers: &[f32]| {
            let matrix = made(vm, MATRIX, "()V", vec![]);
            vm.invoke_virtual_args(matrix, change, signature, f(numbers)).unwrap();
            let mut args = vec![page];
            args.extend(i(&[0, 0, 2, 2]));
            args.extend([matrix, JValue::Int(1)]);
            let bitmap = vm.invoke_static(BITMAP, "createBitmap", CHANGED, args).unwrap();
            pixels(vm, bitmap)
        };
        assert_eq!(with(vm, "postRotate", "(F)Z", &[90.0]), [2, 0, 3, 1]);
        assert_eq!(with(vm, "setRotate", "(FFF)V", &[180.0, 1.0, 1.0]), [3, 2, 1, 0]);
        assert_eq!(with(vm, "postScale", "(FF)Z", &[-1.0, 1.0]), [1, 0, 3, 2]);
        assert_eq!(with(vm, "preScale", "(FF)Z", &[2.0, 1.0]), [0, 0, 1, 1, 2, 2, 3, 3]);
        assert_eq!(resized(2, 2, &[0, 2, 4, 6], 1, 1), [3]);
    }

    #[test]
    fn a_clip_holds_until_restore() {
        let vm = &mut vm();
        let out = bitmap_alloc(vm, 3, 1, vec![0; 3]).ok().unwrap();
        let canvas = made(vm, CANVAS, "(Landroid/graphics/Bitmap;)V", vec![out]);
        vm.invoke_virtual_args(canvas, "save", "()I", vec![]).unwrap();
        vm.invoke_virtual_args(canvas, "clipRect", "(IIII)Z", i(&[1, 0, 2, 1])).unwrap();
        vm.invoke_virtual_args(canvas, "drawRGB", "(III)V", i(&[0, 0, 7])).unwrap();
        assert_eq!(pixels(vm, out), [0, 7, 0]);
        vm.invoke_virtual_args(canvas, "restoreToCount", "(I)V", i(&[1])).unwrap();
        vm.invoke_virtual_args(canvas, "drawRGB", "(III)V", i(&[0, 0, 9])).unwrap();
        assert_eq!(pixels(vm, out), [9, 9, 9]);
    }
}
