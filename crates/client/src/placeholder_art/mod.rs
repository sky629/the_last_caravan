//! 임시 그림을 그려서 `assets/sprites/`에 PNG 파일로 씁니다. 진짜 그림이 생기기 전에 그림을 갈아 끼우는 구조를 쓰기 위한 그림이고, 시험할 때만 컴파일됩니다.
//! 종류마다의 몸의 크기는 `sheets`의 규격에서, 색은 이 모듈의 `colors`와 `config`에서 가져옵니다. 그림을 진짜 그림으로 모두 바꾸면 이 모듈과 아래 두 시험을 지웁니다.
//!
//! - 다시 그리기: `cargo test -p caravan_client --locked --bin caravan-client redraw_the_placeholder_sheets -- --ignored`
//! - 미리 보기: `SPRITE_PREVIEW_DIR=<폴더> cargo test -p caravan_client --locked --bin caravan-client preview_the_placeholder_sheets -- --ignored`
//!   폴더에 그림마다 6배로 키운 PNG와, 모든 그림을 지면 위에 놓은 `scene.png`를 씁니다.

mod blocks;
mod canvas;
mod colors;
mod figures;

use std::path::Path;

use canvas::Canvas;

use crate::sheets::Sheet;

/// 그림 `sheet`의 파일 전체를 그립니다. 칸마다 그려서 규격의 자리에 붙입니다.
pub fn sheet_picture(sheet: Sheet) -> Canvas {
    let spec = sheet.spec();
    let size = spec.size();
    let mut picture = Canvas::new(size.x, size.y);
    for (row, cells) in spec.rows.iter().enumerate() {
        for cell in 0..*cells {
            let drawing = figures::figure(sheet, row, cell)
                .or_else(|| blocks::object(sheet, row, cell))
                .expect("every sheet has a drawing");
            assert_eq!(
                (drawing.width, drawing.height),
                (spec.cell.x, spec.cell.y),
                "{} row {row} cell {cell} is drawn at the size of the cell",
                spec.file
            );
            let origin = spec.cell_origin(row, cell);
            picture.paste(&drawing, origin.x as i32, origin.y as i32);
        }
    }
    picture
}

/// 점마다 빨강, 초록, 파랑, 투명도 8비트씩의 PNG 파일의 내용입니다.
pub fn png_bytes(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::High);
    let mut writer = encoder.write_header().expect("a PNG header is written");
    writer
        .write_image_data(rgba)
        .expect("the pixels are written");
    writer.finish().expect("the PNG is finished");
    bytes
}

fn write_png(path: &Path, width: u32, height: u32, rgba: &[u8]) {
    std::fs::write(path, png_bytes(width, height, rgba)).expect("the sprite folder is writable");
}

fn sprite_folder() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/sprites")
}

#[test]
#[ignore = "파일을 쓰므로 --ignored로만 실행합니다"]
fn redraw_the_placeholder_sheets() {
    for sheet in Sheet::ALL {
        let picture = sheet_picture(sheet);
        write_png(
            &sprite_folder().join(sheet.spec().file),
            picture.width,
            picture.height,
            &picture.bytes(),
        );
    }
}

#[test]
#[ignore = "미리 보기 파일을 쓰므로 --ignored로만 실행합니다"]
fn preview_the_placeholder_sheets() {
    let folder = std::path::PathBuf::from(
        std::env::var("SPRITE_PREVIEW_DIR").expect("SPRITE_PREVIEW_DIR names the folder"),
    );
    std::fs::create_dir_all(&folder).expect("the preview folder is writable");
    let background = canvas::Rgba::rgb(52, 70, 46);
    let scale = 6_u32;
    for sheet in Sheet::ALL {
        let picture = sheet_picture(sheet);
        let mut big = Canvas::new(picture.width * scale, picture.height * scale);
        big.rect(0, 0, big.width as i32, big.height as i32, background);
        for y in 0..picture.height as i32 {
            for x in 0..picture.width as i32 {
                let color = picture.at(x, y);
                if !color.is_clear() {
                    big.rect(
                        x * scale as i32,
                        y * scale as i32,
                        scale as i32,
                        scale as i32,
                        color,
                    );
                }
            }
        }
        write_png(
            &folder.join(format!("{}.x6.png", sheet.spec().file)),
            big.width,
            big.height,
            &big.bytes(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sheet_is_drawn_at_the_size_its_spec_says_and_passes_the_spec_check() {
        for sheet in Sheet::ALL {
            let picture = sheet_picture(sheet);
            let spec = sheet.spec();
            assert_eq!(
                spec.check(
                    bevy::prelude::UVec2::new(picture.width, picture.height),
                    &picture.bytes()
                ),
                Ok(()),
                "{}",
                spec.file
            );
            assert!(picture.solid_count() > 0, "{} is not empty", spec.file);
        }
    }
}
