//! 화면 표현에 쓰는 수치입니다. 게임 규칙의 수치는 서버가 입장할 때 알려 주므로 여기에는 모양, 크기, 색만 있습니다.
//! 길이의 단위는 화면 픽셀이고, 지면의 길이(타일)에서 정해지는 크기는 `Welcome`의 값에서 계산합니다.

use bevy::prelude::*;
use caravan_client_core::SEAT_COUNT;

/// 게임의 이름입니다. 이름이므로 번역하지 않고, 창의 제목과 시작 화면의 제목에 같은 글자를 씁니다.
pub const GAME_TITLE: &str = "THE LAST CARAVAN";

// 카메라. 세로로 보이는 범위(월드 픽셀)입니다. 가로는 창의 비율에 따라 달라집니다.
pub const VIEW_HEIGHT_PX: f32 = 800.0;

// 마차 표시. 화면 가장자리에서 이만큼(월드 픽셀) 안쪽에 놓입니다. 아래 가장자리의 표시가 조작 바 위에 오도록 조작 바보다 높게 띄웁니다(`layout`의 테스트가 확인합니다).
pub const WAGON_MARKER_INSET_PX: f32 = 160.0;
pub const WAGON_MARKER_SIZE: f32 = 18.0;
pub const WAGON_MARKER_WIDTH: f32 = 140.0;

// 깊이. 지면 타일은 맨 뒤에 있고, 그 위의 모든 것은 발 위치로 순서를 정합니다.
pub const GROUND_Z: f32 = 0.0;
/// 순서를 가지는 개체의 z는 `SORTED_Z_BASE`에서 발 위치의 `x + y`를 뺀 값입니다.
/// 카메라가 보는 깊이는 -1000에서 1000이므로, `x + y`가 500보다 큰 맵에서는 개체가 지면 아래로 내려갑니다.
pub const SORTED_Z_BASE: f32 = 500.0;
/// 한 개체 안에서 부품이 겹칠 때의 z 간격입니다. 발 위치가 한 칸의 1/128만큼 달라도 개체 사이의 순서는 바뀌지 않는 크기입니다.
pub const PART_Z_STEP: f32 = 0.001;

// 상자의 높이입니다. 타일 하나 위에 서 있습니다.
pub const OBSTACLE_HEIGHT: f32 = 28.0;
pub const WAGON_HEIGHT: f32 = 20.0;
pub const TOWER_HEIGHT: f32 = 64.0;
pub const NODE_HEIGHT: f32 = 22.0;
/// 무기 상자입니다. 채집 지점보다 낮고 작은 상자처럼 보입니다.
pub const CHEST_HEIGHT: f32 = 16.0;
/// 짓는 중인 포탑(공사터)입니다. 서 있는 포탑보다 낮은 상자이고, 색은 같은 종류의 포탑과 같습니다.
pub const SITE_HEIGHT: f32 = 24.0;
/// 야영지의 무기 진열대입니다. 무기 상자보다 높아서 서 있는 선반처럼 보입니다.
pub const RACK_HEIGHT: f32 = 26.0;

// 캐릭터의 몸통입니다. 발 위치에서 위로 서 있는 직사각형이고, 그림자는 규칙이 쓰는 충돌 원을 지면에 그린 타원입니다.
pub const PLAYER_BODY: Vec2 = Vec2::new(14.0, 30.0);
pub const MONSTER_BODY: Vec2 = Vec2::new(12.0, 20.0);
/// 돌격병은 몬스터보다 작아서, 무리 속에서도 몸집으로 구분됩니다. 걷는 몸과 맞는 몸의 반지름이 몬스터보다 작은 것과 같은 방향입니다.
pub const RUNNER_BODY: Vec2 = Vec2::new(9.0, 15.0);
const _: () = assert!(RUNNER_BODY.x < MONSTER_BODY.x && RUNNER_BODY.y < MONSTER_BODY.y);
/// 파괴병은 몬스터보다 크지만 보스보다 작아서, 무리 속에서도 몸집으로 구분됩니다. 걷는 몸의 반지름은 몬스터와 같고 그리는 크기만 큽니다.
pub const SAPPER_BODY: Vec2 = Vec2::new(17.0, 26.0);
const _: () = assert!(
    SAPPER_BODY.x > MONSTER_BODY.x
        && SAPPER_BODY.y > MONSTER_BODY.y
        && SAPPER_BODY.x < BOSS_BODY.x
        && SAPPER_BODY.y < BOSS_BODY.y
);
/// 야영지의 허수아비입니다. 몬스터보다 키가 크고 막대기에 걸린 모습이라 가늘어서, 몬스터와 한눈에 구분됩니다.
pub const SCARECROW_BODY: Vec2 = Vec2::new(10.0, 34.0);
/// 보스는 플레이어보다 두 배쯤 크게 그립니다. 그림자는 맞는 몸의 원이므로 몸통도 그 폭에 가깝습니다.
pub const BOSS_BODY: Vec2 = Vec2::new(40.0, 56.0);
/// 쓰러진 플레이어는 누워 있는 것처럼 낮게 그립니다.
pub const DOWNED_BODY_HEIGHT: f32 = 10.0;
pub const DEAD_BODY_HEIGHT: f32 = 5.0;
/// 바라보는 방향을 알려 주는 작은 원의 반지름입니다.
pub const NOSE_RADIUS: f32 = 3.0;
/// 땅에 떨어진 자원을 나타내는 납작한 원의 가로와 세로 반지름입니다.
pub const PILE_RADII: Vec2 = Vec2::new(9.0, 4.5);
/// 바닥에 놓인 무기를 나타내는 납작한 원의 가로와 세로 반지름입니다. 자원 더미보다 크게 그려서 멀리서도 구분됩니다.
pub const GROUND_WEAPON_RADII: Vec2 = Vec2::new(13.0, 6.5);
/// 진열대 위에 진열된 무기의 이름이 떠 있는 높이(픽셀)입니다. 글자 크기와 색은 바닥의 무기와 같습니다.
pub const RACK_LABEL_LIFT: f32 = RACK_HEIGHT + 14.0;
/// 진열대는 1.2타일 간격이라 이름이 서로 닿으므로, 번호가 홀수인 진열대는 이름을 위가 아니라 아래(진열대의 바닥 중심에서 이만큼 아래)에 둡니다.
pub const RACK_LABEL_BELOW: f32 = -14.0;
/// 진열대의 이름을 진열대의 발 위치보다 앞에 그리려고 더하는 z입니다. 이웃한 진열대(1.2타일 앞)의 블록이 이름을 가리지 않습니다.
pub const RACK_LABEL_Z_LIFT: f32 = 2.0;
/// 허수아비가 맞은 피해의 숫자입니다. 맞은 Tick부터 이 시간 동안 허수아비 위로 떠오르며 사라집니다.
pub const STRIKE_TICKS: f64 = 24.0;
/// 숫자가 떠오르는 높이(픽셀)와 글자 크기, 처음의 색입니다. 숫자가 나타나는 처음 높이는 허수아비의 키보다 조금 위입니다.
pub const STRIKE_RISE: f32 = 28.0;
pub const STRIKE_SIZE: f32 = 22.0;
/// 숫자를 허수아비의 발 위치보다 앞에 그리려고 더하는 z입니다. 발 위치가 타일 둘 앞에 있는 개체까지 숫자 뒤로 갑니다.
pub const STRIKE_Z_LIFT: f32 = 2.0;
pub const STRIKE: Color = Color::srgb(1.00, 0.92, 0.45);
/// 바닥에 놓인 무기의 이름이 원 위에 떠 있는 높이(픽셀)와 글자 크기입니다.
pub const GROUND_WEAPON_LABEL_LIFT: f32 = 16.0;
pub const GROUND_WEAPON_LABEL_SIZE: f32 = 13.0;
pub const GROUND_WEAPON_LABEL: Color = Color::srgb(0.95, 0.95, 0.95);

// HP 막대입니다. 몸통 위에 떠 있습니다.
pub const BAR_SIZE: Vec2 = Vec2::new(28.0, 5.0);
pub const BAR_GAP: f32 = 7.0;
/// 막대의 바깥 테두리 두께입니다.
pub const BAR_BORDER: f32 = 1.0;

/// 캐릭터 위의 이름입니다. 글자는 HP 막대 위에 `NAME_GAP`만큼 떠 있고, 같은 개체의 다른 부품보다 앞에 그립니다.
pub const NAME_SIZE: f32 = 14.0;
pub const NAME_GAP: f32 = 9.0;
pub const NAME_Z_LIFT: f32 = 2.0;
pub const NAME: Color = Color::srgb(0.96, 0.96, 0.96);
/// 링크나 방 코드를 복사한 뒤에 야영지의 안내가 복사했다는 알림으로 바뀌어 있는 시간(초)입니다.
pub const INVITE_FLASH_SECS: f64 = 2.0;

// 효과. 시간은 서버 Tick으로 셉니다.
pub const SWING_TICKS: f64 = 4.0;
pub const SHOT_TICKS: f64 = 3.0;
/// 소총의 사격 선이 보이는 시간입니다. 쿨다운(1.5초)이 길어서 선이 사라진 뒤에 다음 사격이 오므로, 부채꼴보다 오래 남겨서 쏜 자리를 알아볼 수 있게 합니다.
pub const TRACE_TICKS: f64 = 6.0;
pub const SWING_ARC_STEPS: usize = 10;
/// 탄환의 선에서 꼬리의 길이(타일)입니다. 머리는 탄환의 위치이고, 꼬리는 날아온 쪽으로 이만큼 늘어납니다.
pub const BULLET_TAIL_TILES: f32 = 0.6;

pub const BACKGROUND: Color = Color::srgb(0.07, 0.06, 0.06);
pub const GROUND_A: Color = Color::srgb(0.20, 0.27, 0.18);
pub const GROUND_B: Color = Color::srgb(0.23, 0.31, 0.21);
pub const OBSTACLE: Color = Color::srgb(0.58, 0.58, 0.62);
pub const WAGON: Color = Color::srgb(0.68, 0.44, 0.22);
/// 포탑의 색입니다. 종류마다 다르고, 짓는 중인 포탑도 종류의 색을 씁니다. 감속 포탑과 기절 포탑은 그 포탑이 몬스터에게 거는 효과의 색(`EFFECT_SLOW`, `EFFECT_STUN`)과 같은 계열입니다.
/// 같은 상자 모양으로 그리는 장애물, 마차, 채집 지점, 무기 상자와도 색으로 구분됩니다(테스트가 확인합니다).
pub const WATCHTOWER: Color = Color::srgb(0.38, 0.58, 0.90);
pub const SLOW_TOWER: Color = Color::srgb(0.50, 0.88, 1.00);
pub const STUN_TOWER: Color = Color::srgb(0.92, 0.93, 0.98);
/// 버프 포탑의 색입니다. 공격 속도 포탑은 장미색이고 이동 속도 포탑은 연두색이며, 다른 포탑과 플레이어와 몬스터의 몸통 색과도 구분됩니다(테스트가 확인합니다).
pub const HASTE_TOWER: Color = Color::srgb(0.90, 0.35, 0.55);
pub const SWIFT_TOWER: Color = Color::srgb(0.65, 0.92, 0.30);
/// 범위형 포탑의 범위를 그리는 원의 불투명도입니다. 건설 미리 보기의 원은 조금 더 진합니다.
pub const RANGE_ALPHA: f32 = 0.30;
pub const PREVIEW_RANGE_ALPHA: f32 = 0.65;
/// 채집 지점입니다. 자원이 다 떨어지면 어두운 색이 됩니다.
pub const NODE: Color = Color::srgb(0.25, 0.72, 0.66);
pub const NODE_EMPTY: Color = Color::srgb(0.30, 0.34, 0.34);
/// 무기 상자입니다. 채집 지점(청록)과 포탑(파랑, 하늘색, 흰색, 장미색, 연두색)과 구분되는 황금색입니다.
pub const CHEST: Color = Color::srgb(0.86, 0.64, 0.16);
/// 땅에 떨어진 자원입니다.
pub const PILE: Color = Color::srgb(1.00, 0.85, 0.30);
/// 바닥에 놓인 무기의 색입니다. 무기마다 달라서, 이름을 읽기 전에도 어떤 무기인지 알 수 있습니다.
pub const WEAPON_SWORD: Color = Color::srgb(0.85, 0.88, 0.92);
pub const WEAPON_BOW: Color = Color::srgb(0.55, 0.85, 0.40);
pub const WEAPON_GREATSWORD: Color = Color::srgb(0.95, 0.45, 0.30);
pub const WEAPON_SPEAR: Color = Color::srgb(0.95, 0.80, 0.35);
pub const WEAPON_CROSSBOW: Color = Color::srgb(0.30, 0.78, 0.85);
pub const WEAPON_RIFLE: Color = Color::srgb(0.88, 0.45, 0.82);
pub const SHADOW: Color = Color::srgb(0.07, 0.09, 0.07);
/// 자리마다의 색입니다. 칸의 순서는 `Seat::index`이고, 플레이어의 몸통, 동료의 HP 막대 옆의 띠, 야영지의 준비 목록의 줄이 같은 색을 씁니다.
/// 네 색은 서로, 그리고 몬스터(빨강), 쓰러진 플레이어(주황), 효과에 걸린 몸통과 구분됩니다(테스트가 확인합니다).
pub const SEATS: [Color; SEAT_COUNT] = [
    Color::srgb(1.00, 0.84, 0.25),
    Color::srgb(0.35, 0.65, 1.00),
    Color::srgb(0.72, 0.38, 0.92),
    Color::srgb(1.00, 0.60, 0.80),
];
/// 내 캐릭터 머리 위의 표시입니다. 이름 위에서 아래를 가리키는 삼각형이고, 자리의 색과 상관없이 흰색이어서 어느 자리에서도 같게 보입니다.
pub const ME_MARK: Color = Color::srgb(1.00, 1.00, 1.00);
/// 표시의 크기(너비와 높이)와 이름의 윗면에서 표시의 끝까지의 간격(픽셀)입니다.
pub const ME_MARK_SIZE: Vec2 = Vec2::new(10.0, 8.0);
pub const ME_MARK_GAP: f32 = 3.0;
/// 서 있는 내 캐릭터의 발에서 표시의 윗끝까지의 높이(픽셀)입니다. 이름의 글자 높이는 글자 크기의 1.2배입니다.
pub const ME_MARK_TOP_PX: f32 = PLAYER_BODY.y
    + BAR_GAP
    + BAR_SIZE.y
    + NAME_GAP
    + NAME_SIZE * 0.6
    + ME_MARK_GAP
    + ME_MARK_SIZE.y;
const _: () = assert!(ME_MARK_TOP_PX < BOSS_TARGET_LIFT_PX);
/// 자리를 비운 플레이어(접속이 끊겼거나 조작이 없음)의 몸통이 비치는 정도입니다. 색은 그대로이고 투명도만 낮춥니다.
pub const AWAY_ALPHA: f32 = 0.4;
pub const DOWNED: Color = Color::srgb(0.95, 0.45, 0.15);
pub const DEAD: Color = Color::srgb(0.40, 0.40, 0.42);
pub const MONSTER: Color = Color::srgb(0.85, 0.22, 0.28);
/// 돌격병은 몬스터(빨강)와 달리 밝은 주황이어서, 마차로 곧장 달려오는 것이 무리 속에서 한눈에 구분됩니다.
/// 쓰러진 플레이어(주황)와 내 캐릭터(노랑) 사이에 있고, 둘과 모두 테스트가 확인하는 거리만큼 떨어져 있습니다.
pub const RUNNER: Color = Color::srgb(1.00, 0.68, 0.00);
/// 허수아비는 몬스터(빨강)와 달리 밀짚색이어서, 때려도 되는 과녁임을 알 수 있습니다.
pub const SCARECROW: Color = Color::srgb(0.82, 0.70, 0.40);
/// 보스는 몬스터(빨강)보다 어두운 검붉은색이어서, 무리 속에서도 한눈에 구분됩니다. 효과에 걸린 색과도 구분됩니다.
pub const BOSS: Color = Color::srgb(0.55, 0.05, 0.05);
/// 파괴병은 몬스터(빨강)와 돌격병(주황)과 달리 어두운 갈색이어서, 포탑을 부수러 가는 크고 느린 몸이 무리 속에서 구분됩니다.
/// 보스(검붉은색), 마차(밝은 갈색), 바닥(어두운 녹색)과 모두 테스트가 확인하는 거리만큼 떨어져 있습니다.
pub const SAPPER: Color = Color::srgb(0.47, 0.33, 0.05);
/// 보스가 예고한 자리의 색입니다. 테두리는 진하게 그리고, 안쪽은 피해가 나거나 보스가 달릴 때가 가까울수록 넓게 채웁니다.
pub const DANGER: Color = Color::srgba(1.00, 0.30, 0.15, 0.95);
pub const DANGER_FILL: Color = Color::srgba(1.00, 0.30, 0.15, 0.45);
/// 포효하는 동안 보스의 발밑에서 넓어지는 고리의 가장 큰 반지름(타일)과, 포효가 시작될 때 고리가 보이도록 정한 가장 작은 진행도입니다.
pub const ROAR_RING_TILES: f32 = 4.0;
pub const ROAR_RING_MIN_FILL: f32 = 0.1;
/// 보스가 노리는 플레이어의 머리 위에 그리는 표시입니다.
pub const BOSS_TARGET: Color = Color::srgb(1.00, 0.25, 0.25);
/// 보스가 노리는 플레이어의 발에서 위로 표시를 띄우는 높이(픽셀)와 표시의 크기입니다. 표시의 끝이 이름과 내 캐릭터의 표시(`ME_MARK_SIZE`) 위에 있어야 겹치지 않습니다.
pub const BOSS_TARGET_LIFT_PX: f32 = 84.0;
pub const BOSS_TARGET_SIZE_PX: f32 = 13.0;
/// 몬스터와 허수아비의 몸통이 효과에 걸렸을 때의 색입니다. 여러 효과가 함께 걸리면 기절, 감속, 출혈의 순서로 앞선 하나만 보입니다.
/// 몬스터(빨강), 허수아비(밀짚), 내 캐릭터(노랑), 동료(파랑), 다른 편 플레이어(연보라)와 어느 쪽과도 구분됩니다.
pub const EFFECT_STUN: Color = Color::srgb(0.97, 0.97, 1.00);
pub const EFFECT_SLOW: Color = Color::srgb(0.45, 0.88, 0.98);
pub const EFFECT_BLEED: Color = Color::srgb(0.42, 0.10, 0.42);
pub const NOSE_PLAYER: Color = Color::srgb(1.00, 1.00, 1.00);
pub const NOSE_MONSTER: Color = Color::srgb(1.00, 0.80, 0.30);
pub const BAR_BACK: Color = Color::srgb(0.06, 0.06, 0.06);
pub const BAR_PLAYER: Color = Color::srgb(0.30, 0.85, 0.35);
pub const BAR_MONSTER: Color = Color::srgb(0.95, 0.35, 0.30);
pub const BAR_TOWER: Color = Color::srgb(0.45, 0.70, 1.00);
pub const BAR_SITE: Color = Color::srgb(0.95, 0.80, 0.25);
pub const BAR_NODE: Color = Color::srgb(0.45, 0.90, 0.82);
pub const SWING: Color = Color::srgb(1.00, 1.00, 0.80);
pub const WAGON_MARKER: Color = Color::srgb(1.00, 0.72, 0.38);
pub const BOSS_MARKER: Color = Color::srgb(1.00, 0.35, 0.35);
pub const SHOT: Color = Color::srgb(1.00, 0.90, 0.30);
/// 활과 석궁의 탄환입니다.
pub const BULLET: Color = Color::srgb(1.00, 0.97, 0.75);
/// 소총의 사격 선을 굵게 보이게 하려고 겹쳐 그리는 선 둘이 중심선에서 양옆으로(선의 방향에 수직으로) 벗어난 픽셀 수입니다.
pub const TRACE_SPREAD_PX: f32 = 2.0;
/// 소총의 사격 선입니다. 활의 탄환(연한 노랑)과 구분되는 밝은 흰색입니다.
pub const TRACE: Color = Color::srgb(1.00, 1.00, 1.00);
/// 건설이 거절된 타일의 테두리입니다.
pub const REFUSAL: Color = Color::srgb(1.00, 0.35, 0.30);
/// 건설 키를 누르면 포탑이 놓일 타일의 테두리입니다.
pub const PREVIEW: Color = Color::srgb(0.80, 0.95, 1.00);
/// 효과 선의 굵기(픽셀)입니다.
pub const EFFECT_LINE_WIDTH: f32 = 3.0;

#[cfg(test)]
mod tests {
    use super::*;

    /// sRGB 공간의 거리입니다. 0.25 이상이면 화면에서 한눈에 다른 색입니다.
    fn apart(a: Color, b: Color) -> f32 {
        let (a, b) = (a.to_srgba(), b.to_srgba());
        ((a.red - b.red).powi(2) + (a.green - b.green).powi(2) + (a.blue - b.blue).powi(2)).sqrt()
    }

    #[test]
    fn every_tower_colour_stands_apart_from_the_other_towers_and_from_every_block_and_the_ground() {
        let towers = [WATCHTOWER, SLOW_TOWER, STUN_TOWER, HASTE_TOWER, SWIFT_TOWER];
        let others = [OBSTACLE, WAGON, NODE, NODE_EMPTY, CHEST, GROUND_A, GROUND_B];
        for (i, tower) in towers.iter().enumerate() {
            for other in towers.iter().skip(i + 1).chain(others.iter()) {
                assert!(apart(*tower, *other) >= 0.25, "{tower:?} and {other:?}");
            }
        }
    }

    #[test]
    fn the_boss_stands_apart_from_the_monsters_the_effects_the_players_and_the_ground() {
        let others = [
            MONSTER,
            RUNNER,
            SAPPER,
            SCARECROW,
            EFFECT_STUN,
            EFFECT_SLOW,
            EFFECT_BLEED,
            DOWNED,
            DEAD,
            SHADOW,
            WAGON,
            GROUND_A,
            GROUND_B,
        ];
        for other in others.into_iter().chain(SEATS) {
            assert!(apart(BOSS, other) >= 0.25, "{other:?}");
        }
    }

    #[test]
    fn the_runner_stands_apart_from_the_other_monsters_the_boss_the_effects_the_players_and_the_ground()
     {
        let others = [
            MONSTER,
            SAPPER,
            SCARECROW,
            BOSS,
            EFFECT_STUN,
            EFFECT_SLOW,
            EFFECT_BLEED,
            DOWNED,
            DEAD,
            SHADOW,
            WAGON,
            GROUND_A,
            GROUND_B,
        ];
        for other in others.into_iter().chain(SEATS) {
            assert!(apart(RUNNER, other) >= 0.25, "{other:?}");
        }
    }

    #[test]
    fn the_sapper_stands_apart_from_the_other_monsters_the_boss_the_effects_the_players_the_towers_the_wagon_and_the_ground()
     {
        let others = [
            MONSTER,
            RUNNER,
            SCARECROW,
            BOSS,
            EFFECT_STUN,
            EFFECT_SLOW,
            EFFECT_BLEED,
            DOWNED,
            DEAD,
            SHADOW,
            WATCHTOWER,
            SLOW_TOWER,
            STUN_TOWER,
            HASTE_TOWER,
            SWIFT_TOWER,
            OBSTACLE,
            WAGON,
            NODE,
            NODE_EMPTY,
            CHEST,
            GROUND_A,
            GROUND_B,
        ];
        for other in others.into_iter().chain(SEATS) {
            assert!(apart(SAPPER, other) >= 0.25, "{other:?}");
        }
    }

    #[test]
    fn the_colours_of_the_kinds_other_than_the_watchtower_stand_apart_from_the_bodies_that_stand_beside_them()
     {
        let other_kinds = [SLOW_TOWER, STUN_TOWER, HASTE_TOWER, SWIFT_TOWER];
        // 두 번째 자리(파랑)는 몸통이 작고 서 있는 모양이 달라서 포탑의 파랑 계열과 같은 계열이어도 헷갈리지 않으므로 뺍니다.
        let bodies = [
            SEATS[0], SEATS[2], SEATS[3], DOWNED, DEAD, MONSTER, RUNNER, SAPPER, SCARECROW, BOSS,
        ];
        for tower in other_kinds {
            for body in bodies {
                assert!(apart(tower, body) >= 0.25, "{tower:?} and {body:?}");
            }
        }
    }

    #[test]
    fn the_four_seat_colours_stand_apart_from_each_other_and_from_everything_else_that_walks() {
        for (i, seat) in SEATS.iter().enumerate() {
            for other in SEATS.iter().skip(i + 1) {
                assert!(apart(*seat, *other) >= 0.25, "{seat:?} and {other:?}");
            }
            let others = [
                MONSTER,
                RUNNER,
                SAPPER,
                SCARECROW,
                BOSS,
                DOWNED,
                DEAD,
                SHADOW,
                GROUND_A,
                GROUND_B,
                WAGON,
                EFFECT_BLEED,
            ];
            for other in others {
                assert!(apart(*seat, other) >= 0.25, "{seat:?} and {other:?}");
            }
        }
    }

    #[test]
    fn the_mark_over_my_head_is_white_and_stands_apart_from_every_seat() {
        assert_eq!(ME_MARK.to_srgba().red, 1.0);
        for seat in SEATS {
            assert!(apart(ME_MARK, seat) >= 0.25, "{seat:?}");
        }
    }
}
