//! 그림 파일을 읽어서 그림판(atlas) 하나로 묶고, 개체가 쓸 스프라이트를 만들어 줍니다.
//!
//! 그림 파일(`assets/sprites/*.png`)은 `include_bytes!`로 실행 파일에 들어가고, 시작할 때 한 번 읽어서 규격(`sheets`)과 맞는지 봅니다.
//! 맞는 그림만 한 장의 그림판으로 묶으므로 모든 스프라이트가 같은 이미지를 쓰고, GPU에 올리는 텍스처가 하나입니다. 어느 그림의 어느 칸을 보일지는 스프라이트의 `rect`가 정합니다.
//! Bevy는 이미지, 칸(`rect`), 색, 좌우 뒤집힘, 기준점이 모두 같은 스프라이트끼리만 재질 하나를 나눠 쓰므로, 칸이나 방향이 다른 스프라이트는 그림판이 하나여도 다른 재질로 그립니다.
//! 효과에 걸린 몬스터에게 입힐 그림(`Colors::Shadable`)은 읽은 그림에서 명암만 남겨 만들고(`caravan_client_core::shaded`) 같은 그림판에 함께 묶습니다.
//!
//! 그림판은 가장 가까운 픽셀을 골라서 그립니다(`ImageSampler::nearest`). 그림 한 픽셀은 세계 좌표의 한 픽셀이고 스프라이트의 크기는 늘리지 않습니다.

use bevy::asset::RenderAssetUsages;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::sprite::Anchor;
use caravan_client_core::shaded;

use crate::sheets::{Colors, Sheet, SheetError};

/// 그림판의 가로 한계(픽셀)입니다. 그림을 왼쪽에서 오른쪽으로 놓다가 이 폭을 넘으면 다음 줄에 놓습니다.
const ATLAS_WIDTH: u32 = 256;
/// 그림판의 한 변의 한계(픽셀)입니다. 웹의 그래픽 기능(WebGL2)이 반드시 지원하는 가장 작은 텍스처의 크기입니다.
const ATLAS_LIMIT: u32 = 2048;

/// 그림 파일의 내용입니다. `match`가 모든 그림을 다루므로, 그림을 추가하면 여기서 컴파일 오류가 납니다.
fn bytes(sheet: Sheet) -> &'static [u8] {
    match sheet {
        Sheet::Player => include_bytes!("../assets/sprites/player.png"),
        Sheet::Grunt => include_bytes!("../assets/sprites/grunt.png"),
        Sheet::Runner => include_bytes!("../assets/sprites/runner.png"),
        Sheet::Sapper => include_bytes!("../assets/sprites/sapper.png"),
        Sheet::Scarecrow => include_bytes!("../assets/sprites/scarecrow.png"),
        Sheet::Boss => include_bytes!("../assets/sprites/boss.png"),
        Sheet::Wagon => include_bytes!("../assets/sprites/wagon.png"),
        Sheet::Obstacle => include_bytes!("../assets/sprites/obstacle.png"),
        Sheet::Watchtower => include_bytes!("../assets/sprites/tower_watch.png"),
        Sheet::SlowTower => include_bytes!("../assets/sprites/tower_slow.png"),
        Sheet::StunTower => include_bytes!("../assets/sprites/tower_stun.png"),
        Sheet::HasteTower => include_bytes!("../assets/sprites/tower_haste.png"),
        Sheet::SwiftTower => include_bytes!("../assets/sprites/tower_swift.png"),
        Sheet::Node => include_bytes!("../assets/sprites/node.png"),
        Sheet::Chest => include_bytes!("../assets/sprites/chest.png"),
        Sheet::Rack => include_bytes!("../assets/sprites/rack.png"),
        Sheet::Weapon => include_bytes!("../assets/sprites/weapon.png"),
        Sheet::Pile => include_bytes!("../assets/sprites/pile.png"),
        Sheet::Bullet => include_bytes!("../assets/sprites/bullet.png"),
    }
}

/// 읽어서 규격과 맞는 것을 확인한 그림 하나입니다. `rgba`는 점마다 빨강, 초록, 파랑, 투명도의 순서로 쓴 바이트입니다.
pub struct Loaded {
    pub sheet: Sheet,
    pub size: UVec2,
    pub rgba: Vec<u8>,
}

/// PNG 파일의 내용을 가장 가까운 픽셀을 골라서 그리는 이미지로 읽습니다. 한 픽셀이 빨강, 초록, 파랑, 투명도 8비트씩이 아니면 `file`의 이름과 함께 거절합니다.
/// 그림판의 그림과 이펙트 그림(`fx::sheet`)이 함께 씁니다.
pub fn decode(file: &'static str, png: &[u8]) -> Result<Image, SheetError> {
    let unreadable = |why: String| SheetError::Unreadable { file, why };
    let image = Image::from_buffer(
        png,
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::nearest(),
        RenderAssetUsages::default(),
    )
    .map_err(|error| unreadable(error.to_string()))?;
    if image.texture_descriptor.format != TextureFormat::Rgba8UnormSrgb {
        return Err(unreadable(format!(
            "the pixels are {:?}, not 8 bits of red, green, blue and alpha",
            image.texture_descriptor.format
        )));
    }
    Ok(image)
}

/// PNG 파일의 내용을 읽어서 `sheet`의 규격과 맞는지 봅니다.
pub fn read(sheet: Sheet, png: &[u8]) -> Result<Loaded, SheetError> {
    let spec = sheet.spec();
    let image = decode(spec.file, png)?;
    let size = image.size();
    let rgba = image.data.ok_or_else(|| SheetError::Unreadable {
        file: spec.file,
        why: "the picture has no pixels".to_string(),
    })?;
    spec.check(size, &rgba)?;
    Ok(Loaded { sheet, size, rgba })
}

/// 그림판 안의 그림 하나가 놓인 곳입니다. 왼쪽 위 모서리입니다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Place {
    sheet: Sheet,
    /// 명암만 남긴 그림이면 참입니다.
    shaded: bool,
    origin: UVec2,
    size: UVec2,
}

/// 그림판의 점과 그 안에 그림이 놓인 곳입니다.
pub struct Atlas {
    pub size: UVec2,
    pub rgba: Vec<u8>,
    /// `Sheet::ALL`의 순서로 놓은 원래 그림 다음에 명암만 남긴 그림이 놓입니다.
    places: Vec<Place>,
    /// 그림마다 명암만 남긴 그림이 `places`의 어디에 있는지입니다. 없으면 `None`입니다.
    shaded_at: [Option<usize>; Sheet::ALL.len()],
}

/// 읽은 그림들을 한 장으로 묶습니다. 그림을 `ALL`의 순서대로 왼쪽에서 오른쪽으로 놓고, `ATLAS_WIDTH`를 넘으면 다음 줄로 갑니다.
/// 효과에 걸린 몬스터에게 입힐 그림(`Colors::Shadable`)은 그 뒤에 놓습니다.
pub fn pack(loaded: &[Loaded]) -> Atlas {
    let mut pieces: Vec<(Sheet, bool, UVec2, Vec<u8>)> = Vec::new();
    for sheet in Sheet::ALL {
        let picture = loaded
            .iter()
            .find(|picture| picture.sheet == sheet)
            .expect("every sheet was read");
        pieces.push((sheet, false, picture.size, picture.rgba.clone()));
    }
    for picture in loaded {
        if picture.sheet.spec().colors == Colors::Shadable {
            pieces.push((picture.sheet, true, picture.size, shaded(&picture.rgba)));
        }
    }

    let mut places = Vec::with_capacity(pieces.len());
    let (mut x, mut y, mut shelf_height, mut width) = (0_u32, 0_u32, 0_u32, 0_u32);
    for (sheet, shaded, size, _) in &pieces {
        if x > 0 && x + size.x > ATLAS_WIDTH {
            y += shelf_height;
            x = 0;
            shelf_height = 0;
        }
        places.push(Place {
            sheet: *sheet,
            shaded: *shaded,
            origin: UVec2::new(x, y),
            size: *size,
        });
        x += size.x;
        width = width.max(x);
        shelf_height = shelf_height.max(size.y);
    }
    let size = UVec2::new(width, y + shelf_height);
    assert!(
        size.x <= ATLAS_LIMIT && size.y <= ATLAS_LIMIT,
        "the sprite sheets do not fit one {ATLAS_LIMIT}x{ATLAS_LIMIT} atlas: {size}"
    );

    let mut rgba = vec![0_u8; (size.x * size.y * 4) as usize];
    for (place, (_, _, _, pixels)) in places.iter().zip(&pieces) {
        for row in 0..place.size.y {
            let from = (row * place.size.x * 4) as usize;
            let to = (((place.origin.y + row) * size.x + place.origin.x) * 4) as usize;
            let len = (place.size.x * 4) as usize;
            rgba[to..to + len].copy_from_slice(&pixels[from..from + len]);
        }
    }
    let mut shaded_at = [None; Sheet::ALL.len()];
    for (index, place) in places.iter().enumerate() {
        if place.shaded {
            shaded_at[place.sheet.index()] = Some(index);
        }
    }
    Atlas {
        size,
        rgba,
        places,
        shaded_at,
    }
}

impl Atlas {
    /// 그림이 놓인 곳입니다. 명암만 남긴 그림을 물었는데 그 그림이 없으면 원래 그림이 놓인 곳입니다.
    fn place(&self, sheet: Sheet, shaded: bool) -> Place {
        let index = if shaded {
            self.shaded_at[sheet.index()].unwrap_or(sheet.index())
        } else {
            sheet.index()
        };
        self.places[index]
    }

    fn image(&self) -> Image {
        let mut image = Image::new(
            Extent3d {
                width: self.size.x,
                height: self.size.y,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            self.rgba.clone(),
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );
        image.sampler = ImageSampler::nearest();
        image
    }
}

/// 모든 그림 파일을 읽어서 한 장으로 묶습니다. 실행 파일에 들어간 그림이 규격과 맞지 않으면 어느 파일이 왜 틀렸는지 돌려줍니다.
pub fn load() -> Result<Atlas, SheetError> {
    let loaded = Sheet::ALL
        .into_iter()
        .map(|sheet| read(sheet, bytes(sheet)))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(pack(&loaded))
}

/// 개체가 쓰는 그림판입니다.
#[derive(Resource)]
pub struct Art {
    image: Handle<Image>,
    atlas: Atlas,
}

impl Art {
    /// 그림판의 이미지입니다.
    #[cfg(test)]
    pub fn image(&self) -> &Handle<Image> {
        &self.image
    }

    /// `sheet`의 `row`행 `cell`칸이 그림판 안에서 놓인 사각형입니다. `shaded`이면 명암만 남긴 그림의 칸입니다(그림이 없으면 원래 그림의 칸).
    pub fn rect(&self, sheet: Sheet, row: usize, cell: u32, shaded: bool) -> Rect {
        let spec = sheet.spec();
        let place = self.atlas.place(sheet, shaded);
        let origin = place.origin + spec.cell_origin(row, cell);
        Rect::from_corners(origin.as_vec2(), (origin + spec.cell).as_vec2())
    }

    /// 그림판의 크기(픽셀)입니다.
    #[cfg(test)]
    pub fn size(&self) -> UVec2 {
        self.atlas.size
    }

    /// 칸의 기준점이 스프라이트의 위치가 되게 하는 값입니다.
    pub fn anchor(sheet: Sheet) -> Anchor {
        let spec = sheet.spec();
        Anchor(Vec2::new(
            spec.foot.x as f32 / spec.cell.x as f32 - 0.5,
            0.5 - spec.foot.y as f32 / spec.cell.y as f32,
        ))
    }

    /// `sheet`의 `row`행 `cell`칸을 그리는 스프라이트입니다. 크기는 칸의 크기 그대로이고(그림 한 픽셀이 세계 좌표의 한 픽셀입니다), `color`를 곱해서 그립니다.
    pub fn sprite(
        &self,
        sheet: Sheet,
        row: usize,
        cell: u32,
        shaded: bool,
        color: Color,
    ) -> (Sprite, Anchor) {
        (
            Sprite {
                image: self.image.clone(),
                rect: Some(self.rect(sheet, row, cell, shaded)),
                color,
                ..default()
            },
            Art::anchor(sheet),
        )
    }

    /// 스프라이트가 그림판의 어느 그림의 어느 행과 칸을 보이는지입니다. 그림판의 어느 그림에도 속하지 않으면 없습니다.
    #[cfg(test)]
    pub fn locate(&self, sprite: &Sprite) -> Option<Located> {
        let corner = sprite.rect?.min;
        self.atlas.places.iter().find_map(|place| {
            let origin = place.origin.as_vec2();
            let end = (place.origin + place.size).as_vec2();
            let inside = corner.cmpge(origin).all() && corner.cmplt(end).all();
            let spec = place.sheet.spec();
            inside.then(|| {
                let offset = (corner - origin).as_uvec2();
                Located {
                    sheet: place.sheet,
                    shaded: place.shaded,
                    row: (offset.y / spec.cell.y) as usize,
                    cell: offset.x / spec.cell.x,
                }
            })
        })
    }
}

/// 스프라이트가 그림판에서 보이는 칸입니다.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Located {
    pub sheet: Sheet,
    /// 효과에 걸린 몬스터에게 입히는, 명암만 남긴 그림이면 참입니다.
    pub shaded: bool,
    pub row: usize,
    pub cell: u32,
}

/// 시작할 때 한 번 실행해서 그림 파일을 읽고 `Art`를 넣습니다. 실행 파일에 든 그림이 규격과 맞지 않으면 어느 파일이 왜 틀렸는지 알리고 멈춥니다.
pub fn setup_art(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let atlas = match load() {
        Ok(atlas) => atlas,
        Err(error) => panic!("a sprite sheet does not match its spec: {error}"),
    };
    let image = images.add(atlas.image());
    commands.insert_resource(Art { image, atlas });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::png_bytes;

    fn art() -> Art {
        Art {
            image: Handle::default(),
            atlas: load().expect("the embedded sheets match their specs"),
        }
    }

    fn read_all() -> Vec<Loaded> {
        Sheet::ALL
            .into_iter()
            .map(|sheet| read(sheet, bytes(sheet)).expect("the embedded sheet matches its spec"))
            .collect()
    }

    fn solid_png(sheet: Sheet, pixel: [u8; 4]) -> Vec<u8> {
        let size = sheet.spec().size();
        let rgba: Vec<u8> = (0..size.x * size.y).flat_map(|_| pixel).collect();
        png_bytes(size.x, size.y, &rgba)
    }

    /// 그림판에서 사각형 안의 점들입니다.
    fn pixels_in(atlas: &Atlas, rect: Rect) -> Vec<[u8; 4]> {
        let (min, max) = (rect.min.as_uvec2(), rect.max.as_uvec2());
        let mut pixels = Vec::new();
        for y in min.y..max.y {
            for x in min.x..max.x {
                let at = ((y * atlas.size.x + x) * 4) as usize;
                pixels.push(atlas.rgba[at..at + 4].try_into().unwrap());
            }
        }
        pixels
    }

    fn pixels_of_cell(loaded: &Loaded, row: usize, cell: u32) -> Vec<[u8; 4]> {
        let spec = loaded.sheet.spec();
        let origin = spec.cell_origin(row, cell);
        let mut pixels = Vec::new();
        for y in origin.y..origin.y + spec.cell.y {
            for x in origin.x..origin.x + spec.cell.x {
                let at = ((y * loaded.size.x + x) * 4) as usize;
                pixels.push(loaded.rgba[at..at + 4].try_into().unwrap());
            }
        }
        pixels
    }

    #[test]
    fn the_embedded_sheets_pack_into_one_atlas_that_fits_the_limit_without_overlap() {
        let atlas = load().expect("the embedded sheets match their specs");
        assert!(atlas.size.x <= ATLAS_LIMIT && atlas.size.y <= ATLAS_LIMIT);
        assert_eq!(atlas.rgba.len(), (atlas.size.x * atlas.size.y * 4) as usize);
        let shadable = Sheet::ALL
            .iter()
            .filter(|sheet| sheet.spec().colors == Colors::Shadable)
            .count();
        assert_eq!(atlas.places.len(), Sheet::ALL.len() + shadable);
        for (index, place) in atlas.places.iter().enumerate() {
            let end = place.origin + place.size;
            assert!(end.x <= atlas.size.x && end.y <= atlas.size.y, "{place:?}");
            for other in &atlas.places[index + 1..] {
                let apart = end.x <= other.origin.x
                    || other.origin.x + other.size.x <= place.origin.x
                    || end.y <= other.origin.y
                    || other.origin.y + other.size.y <= place.origin.y;
                assert!(apart, "{place:?} overlaps {other:?}");
            }
        }
    }

    #[test]
    fn every_cell_of_the_atlas_holds_the_pixels_of_the_file_it_comes_from() {
        let art = art();
        for loaded in read_all() {
            let spec = loaded.sheet.spec();
            for (row, cells) in spec.rows.iter().enumerate() {
                for cell in 0..*cells {
                    let rect = art.rect(loaded.sheet, row, cell, false);
                    assert_eq!(rect.size().as_uvec2(), spec.cell, "{}", spec.file);
                    assert_eq!(
                        pixels_in(&art.atlas, rect),
                        pixels_of_cell(&loaded, row, cell),
                        "{} row {row} cell {cell}",
                        spec.file
                    );
                }
            }
        }
    }

    #[test]
    fn a_cell_moves_across_with_its_cell_and_down_with_its_row() {
        let art = art();
        let spec = Sheet::Player.spec();
        let first = art.rect(Sheet::Player, 0, 0, false).min;
        assert_eq!(
            art.rect(Sheet::Player, 0, 1, false).min - first,
            Vec2::new(spec.cell.x as f32, 0.0)
        );
        assert_eq!(
            art.rect(Sheet::Player, 2, 0, false).min - first,
            Vec2::new(0.0, 2.0 * spec.cell.y as f32)
        );
    }

    #[test]
    fn the_shaded_picture_of_a_monster_keeps_its_outline_and_a_sheet_without_one_is_drawn_as_it_is()
    {
        let art = art();
        let spec = Sheet::Grunt.spec();
        let plain = pixels_in(&art.atlas, art.rect(Sheet::Grunt, 0, 0, false));
        let shaded = pixels_in(&art.atlas, art.rect(Sheet::Grunt, 0, 0, true));
        assert_ne!(plain, shaded, "{} has a shaded copy", spec.file);
        let alphas = |pixels: &[[u8; 4]]| pixels.iter().map(|pixel| pixel[3]).collect::<Vec<_>>();
        assert_eq!(alphas(&plain), alphas(&shaded));
        assert!(
            shaded
                .iter()
                .filter(|pixel| pixel[3] != 0)
                .all(|pixel| pixel[0] == pixel[1] && pixel[1] == pixel[2]),
            "only light and dark are left"
        );

        for sheet in [Sheet::Wagon, Sheet::Player] {
            assert_eq!(
                art.rect(sheet, 0, 0, true),
                art.rect(sheet, 0, 0, false),
                "{sheet:?} has no shaded copy"
            );
        }
    }

    #[test]
    fn a_sprite_shows_its_cell_at_its_own_size_with_its_foot_at_the_position() {
        let art = art();
        let (sprite, anchor) = art.sprite(Sheet::Player, 1, 0, false, Color::WHITE);
        let spec = Sheet::Player.spec();
        assert_eq!(
            sprite.custom_size, None,
            "one picture pixel is one world pixel"
        );
        assert_eq!(sprite.rect.unwrap().size().as_uvec2(), spec.cell);
        assert_eq!(
            anchor.0,
            Vec2::new(0.0, -0.5),
            "the foot is the middle of the bottom edge"
        );
    }

    #[test]
    fn the_anchor_of_every_sheet_puts_the_foot_of_its_spec_at_the_position() {
        for sheet in Sheet::ALL {
            let spec = sheet.spec();
            let Anchor(anchor) = Art::anchor(sheet);
            let (cell, foot) = (spec.cell.as_vec2(), spec.foot.as_vec2());
            // 기준점은 스프라이트의 가운데가 0이고 오른쪽과 위쪽이 양수이며, 칸의 크기에 대한 비율입니다.
            // 칸의 왼쪽 위 모서리에서 발까지의 간격으로 되돌리면 규격의 기준점입니다.
            let from_corner = Vec2::new((anchor.x + 0.5) * cell.x, (0.5 - anchor.y) * cell.y);
            assert!(
                from_corner.abs_diff_eq(foot, 1e-3),
                "{} puts the foot at {from_corner} and its spec says {foot}",
                spec.file
            );
        }
    }

    #[test]
    fn what_a_sprite_shows_can_be_told_back_from_its_rectangle() {
        let art = art();
        for sheet in Sheet::ALL {
            let spec = sheet.spec();
            for (row, cells) in spec.rows.iter().enumerate() {
                for cell in 0..*cells {
                    for shaded in [false, true] {
                        let (sprite, _) = art.sprite(sheet, row, cell, shaded, Color::WHITE);
                        let shown = art.locate(&sprite).unwrap();
                        let has_shade = spec.colors == Colors::Shadable;
                        assert_eq!(
                            (shown.sheet, shown.shaded, shown.row, shown.cell),
                            (sheet, shaded && has_shade, row, cell)
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn bytes_that_are_not_a_png_are_refused_with_the_name_of_the_file() {
        let Err(error) = read(Sheet::Grunt, b"this is not a picture") else {
            panic!("a text is not a picture");
        };
        assert!(
            matches!(
                error,
                SheetError::Unreadable {
                    file: "grunt.png",
                    ..
                }
            ),
            "{error:?}"
        );
        assert!(error.to_string().starts_with("grunt.png"));
    }

    #[test]
    fn a_png_of_sixteen_bits_a_channel_is_refused_because_the_sheet_needs_eight() {
        let size = Sheet::Grunt.spec().size();
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, size.x, size.y);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Sixteen);
        let mut writer = encoder.write_header().unwrap();
        writer
            .write_image_data(&vec![0x80; (size.x * size.y * 8) as usize])
            .unwrap();
        writer.finish().unwrap();

        let Err(error) = read(Sheet::Grunt, &bytes) else {
            panic!("a sixteen bit picture is not eight bits a channel");
        };
        assert!(
            matches!(
                error,
                SheetError::Unreadable {
                    file: "grunt.png",
                    ..
                }
            ),
            "{error:?}"
        );
    }

    #[test]
    fn a_picture_of_another_size_than_the_spec_is_refused() {
        let wrong = png_bytes(3, 3, &[255; 36]);
        assert_eq!(
            read(Sheet::Player, &wrong).err(),
            Some(SheetError::WrongSize {
                file: "player.png",
                expected: Sheet::Player.spec().size(),
                found: UVec2::new(3, 3)
            })
        );
    }

    #[test]
    fn a_tinted_picture_with_a_coloured_pixel_is_refused_at_that_pixel() {
        let size = Sheet::Player.spec().size();
        let mut rgba: Vec<u8> = (0..size.x * size.y)
            .flat_map(|_| [255, 255, 255, 255])
            .collect();
        let at = ((4 * size.x + 7) * 4) as usize;
        rgba[at..at + 4].copy_from_slice(&[255, 0, 0, 255]);
        let png = png_bytes(size.x, size.y, &rgba);
        assert_eq!(
            read(Sheet::Player, &png).err(),
            Some(SheetError::NotGrey {
                file: "player.png",
                at: UVec2::new(7, 4)
            })
        );
    }

    #[test]
    fn a_file_drawn_to_the_same_spec_replaces_a_picture_and_nothing_else_moves() {
        let before = art();
        let mut loaded = read_all();
        let swapped = [30, 60, 240, 255];
        let at = loaded
            .iter()
            .position(|picture| picture.sheet == Sheet::Grunt)
            .unwrap();
        loaded[at] =
            read(Sheet::Grunt, &solid_png(Sheet::Grunt, swapped)).expect("the same spec passes");
        let after = Art {
            image: Handle::default(),
            atlas: pack(&loaded),
        };

        assert_eq!(before.atlas.size, after.atlas.size);
        for sheet in Sheet::ALL {
            let spec = sheet.spec();
            for (row, cells) in spec.rows.iter().enumerate() {
                for cell in 0..*cells {
                    for shaded in [false, true] {
                        assert_eq!(
                            before.rect(sheet, row, cell, shaded),
                            after.rect(sheet, row, cell, shaded),
                            "the place of {} does not depend on what is drawn",
                            spec.file
                        );
                    }
                }
            }
        }
        let grunt = after.rect(Sheet::Grunt, 0, 1, false);
        assert!(
            pixels_in(&after.atlas, grunt)
                .iter()
                .all(|pixel| *pixel == swapped)
        );
        assert!(
            pixels_in(&before.atlas, before.rect(Sheet::Grunt, 0, 1, false))
                .iter()
                .any(|pixel| *pixel != swapped)
        );
        let runner = |art: &Art| pixels_in(&art.atlas, art.rect(Sheet::Runner, 0, 0, false));
        assert_eq!(
            runner(&before),
            runner(&after),
            "the other sheets are as they were"
        );
    }
}
