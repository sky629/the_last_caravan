//! 이펙트 그림의 표입니다. `scripts/fx-sheets.mjs`가 만든 파일이므로 손으로 고치지 않습니다.
//! 이펙트를 더하거나 바꾸려면 그 스크립트의 목록을 고치고 다시 실행합니다. 그림 파일(`assets/fx/*.png`)도 그 스크립트가 함께 만듭니다.

use bevy::math::{IVec2, UVec2};

use super::sheet::FxSpec;

const SWORD_SLASH: FxSpec = FxSpec {
    file: "sword_slash.png",
    cell: UVec2::new(128, 102),
    pivot: IVec2::new(44, 72),
    columns: 4,
    frames: 12,
    fps: 15,
    looped: false,
};

const GREAT_SLASH: FxSpec = FxSpec {
    file: "great_slash.png",
    cell: UVec2::new(135, 103),
    pivot: IVec2::new(44, 73),
    columns: 4,
    frames: 12,
    fps: 15,
    looped: false,
};

const THRUST: FxSpec = FxSpec {
    file: "thrust.png",
    cell: UVec2::new(147, 66),
    pivot: IVec2::new(8, 35),
    columns: 3,
    frames: 12,
    fps: 15,
    looped: false,
};

const HIT_SPARK: FxSpec = FxSpec {
    file: "hit_spark.png",
    cell: UVec2::new(119, 71),
    pivot: IVec2::new(34, 36),
    columns: 3,
    frames: 9,
    fps: 15,
    looped: false,
};

const BLOOD_SPARK: FxSpec = FxSpec {
    file: "blood_spark.png",
    cell: UVec2::new(123, 68),
    pivot: IVec2::new(34, 34),
    columns: 3,
    frames: 9,
    fps: 15,
    looped: false,
};

const BLUNT_HIT: FxSpec = FxSpec {
    file: "blunt_hit.png",
    cell: UVec2::new(91, 81),
    pivot: IVec2::new(47, 44),
    columns: 4,
    frames: 15,
    fps: 15,
    looped: false,
};

const ZAP: FxSpec = FxSpec {
    file: "zap.png",
    cell: UVec2::new(129, 104),
    pivot: IVec2::new(75, 52),
    columns: 4,
    frames: 15,
    fps: 15,
    looped: false,
};

const MUZZLE_FLASH: FxSpec = FxSpec {
    file: "muzzle_flash.png",
    cell: UVec2::new(71, 48),
    pivot: IVec2::new(30, 42),
    columns: 4,
    frames: 23,
    fps: 12,
    looped: false,
};

const BULLET_IMPACT: FxSpec = FxSpec {
    file: "bullet_impact.png",
    cell: UVec2::new(112, 64),
    pivot: IVec2::new(80, 49),
    columns: 4,
    frames: 18,
    fps: 12,
    looped: false,
};

const POOF: FxSpec = FxSpec {
    file: "poof.png",
    cell: UVec2::new(91, 76),
    pivot: IVec2::new(43, 65),
    columns: 5,
    frames: 20,
    fps: 12,
    looped: false,
};

const DUST_RING: FxSpec = FxSpec {
    file: "dust_ring.png",
    cell: UVec2::new(136, 41),
    pivot: IVec2::new(69, 27),
    columns: 3,
    frames: 20,
    fps: 12,
    looped: false,
};

const GROUND_SLAM: FxSpec = FxSpec {
    file: "ground_slam.png",
    cell: UVec2::new(244, 172),
    pivot: IVec2::new(122, 129),
    columns: 5,
    frames: 33,
    fps: 10,
    looped: false,
};

const SHOCKWAVE: FxSpec = FxSpec {
    file: "shockwave.png",
    cell: UVec2::new(255, 150),
    pivot: IVec2::new(129, 119),
    columns: 4,
    frames: 24,
    fps: 12,
    looped: false,
};

const PORTAL: FxSpec = FxSpec {
    file: "portal.png",
    cell: UVec2::new(193, 133),
    pivot: IVec2::new(93, 106),
    columns: 6,
    frames: 39,
    fps: 10,
    looped: false,
};

const DARK_BURST: FxSpec = FxSpec {
    file: "dark_burst.png",
    cell: UVec2::new(246, 237),
    pivot: IVec2::new(123, 196),
    columns: 7,
    frames: 39,
    fps: 10,
    looped: false,
};

const WRECK: FxSpec = FxSpec {
    file: "wreck.png",
    cell: UVec2::new(252, 232),
    pivot: IVec2::new(127, 199),
    columns: 5,
    frames: 27,
    fps: 10,
    looped: false,
};

const FIREWORK: FxSpec = FxSpec {
    file: "firework.png",
    cell: UVec2::new(197, 234),
    pivot: IVec2::new(99, 96),
    columns: 7,
    frames: 37,
    fps: 10,
    looped: false,
};

const COLLECT_BURST: FxSpec = FxSpec {
    file: "collect_burst.png",
    cell: UVec2::new(77, 87),
    pivot: IVec2::new(36, 80),
    columns: 5,
    frames: 17,
    fps: 12,
    looped: false,
};

const HEAL_RING: FxSpec = FxSpec {
    file: "heal_ring.png",
    cell: UVec2::new(154, 117),
    pivot: IVec2::new(77, 86),
    columns: 5,
    frames: 30,
    fps: 10,
    looped: false,
};

const STUN_STARS: FxSpec = FxSpec {
    file: "stun_stars.png",
    cell: UVec2::new(51, 39),
    pivot: IVec2::new(25, 55),
    columns: 5,
    frames: 24,
    fps: 12,
    looped: true,
};

const BLESSING: FxSpec = FxSpec {
    file: "blessing.png",
    cell: UVec2::new(52, 126),
    pivot: IVec2::new(26, 108),
    columns: 9,
    frames: 30,
    fps: 10,
    looped: true,
};

/// 이펙트 그림 파일마다 하나씩 있는 이름입니다.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Fx {
    SwordSlash,
    GreatSlash,
    Thrust,
    HitSpark,
    BloodSpark,
    BluntHit,
    Zap,
    MuzzleFlash,
    BulletImpact,
    Poof,
    DustRing,
    GroundSlam,
    Shockwave,
    Portal,
    DarkBurst,
    Wreck,
    Firework,
    CollectBurst,
    HealRing,
    StunStars,
    Blessing,
}

impl Fx {
    pub const ALL: [Fx; 21] = [
        Fx::SwordSlash,
        Fx::GreatSlash,
        Fx::Thrust,
        Fx::HitSpark,
        Fx::BloodSpark,
        Fx::BluntHit,
        Fx::Zap,
        Fx::MuzzleFlash,
        Fx::BulletImpact,
        Fx::Poof,
        Fx::DustRing,
        Fx::GroundSlam,
        Fx::Shockwave,
        Fx::Portal,
        Fx::DarkBurst,
        Fx::Wreck,
        Fx::Firework,
        Fx::CollectBurst,
        Fx::HealRing,
        Fx::StunStars,
        Fx::Blessing,
    ];

    /// `Fx::ALL`에서 이 그림의 자리입니다.
    pub const fn index(self) -> usize {
        self as usize
    }

    pub const fn spec(self) -> &'static FxSpec {
        match self {
            Fx::SwordSlash => &SWORD_SLASH,
            Fx::GreatSlash => &GREAT_SLASH,
            Fx::Thrust => &THRUST,
            Fx::HitSpark => &HIT_SPARK,
            Fx::BloodSpark => &BLOOD_SPARK,
            Fx::BluntHit => &BLUNT_HIT,
            Fx::Zap => &ZAP,
            Fx::MuzzleFlash => &MUZZLE_FLASH,
            Fx::BulletImpact => &BULLET_IMPACT,
            Fx::Poof => &POOF,
            Fx::DustRing => &DUST_RING,
            Fx::GroundSlam => &GROUND_SLAM,
            Fx::Shockwave => &SHOCKWAVE,
            Fx::Portal => &PORTAL,
            Fx::DarkBurst => &DARK_BURST,
            Fx::Wreck => &WRECK,
            Fx::Firework => &FIREWORK,
            Fx::CollectBurst => &COLLECT_BURST,
            Fx::HealRing => &HEAL_RING,
            Fx::StunStars => &STUN_STARS,
            Fx::Blessing => &BLESSING,
        }
    }

    /// 그림 파일의 내용입니다.
    pub fn png(self) -> &'static [u8] {
        match self {
            Fx::SwordSlash => include_bytes!("../../assets/fx/sword_slash.png"),
            Fx::GreatSlash => include_bytes!("../../assets/fx/great_slash.png"),
            Fx::Thrust => include_bytes!("../../assets/fx/thrust.png"),
            Fx::HitSpark => include_bytes!("../../assets/fx/hit_spark.png"),
            Fx::BloodSpark => include_bytes!("../../assets/fx/blood_spark.png"),
            Fx::BluntHit => include_bytes!("../../assets/fx/blunt_hit.png"),
            Fx::Zap => include_bytes!("../../assets/fx/zap.png"),
            Fx::MuzzleFlash => include_bytes!("../../assets/fx/muzzle_flash.png"),
            Fx::BulletImpact => include_bytes!("../../assets/fx/bullet_impact.png"),
            Fx::Poof => include_bytes!("../../assets/fx/poof.png"),
            Fx::DustRing => include_bytes!("../../assets/fx/dust_ring.png"),
            Fx::GroundSlam => include_bytes!("../../assets/fx/ground_slam.png"),
            Fx::Shockwave => include_bytes!("../../assets/fx/shockwave.png"),
            Fx::Portal => include_bytes!("../../assets/fx/portal.png"),
            Fx::DarkBurst => include_bytes!("../../assets/fx/dark_burst.png"),
            Fx::Wreck => include_bytes!("../../assets/fx/wreck.png"),
            Fx::Firework => include_bytes!("../../assets/fx/firework.png"),
            Fx::CollectBurst => include_bytes!("../../assets/fx/collect_burst.png"),
            Fx::HealRing => include_bytes!("../../assets/fx/heal_ring.png"),
            Fx::StunStars => include_bytes!("../../assets/fx/stun_stars.png"),
            Fx::Blessing => include_bytes!("../../assets/fx/blessing.png"),
        }
    }
}
