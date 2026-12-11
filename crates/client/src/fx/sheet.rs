//! 이펙트 그림 파일의 규격과, 규격에서 나오는 계산(파일의 크기, 프레임의 사각형, 지난 시간의 프레임, 기준점)입니다. 규격의 값은 스크립트가 만든 표(`table.rs`)에 있습니다.
//!
//! 파일 하나는 PNG 하나이고 프레임이 격자로 놓입니다. 왼쪽 위의 칸부터 오른쪽으로 놓고, 줄이 차면 다음 줄의 왼쪽으로 갑니다. 마지막 줄의 남는 칸은 비어 있습니다.
//! 시작할 때 모든 파일을 한 번 읽어서 크기가 규격과 맞는지 보고, 이펙트마다 이미지 하나로 올립니다. 그림판(`art::Atlas`)에 넣지 않는 이유는 이펙트 그림을 합치면 그림판의 한계(2048 픽셀)를 넘기 때문입니다.

use bevy::prelude::*;
use bevy::sprite::Anchor;

use super::table::Fx;
use crate::art;
use crate::sheets::SheetError;

/// 이펙트 그림 파일 하나의 규격입니다.
#[derive(Debug, PartialEq, Eq)]
pub struct FxSpec {
    /// `assets/fx/` 안의 파일 이름입니다.
    pub file: &'static str,
    /// 칸(프레임 하나)의 크기(픽셀)입니다.
    pub cell: UVec2,
    /// 기준점입니다. 칸의 왼쪽 위 모서리에서 오른쪽과 아래로 잰 픽셀 수이고, 칸 밖에 있을 수 있습니다.
    pub pivot: IVec2,
    /// 한 줄에 놓인 칸의 수입니다.
    pub columns: u32,
    pub frames: u32,
    pub fps: u32,
    pub looped: bool,
}

impl FxSpec {
    /// 파일의 크기(픽셀)입니다. 프레임을 모두 담는 줄의 수만큼 세로로 놓입니다.
    pub fn size(&self) -> UVec2 {
        UVec2::new(
            self.cell.x * self.columns,
            self.cell.y * self.frames.div_ceil(self.columns),
        )
    }

    /// `frame`번째(0부터) 프레임이 파일 안에서 놓인 사각형입니다.
    pub fn rect(&self, frame: u32) -> Rect {
        let origin = UVec2::new(frame % self.columns, frame / self.columns) * self.cell;
        Rect::from_corners(origin.as_vec2(), (origin + self.cell).as_vec2())
    }

    /// 시작한 뒤 `secs`초(0 이상)가 지났을 때 그릴 프레임입니다. 한 번 그리는 그림은 마지막 프레임이 지나면 없고, 되풀이하는 그림은 첫 프레임으로 돌아갑니다.
    pub fn frame_at(&self, secs: f64) -> Option<u32> {
        let shown = (secs * f64::from(self.fps)).floor() as u32;
        if self.looped {
            Some(shown % self.frames)
        } else {
            (shown < self.frames).then_some(shown)
        }
    }

    /// 기준점이 스프라이트의 위치에 오게 하는 값입니다. Bevy는 뒤집힌 그림의 기준점을 옮기지 않으므로,
    /// 좌우(`flip_x`)나 위아래(`flip_y`)로 뒤집어 그리면 기준점도 뒤집힌 그림 속의 자리로 옮깁니다.
    pub fn anchor(&self, flip_x: bool, flip_y: bool) -> Anchor {
        let (cell, pivot) = (self.cell.as_vec2(), self.pivot.as_vec2());
        let x = pivot.x / cell.x - 0.5;
        let y = 0.5 - pivot.y / cell.y;
        Anchor(Vec2::new(
            if flip_x { -x } else { x },
            if flip_y { -y } else { y },
        ))
    }
}

/// 이펙트마다 올린 그림입니다. `Fx::index`의 차례로 놓입니다.
#[derive(Resource)]
pub struct FxImages(Vec<Handle<Image>>);

impl FxImages {
    pub fn of(&self, fx: Fx) -> &Handle<Image> {
        &self.0[fx.index()]
    }
}

/// PNG 파일의 내용을 읽어서 `fx`의 규격과 크기가 맞는지 봅니다.
fn read(fx: Fx, png: &[u8]) -> Result<Image, SheetError> {
    let spec = fx.spec();
    let image = art::decode(spec.file, png)?;
    let (expected, found) = (spec.size(), image.size());
    if found != expected {
        return Err(SheetError::WrongSize {
            file: spec.file,
            expected,
            found,
        });
    }
    Ok(image)
}

/// 실행 파일에 든 이펙트 그림을 모두 `Fx::ALL`의 차례로 읽습니다. 규격과 맞지 않는 파일이 있으면 어느 파일이 왜 틀렸는지 돌려줍니다.
fn load() -> Result<Vec<Image>, SheetError> {
    Fx::ALL.into_iter().map(|fx| read(fx, fx.png())).collect()
}

/// 시작할 때 한 번 실행해서 이펙트 그림을 읽고 `FxImages`를 넣습니다. 실행 파일에 든 그림이 규격과 맞지 않으면 어느 파일이 왜 틀렸는지 알리고 멈춥니다.
pub fn setup_fx(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let sheets = match load() {
        Ok(sheets) => sheets,
        Err(error) => panic!("an effect sheet does not match its spec: {error}"),
    };
    commands.insert_resource(FxImages(
        sheets.into_iter().map(|image| images.add(image)).collect(),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::png_bytes;
    use std::collections::HashSet;

    #[test]
    fn every_embedded_effect_sheet_is_a_png_of_the_size_its_spec_gives() {
        let sheets = load().expect("the embedded effect sheets match their specs");
        assert_eq!(sheets.len(), Fx::ALL.len());
        let files: HashSet<_> = Fx::ALL.iter().map(|fx| fx.spec().file).collect();
        assert_eq!(files.len(), Fx::ALL.len(), "no two effects share a file");
        for (index, (fx, image)) in Fx::ALL.into_iter().zip(&sheets).enumerate() {
            assert_eq!(fx.index(), index);
            assert_eq!(image.size(), fx.spec().size(), "{}", fx.spec().file);
            assert!(
                fx.spec().size().max_element() <= 2048,
                "{} fits one texture of the web",
                fx.spec().file
            );
        }
    }

    #[test]
    fn a_picture_of_another_size_than_the_spec_is_refused_with_the_name_of_the_file() {
        let spec = Fx::HitSpark.spec();
        let wrong = png_bytes(3, 3, &[255; 36]);
        assert_eq!(
            read(Fx::HitSpark, &wrong).err(),
            Some(SheetError::WrongSize {
                file: spec.file,
                expected: spec.size(),
                found: UVec2::new(3, 3),
            })
        );
        let Err(error) = read(Fx::HitSpark, b"this is not a picture") else {
            panic!("a text is not a picture");
        };
        assert!(error.to_string().starts_with(spec.file), "{error}");
    }

    #[test]
    fn the_frames_lie_left_to_right_then_row_by_row_and_all_of_them_inside_the_file() {
        for fx in Fx::ALL {
            let spec = fx.spec();
            let size = spec.size().as_vec2();
            let cell = spec.cell.as_vec2();
            for frame in 0..spec.frames {
                let rect = spec.rect(frame);
                assert_eq!(rect.size(), cell, "{} frame {frame}", spec.file);
                assert!(
                    rect.max.x <= size.x && rect.max.y <= size.y,
                    "{} frame {frame}",
                    spec.file
                );
                let expected = Vec2::new(
                    (frame % spec.columns) as f32 * cell.x,
                    (frame / spec.columns) as f32 * cell.y,
                );
                assert_eq!(rect.min, expected, "{} frame {frame}", spec.file);
            }
            let last_row = spec.rect(spec.frames - 1).max.y;
            assert_eq!(last_row, size.y, "{} has no empty row", spec.file);
        }
    }

    #[test]
    fn a_one_shot_effect_runs_through_its_frames_once_and_a_looping_one_starts_over() {
        for fx in Fx::ALL {
            let spec = fx.spec();
            let per_frame = 1.0 / f64::from(spec.fps);
            assert_eq!(spec.frame_at(0.0), Some(0), "{}", spec.file);
            assert_eq!(spec.frame_at(per_frame * 1.5), Some(1), "{}", spec.file);
            let last = spec.frame_at(per_frame * (f64::from(spec.frames) - 0.5));
            assert_eq!(last, Some(spec.frames - 1), "{}", spec.file);
            let after = spec.frame_at(per_frame * (f64::from(spec.frames) + 0.5));
            if spec.looped {
                assert_eq!(after, Some(0), "{} starts over", spec.file);
            } else {
                assert_eq!(after, None, "{} has ended", spec.file);
            }
        }
        assert!(Fx::StunStars.spec().looped && Fx::Blessing.spec().looped);
        assert!(!Fx::HitSpark.spec().looped);
    }

    /// 그림 속의 기준점이 화면에서 놓이는 곳을 스프라이트의 위치에서 잰 값입니다. Bevy는 칸의 가운데가 0이고 오른쪽과 위쪽이 양수인 기준점(`anchor`)만큼 그림을 옮기고,
    /// 뒤집힌 그림은 그 자리에서 칸의 가운데를 축으로 거울에 비춥니다.
    fn pivot_on_screen(spec: &FxSpec, anchor: Anchor, flip_x: bool, flip_y: bool) -> Vec2 {
        let cell = spec.cell.as_vec2();
        let left_top = Vec2::new(-(anchor.0.x + 0.5) * cell.x, (0.5 - anchor.0.y) * cell.y);
        let pivot = spec.pivot.as_vec2();
        let across = if flip_x { cell.x - pivot.x } else { pivot.x };
        let down = if flip_y { cell.y - pivot.y } else { pivot.y };
        left_top + Vec2::new(across, -down)
    }

    #[test]
    fn the_pivot_of_every_effect_lands_on_the_position_however_it_is_flipped() {
        for fx in Fx::ALL {
            let spec = fx.spec();
            for (flip_x, flip_y) in [(false, false), (true, false), (false, true), (true, true)] {
                let anchor = spec.anchor(flip_x, flip_y);
                let at = pivot_on_screen(spec, anchor, flip_x, flip_y);
                assert!(
                    at.abs_diff_eq(Vec2::ZERO, 1e-3),
                    "{} flipped {flip_x} {flip_y}: the pivot is at {at}",
                    spec.file
                );
            }
        }
    }
}
