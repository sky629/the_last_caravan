//! 같은 입력의 열에서 이동 계산(`caravan_rules::advance`)이 PC와 wasm에서 같은 값을 내는지 견주는 프로그램입니다.
//!
//! 서버는 PC의 빌드이고 웹 클라이언트는 wasm의 빌드이며, 클라이언트는 내 캐릭터의 이동을 서버와 같은 `advance`로 예측합니다.
//! 두 빌드가 같은 입력에서 한 비트라도 다른 위치를 내면 예측이 서버와 어긋나므로, 이 프로그램은 같은 입력의 열을 두 빌드에서 돌려서 결과를 하나의 해시로 줄입니다.
//!
//! 입력의 열은 씨앗 하나에서 정해지는 `TICKS` Tick입니다. 걷기, 대각선, 짧은 방향, 달리기와 게이지가 다 떨어짐, 장애물과 마차와 포탑과 상자를 따라 미끄러짐, 밀려남, 쓰러져서 기기,
//! 일하는 중과 사망이 모두 나옵니다. 밀려남, 쓰러짐, 일, 사망, 이동 속도 버프는 서버가 정하는 일이므로 구간이 바뀔 때 상태에 직접 적습니다.
//! 해시에는 Tick마다 위치, 보는 방향, 생명 상태, 게이지의 점수, 하는 일, 버프의 비트가 모두 들어갑니다.
//! 난수는 정수 연산만 쓰고 방향은 정수를 `f32`로 바꾼 값이므로, 입력의 열 자체는 플랫폼마다 달라지지 않습니다.
//!
//! PC에서는 `caravan-parity`가 해시를 출력하고, wasm에서는 `parity_hash`가 해시를 돌려줍니다. `scripts/wasm-parity.sh`가 둘을 실행해서 견줍니다.

use caravan_rules::{
    AimDir, ChestId, Condition, Motion, MotionTuning, MoveDir, NodeId, PlayerInput, Stamina, Tile,
    TileMap, TowerId, Tuning, Vec2, Work, advance,
};

/// 입력의 열을 정하는 씨앗입니다.
const SEED: u64 = 0x1A57_CA2A_2026_1130;

/// 돌리는 Tick의 수입니다. 기본 수치에서 10분입니다.
pub const TICKS: u32 = 12_000;

/// 구간이 이어지는 Tick 수의 범위입니다.
const SEGMENT_TICKS: std::ops::Range<u32> = 10..120;

/// 입력의 열을 돌린 결과입니다. 견주는 것은 `hash`뿐이고, 나머지는 열이 이동의 종류를 골고루 지나갔는지 보여 줍니다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Report {
    pub hash: u64,
    pub ticks: u32,
    /// 이동 키를 눌렀는데 걷는 한 걸음의 절반도 못 간 Tick입니다. 장애물, 마차, 포탑, 상자, 맵의 끝에 막히거나 미끄러진 Tick입니다.
    pub held_back: u32,
    /// 달리느라 게이지가 준 Tick입니다.
    pub sprinted: u32,
    /// 달리려 했지만 게이지가 모자라서 걸은 Tick입니다.
    pub out_of_breath: u32,
    /// 밀려난 Tick입니다.
    pub knocked: u32,
    /// 쓰러져서 기어간 Tick입니다.
    pub crawled: u32,
}

/// 입력의 열을 `TICKS` Tick 돌립니다.
pub fn run() -> Report {
    let tuning = Tuning::default();
    let motion_tuning = tuning.motion();
    let course = Course::of(&tuning);
    let parts = motion_tuning.parts();
    let walk_step = parts.walk_speed / parts.tick_hz as f32;
    let mut rng = Rng(SEED);
    let mut motion = Motion {
        pos: course.spawns[0],
        facing: Vec2::new(0.0, 1.0),
        condition: Condition::Alive {
            stamina: Stamina::from_points(u32::MAX, &motion_tuning),
            work: Work::Free,
            swift: false,
        },
    };
    let mut segment = Segment::still(0);
    let mut hash = FNV_OFFSET;
    let mut report = Report {
        hash,
        ticks: TICKS,
        held_back: 0,
        sprinted: 0,
        out_of_breath: 0,
        knocked: 0,
        crawled: 0,
    };
    for _ in 0..TICKS {
        if segment.ticks_left == 0 {
            segment = Segment::next(&mut rng, &mut motion, &course, &motion_tuning);
        }
        segment.ticks_left -= 1;
        let direction = match segment.drive {
            Drive::Heading(direction) => direction,
            Drive::Toward(target) => target - motion.pos,
            Drive::Still => Vec2::ZERO,
        };
        let input = PlayerInput {
            move_dir: MoveDir::new(direction.x, direction.y),
            aim: if segment.aimed {
                AimDir::new(direction.x, direction.y)
            } else {
                AimDir::default()
            },
            sprint: segment.sprint,
            ..PlayerInput::default()
        };
        let before = motion;
        advance(&mut motion, &input, &course.tiles, &motion_tuning);
        report.count(&before, &motion, &input, walk_step, &motion_tuning);
        mix_motion(&mut hash, &motion);
    }
    report.hash = hash;
    report
}

/// wasm 모듈이 내보내는 함수입니다. node가 이 값을 읽어서 PC가 출력한 해시와 견줍니다.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn parity_hash() -> u64 {
    run().hash
}

impl Report {
    /// `advance` 한 번이 `before`를 `after`로 바꾼 Tick을 종류별로 셉니다.
    fn count(
        &mut self,
        before: &Motion,
        after: &Motion,
        input: &PlayerInput,
        walk_step: f32,
        t: &MotionTuning,
    ) {
        let pressed = input.move_dir.get().length();
        let moved = after.pos.distance(before.pos);
        match (before.condition, after.condition) {
            (
                Condition::Alive {
                    stamina: was, work, ..
                },
                Condition::Alive { stamina: now, .. },
            ) => match work {
                Work::Knocked { ticks_left, .. } if ticks_left > 0 => self.knocked += 1,
                Work::Free => {
                    if now.points() < was.points() {
                        self.sprinted += 1;
                    }
                    if input.sprint && pressed > 0.0 && was.points() < t.parts().refill_ticks {
                        self.out_of_breath += 1;
                    }
                    if pressed >= 0.5 && moved < 0.5 * walk_step * pressed {
                        self.held_back += 1;
                    }
                }
                _ => {}
            },
            (Condition::Downed, _) if pressed > 0.0 => self.crawled += 1,
            _ => {}
        }
    }
}

/// 열이 걷는 맵입니다. 기본 맵의 장애물과 마차와 채집 지점에, 마차 곁의 포탑 넷과 상자 둘을 더합니다.
struct Course {
    tiles: TileMap,
    /// 플레이어가 나타나는 자리와 맵의 네 구석입니다. 구간이 시작될 때 플레이어가 옮겨지는 자리입니다.
    spawns: Vec<Vec2>,
    /// 부딪히러 가는 자리입니다. 장애물, 마차, 포탑의 중심입니다.
    obstacles: Vec<Vec2>,
}

impl Course {
    fn of(tuning: &Tuning) -> Course {
        let map = &tuning.map;
        let nodes: Vec<(NodeId, Tile)> = map
            .nodes
            .iter()
            .zip(1..)
            .map(|(tile, id)| (NodeId(id), *tile))
            .collect();
        let towers = [
            (TowerId(1), Tile::new(29, 31)),
            (TowerId(2), Tile::new(34, 32)),
            (TowerId(3), Tile::new(31, 33)),
            (TowerId(4), Tile::new(32, 30)),
        ];
        let chests: Vec<(ChestId, Tile)> = map
            .chest_sites
            .iter()
            .take(2)
            .zip(1..)
            .map(|(tile, id)| (ChestId(id), *tile))
            .collect();
        let tiles = TileMap::observed(
            (map.width as u16, map.height as u16),
            &map.obstacles,
            map.wagon,
            &nodes,
            &towers,
            &chests,
        );
        let obstacles = map
            .obstacles
            .iter()
            .map(|rect| rect.center())
            .chain([map.wagon.center()])
            .chain(towers.iter().map(|(_, tile)| tile.center()))
            .collect();
        let (right, top) = (map.width - 1.0, map.height - 1.0);
        let spawns = map
            .player_spawns
            .iter()
            .copied()
            .chain([
                Vec2::new(1.0, 1.0),
                Vec2::new(right, 1.0),
                Vec2::new(1.0, top),
                Vec2::new(right, top),
            ])
            .collect();
        Course {
            tiles,
            spawns,
            obstacles,
        }
    }
}

/// 구간 하나 동안 누르는 조작입니다.
struct Segment {
    drive: Drive,
    /// 조준 방향을 주는지입니다. 주지 않으면 보는 방향이 그대로입니다.
    aimed: bool,
    sprint: bool,
    ticks_left: u32,
}

#[derive(Clone, Copy)]
enum Drive {
    /// 정한 방향(길이가 1보다 짧을 수 있습니다)으로 걷습니다.
    Heading(Vec2),
    /// 자리를 향해 걷습니다. 가까워지면 방향이 짧아져서 천천히 걷습니다.
    Toward(Vec2),
    Still,
}

impl Segment {
    fn still(ticks_left: u32) -> Segment {
        Segment {
            drive: Drive::Still,
            aimed: false,
            sprint: false,
            ticks_left,
        }
    }

    /// 다음 구간입니다. 구간이 시작될 때 서버가 정하는 일을 `motion`에 먼저 적습니다.
    fn next(rng: &mut Rng, motion: &mut Motion, course: &Course, t: &MotionTuning) -> Segment {
        settle(rng, motion, t);
        let ticks_left = SEGMENT_TICKS.start + rng.below(SEGMENT_TICKS.end - SEGMENT_TICKS.start);
        let sprint = rng.below(5) < 2;
        let aimed = rng.below(4) != 0;
        let drive = match rng.below(100) {
            0..=24 => Drive::Heading(rng.direction()),
            25..=36 => Drive::Heading(Vec2::new(rng.sign(), rng.sign())),
            37..=44 => {
                let short = rng.direction() * 0.3;
                Drive::Heading(short)
            }
            45..=59 => {
                let obstacle = course.obstacles[rng.below(course.obstacles.len() as u32) as usize];
                let aside = Vec2::new(rng.unit(), rng.unit()) * 1.5;
                Drive::Toward(obstacle + aside)
            }
            60..=67 => Drive::Still,
            68..=79 => {
                knock(rng, motion);
                Drive::Heading(rng.direction())
            }
            80..=86 => {
                motion.condition = Condition::Downed;
                Drive::Heading(rng.direction())
            }
            87..=90 => {
                if let Condition::Alive { work, .. } = &mut motion.condition {
                    *work = Work::Busy;
                }
                Drive::Heading(rng.direction())
            }
            91..=92 => {
                motion.condition = Condition::Dead;
                Drive::Heading(rng.direction())
            }
            _ => {
                motion.pos = course.spawns[rng.below(course.spawns.len() as u32) as usize];
                Drive::Heading(rng.direction())
            }
        };
        Segment {
            drive,
            aimed,
            sprint,
            ticks_left,
        }
    }
}

/// 서버가 정하는 일 가운데 구간 사이에 일어나는 것입니다. 일이 끝나고, 쓰러진 플레이어가 일어나고, 이동 속도 버프가 시작되거나 끝납니다.
fn settle(rng: &mut Rng, motion: &mut Motion, t: &MotionTuning) {
    match &mut motion.condition {
        Condition::Alive { work, swift, .. } => {
            if matches!(work, Work::Busy) {
                *work = Work::Free;
            }
            if rng.below(5) == 0 {
                *swift = !*swift;
            }
        }
        Condition::Downed | Condition::Dead => {
            if rng.below(3) != 0 {
                motion.condition = Condition::Alive {
                    stamina: Stamina::from_points(u32::MAX, t),
                    work: Work::Free,
                    swift: false,
                };
            }
        }
    }
}

/// 살아 있는 플레이어를 보스의 돌진처럼 한 방향으로 Tick마다 밀려나게 합니다.
fn knock(rng: &mut Rng, motion: &mut Motion) {
    let step = rng.direction().normalize_or_zero() * (0.2 + 0.35 * rng.unit().abs());
    if let Condition::Alive { work, .. } = &mut motion.condition {
        *work = Work::Knocked {
            step,
            ticks_left: 4 + rng.below(9),
        };
    }
}

/// 입력의 열을 만드는 난수입니다(SplitMix64). 정수 연산뿐이어서 플랫폼마다 같은 수열을 냅니다.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// 0 이상 `n` 미만입니다.
    fn below(&mut self, n: u32) -> u32 {
        (self.next() >> 32) as u32 % n
    }

    /// -1 이상 1 이하이고 0.001 단위입니다.
    fn unit(&mut self) -> f32 {
        (self.below(2001) as i32 - 1000) as f32 / 1000.0
    }

    /// -1이나 1입니다.
    fn sign(&mut self) -> f32 {
        if self.below(2) == 0 { -1.0 } else { 1.0 }
    }

    /// 길이가 1보다 길 수 있는 방향입니다. 길이가 1을 넘으면 `MoveDir`이 1로 줄입니다.
    fn direction(&mut self) -> Vec2 {
        Vec2::new(self.unit(), self.unit()) * 1.2
    }
}

const FNV_OFFSET: u64 = 0xCBF2_9CE4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01B3;

/// 해시에 32비트 값 하나를 섞습니다(FNV-1a).
fn mix(hash: &mut u64, word: u32) {
    for byte in word.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

/// 이동을 정하는 상태의 모든 비트를 해시에 섞습니다.
fn mix_motion(hash: &mut u64, motion: &Motion) {
    for value in [motion.pos.x, motion.pos.y, motion.facing.x, motion.facing.y] {
        mix(hash, value.to_bits());
    }
    match motion.condition {
        Condition::Alive {
            stamina,
            work,
            swift,
        } => {
            mix(hash, 0);
            mix(hash, stamina.points());
            mix(hash, u32::from(swift));
            match work {
                Work::Free => mix(hash, 0),
                Work::Busy => mix(hash, 1),
                Work::Knocked { step, ticks_left } => {
                    mix(hash, 2);
                    mix(hash, step.x.to_bits());
                    mix(hash, step.y.to_bits());
                    mix(hash, ticks_left);
                }
            }
        }
        Condition::Downed => mix(hash, 1),
        Condition::Dead => mix(hash, 2),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_run_gives_the_same_hash() {
        assert_eq!(run(), run());
    }

    fn hash_of(motion: &Motion) -> u64 {
        let mut hash = FNV_OFFSET;
        mix_motion(&mut hash, motion);
        hash
    }

    #[test]
    fn the_hash_follows_every_bit_of_the_position_and_every_part_of_the_state() {
        let t = Tuning::default().motion();
        let alive = |points, work, swift| Condition::Alive {
            stamina: Stamina::from_points(points, &t),
            work,
            swift,
        };
        let base = Motion {
            pos: Vec2::new(1.0, 2.0),
            facing: Vec2::new(0.0, 1.0),
            condition: alive(1000, Work::Free, false),
        };
        let next_bit = |value: f32| f32::from_bits(value.to_bits() + 1);
        let knocked =
            |step: Vec2, ticks_left| alive(1000, Work::Knocked { step, ticks_left }, false);
        let step = Vec2::new(0.25, -0.5);
        let variants = [
            base,
            Motion {
                pos: Vec2::new(next_bit(1.0), 2.0),
                ..base
            },
            Motion {
                pos: Vec2::new(1.0, next_bit(2.0)),
                ..base
            },
            Motion {
                facing: Vec2::new(next_bit(0.0), 1.0),
                ..base
            },
            Motion {
                facing: Vec2::new(0.0, next_bit(1.0)),
                ..base
            },
            Motion {
                condition: alive(999, Work::Free, false),
                ..base
            },
            Motion {
                condition: alive(1000, Work::Busy, false),
                ..base
            },
            Motion {
                condition: alive(1000, Work::Free, true),
                ..base
            },
            Motion {
                condition: knocked(step, 5),
                ..base
            },
            Motion {
                condition: knocked(step, 4),
                ..base
            },
            Motion {
                condition: knocked(Vec2::new(next_bit(0.25), -0.5), 5),
                ..base
            },
            Motion {
                condition: knocked(Vec2::new(0.25, next_bit(-0.5)), 5),
                ..base
            },
            Motion {
                condition: Condition::Downed,
                ..base
            },
            Motion {
                condition: Condition::Dead,
                ..base
            },
        ];
        let hashes: std::collections::BTreeSet<u64> = variants.iter().map(hash_of).collect();
        assert_eq!(hashes.len(), variants.len(), "two states share a hash");
    }

    #[test]
    fn the_run_walks_blocked_sprints_out_of_breath_gets_knocked_and_crawls() {
        let report = run();
        assert_eq!(report.ticks, TICKS);
        for (what, ticks) in [
            ("held back", report.held_back),
            ("sprinted", report.sprinted),
            ("out of breath", report.out_of_breath),
            ("knocked", report.knocked),
            ("crawled", report.crawled),
        ] {
            assert!(ticks >= 100, "{what} in only {ticks} of {TICKS} ticks");
        }
    }
}
