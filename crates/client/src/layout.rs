//! HUD의 크기와 자리를 정하는 수치입니다. 길이의 단위는 화면 픽셀입니다.
//!
//! ```text
//!   ┌ 위쪽 줄 ──────────────────────────────────────────────────────────┐
//!   │ [왼쪽: 내 막대, 마차, 동료]  [가운데: 보스 HP, 할 일 한 줄]  [오른쪽: 날, 시간, 자원, 야영지] │
//!   │                                                                    │
//!   │ 무대 ─ 위쪽 줄의 아래에서 조작 바의 위까지. 크게 뜨는 안내와 결과 화면과 창(조작법, 나가기)이 놓입니다 │
//!   │                                                                    │
//!   │ 아래 가운데: 출혈 시간, 거절 이유, 진행 막대                                      │
//!   ├ 조작 바 (칸 열 개, 칸마다 폭이 고정) ─────────────────────────────────┤
//!   └ 상태 줄: 접속 상태와 방 코드, H와 Esc의 안내 ──────────────────────────┘
//! ```
//!
//! 위쪽은 가로 한 줄(flex)이어서 왼쪽, 가운데, 오른쪽이 서로 겹치지 않고, 가운데가 남은 폭만 씁니다.
//! 무대는 왼쪽의 막대 셋과 가운데의 보스 막대와 할 일 한 줄의 아래에서 시작하고 조작 바 위에서 끝나므로,
//! 무대에 놓이는 것은 그것들과도 조작 바와도 겹치지 않습니다. 오른쪽 덩어리는 무대의 위쪽에 걸치지만, 줄의 폭이 `RIGHT_LINE_WIDTH`를 넘지 않고
//! (더 긴 문구는 줄을 바꿉니다) 무대의 가운데에 뜨는 창이 그 폭의 바깥에 놓이므로 창과 겹치지 않습니다.
//! 입장한 사람이 늘수록 길어지는 동료의 막대와 야영지의 준비 목록은 이 약속에 들지 않습니다.
//! 글자 크기는 모두 갈무리(GalmuriMono9)의 도트가 고르게 그려지는 9의 배수이고, 줄 높이는 글자 크기의 1.2배입니다(`LINE`).
//! 아래 테스트가 1280×720과 960×540에서 이 수치들이 서로 겹치지 않고 화면 안에 있는지 셈으로 확인합니다.

use caravan_client_core::SLOT_CELLS;

/// 글자 크기입니다. 영문자 한 글자의 폭은 크기의 절반이고, 한글은 크기와 같습니다.
pub const SMALL: f32 = 18.0;
pub const MEDIUM: f32 = 27.0;
pub const LARGE: f32 = 36.0;
pub const HUGE: f32 = 45.0;

/// 줄 높이는 글자 크기의 이 배수입니다. Bevy가 `LineHeight`를 따로 정하지 않았을 때 쓰는 값과 같고, 글자 노드에 이 값을 직접 정합니다.
pub const LINE: f32 = 1.2;

/// 글자 크기가 `size`일 때 한 줄의 높이입니다.
pub const fn line(size: f32) -> f32 {
    size * LINE
}

/// 글자 크기가 `size`일 때 글꼴의 칸 `count`개의 폭입니다. 영문자는 한 칸, 한글은 두 칸입니다.
pub const fn cells(count: usize, size: f32) -> f32 {
    count as f32 * size / 2.0
}

pub const METER_WIDTH: f32 = 260.0;
pub const METER_HEIGHT: f32 = line(SMALL) + 4.0;
pub const METER_GAP: f32 = 4.0;
/// 막대 왼쪽 끝에 세우는 자리의 색의 띠의 폭입니다.
pub const SEAT_CHIP_WIDTH: f32 = 6.0;
/// 오른쪽 덩어리의 줄이 가질 수 있는 가장 큰 폭입니다. 가장 넓은 줄은 낮밤의 줄(`NIGHT 3 / 3`, 27픽셀 글자 열한 칸)이고,
/// 그보다 긴 문구(가득 찬 자원을 가져가라는 안내, 야영지의 출발까지 남은 시간)는 이 폭에서 줄을 바꿉니다.
pub const RIGHT_LINE_WIDTH: f32 = cells(11, MEDIUM);
pub const ACTION_WIDTH: f32 = 380.0;
/// 보스의 HP 막대의 가장 큰 폭입니다. 가운데에 남은 폭이 이보다 좁으면 남은 폭에 맞춥니다.
pub const BOSS_WIDTH: f32 = 380.0;

/// 위쪽 줄의 안쪽 여백과 세 덩어리 사이의 간격입니다.
pub const TOP_PAD: f32 = 10.0;
pub const TOP_PAD_LEFT: f32 = 10.0;
pub const TOP_PAD_RIGHT: f32 = 16.0;
pub const TOP_GAP: f32 = 12.0;

/// 조작 바의 칸 안쪽 여백(좌우, 위아래)과 칸 사이의 간격, 화면의 좌우 가장자리에서 남기는 여백입니다.
pub const BAR_PAD_X: f32 = 4.0;
pub const BAR_PAD_Y: f32 = 4.0;
pub const BAR_GAP: f32 = 3.0;
pub const BAR_MARGIN: f32 = 6.0;
/// 칸은 키와 하는 일의 두 줄입니다.
pub const BAR_HEIGHT: f32 = 2.0 * line(SMALL) + 2.0 * BAR_PAD_Y;
/// 화면 아래에서 조작 바까지, 상태 줄까지의 거리입니다. 상태 줄은 한 줄이고 조작 바 아래에 있습니다.
pub const BAR_BOTTOM: f32 = 30.0;
pub const STATUS_BOTTOM: f32 = 4.0;
/// 위쪽 왼쪽 덩어리에 늘 있는 막대 셋(내 HP, 기력, 마차)의 아래 끝이고, 동료의 막대는 이 아래에 입장한 사람 수만큼 붙습니다.
/// 막대 사이의 간격 둘과, 동료의 막대를 담는 상자(비어 있어도 간격이 붙습니다) 앞의 간격 하나를 더합니다.
const TOP_LEFT_BOTTOM: f32 = TOP_PAD + 3.0 * METER_HEIGHT + 3.0 * METER_GAP;
/// 위쪽 가운데 덩어리의 가장 아래 끝입니다. 보스 HP 막대 아래에 할 일 한 줄이 한 줄로 놓일 때입니다.
const TOP_MIDDLE_BOTTOM: f32 = TOP_PAD + METER_HEIGHT + WINDOW_GAP + line(MEDIUM) + WINDOW_GAP;
/// 화면 위에서 무대의 위 끝까지의 거리입니다. 왼쪽의 막대 셋과 가운데의 보스 막대와 할 일 한 줄이 끝난 자리입니다.
/// 오른쪽 덩어리는 이보다 아래까지 내려오지만 폭이 `RIGHT_LINE_WIDTH` 이하이므로 무대 가운데의 창과 옆으로 겹치지 않습니다.
pub const STAGE_TOP: f32 = if TOP_LEFT_BOTTOM > TOP_MIDDLE_BOTTOM {
    TOP_LEFT_BOTTOM
} else {
    TOP_MIDDLE_BOTTOM
};
/// 화면 아래에서 무대의 아래 끝까지의 거리입니다. 조작 바의 윗면보다 위에 있어서, 무대와 아래 가운데의 안내는 조작 바와 겹치지 않습니다.
pub const STAGE_BOTTOM: f32 = 90.0;

/// 조작 바 칸의 폭입니다. 칸 안의 글자가 가장 길 때(`SLOT_CELLS`)에 맞추어 고정하므로, 글자가 바뀌어도 바가 움직이지 않습니다.
pub const fn slot_width(slot: usize) -> f32 {
    cells(SLOT_CELLS[slot], SMALL) + 2.0 * BAR_PAD_X
}

/// 칸을 모두 놓은 조작 바의 폭입니다.
#[cfg(test)]
const fn bar_width() -> f32 {
    let mut width = BAR_GAP * (SLOT_CELLS.len() - 1) as f32;
    let mut slot = 0;
    while slot < SLOT_CELLS.len() {
        width += slot_width(slot);
        slot += 1;
    }
    width
}

/// 조작법 창과 결과 화면과 나가기 확인 창의 안쪽 여백입니다.
pub const WINDOW_PAD_X: f32 = 28.0;
pub const WINDOW_PAD_Y: f32 = 20.0;
pub const WINDOW_GAP: f32 = 12.0;
/// 조작법 창에서 키의 열과 하는 일의 열 사이의 간격입니다.
pub const HELP_COLUMN_GAP: f32 = 24.0;
pub const RESULT_PAD_X: f32 = 36.0;
pub const RESULT_GAP: f32 = 10.0;
pub const LEAVE_PAD_X: f32 = 48.0;
pub const LEAVE_PAD_Y: f32 = 28.0;
pub const LEAVE_GAP: f32 = 16.0;

#[cfg(test)]
mod tests {
    use caravan_client_core::{Goal, Hud, Invite, InviteKind, Lang, Phrase};
    use caravan_protocol::{WireBuffs, WireLife, WireNightStep, WireOutcome, WirePhase};

    use super::*;
    use crate::config;
    use crate::testing::{
        YOU, alive_player, deliver_report, deliver_roster, empty_frame, joined_flow,
    };

    /// 화면에 놓이는 것의 사각형입니다. 화면의 왼쪽 위가 원점이고 단위는 픽셀입니다.
    #[derive(Clone, Copy, Debug)]
    struct Area {
        left: f32,
        top: f32,
        right: f32,
        bottom: f32,
    }

    impl Area {
        fn overlaps(self, other: Area) -> bool {
            self.left < other.right
                && other.left < self.right
                && self.top < other.bottom
                && other.top < self.bottom
        }
    }

    /// 검사하는 두 창의 크기입니다. 뒤의 것은 웹의 좁은 창입니다.
    const WINDOWS: [(f32, f32); 2] = [(1280.0, 720.0), (960.0, 540.0)];
    const LANGS: [Lang; 2] = [Lang::Ko, Lang::En];
    const INVITE: Invite = Invite {
        kind: InviteKind::Code,
        copied: false,
    };

    /// 글자 한 줄의 폭입니다.
    fn text_width(text: &str, size: f32) -> f32 {
        cells(caravan_client_core::display_width(text), size)
    }

    #[test]
    fn the_whole_bar_with_every_slot_at_its_widest_fits_the_narrow_window_with_its_margins() {
        for (width, _) in WINDOWS {
            assert!(
                bar_width() + 2.0 * BAR_MARGIN <= width,
                "the bar is {} wide in a window {width} wide",
                bar_width()
            );
        }
    }

    #[test]
    fn the_bar_the_status_line_and_the_stage_sit_one_above_the_other_without_touching() {
        let status_top = STATUS_BOTTOM + line(SMALL);
        assert!(status_top <= BAR_BOTTOM, "the status line is under the bar");
        let bar_top = BAR_BOTTOM + BAR_HEIGHT;
        assert!(bar_top <= STAGE_BOTTOM, "the stage ends above the bar");
        for (_, height) in WINDOWS {
            assert!(
                height - STAGE_BOTTOM - STAGE_TOP > 0.0,
                "a stage is left in a window {height} high"
            );
        }
    }

    /// 글자를 띄어쓰기에서만 줄을 바꾸는 규칙으로 `width` 안에 넣었을 때 줄마다의 폭입니다. 낱말 하나가 `width`보다 길면 그 낱말이 줄 하나를 차지합니다.
    /// 한국어는 낱말 사이에서도 줄을 바꿀 수 있어서 실제 줄 수가 이보다 적을 수 있으므로, 줄 수의 위쪽 한계입니다.
    fn wrapped_widths(text: &str, size: f32, width: f32) -> Vec<f32> {
        let space = cells(1, size);
        let mut lines = vec![0.0_f32];
        let mut first_in_line = true;
        for word in text.split(' ') {
            let word_width = text_width(word, size);
            let line = lines.last_mut().expect("a line is always open");
            let joined = if first_in_line {
                word_width
            } else {
                *line + space + word_width
            };
            if first_in_line || joined <= width {
                *line = joined;
                first_in_line = false;
            } else {
                lines.push(word_width);
            }
        }
        lines
    }

    /// 위쪽 가운데의 폭에서 할 일 한 줄이 줄을 바꾼 줄 수의 위쪽 한계입니다.
    fn goal_lines(text: &str, middle: f32) -> usize {
        wrapped_widths(text, MEDIUM, middle - 2.0 * WINDOW_GAP).len()
    }

    #[test]
    fn the_goal_line_ends_above_the_stage_in_the_narrow_window_even_beside_the_widest_right_column()
    {
        let (width, _) = WINDOWS[1];
        let in_the_camp = width
            - TOP_PAD_LEFT
            - METER_WIDTH
            - 2.0 * TOP_GAP
            - widest_right_column()
            - TOP_PAD_RIGHT;
        let on_an_expedition = width
            - TOP_PAD_LEFT
            - METER_WIDTH
            - 2.0 * TOP_GAP
            - widest_expedition_right_column()
            - TOP_PAD_RIGHT;
        for lang in LANGS {
            for (goal, middle, boss_bar) in [
                (Goal::Camp, in_the_camp, 0.0),
                (Goal::Day, on_an_expedition, 0.0),
                (Goal::Night, on_an_expedition, 0.0),
                (Goal::Boss, on_an_expedition, METER_HEIGHT + WINDOW_GAP),
            ] {
                let text = lang.say(&Phrase::Goal(goal));
                let bottom = TOP_PAD
                    + boss_bar
                    + goal_lines(&text, middle) as f32 * line(MEDIUM)
                    + WINDOW_GAP;
                assert!(
                    bottom <= STAGE_TOP,
                    "{lang:?} {goal:?}: the goal line ends at {bottom}, the stage starts at {STAGE_TOP}"
                );
            }
        }
    }

    #[test]
    fn the_text_sizes_are_multiples_of_nine_so_the_pixel_font_draws_evenly() {
        for size in [SMALL, MEDIUM, LARGE, HUGE, config::WAGON_MARKER_SIZE] {
            assert_eq!(size % 9.0, 0.0, "{size}");
        }
    }

    /// 막대에 쓰는 문구의 가장 큰 값입니다. HP와 수는 네 자리이고 플레이어 번호는 두 자리입니다.
    const BIGGEST: u32 = 9999;
    const BIGGEST_PLAYER: u32 = 99;

    /// 폭이 `METER_WIDTH`인 막대의 문구입니다. 내 막대, 기력, 마차, 동료의 막대에 쓰는 모든 종류이고, 값은 가장 큰 쪽입니다.
    fn phrases_of_the_narrow_meters() -> Vec<Phrase> {
        let id = BIGGEST_PLAYER;
        vec![
            Phrase::You {
                hp: BIGGEST,
                max_hp: BIGGEST,
            },
            Phrase::YouDowned,
            Phrase::YouDead,
            Phrase::Stamina,
            Phrase::Wagon {
                hp: BIGGEST,
                max_hp: BIGGEST,
            },
            Phrase::AllyHp {
                id,
                hp: BIGGEST,
                max_hp: BIGGEST,
            },
            Phrase::AllyReviving { id, percent: 100 },
            Phrase::AllyDowned { id, secs: 99 },
            Phrase::AllyDead { id },
        ]
    }

    /// 폭이 `ACTION_WIDTH`와 `BOSS_WIDTH`인 막대의 문구입니다. 하고 있는 일의 진행 막대와 보스의 막대에 쓰는 모든 종류이고, 값은 가장 큰 쪽입니다.
    fn phrases_of_the_wide_meters() -> Vec<Phrase> {
        vec![
            Phrase::BossHp {
                hp: BIGGEST,
                max_hp: BIGGEST,
            },
            Phrase::Reviving {
                target: BIGGEST_PLAYER,
            },
            Phrase::RepairingWagon {
                hp: BIGGEST,
                max_hp: BIGGEST,
            },
            Phrase::RepairingTower {
                hp: BIGGEST,
                max_hp: BIGGEST,
            },
            Phrase::Gathering {
                amount: BIGGEST,
                total: BIGGEST,
            },
            Phrase::BuildingTower,
            Phrase::OpeningChest,
            Phrase::BeingRevived,
        ]
    }

    #[test]
    fn a_meter_holds_its_widest_label_between_the_seat_stripes_in_both_languages() {
        assert!(METER_HEIGHT >= line(SMALL), "the label fits in the meter");
        for lang in LANGS {
            for (phrases, meter) in [
                (phrases_of_the_narrow_meters(), METER_WIDTH),
                (phrases_of_the_wide_meters(), ACTION_WIDTH.min(BOSS_WIDTH)),
            ] {
                for phrase in phrases {
                    let label = lang.say(&phrase);
                    let width = text_width(&label, SMALL) + 2.0 * SEAT_CHIP_WIDTH;
                    assert!(
                        width <= meter,
                        "{lang:?} {label:?} is {width} wide in a meter {meter} wide"
                    );
                }
            }
        }
    }

    /// 입장을 마친 방에 이름 `names`의 플레이어가 야영지에서 모두 자리에 있을 때의 HUD입니다.
    fn camp_hud(lang: Lang, names: &[&str]) -> Hud {
        let mut flow = joined_flow();
        let members: Vec<(u32, &str)> = names
            .iter()
            .enumerate()
            .map(|(index, name)| (YOU + index as u32, *name))
            .collect();
        deliver_roster(&mut flow, &members);
        let mut frame = empty_frame(WirePhase::Camp {
            ready: members.iter().map(|(id, _)| *id).collect(),
            starting_in: Some(3.0),
            struck: vec![],
        });
        frame.players = members.iter().map(|(id, _)| alive_player(*id)).collect();
        Hud::of(flow.0.session().unwrap(), Some(&frame), INVITE, lang)
    }

    /// 오른쪽 덩어리가 가장 넓을 때의 폭입니다. 야영지에서 이름이 열두 글자인 플레이어 넷이 모두 준비했을 때입니다.
    fn widest_right_column() -> f32 {
        let korean = "가나다라마바사아자차카타";
        let english = "ABCDEFGHIJKL";
        let mut widest: f32 = 0.0;
        for (lang, name) in [(Lang::Ko, korean), (Lang::En, english)] {
            let hud = camp_hud(lang, &[name; 4]);
            let camp = hud.camp.as_ref().expect("the camp panel");
            let rows = camp.rows.iter().map(|row| text_width(&row.text, SMALL));
            let lines = [
                text_width(&camp.room_line, SMALL),
                text_width(camp.countdown.as_deref().unwrap_or(""), MEDIUM),
                text_width(hud.day.as_deref().unwrap_or(""), MEDIUM),
            ];
            widest = rows.chain(lines).fold(widest, f32::max);
        }
        widest
    }

    #[test]
    fn the_middle_of_the_top_row_keeps_a_usable_width_beside_the_widest_camp_list() {
        let right = widest_right_column();
        for (width, _) in WINDOWS {
            let middle =
                width - TOP_PAD_LEFT - METER_WIDTH - TOP_GAP - TOP_GAP - right - TOP_PAD_RIGHT;
            // 할 일 한 줄은 가운데의 폭에서 줄을 바꿉니다. 한 줄에 적어도 열 칸(27픽셀 글자로 135픽셀)은 들어가야 읽을 수 있습니다.
            assert!(
                middle >= cells(10, MEDIUM) + 2.0 * WINDOW_GAP,
                "the middle is {middle} wide in a window {width} wide, the camp list is {right}"
            );
        }
    }

    /// 오른쪽 덩어리의 줄이 놓이는 폭입니다. `RIGHT_LINE_WIDTH`보다 긴 줄은 그 폭에서 줄을 바꾸므로, 줄을 바꾼 줄 가운데 가장 넓은 것의 폭입니다.
    /// 낱말 하나가 `RIGHT_LINE_WIDTH`보다 길면 줄을 바꿔도 줄어들지 않으므로 그 폭을 그대로 돌려주고, 이 값이 `RIGHT_LINE_WIDTH`를 넘는지 테스트가 봅니다.
    fn right_line_width(text: &str, size: f32) -> f32 {
        wrapped_widths(text, size, RIGHT_LINE_WIDTH)
            .into_iter()
            .fold(0.0, f32::max)
    }

    /// 원정 중에 오른쪽 덩어리에 들어가는 줄들입니다. 마지막 밤의 보스전에서 보관함이 가득 차고, 자원을 상한까지 들고, 버프를 둘 다 받았을 때입니다.
    fn expedition_right_lines(lang: Lang) -> Vec<(String, f32)> {
        let flow = joined_flow();
        let capacity = caravan_rules::Tuning::default().resources.carry_capacity;
        let mut frame = empty_frame(WirePhase::Night {
            day: 3,
            wave_count: 3,
            step: WireNightStep::Fighting { wave: 3 },
        });
        let mut me = alive_player(YOU);
        if let WireLife::Alive { carried, buffs, .. } = &mut me.life {
            *carried = capacity;
            *buffs = WireBuffs {
                haste: true,
                swift: true,
            };
        }
        frame.players = vec![me];
        frame.stash = 1000;
        let hud = Hud::of(flow.0.session().unwrap(), Some(&frame), INVITE, lang);
        [
            (&hud.day, MEDIUM),
            (&hud.timer, SMALL),
            (&hud.expedition, SMALL),
            (&hud.stash, SMALL),
            (&hud.carry, SMALL),
            (&hud.buffs, SMALL),
        ]
        .into_iter()
        .map(|(text, size)| (text.clone().unwrap_or_default(), size))
        .collect()
    }

    /// 야영지에서 오른쪽 덩어리 아래에 놓이는 시작까지 남은 시간입니다.
    fn camp_countdown(lang: Lang) -> (String, f32) {
        let hud = camp_hud(lang, &["KANG"]);
        let camp = hud.camp.expect("the camp panel");
        (camp.countdown.expect("everyone is ready"), MEDIUM)
    }

    /// 원정 중에 오른쪽 덩어리가 가장 넓을 때의 폭입니다. 줄을 바꾸는 줄은 바꾼 뒤의 폭입니다.
    fn widest_expedition_right_column() -> f32 {
        LANGS
            .into_iter()
            .flat_map(expedition_right_lines)
            .map(|(text, size)| right_line_width(&text, size))
            .fold(0.0, f32::max)
    }

    #[test]
    fn the_middle_of_the_top_row_holds_the_boss_bar_at_full_width_while_the_boss_is_out() {
        let widest = widest_expedition_right_column();
        let (width, _) = WINDOWS[1];
        let middle = width - TOP_PAD_LEFT - METER_WIDTH - 2.0 * TOP_GAP - widest - TOP_PAD_RIGHT;
        assert!(
            middle >= BOSS_WIDTH,
            "{middle} is left in the middle, the right column is {widest}"
        );
    }

    /// 조작법 창이 `window`(너비, 높이)의 무대 가운데에 놓이는 사각형입니다.
    fn help_window(lang: Lang, (window_width, window_height): (f32, f32)) -> Area {
        let mut flow = joined_flow();
        flow.0.toggle_help();
        let hud = Hud::of(flow.0.session().unwrap(), None, INVITE, lang);
        let help = hud.help.expect("the window is open");
        let keys = help
            .rows
            .iter()
            .map(|row| text_width(&row.keys, SMALL))
            .fold(0.0, f32::max);
        let what = help
            .rows
            .iter()
            .map(|row| text_width(&row.what, SMALL))
            .fold(0.0, f32::max);
        let width = 2.0 * WINDOW_PAD_X + keys + HELP_COLUMN_GAP + what;
        let height = 2.0 * WINDOW_PAD_Y + help.rows.len() as f32 * line(SMALL);
        let top = STAGE_TOP + (window_height - STAGE_BOTTOM - STAGE_TOP - height) / 2.0;
        let left = (window_width - width) / 2.0;
        Area {
            left,
            top,
            right: left + width,
            bottom: top + height,
        }
    }

    #[test]
    fn the_help_window_fits_between_the_top_row_and_the_bar_in_both_languages_and_both_windows() {
        for lang in LANGS {
            for window in WINDOWS {
                let (window_width, window_height) = window;
                let area = help_window(lang, window);
                assert!(
                    area.right - area.left <= window_width,
                    "{lang:?}: {area:?} in {window_width}"
                );
                assert!(
                    area.bottom - area.top <= window_height - STAGE_BOTTOM - STAGE_TOP,
                    "{lang:?}: {area:?} in the stage of a window {window_height} high"
                );
                // 창은 무대의 가운데에 놓입니다. 왼쪽의 막대 셋, 가운데의 보스 막대와 할 일 한 줄과 겹치지 않아야 합니다.
                let meters = Area {
                    left: TOP_PAD_LEFT,
                    top: TOP_PAD,
                    right: TOP_PAD_LEFT + METER_WIDTH,
                    bottom: TOP_LEFT_BOTTOM,
                };
                let middle = Area {
                    left: 0.0,
                    top: TOP_PAD,
                    right: window_width,
                    bottom: TOP_MIDDLE_BOTTOM,
                };
                assert!(
                    !area.overlaps(meters),
                    "{lang:?}: the help window {area:?} covers the meters {meters:?} in {window_width}x{window_height}"
                );
                assert!(
                    !area.overlaps(middle),
                    "{lang:?}: the help window {area:?} covers the boss bar and the goal line {middle:?} in {window_width}x{window_height}"
                );
            }
        }
    }

    #[test]
    fn every_line_of_the_right_column_wraps_into_its_line_width_in_both_languages() {
        let camp = LANGS.map(camp_countdown);
        let lines = LANGS
            .into_iter()
            .flat_map(expedition_right_lines)
            .chain(camp);
        for (text, size) in lines {
            let widest = right_line_width(&text, size);
            assert!(
                widest <= RIGHT_LINE_WIDTH,
                "{text:?} is {widest} wide after wrapping, the line width is {RIGHT_LINE_WIDTH}"
            );
        }
    }

    #[test]
    fn the_help_window_stays_clear_of_the_right_column_while_a_full_load_and_the_countdown_are_shown()
     {
        for lang in LANGS {
            let widest = expedition_right_lines(lang)
                .into_iter()
                .chain([camp_countdown(lang)])
                .map(|(text, size)| right_line_width(&text, size))
                .fold(0.0, f32::max);
            for window in WINDOWS {
                let area = help_window(lang, window);
                let column_left = window.0 - TOP_PAD_RIGHT - widest;
                assert!(
                    area.right <= column_left,
                    "{lang:?}: the help window ends at {} and the right column starts at {column_left} in a window {} wide",
                    area.right,
                    window.0
                );
            }
        }
    }

    #[test]
    fn the_full_load_line_and_the_english_countdown_are_longer_than_a_line_so_they_do_wrap() {
        for lang in LANGS {
            let (full, _) = expedition_right_lines(lang)
                .into_iter()
                .nth(4)
                .expect("the carry line");
            assert!(text_width(&full, SMALL) > RIGHT_LINE_WIDTH, "{full:?}");
        }
        let (countdown, _) = camp_countdown(Lang::En);
        assert!(
            text_width(&countdown, MEDIUM) > RIGHT_LINE_WIDTH,
            "{countdown:?}"
        );
    }

    #[test]
    fn the_result_screen_and_the_leave_window_fit_between_the_top_row_and_the_bar() {
        let table_rows = 1 + 4;
        let result_height = 2.0 * WINDOW_PAD_Y
            + line(HUGE)
            + line(MEDIUM)
            + table_rows as f32 * line(SMALL)
            + line(MEDIUM)
            + line(SMALL)
            + 4.0 * RESULT_GAP;
        let leave_height = 2.0 * LEAVE_PAD_Y + line(LARGE) + LEAVE_GAP + line(MEDIUM);
        for (_, window_height) in WINDOWS {
            let stage = window_height - STAGE_BOTTOM - STAGE_TOP;
            assert!(result_height <= stage, "{result_height}");
            assert!(leave_height <= stage, "{leave_height}");
        }
    }

    #[test]
    fn the_result_table_with_four_players_of_twelve_letters_fits_the_narrow_window() {
        let mut flow = joined_flow();
        let names = [
            ("가나다라마바사아자차카타", Lang::Ko),
            ("ABCDEFGHIJKL", Lang::En),
        ];
        for (name, lang) in names {
            deliver_report(&mut flow, &[name; 4]);
            let mut frame = empty_frame(WirePhase::Debrief {
                outcome: WireOutcome::Victory,
                secs_left: 30.0,
                confirmed: vec![],
            });
            frame.players = (YOU..YOU + 4).map(alive_player).collect();
            let hud = Hud::of(flow.0.session().unwrap(), Some(&frame), INVITE, lang);
            let panel = hud.debrief.expect("the result screen");
            assert_eq!(panel.table.len(), 5, "a head line and four players");
            let table = panel
                .table
                .iter()
                .map(|line| text_width(line, SMALL))
                .fold(0.0, f32::max);
            let summary = text_width(panel.summary.as_deref().unwrap_or(""), MEDIUM);
            let title = text_width(&panel.title, HUGE);
            let width = 2.0 * RESULT_PAD_X + table.max(summary).max(title);
            assert!(width <= WINDOWS[1].0, "{lang:?}: {width}");
        }
    }

    #[test]
    fn the_edge_marker_for_the_wagon_and_the_boss_stays_above_the_bar() {
        let (_, height) = WINDOWS[1];
        let screen_per_world = height / config::VIEW_HEIGHT_PX;
        let centre_from_bottom = config::WAGON_MARKER_INSET_PX * screen_per_world;
        let lowest = centre_from_bottom - line(config::WAGON_MARKER_SIZE) / 2.0;
        assert!(
            lowest >= STAGE_BOTTOM,
            "the marker reaches down to {lowest}, the stage ends at {STAGE_BOTTOM}"
        );
    }
}
