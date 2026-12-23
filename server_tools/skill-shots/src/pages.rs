//! 整页截图（秘籍选择、奇穴选择）的切卡处理与图片预处理。
//!
//! 现在直接用 `image` 跨平台处理，不再依赖 macOS 的 `sips`。

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use image::{GenericImageView, imageops};

/// 卡片网格区域的默认占比（x0, y0, x1, y1），对应无界「秘籍选择」页面。
pub const DEFAULT_AREA: [f32; 4] = [0.020, 0.130, 0.994, 0.815];

pub struct Grid {
    pub cols: u32,
    pub rows: u32,
    pub area: [f32; 4],
}

impl Default for Grid {
    fn default() -> Self {
        Self {
            cols: 4,
            rows: 2,
            area: DEFAULT_AREA,
        }
    }
}

static TEMP_SEQ: AtomicUsize = AtomicUsize::new(0);

fn safe_stem(img: &Path) -> String {
    img.file_stem()
        .map(|s| s.to_string_lossy().replace([' ', '/', '\\'], "_"))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "img".into())
}

fn temp_path(img: &Path, tag: &str) -> PathBuf {
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "skill-shots-{}-{tag}-{}-{seq}.png",
        safe_stem(img),
        std::process::id()
    ))
}

fn load_image(img: &Path) -> Result<image::DynamicImage, String> {
    image::open(img).map_err(|e| format!("读取图片 {} 失败：{e}", img.display()))
}

/// 按比例裁一块区域到临时文件（x0, y0, x1, y1 都是 0~1 的相对坐标）。
pub fn crop_region(img: &Path, area: [f32; 4], tag: &str) -> Result<PathBuf, String> {
    let source = load_image(img)?;
    let (w, h) = source.dimensions();
    if w == 0 || h == 0 {
        return Err("图片尺寸为 0".into());
    }
    let [ax0, ay0, ax1, ay1] = area.map(|v| v.clamp(0.0, 1.0));
    let x0 = ((ax0 * w as f32).floor() as u32).min(w - 1);
    let y0 = ((ay0 * h as f32).floor() as u32).min(h - 1);
    let cw = (((ax1 - ax0).max(0.0) * w as f32).floor() as u32).max(1);
    let ch = (((ay1 - ay0).max(0.0) * h as f32).floor() as u32).max(1);
    let cw = cw.min(w - x0);
    let ch = ch.min(h - y0);
    if cw == 0 || ch == 0 {
        return Err("裁剪区域为空".into());
    }
    let cropped = imageops::crop_imm(&source, x0, y0, cw, ch).to_image();
    let out = temp_path(img, tag);
    cropped
        .save(&out)
        .map_err(|e| format!("写入裁剪图 {} 失败：{e}", out.display()))?;
    Ok(out)
}

/// 把图片等比放大到目标宽度（只放大不缩小），给 OCR 更清晰的像素。
/// 游戏 UI 里的 tooltip 通常只有 300~900px 宽，直接 OCR 会把「变徵」认成「变征」。
pub fn upscale(img: &Path, target_width: u32) -> Result<PathBuf, String> {
    let source = load_image(img)?;
    let (w, h) = source.dimensions();
    if w == 0 || h == 0 {
        return Err("图片尺寸为 0".into());
    }
    if w >= target_width {
        return Ok(img.to_path_buf());
    }
    let target_height = ((h as f32) * (target_width as f32 / w as f32))
        .round()
        .max(1.0) as u32;
    let upscaled = source.resize_exact(target_width, target_height, imageops::FilterType::Lanczos3);
    let out = temp_path(img, &format!("{target_width}x"));
    upscaled
        .save(&out)
        .map_err(|e| format!("写入放大图 {} 失败：{e}", out.display()))?;
    Ok(out)
}

/// 读取图片尺寸。
pub fn image_size(img: &Path) -> Result<(u32, u32), String> {
    image::image_dimensions(img).map_err(|e| format!("读取图片尺寸 {} 失败：{e}", img.display()))
}

/// 按网格把整页截图裁成若干卡片 PNG，写入 `tmp_dir`，返回文件路径。
pub fn crop_cells(img: &Path, grid: &Grid, tmp_dir: &Path) -> Result<Vec<PathBuf>, String> {
    if grid.cols == 0 || grid.rows == 0 {
        return Err("网格行列数必须大于 0".into());
    }
    let source = load_image(img)?;
    let (w, h) = source.dimensions();
    let (w, h) = (w as f32, h as f32);
    let [ax0, ay0, ax1, ay1] = grid.area.map(|v| v.clamp(0.0, 1.0));
    let (x0, y0, x1, y1) = (ax0 * w, ay0 * h, ax1 * w, ay1 * h);
    let cw = (x1 - x0) / grid.cols as f32;
    let ch = (y1 - y0) / grid.rows as f32;
    if cw <= 0.0 || ch <= 0.0 {
        return Err("卡片网格区域为空".into());
    }

    std::fs::create_dir_all(tmp_dir).map_err(|e| format!("创建临时目录失败：{e}"))?;
    let stem = safe_stem(img);

    let mut out = Vec::new();
    for row in 0..grid.rows {
        for col in 0..grid.cols {
            let cx = (x0 + cw * col as f32).round().max(0.0) as u32;
            let cy = (y0 + ch * row as f32).round().max(0.0) as u32;
            let cx = cx.min(source.width().saturating_sub(1));
            let cy = cy.min(source.height().saturating_sub(1));
            let cw_px = (cw.round().max(1.0) as u32).min(source.width() - cx);
            let ch_px = (ch.round().max(1.0) as u32).min(source.height() - cy);
            if cw_px == 0 || ch_px == 0 {
                return Err("卡片裁剪区域为空".into());
            }
            let path = tmp_dir.join(format!("{stem}_r{row}c{col}.png"));
            let card = imageops::crop_imm(&source, cx, cy, cw_px, ch_px).to_image();
            card.save(&path)
                .map_err(|e| format!("写入卡片 {} 失败：{e}", path.display()))?;
            out.push(path);
        }
    }
    Ok(out)
}
