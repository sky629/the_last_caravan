//! 화면 위에 표시할 내용(HUD)을 정하는 곳입니다. 문구, 막대의 채움 비율, 색의 종류만 정하고, 그리는 일은 Bevy 쪽이 합니다.
//!
//! 문구는 `Phrase`(문구의 종류와 값)로 만들고 지금 언어(`Lang`)로 글자를 만듭니다. `Hud`는 글자를 가지므로 그리는 쪽은 언어를 모릅니다.
//! `Hud::of`가 프레임마다 지금의 언어로 새로 만드므로, 언어를 바꾸면 바로 다음 프레임의 모든 문구가 바뀝니다.
//! 두 언어의 `Hud`는 같은 상황에서 같은 칸을 채우고, 칸의 글자만 다릅니다.
//! 모든 값은 지금 그리는 `Frame`에서 오므로, 막대는 그 피해를 일으킨 공격이 화면에 나타난 뒤에 줄어듭니다.

use caravan_protocol::{
    RoomCode, Welcome, WireInteraction, WireLife, WireMember, WireNightStep, WireOutcome,
    WirePhase, WireRecordRow, WireRepairTarget, WireReport, WireTowerState, WorldInfo,
};
use caravan_rules::Team;

use crate::bar::ControlBar;
use crate::boss;
use crate::interp::{Frame, PlayerView};
use crate::seat::Seat;
use crate::session::Session;
use crate::text::{
    Control, Lang, NamedControl, Phrase, RecordColumn, display_width, pad_end, pad_start,
};

/// 한 프레임에 표시할 모든 것입니다. 없는 값은 `None`이거나 비어 있고, Bevy 쪽은 그 칸을 숨깁니다.
#[derive(Clone, Debug, PartialEq)]
pub struct Hud {
    /// 접속 상태 한 줄입니다. 시작 화면에서는 비어 있습니다.
    pub connection: String,
    pub room: Option<String>,
    pub expedition: Option<String>,
    /// 「DAY 1 / 3」이나 「NIGHT 2 / 3」(한국어는 「낮 1 / 3」, 「밤 2 / 3」)처럼 지금이 몇 번째 날의 낮인지 밤인지입니다. 야영지에서는 야영지의 이름이고, 결과를 보여 주는 동안에는 없습니다.
    pub day: Option<String>,
    /// 낮의 남은 시간, 밤의 무리 번호, 새벽이 끝나기까지의 시간입니다. 결과를 보여 주는 동안에는 없습니다.
    pub timer: Option<String>,
    /// 모든 플레이어가 함께 쓰는 보관함의 자원입니다.
    pub stash: Option<String>,
    /// 내가 들고 있는 자원과 들 수 있는 상한입니다. 살아 있을 때만 있습니다.
    pub carry: Option<String>,
    /// 화면 아래의 조작 바입니다. 내 캐릭터가 화면에 있으면 원정, 야영지, 결과 화면에서 항상 있습니다. 쓰러졌어도 든 무기는 보입니다.
    pub bar: Option<ControlBar>,
    /// 조작 바 아래 오른쪽에 적는 두 키(조작법 창과 나가기)의 안내입니다. 방에 들어간 뒤에 항상 있습니다.
    pub keys: Option<String>,
    /// 새 단계가 시작될 때 화면 위쪽에 4초 동안 보이는 할 일 한 줄입니다. 야영지, 낮, 밤, 보스에만 있습니다.
    pub goal: Option<String>,
    /// `H`를 눌렀을 때 화면 가운데에 띄우는 조작법 창입니다. 창이 떠 있는 동안만 있고, 게임은 멈추지 않습니다.
    pub help: Option<HelpPanel>,
    /// 내가 받은 버프의 이름입니다. 공격 속도와 이동 속도의 버프 가운데 받은 것을 두 칸 띄워 적습니다.
    /// 살아 있고 버프가 있을 때만 있고, 결과를 보여 주는 동안에도 없습니다. 다른 플레이어의 버프는 보이지 않습니다.
    pub buffs: Option<String>,
    /// 화면 가운데에 크게 띄우는 안내입니다. 접속과 첫 스냅샷을 기다리는 안내가 여기에 나옵니다.
    pub banner: Option<Banner>,
    /// 야영지에서 화면 오른쪽에 띄우는 준비 목록입니다. 야영지일 때만 있습니다.
    pub camp: Option<CampPanel>,
    /// 결과 화면의 가운데에 띄우는 원정의 요약과 개인별 기록의 표입니다. 결과 화면일 때만 있습니다.
    pub debrief: Option<DebriefPanel>,
    /// 방에서 Esc를 눌렀을 때 화면 가운데에 띄우는 나가기 확인 창입니다. 창이 떠 있는 동안만 있고, 게임은 멈추지 않습니다.
    pub leave: Option<LeavePanel>,
    pub me: Option<SeatedMeter>,
    /// 내 달리기 게이지입니다. 살아 있을 때만 있습니다.
    pub stamina: Option<Meter>,
    pub wagon: Option<Meter>,
    /// 보스와 싸우는 동안 화면 위쪽 가운데에 띄우는 보스의 HP 막대입니다. 몸이 있는 동안만 있습니다.
    pub boss: Option<Meter>,
    /// 같은 편 동료의 HP 막대입니다. 막대마다 그 동료의 자리가 있어서, 캐릭터와 같은 색으로 구분합니다.
    pub allies: Vec<SeatedMeter>,
    /// 부활, 수리, 건설이 진행되는 동안 화면 아래에 띄우는 진행 막대입니다.
    pub action: Option<Meter>,
    /// 쓰러진 동안의 출혈 시간 안내입니다.
    pub bleed: Option<String>,
    /// 건설 키를 누르고 있지만 세울 수 없을 때, 또는 수리하는 중인데 보관함이 비용을 낼 수 없을 때의 이유입니다.
    pub refusal: Option<String>,
}

/// 야영지의 준비 목록입니다.
#[derive(Clone, Debug, PartialEq)]
pub struct CampPanel {
    /// 방 코드와 C로 하게 되는 일입니다. 웹은 링크를, PC는 방 코드를 복사하고, 복사한 직후에는 복사했다는 알림으로 바뀝니다.
    pub room_line: String,
    /// 방에 있는 플레이어마다 한 줄이고 번호 순서입니다. 줄은 플레이어의 이름이고(명단에 아직 없으면 플레이어 번호), 내 줄에는 나라는 표시가 붙고,
    /// 자리를 비운 플레이어(접속이 끊겼거나 조작이 없음)는 자리를 비웠다는 글자, 준비한 플레이어는 준비했다는 글자, 아니면 `...`입니다.
    pub rows: Vec<CampRow>,
    /// 모두가 준비해서 카운트다운이 도는 동안의 남은 시간입니다.
    pub countdown: Option<String>,
}

/// 야영지의 준비 목록의 한 줄입니다.
#[derive(Clone, Debug, PartialEq)]
pub struct CampRow {
    pub text: String,
    /// 이 줄의 플레이어가 앉은 자리입니다. 줄을 이 자리의 색으로 씁니다.
    pub seat: Seat,
}

/// 결과 화면입니다. 위에 원정이 성공했는지와 요약이 있고, 아래에 플레이어마다 한 줄의 기록이 있습니다.
#[derive(Clone, Debug, PartialEq)]
pub struct DebriefPanel {
    /// 원정이 성공했는지 실패했는지입니다.
    pub title: String,
    pub tone: BannerTone,
    /// 버틴 날, 걸린 시간(분과 초), 포탑이 처치한 수입니다. 버틴 날은 원정이 끝난 날입니다.
    /// 지금 그리는 원정의 결과가 아직 도착하지 않았으면 없습니다.
    pub summary: Option<String>,
    /// 표의 머리 줄 하나와 플레이어마다 한 줄이고, 플레이어 번호 순서입니다. 칸은 글꼴의 칸(영문자는 한 칸, 한글은 두 칸)을 맞춰서 한 줄씩 세로로 나란히 서고,
    /// 이름은 왼쪽에 맞추고 수는 오른쪽에 맞춥니다. 요약과 같이 결과가 아직 도착하지 않았으면 비어 있습니다.
    pub table: Vec<String>,
    /// 내가 Enter를 누르면 하게 되는 일과 확인한 사람의 수입니다. 내가 확인했으면 기다리라는 안내입니다.
    pub action: String,
    /// 모두가 확인하지 않아도 야영지로 돌아가기까지 남은 시간입니다.
    pub countdown: String,
}

/// 조작법 창입니다. 키와 그 키가 하는 일을 줄마다 적고, 줄은 `Control::ALL`의 순서입니다.
#[derive(Clone, Debug, PartialEq)]
pub struct HelpPanel {
    pub rows: Vec<HelpRow>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HelpRow {
    pub keys: String,
    pub what: String,
}

/// 나가기 확인 창입니다. 질문 한 줄과 두 키가 하는 일입니다.
#[derive(Clone, Debug, PartialEq)]
pub struct LeavePanel {
    /// 방을 나갈지 묻는 질문입니다.
    pub title: String,
    /// Enter와 Esc가 하는 일입니다.
    pub action: String,
}

/// 어느 플레이어의 것인지 아는 막대입니다. 막대 옆에 그 플레이어의 자리의 색을 보입니다.
#[derive(Clone, Debug, PartialEq)]
pub struct SeatedMeter {
    pub seat: Seat,
    pub meter: Meter,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Meter {
    pub label: String,
    /// 0.0에서 1.0 사이의 채움 비율입니다.
    pub fraction: f32,
    pub tone: Tone,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Banner {
    pub title: String,
    pub tone: BannerTone,
}

/// 막대의 색을 고르는 종류입니다. 실제 색은 Bevy 쪽이 정합니다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Health,
    Wagon,
    Progress,
    Stamina,
    Downed,
    /// 사망해서 더 이상 채울 것이 없는 상태입니다.
    Gone,
    /// 보스의 HP 막대입니다.
    Boss,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BannerTone {
    Info,
    Good,
    Bad,
}

/// 야영지에서 C로 복사하는 것입니다. 웹은 링크를, PC는 방 코드를 복사합니다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InviteKind {
    Link,
    Code,
}

/// 초대의 지금 상태입니다. `copied`는 C를 눌러 복사한 직후의 잠시 동안 참이고, 안내 문구가 복사했다는 알림으로 바뀝니다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Invite {
    pub kind: InviteKind,
    pub copied: bool,
}

impl Invite {
    fn phrase(self, room: &RoomCode) -> Phrase {
        let room = room.to_string();
        if self.copied {
            Phrase::RoomCopied {
                room,
                kind: self.kind,
            }
        } else {
            Phrase::RoomCopy {
                room,
                kind: self.kind,
            }
        }
    }
}

impl Hud {
    /// 아무것도 표시하지 않는 HUD입니다. 시작 화면에서는 방에 관한 값이 없으므로 이 값을 그립니다.
    pub fn none() -> Hud {
        Hud {
            connection: String::new(),
            room: None,
            expedition: None,
            day: None,
            timer: None,
            stash: None,
            carry: None,
            bar: None,
            keys: None,
            goal: None,
            help: None,
            buffs: None,
            banner: None,
            camp: None,
            debrief: None,
            leave: None,
            me: None,
            stamina: None,
            wagon: None,
            boss: None,
            allies: Vec::new(),
            action: None,
            bleed: None,
            refusal: None,
        }
    }

    /// 접속 상태와 지금 그릴 방의 모습에서 HUD에 표시할 내용을 `lang`으로 만듭니다. 방에 들어가기 전에는 `frame`이 없습니다.
    pub fn of(session: &Session, frame: Option<&Frame>, invite: Invite, lang: Lang) -> Hud {
        let mut hud = Hud {
            connection: lang.say(&session.status()),
            ..Hud::none()
        };
        if let Some(joined) = session.joined() {
            hud.room = Some(lang.say(&Phrase::Room(joined.room.to_string())));
            hud.leave = joined.leave_prompt.is_open().then(|| leave_panel(lang));
            hud.help = joined.help_window.is_open().then(|| help_panel(lang));
            hud.keys = Some(keys_text(lang));
        }
        hud.banner = session_banner(session, frame, lang);

        let (Some(joined), Some(frame)) = (session.joined(), frame) else {
            return hud;
        };
        let you = joined.welcome.you;
        let my_team = Team(joined.welcome.team);
        (hud.day, hud.timer) = phase_text(&frame.phase, joined.welcome.world.day_count, lang);
        hud.goal = joined
            .goal
            .shown()
            .map(|goal| lang.say(&Phrase::Goal(goal)));
        match &frame.phase {
            WirePhase::Camp {
                ready, starting_in, ..
            } => {
                // 야영지에서는 방 코드가 준비 목록 위의 줄에 있으므로 오른쪽 아래의 방 코드는 감춥니다.
                hud.room = None;
                hud.camp = Some(camp_panel(
                    &frame.players,
                    you,
                    ready,
                    *starting_in,
                    &joined.roster,
                    lang.say(&invite.phrase(&joined.room)),
                    lang,
                ));
            }
            phase => {
                // 보관함은 원정의 것이므로 야영지에서는 보이지 않습니다.
                hud.expedition = Some(lang.say(&Phrase::Expedition(frame.expedition)));
                hud.stash = Some(lang.say(&Phrase::Stash(frame.stash)));
                if let WirePhase::Debrief {
                    outcome,
                    secs_left,
                    confirmed,
                } = phase
                {
                    // 결과는 몇 번째 원정의 것인지 알고 있으므로, 지금 그리는 원정의 결과일 때만 보여 줍니다.
                    let report = joined
                        .report
                        .as_ref()
                        .filter(|report| report.expedition == frame.expedition);
                    hud.debrief = Some(debrief_panel(
                        *outcome,
                        *secs_left,
                        confirmed,
                        you,
                        agreement(&joined.roster, &frame.players, confirmed),
                        report.map(|report| (report, joined.welcome.world.day_count)),
                        lang,
                    ));
                }
            }
        }
        hud.wagon = Some(Meter {
            label: lang.say(&Phrase::Wagon {
                hp: frame.wagon.hp,
                max_hp: frame.wagon.max_hp,
            }),
            fraction: bar_fraction(frame.wagon.hp, frame.wagon.max_hp),
            tone: Tone::Wagon,
        });
        hud.boss = boss::boss_view(frame).map(|view| view.meter(lang));
        // 보스가 나타나기를 기다리는 동안 화면 가운데에 크게 위험을 알립니다. 방에 들어간 뒤에는 접속 안내가 없으므로 겹치지 않습니다.
        hud.banner = warning_banner(frame, lang);
        hud.allies = frame
            .players
            .iter()
            .filter(|player| player.id != you && player.team.is_allied_with(my_team))
            .map(|ally| SeatedMeter {
                seat: Seat::of(ally.id),
                meter: ally_meter(ally, lang),
            })
            .collect();

        if let Some(me) = frame.player(you) {
            hud.me = Some(SeatedMeter {
                seat: Seat::of(me.id),
                meter: my_meter(me, lang),
            });
            hud.bar = Some(ControlBar::of(me, frame, &joined.welcome, lang));
            hud.stamina = stamina_meter(me, &joined.welcome, lang);
            // 결과 화면에서는 세계가 멈춰 있고 F와 B를 처리하지 않습니다. 그래서 원정이 끝난 순간에 멈춘 안내(진행 막대, 거절 이유, 출혈 시간)는 보여 주지 않습니다.
            if matches!(frame.phase, WirePhase::Debrief { .. }) {
                return hud;
            }
            hud.buffs = buffs_text(me, lang);
            hud.action = action_meter(me, frame, &joined.welcome.world, lang);
            if let WireLife::Alive {
                carried,
                interaction,
                build_refusal,
                ..
            } = me.life
            {
                // 든 자원은 원정의 것이므로 야영지에서는 보이지 않습니다.
                if !matches!(frame.phase, WirePhase::Camp { .. }) {
                    hud.carry = Some(carry_text(
                        carried,
                        joined.welcome.world.carry_capacity,
                        lang,
                    ));
                }
                hud.refusal = build_refusal
                    .map(|refusal| lang.say(&Phrase::CannotBuild(refusal.why)))
                    .or_else(|| repair_refusal_text(interaction, lang));
            }
            if let WireLife::Downed {
                bleed_secs_left,
                revive_progress,
            } = me.life
            {
                let secs = whole_secs(bleed_secs_left);
                hud.bleed = Some(lang.say(&if revive_progress.is_some() {
                    Phrase::DownedBeingRevived { secs }
                } else {
                    Phrase::DownedBleeding { secs }
                }));
            }
        }
        hud
    }
}

/// 조작법 창의 문구입니다. 방에 들어간 뒤라면 첫 스냅샷을 기다리는 동안과 결과 화면에서도 같습니다.
fn help_panel(lang: Lang) -> HelpPanel {
    HelpPanel {
        rows: Control::ALL
            .into_iter()
            .map(|control| HelpRow {
                keys: control.key(lang),
                what: lang.say(&Phrase::HelpWhat(control)),
            })
            .collect(),
    }
}

/// 조작법 창과 나가기 키의 안내입니다. 키의 이름 뒤에 그 키가 하는 일이 옵니다.
fn keys_text(lang: Lang) -> String {
    [NamedControl::Help, NamedControl::Leave]
        .map(|control| {
            format!(
                "{}  {}",
                control.control().key(lang),
                lang.say(&Phrase::ControlName(control))
            )
        })
        .join("      ")
}

/// 나가기 확인 창의 문구입니다. 방에 들어간 뒤라면 첫 스냅샷을 기다리는 동안과 결과 화면에서도 같습니다.
fn leave_panel(lang: Lang) -> LeavePanel {
    LeavePanel {
        title: lang.say(&Phrase::LeaveTitle),
        action: lang.say(&Phrase::LeaveKeys),
    }
}

/// 마지막 무리를 모두 처치하고 보스가 나타나기를 기다리는 동안의 경고입니다. 남은 시간은 올림한 초입니다.
fn warning_banner(frame: &Frame, lang: Lang) -> Option<Banner> {
    boss::warning_secs(frame).map(|secs| Banner {
        title: lang.say(&Phrase::BossComing { secs }),
        tone: BannerTone::Bad,
    })
}

/// 방에 들어가기 전과 첫 스냅샷을 기다리는 동안 화면 가운데에 띄울 안내입니다.
/// 끝난 세션은 `Flow`가 곧바로 시작 화면으로 돌아가서 이유를 시작 화면에 보여 주므로, 이 함수에 오지 않습니다.
fn session_banner(session: &Session, frame: Option<&Frame>, lang: Lang) -> Option<Banner> {
    match session {
        Session::InRoom(_) if frame.is_some() => None,
        Session::InRoom(_) => Some(Banner {
            title: lang.say(&Phrase::WaitingForSnapshot),
            tone: BannerTone::Info,
        }),
        _ => Some(Banner {
            title: lang.say(&session.status()),
            tone: BannerTone::Info,
        }),
    }
}

/// 결과 화면입니다. 요약과 표는 서버가 따로 보낸 결과(`report`와 원정의 날 수)에서 오고, 결과가 도착하기 전에는 성공 여부와 확인 안내만 나옵니다.
/// 확인 안내는 확인한 사람의 수이고, 내가 확인했으면 Enter를 누르라는 안내 대신 기다리라는 안내가 나옵니다.
/// 남은 시간은 모두가 확인하지 않아도 야영지로 돌아가기까지의 시간입니다.
fn debrief_panel(
    outcome: WireOutcome,
    secs_left: f32,
    confirmed: &[u32],
    you: u32,
    (done, required): (usize, usize),
    report: Option<(&WireReport, u32)>,
    lang: Lang,
) -> DebriefPanel {
    let (title, tone) = match outcome {
        WireOutcome::Victory => (Phrase::ExpeditionSuccess, BannerTone::Good),
        WireOutcome::Defeat => (Phrase::ExpeditionFailed, BannerTone::Bad),
    };
    let action = if confirmed.contains(&you) {
        Phrase::WaitingForOthers { done, required }
    } else {
        Phrase::BackToCamp { done, required }
    };
    DebriefPanel {
        title: lang.say(&title),
        tone,
        summary: report.map(|(report, day_count)| {
            lang.say(&Phrase::Summary {
                day: report.day,
                day_count,
                elapsed_secs: report.elapsed_secs,
                tower_kills: report.tower_kills,
            })
        }),
        table: report.map_or_else(Vec::new, |(report, _)| record_table(&report.rows, lang)),
        action: lang.say(&action),
        countdown: lang.say(&Phrase::BackToCampIn(whole_secs(secs_left))),
    }
}

/// 개인별 기록의 표입니다. 머리 줄 하나와 플레이어마다 한 줄이고, 칸의 너비는 머리 글자와 그 칸에서 가장 긴 값 가운데 긴 쪽입니다.
/// 너비는 글꼴의 칸으로 셉니다. 글꼴(GalmuriMono)에서 영문자와 숫자는 한 칸이고 한글은 두 칸이므로, 칸의 수를 맞추면 칸이 세로로 나란히 섭니다.
/// 이름은 왼쪽에, 수는 오른쪽에 맞춥니다.
fn record_table(rows: &[WireRecordRow], lang: Lang) -> Vec<String> {
    let numbers = |row: &WireRecordRow| {
        [row.kills, row.revives, row.downs, row.deposited].map(|value| value.to_string())
    };
    let head = |column| lang.say(&Phrase::RecordHead(column));
    let name_head = head(RecordColumn::Name);
    let heads = [
        RecordColumn::Kills,
        RecordColumn::Revives,
        RecordColumn::Downs,
        RecordColumn::Deposited,
    ]
    .map(head);
    let name_width = rows
        .iter()
        .map(|row| display_width(&row.name))
        .fold(display_width(&name_head), usize::max);
    let widths: Vec<usize> = (0..heads.len())
        .map(|column| {
            rows.iter()
                .map(|row| display_width(&numbers(row)[column]))
                .fold(display_width(&heads[column]), usize::max)
        })
        .collect();
    let line = |name: &str, cells: [String; 4]| {
        let mut line = pad_end(name, name_width);
        for (cell, width) in cells.iter().zip(&widths) {
            line.push_str("   ");
            line.push_str(&pad_start(cell, *width));
        }
        line
    };
    let mut table = vec![line(&name_head, heads)];
    table.extend(rows.iter().map(|row| line(&row.name, numbers(row))));
    table
}

/// 결과 화면에서 확인한 사람의 수와 확인해야 하는 사람의 수입니다. 자리를 비운 사람은 서버가 기다리지 않으므로 어느 쪽에도 세지 않습니다.
/// 명단에 없는 사람은(명단이 아직 오지 않았을 때) 자리에 있는 것으로 셉니다.
fn agreement(roster: &[WireMember], players: &[PlayerView], confirmed: &[u32]) -> (usize, usize) {
    let away = |id: u32| roster.iter().any(|member| member.id == id && !member.here);
    let required = players.iter().filter(|player| !away(player.id)).count();
    let done = confirmed.iter().filter(|&&id| !away(id)).count();
    (done, required)
}

/// 야영지의 준비 목록입니다. 목록은 방에 있는 모든 플레이어이고, 카운트다운은 모두가 준비한 동안만 있습니다.
fn camp_panel(
    players: &[PlayerView],
    you: u32,
    ready: &[u32],
    starting_in: Option<f32>,
    roster: &[WireMember],
    room_line: String,
    lang: Lang,
) -> CampPanel {
    let rows = players
        .iter()
        .map(|player| {
            let member = roster.iter().find(|member| member.id == player.id);
            let called = match member {
                Some(member) => member.name.clone(),
                None => lang.say(&Phrase::PlayerNumber(player.id)),
            };
            let name = if player.id == you {
                format!("{called}  {}", lang.say(&Phrase::YouMark))
            } else {
                called
            };
            // 자리를 비운 사람은 「모두 준비」에서 빠지므로, 준비했는지보다 자리에 없다는 것을 보여 줍니다.
            let state = if member.is_some_and(|member| !member.here) {
                lang.say(&Phrase::Away)
            } else if ready.contains(&player.id) {
                lang.say(&Phrase::Ready)
            } else {
                "...".to_string()
            };
            CampRow {
                text: format!("{name}  {state}"),
                seat: Seat::of(player.id),
            }
        })
        .collect();
    CampPanel {
        room_line,
        rows,
        countdown: starting_in.map(|secs| lang.say(&Phrase::StartingIn(whole_secs(secs)))),
    }
}

/// 화면 오른쪽 위에 적는 두 줄입니다. 첫 줄은 몇 번째 날의 낮인지 밤인지이고, 둘째 줄은 거기서 기다리는 것입니다.
fn phase_text(phase: &WirePhase, day_count: u32, lang: Lang) -> (Option<String>, Option<String>) {
    let (day, timer) = match *phase {
        WirePhase::Day { day, secs_left } => (
            Phrase::DayOf { day, day_count },
            Phrase::NightIn(whole_secs(secs_left)),
        ),
        WirePhase::Night {
            day,
            wave_count,
            step,
        } => (
            Phrase::NightOf { day, day_count },
            match step {
                WireNightStep::Waiting {
                    next_wave,
                    secs_left,
                } => Phrase::WaveIn {
                    wave: next_wave,
                    wave_count,
                    secs: whole_secs(secs_left),
                },
                WireNightStep::Fighting { wave } => Phrase::Wave { wave, wave_count },
                WireNightStep::Warning { secs_left } => Phrase::BossIn(whole_secs(secs_left)),
                WireNightStep::Boss(_) => Phrase::Boss,
            },
        ),
        WirePhase::Dawn {
            next_day,
            secs_left,
        } => (
            Phrase::Dawn,
            Phrase::DayIn {
                day: next_day,
                day_count,
                secs: whole_secs(secs_left),
            },
        ),
        WirePhase::Camp { .. } => return (Some(lang.say(&Phrase::Camp)), None),
        WirePhase::Debrief { .. } => return (None, None),
    };
    (Some(lang.say(&day)), Some(lang.say(&timer)))
}

fn my_meter(me: &PlayerView, lang: Lang) -> Meter {
    match me.life {
        WireLife::Alive { hp, max_hp, .. } => Meter {
            label: lang.say(&Phrase::You { hp, max_hp }),
            fraction: bar_fraction(hp, max_hp),
            tone: Tone::Health,
        },
        WireLife::Downed { .. } => Meter {
            label: lang.say(&Phrase::YouDowned),
            fraction: 0.0,
            tone: Tone::Downed,
        },
        WireLife::Dead => Meter {
            label: lang.say(&Phrase::YouDead),
            fraction: 0.0,
            tone: Tone::Gone,
        },
    }
}

/// 내 달리기 게이지입니다. 게이지의 점수에서 서버와 같은 식으로 구한 백분율이므로 100에 대한 비율입니다. 쓰러졌거나 사망했으면 게이지가 없습니다.
fn stamina_meter(me: &PlayerView, welcome: &Welcome, lang: Lang) -> Option<Meter> {
    me.stamina_percent(welcome).map(|percent| Meter {
        label: lang.say(&Phrase::Stamina),
        fraction: bar_fraction(u32::from(percent), 100),
        tone: Tone::Stamina,
    })
}

fn ally_meter(ally: &PlayerView, lang: Lang) -> Meter {
    let id = ally.id;
    match ally.life {
        WireLife::Alive { hp, max_hp, .. } => Meter {
            label: lang.say(&Phrase::AllyHp { id, hp, max_hp }),
            fraction: bar_fraction(hp, max_hp),
            tone: Tone::Health,
        },
        WireLife::Downed {
            bleed_secs_left,
            revive_progress,
        } => Meter {
            label: lang.say(&match revive_progress {
                Some(progress) => Phrase::AllyReviving {
                    id,
                    percent: percent(progress),
                },
                None => Phrase::AllyDowned {
                    id,
                    secs: whole_secs(bleed_secs_left),
                },
            }),
            fraction: revive_progress.unwrap_or(0.0),
            tone: Tone::Downed,
        },
        WireLife::Dead => Meter {
            label: lang.say(&Phrase::AllyDead { id }),
            fraction: 0.0,
            tone: Tone::Gone,
        },
    }
}

/// 내가 부활, 수리, 채집, 건설, 상자 열기를 하고 있거나 부활당하고 있을 때의 진행 막대입니다.
/// 수리에는 진행도가 따로 없으므로, 수리하는 포탑이나 마차의 HP가 차오르는 모습을 진행도로 보여 줍니다.
/// 포탑의 최대 HP는 종류마다 다르므로 입장 안내(`world`)의 종류표에서 읽습니다.
/// 채집도 마찬가지로 채집하는 지점의 남은 자원(`world.node_amount`가 가득 찬 양)이 줄어드는 모습을 보여 줍니다.
fn action_meter(me: &PlayerView, frame: &Frame, world: &WorldInfo, lang: Lang) -> Option<Meter> {
    match me.life {
        WireLife::Alive {
            interaction: Some(WireInteraction::Reviving { target, progress }),
            ..
        } => Some(Meter {
            label: lang.say(&Phrase::Reviving { target }),
            fraction: progress,
            tone: Tone::Progress,
        }),
        WireLife::Alive {
            interaction:
                Some(WireInteraction::Repairing {
                    target: WireRepairTarget::Wagon,
                    ..
                }),
            ..
        } => Some(Meter {
            label: lang.say(&Phrase::RepairingWagon {
                hp: frame.wagon.hp,
                max_hp: frame.wagon.max_hp,
            }),
            fraction: bar_fraction(frame.wagon.hp, frame.wagon.max_hp),
            tone: Tone::Progress,
        }),
        WireLife::Alive {
            interaction:
                Some(WireInteraction::Repairing {
                    target: WireRepairTarget::Tower { tower },
                    ..
                }),
            ..
        } => {
            let tower = frame
                .towers
                .iter()
                .find(|candidate| candidate.id == tower)?;
            let WireTowerState::Standing { hp, .. } = tower.state else {
                return None;
            };
            let max_hp = world.structure(tower.kind)?.max_hp;
            Some(Meter {
                label: lang.say(&Phrase::RepairingTower { hp, max_hp }),
                fraction: bar_fraction(hp, max_hp),
                tone: Tone::Progress,
            })
        }
        WireLife::Alive {
            interaction: Some(WireInteraction::Gathering { node }),
            ..
        } => {
            let node = frame.nodes.iter().find(|candidate| candidate.id == node)?;
            Some(Meter {
                label: lang.say(&Phrase::Gathering {
                    amount: node.amount,
                    total: world.node_amount,
                }),
                fraction: bar_fraction(node.amount, world.node_amount),
                tone: Tone::Progress,
            })
        }
        WireLife::Alive {
            interaction: Some(WireInteraction::Building { tower }),
            ..
        } => {
            let tower = frame
                .towers
                .iter()
                .find(|candidate| candidate.id == tower)?;
            let WireTowerState::Building { progress } = tower.state else {
                return None;
            };
            Some(Meter {
                label: lang.say(&Phrase::BuildingTower),
                fraction: progress,
                tone: Tone::Progress,
            })
        }
        WireLife::Alive {
            interaction: Some(WireInteraction::Opening { progress, .. }),
            ..
        } => Some(Meter {
            label: lang.say(&Phrase::OpeningChest),
            fraction: progress,
            tone: Tone::Progress,
        }),
        WireLife::Downed {
            revive_progress: Some(progress),
            ..
        } => Some(Meter {
            label: lang.say(&Phrase::BeingRevived),
            fraction: progress,
            tone: Tone::Progress,
        }),
        _ => None,
    }
}

/// 내가 받은 버프의 이름입니다. 받은 버프가 없으면 `None`입니다. 쓰러지면 버프가 없어지므로 살아 있을 때만 있습니다.
fn buffs_text(me: &PlayerView, lang: Lang) -> Option<String> {
    let WireLife::Alive { buffs, .. } = me.life else {
        return None;
    };
    let names: Vec<String> = [(buffs.haste, Phrase::Haste), (buffs.swift, Phrase::Swift)]
        .into_iter()
        .filter_map(|(on, name)| on.then(|| lang.say(&name)))
        .collect();
    (!names.is_empty()).then(|| names.join("  "))
}

/// 든 자원과 상한입니다. 상한까지 들면 더 채집할 수 없으므로, 마차로 가져가라는 안내를 붙입니다.
fn carry_text(carried: u32, capacity: u32, lang: Lang) -> String {
    lang.say(&if carried >= capacity {
        Phrase::CarryFull { carried, capacity }
    } else {
        Phrase::Carry { carried, capacity }
    })
}

/// 수리하는 중인데 보관함의 자원이 수리의 비용보다 적을 때 알리는 문구입니다.
fn repair_refusal_text(interaction: Option<WireInteraction>, lang: Lang) -> Option<String> {
    matches!(
        interaction,
        Some(WireInteraction::Repairing {
            stash_short: true,
            ..
        })
    )
    .then(|| lang.say(&Phrase::CannotRepairStash))
}

/// 막대의 채움 비율입니다. 화면에 막대를 그리는 곳은 모두 이 함수로 비율을 구합니다.
/// 서버가 보낸 최댓값이 0이어도 나누지 않고 빈 막대(0)로 돌려주며, 값이 최댓값을 넘으면 가득 찬 막대(1)입니다.
pub fn bar_fraction(value: u32, max: u32) -> f32 {
    if max == 0 {
        0.0
    } else {
        (value as f32 / max as f32).clamp(0.0, 1.0)
    }
}

fn percent(fraction: f32) -> u32 {
    (fraction * 100.0).round() as u32
}

/// 남은 시간은 올림해서 보여 줍니다. 0.4초가 남았을 때 「0초」라고 하면 이미 끝난 것처럼 보이기 때문입니다.
fn whole_secs(secs: f32) -> u32 {
    secs.ceil().max(0.0) as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use caravan_protocol::{
        ClientEvent, PlayerName, RoomCode, SeatToken, ServerMsg, Snapshot, Welcome, WireAim,
        WireBoss, WireBossAct, WireBuffs, WireBuildRefusal, WireCannotBuild, WireLoadout,
        WireMonsterEffects, WireMonsterKind, WireNode, WirePrompt, WireRoster, WireShot,
        WireStructureKind, WireTile, WireTower, WireWagon, WireWeaponKind,
    };
    use caravan_rules::{MoveDir, PlayerInput, PlayerInputs, Seed, Sim, Start, Team, Tuning, Vec2};

    use crate::bar::CellState;
    use crate::interp::{MonsterView, PlayerView, SnapshotBuffer};
    use crate::launch::DEFAULT_SERVER;
    use crate::leave::LeavePrompt;
    use crate::start::JoinRequest;

    const YOU: u32 = 1;
    const EN: Lang = Lang::En;
    const KO: Lang = Lang::Ko;
    const INVITE: Invite = Invite {
        kind: InviteKind::Link,
        copied: false,
    };

    fn request(room: &str) -> JoinRequest {
        JoinRequest {
            name: PlayerName::parse("KANG").unwrap(),
            room: Some(RoomCode::parse(room).unwrap()),
        }
    }

    fn session_in_room() -> Session {
        session_in_room_with(|_| {})
    }

    /// 입장 안내를 `adjust`로 고친 방입니다.
    fn session_in_room_with(adjust: impl FnOnce(&mut Welcome)) -> Session {
        let mut sim = Sim::new(Tuning::default(), Seed(1));
        let first = sim.add_player().unwrap();
        let room = RoomCode::parse("test").unwrap();
        let mut welcome =
            Welcome::from_sim(&sim, sim.player(first).unwrap(), &room, SeatToken([7; 16]));
        welcome.you = YOU;
        adjust(&mut welcome);
        let mut session = Session::new(request("test"), DEFAULT_SERVER.to_string(), None);
        session.on_event(ClientEvent::Connected);
        session.on_event(ClientEvent::Message(ServerMsg::Welcome(Box::new(welcome))));
        session
    }

    fn alive(hp: u32) -> WireLife {
        WireLife::Alive {
            hp,
            max_hp: 100,
            carried: 0,
            stamina_points: 16_000,
            interaction: None,
            build_refusal: None,
            buffs: WireBuffs::NONE,
        }
    }

    fn loadout(held: WireWeaponKind, spare: Option<WireWeaponKind>) -> WireLoadout {
        WireLoadout { held, spare }
    }

    fn player(id: u32, life: WireLife) -> PlayerView {
        PlayerView {
            id,
            team: Team::CARAVAN,
            pos: Vec2::new(5.0, 5.0),
            facing: Vec2::new(1.0, 0.0),
            life,
            last_attack: None,
            loadout: loadout(WireWeaponKind::Sword, None),
            prompt: None,
            build_kind: WireStructureKind::Watchtower,
        }
    }

    fn frame(players: Vec<PlayerView>) -> Frame {
        Frame {
            tick: 100.0,
            expedition: 2,
            phase: WirePhase::Night {
                day: 2,
                wave_count: 3,
                step: WireNightStep::Fighting { wave: 2 },
            },
            wagon: WireWagon {
                hp: 400,
                max_hp: 500,
            },
            stash: 7,
            nodes: vec![WireNode { id: 1, amount: 9 }],
            piles: Vec::new(),
            chests: Vec::new(),
            ground_weapons: Vec::new(),
            towers: vec![WireTower {
                id: 1,
                tile: WireTile { x: 15, y: 11 },
                kind: WireStructureKind::Watchtower,
                state: WireTowerState::Standing {
                    hp: 250,
                    last_shot: None::<WireShot>,
                },
            }],
            players,
            monsters: Vec::new(),
            projectiles: Vec::new(),
        }
    }

    #[test]
    fn the_day_wave_wagon_stash_and_room_are_shown() {
        let session = session_in_room();
        let hud = Hud::of(
            &session,
            Some(&frame(vec![player(YOU, alive(72))])),
            INVITE,
            EN,
        );

        assert_eq!(hud.day.as_deref(), Some("NIGHT 2 / 3"));
        assert_eq!(hud.timer.as_deref(), Some("WAVE 2 / 3"));
        assert_eq!(hud.expedition.as_deref(), Some("EXPEDITION 2"));
        assert_eq!(hud.room.as_deref(), Some("ROOM test"));
        assert_eq!(hud.connection, "Connected");
        let wagon = hud.wagon.unwrap();
        assert_eq!(wagon.label, "WAGON  400 / 500");
        assert!((wagon.fraction - 0.8).abs() < 1e-6);
        assert_eq!(hud.stash.as_deref(), Some("STASH  7"));
        assert_eq!(hud.banner, None);
    }

    #[test]
    fn every_step_of_the_day_names_the_day_and_what_comes_next() {
        let session = session_in_room();
        let shown = |phase| {
            let mut frame = frame(vec![player(YOU, alive(100))]);
            frame.phase = phase;
            let hud = Hud::of(&session, Some(&frame), INVITE, EN);
            (hud.day, hud.timer)
        };
        let text = |day: &str, timer: &str| (Some(day.to_string()), Some(timer.to_string()));

        // 남은 시간은 올림해서 보여 줍니다. 3.2초가 남았을 때 「3초」라고 하면 4번째 초가 끝나기 전에 시작되는 것처럼 보입니다.
        assert_eq!(
            shown(WirePhase::Day {
                day: 1,
                secs_left: 72.2
            }),
            text("DAY 1 / 3", "NIGHT IN 73s")
        );
        assert_eq!(
            shown(WirePhase::Night {
                day: 2,
                wave_count: 3,
                step: WireNightStep::Waiting {
                    next_wave: 3,
                    secs_left: 3.2
                }
            }),
            text("NIGHT 2 / 3", "WAVE 3 / 3 IN 4s")
        );
        assert_eq!(
            shown(WirePhase::Dawn {
                next_day: 3,
                secs_left: 0.4
            }),
            text("DAWN", "DAY 3 / 3 IN 1s")
        );
        assert_eq!(
            shown(WirePhase::Debrief {
                outcome: WireOutcome::Victory,
                secs_left: 5.0,
                confirmed: vec![]
            }),
            (None, None),
            "the result takes the place of the day"
        );
        assert_eq!(
            shown(WirePhase::Camp {
                ready: vec![],
                starting_in: None,
                struck: vec![]
            }),
            (Some("CAMP".to_string()), None),
            "the camp has a name instead of a day"
        );
    }

    #[test]
    fn my_hp_and_my_allies_are_listed_separately() {
        let session = session_in_room();
        let players = vec![
            player(YOU, alive(72)),
            player(2, alive(40)),
            player(
                3,
                WireLife::Downed {
                    bleed_secs_left: 22.4,
                    revive_progress: None,
                },
            ),
            player(4, WireLife::Dead),
        ];
        let hud = Hud::of(&session, Some(&frame(players)), INVITE, EN);

        let me = hud.me.unwrap().meter;
        assert_eq!(me.label, "YOU  72 / 100");
        assert!((me.fraction - 0.72).abs() < 1e-6);
        let labels: Vec<&str> = hud.allies.iter().map(|a| a.meter.label.as_str()).collect();
        assert_eq!(labels, ["P2  40 / 100", "P3  DOWNED 23s", "P4  DEAD"]);
        assert_eq!(hud.allies[2].meter.tone, Tone::Gone);
    }

    fn alive_with_stamina(stamina_points: u32) -> WireLife {
        WireLife::Alive {
            hp: 100,
            max_hp: 100,
            carried: 0,
            stamina_points,
            interaction: None,
            build_refusal: None,
            buffs: WireBuffs::NONE,
        }
    }

    #[test]
    fn my_stamina_is_a_bar_under_my_hp_that_follows_the_percentage_of_the_gauge() {
        let session = session_in_room();
        let full = Hud::of(
            &session,
            Some(&frame(vec![player(YOU, alive(72))])),
            INVITE,
            EN,
        );
        let meter = full.stamina.unwrap();
        assert_eq!(meter.label, "STAMINA");
        assert_eq!(meter.fraction, 1.0);
        assert_eq!(meter.tone, Tone::Stamina);

        // 기본 수치에서 가득 찬 값은 16,000점이고 달리는 Tick 하나의 비용은 200점입니다. 비용에 모자란 점수는 0%로, 비용을 낼 수 있는 점수는 1%로 보입니다.
        for (points, fraction) in [(6_400, 0.4), (200, 0.01), (199, 0.0), (0, 0.0)] {
            let me = player(YOU, alive_with_stamina(points));
            let hud = Hud::of(&session, Some(&frame(vec![me])), INVITE, EN);
            let meter = hud.stamina.expect("a living player has a gauge");
            assert!(
                (meter.fraction - fraction).abs() < 1e-6,
                "{points} points gave {}",
                meter.fraction
            );
        }
        let over = player(YOU, alive_with_stamina(40_000));
        let hud = Hud::of(&session, Some(&frame(vec![over])), INVITE, EN);
        assert_eq!(
            hud.stamina.unwrap().fraction,
            1.0,
            "never more than a full bar"
        );
    }

    /// 막대와 달리기 칸이 Tick마다 서버가 `Stamina::percent`로 구하는 값을 따릅니다. 스냅샷은 점수를 싣고 백분율은 클라이언트가 입장 안내의 수치로 구하므로,
    /// 가득 찬 값이 다른 서버(30Hz에 달리기 5초)에서도 같아야 합니다. 게이지는 달리는 동안 가득 찬 값에서 비용에 모자란 값까지 줄었다가 쉬는 동안 다시 찹니다.
    #[test]
    fn the_stamina_bar_and_the_sprint_cell_follow_the_servers_percentage_at_every_tick_of_a_run() {
        let servers: [fn(&mut Tuning); 2] = [
            |_| {},
            |t| {
                t.tick_hz = 30;
                t.sprint.sprint_secs = 5.0;
            },
        ];
        for adjust in servers {
            let mut tuning = Tuning::default();
            adjust(&mut tuning);
            tuning.camp.start = Start::AtOnce;
            tuning.guards.per_node = 0;
            tuning.guards.per_chest = 0;
            let tick_hz = tuning.tick_hz;
            let mut sim = Sim::new(tuning, Seed(1));
            let id = sim.add_player().unwrap();
            let room = RoomCode::parse("test").unwrap();
            let welcome =
                Welcome::from_sim(&sim, sim.player(id).unwrap(), &room, SeatToken([7; 16]));
            let session = session_in_room_with(|joined| *joined = welcome);
            let mut snapshots = SnapshotBuffer::new(tick_hz);

            let mut seen = (false, false, false);
            for tick in 0..600_u32 {
                let east = tick / 25 % 2 == 0;
                let inputs = PlayerInputs::from([(
                    id,
                    PlayerInput {
                        move_dir: MoveDir::new(if east { 1.0 } else { -1.0 }, 0.0),
                        sprint: tick >= 20 && tick % 300 < 200,
                        ..PlayerInput::default()
                    },
                )]);
                sim.step(&inputs);
                snapshots.push(Snapshot::from_sim(&sim));
                let frame = snapshots.sample_at(sim.tick() as f64).unwrap();

                let served = sim.player(id).unwrap().stamina_percent(sim.tuning());
                let hud = Hud::of(&session, Some(&frame), INVITE, EN);
                let fraction = hud.stamina.expect("a living player has a gauge").fraction;
                assert!(
                    (fraction - f32::from(served) / 100.0).abs() < 1e-6,
                    "tick {tick}: the server says {served} percent, the bar shows {fraction}"
                );
                let sprint = hud
                    .bar
                    .expect("the bar is drawn")
                    .cells
                    .into_iter()
                    .find(|cell| cell.key.as_deref() == Some("Shift"))
                    .expect("the sprint cell");
                assert_eq!(
                    sprint.state == CellState::Active,
                    served > 0,
                    "tick {tick}: {served} percent"
                );
                seen.0 |= served == 100;
                seen.1 |= (1..100).contains(&served);
                seen.2 |= served == 0;
            }
            assert_eq!(
                seen,
                (true, true, true),
                "the gauge was full, partly spent and too low to run"
            );
        }
    }

    #[test]
    fn there_is_no_stamina_bar_while_downed_or_dead_or_before_the_first_snapshot() {
        let session = session_in_room();
        let downed = player(
            YOU,
            WireLife::Downed {
                bleed_secs_left: 20.0,
                revive_progress: None,
            },
        );
        assert_eq!(
            Hud::of(&session, Some(&frame(vec![downed])), INVITE, EN).stamina,
            None
        );
        let dead = player(YOU, WireLife::Dead);
        assert_eq!(
            Hud::of(&session, Some(&frame(vec![dead])), INVITE, EN).stamina,
            None
        );
        assert_eq!(Hud::of(&session, None, INVITE, EN).stamina, None);
    }

    fn with_two_weapons(life: WireLife) -> PlayerView {
        let mut me = player(YOU, life);
        me.loadout = loadout(WireWeaponKind::Bow, Some(WireWeaponKind::Sword));
        me
    }

    /// 조작 바의 칸을 「키 글자 상태」로 적은 것입니다. 무기 칸은 키 대신 `-`를 씁니다.
    fn camp_lines(panel: &CampPanel) -> Vec<&str> {
        panel.rows.iter().map(|row| row.text.as_str()).collect()
    }

    fn bar_cells(hud: &Hud) -> Vec<String> {
        hud.bar
            .as_ref()
            .expect("the bar is drawn")
            .cells
            .iter()
            .map(|cell| {
                format!(
                    "{} {} {:?}",
                    cell.key.as_deref().unwrap_or("-"),
                    cell.label,
                    cell.state
                )
            })
            .collect()
    }

    #[test]
    fn the_bar_is_mine_with_my_weapons_and_my_f_and_stays_while_downed() {
        let session = session_in_room();
        let mut me = with_two_weapons(alive(100));
        me.prompt = Some(WirePrompt::TakeWeapon(WireWeaponKind::Spear));
        let mut ally = player(2, alive(100));
        ally.loadout = loadout(WireWeaponKind::Crossbow, None);
        ally.prompt = Some(WirePrompt::OpenChest);

        let hud = Hud::of(&session, Some(&frame(vec![me, ally])), INVITE, EN);
        let cells = bar_cells(&hud);
        assert_eq!(cells[0], "- BOW Held");
        assert_eq!(cells[1], "- SWORD Active");
        assert!(
            cells.contains(&"F TAKE SPEAR Active".to_string()),
            "{cells:?}"
        );

        let mut downed = with_two_weapons(WireLife::Downed {
            bleed_secs_left: 20.0,
            revive_progress: None,
        });
        downed.prompt = None;
        let hud = Hud::of(&session, Some(&frame(vec![downed])), INVITE, EN);
        let cells = bar_cells(&hud);
        assert_eq!(
            cells[0], "- BOW Held",
            "a downed player still holds the weapon"
        );
        assert_eq!(cells[1], "- SWORD Active");
    }

    #[test]
    fn there_is_no_bar_before_the_first_snapshot_or_while_the_character_is_not_in_the_room() {
        let session = session_in_room();
        assert_eq!(Hud::of(&session, None, INVITE, EN).bar, None);
        assert_eq!(
            Hud::of(
                &session,
                Some(&frame(vec![player(2, alive(100))])),
                INVITE,
                EN
            )
            .bar,
            None,
            "only my own character makes a bar"
        );
        assert_eq!(Hud::none().bar, None);
    }

    #[test]
    fn the_bar_follows_the_language_of_the_screen() {
        let session = session_in_room();
        let me = with_two_weapons(alive(100));
        let hud = |lang| Hud::of(&session, Some(&frame(vec![me.clone()])), INVITE, lang);

        assert!(bar_cells(&hud(KO)).contains(&"G 버리기 Active".to_string()));
        assert!(bar_cells(&hud(EN)).contains(&"G DROP Active".to_string()));
    }

    #[test]
    fn the_bar_is_drawn_in_the_camp_and_the_result_too() {
        let session = session_in_room();
        let camp = WirePhase::Camp {
            ready: vec![],
            starting_in: None,
            struck: vec![],
        };
        let debrief = WirePhase::Debrief {
            outcome: WireOutcome::Victory,
            secs_left: 5.0,
            confirmed: vec![],
        };
        for (phase, last) in [(camp, "R READY Active"), (debrief, "Enter TO CAMP Active")] {
            let mut frame = frame(vec![with_two_weapons(alive(100))]);
            frame.phase = phase.clone();
            let cells = bar_cells(&Hud::of(&session, Some(&frame), INVITE, EN));
            assert_eq!(cells.last().map(String::as_str), Some(last), "{phase:?}");
        }
    }

    fn with_help_open(mut session: Session) -> Session {
        if let Session::InRoom(joined) = &mut session {
            joined.help_window = crate::help::HelpWindow::Open;
        }
        session
    }

    #[test]
    fn the_help_window_lists_every_key_with_what_it_does_and_only_while_it_is_open() {
        let closed = session_in_room();
        let frame = frame(vec![player(YOU, alive(100))]);
        assert_eq!(Hud::of(&closed, Some(&frame), INVITE, EN).help, None);

        let open = with_help_open(session_in_room());
        let panel = Hud::of(&open, Some(&frame), INVITE, KO)
            .help
            .expect("the window is open");
        assert_eq!(panel.rows.len(), Control::ALL.len());
        let row = |keys: &str| {
            panel
                .rows
                .iter()
                .find(|row| row.keys == keys)
                .unwrap_or_else(|| panic!("no row for {keys}: {:?}", panel.rows))
        };
        assert_eq!(row("L").what, "언어 바꾸기");
        assert_eq!(row("H").what, "이 창을 열고 닫기");
        assert_eq!(row("좌클릭").what, "공격 (마우스로 조준)");
        assert_eq!(row("Esc").what, "방 나가기");

        let english = Hud::of(&open, Some(&frame), INVITE, EN).help.unwrap();
        assert!(english.rows.iter().any(|row| row.keys == "LEFT CLICK"));
    }

    #[test]
    fn the_help_window_shows_before_the_first_snapshot_and_on_the_result_screen_too() {
        let open = with_help_open(session_in_room());
        assert!(Hud::of(&open, None, INVITE, EN).help.is_some());

        let mut result = frame(vec![player(YOU, alive(100))]);
        result.phase = WirePhase::Debrief {
            outcome: WireOutcome::Victory,
            secs_left: 5.0,
            confirmed: vec![],
        };
        assert!(Hud::of(&open, Some(&result), INVITE, EN).help.is_some());
    }

    #[test]
    fn the_two_keys_for_the_help_window_and_leaving_are_always_told_in_the_room() {
        let session = session_in_room();
        let frame = frame(vec![player(YOU, alive(100))]);

        assert_eq!(
            Hud::of(&session, Some(&frame), INVITE, EN).keys.as_deref(),
            Some("H  CONTROLS      Esc  LEAVE")
        );
        assert_eq!(
            Hud::of(&session, Some(&frame), INVITE, KO).keys.as_deref(),
            Some("H  조작법      Esc  나가기")
        );
        assert_eq!(
            Hud::of(&session, None, INVITE, EN).keys.as_deref(),
            Some("H  CONTROLS      Esc  LEAVE"),
            "before the first snapshot too"
        );
        assert_eq!(Hud::none().keys, None, "not on the start screen");
    }

    /// 방이 `phase`인 스냅샷이 도착해서 세션이 받았습니다. 호출마다 Tick이 늘어납니다.
    fn deliver_phase(session: &mut Session, phase: WirePhase) {
        use std::sync::atomic::{AtomicU64, Ordering};
        static TICK: AtomicU64 = AtomicU64::new(1);
        let sim = Sim::new(Tuning::default(), Seed(1));
        let mut snapshot = caravan_protocol::Snapshot::from_sim(&sim);
        snapshot.phase = phase;
        snapshot.tick = TICK.fetch_add(1, Ordering::Relaxed);
        session.on_event(ClientEvent::Message(ServerMsg::Snapshot(Box::new(
            snapshot,
        ))));
    }

    #[test]
    fn a_new_phase_shows_its_line_for_four_seconds_and_dawn_shows_none() {
        let mut session = session_in_room();
        let drawn = frame(vec![player(YOU, alive(100))]);
        let goal = |session: &Session, lang| Hud::of(session, Some(&drawn), INVITE, lang).goal;
        assert_eq!(goal(&session, KO), None, "before any snapshot");

        deliver_phase(
            &mut session,
            WirePhase::Day {
                day: 1,
                secs_left: 60.0,
            },
        );
        session.advance(0.0);
        assert_eq!(
            goal(&session, KO).as_deref(),
            Some("자원을 모아 감시탑을 지으십시오")
        );
        assert_eq!(
            goal(&session, EN).as_deref(),
            Some("GATHER RESOURCES AND BUILD WATCHTOWERS")
        );

        session.advance(3.9);
        assert!(goal(&session, KO).is_some(), "3.9 seconds in");
        session.advance(0.2);
        assert_eq!(goal(&session, KO), None, "4.1 seconds in");

        deliver_phase(
            &mut session,
            WirePhase::Night {
                day: 1,
                wave_count: 3,
                step: WireNightStep::Fighting { wave: 1 },
            },
        );
        session.advance(0.0);
        assert_eq!(goal(&session, KO).as_deref(), Some("마차를 지키십시오"));

        deliver_phase(
            &mut session,
            WirePhase::Dawn {
                next_day: 2,
                secs_left: 10.0,
            },
        );
        session.advance(0.0);
        assert_eq!(goal(&session, KO), None, "dawn has no line");

        deliver_phase(
            &mut session,
            WirePhase::Camp {
                ready: vec![],
                starting_in: None,
                struck: vec![],
            },
        );
        session.advance(0.0);
        assert_eq!(
            goal(&session, KO).as_deref(),
            Some("준비가 되면 R을 누르십시오")
        );
    }

    #[test]
    fn the_boss_line_replaces_the_night_line_when_the_boss_appears() {
        let mut session = session_in_room();
        let drawn = frame(vec![player(YOU, alive(100))]);
        deliver_phase(
            &mut session,
            WirePhase::Night {
                day: 3,
                wave_count: 3,
                step: WireNightStep::Fighting { wave: 3 },
            },
        );
        session.advance(0.0);
        session.advance(5.0);
        assert_eq!(Hud::of(&session, Some(&drawn), INVITE, KO).goal, None);

        deliver_phase(
            &mut session,
            WirePhase::Night {
                day: 3,
                wave_count: 3,
                step: boss_step(),
            },
        );
        session.advance(0.0);
        assert_eq!(
            Hud::of(&session, Some(&drawn), INVITE, KO).goal.as_deref(),
            Some("보스를 쓰러뜨리십시오")
        );
    }

    fn alive_doing(interaction: WireInteraction) -> WireLife {
        WireLife::Alive {
            hp: 100,
            max_hp: 100,
            carried: 0,
            stamina_points: 16_000,
            interaction: Some(interaction),
            build_refusal: None,
            buffs: WireBuffs::NONE,
        }
    }

    fn alive_with_buffs(haste: bool, swift: bool) -> WireLife {
        WireLife::Alive {
            hp: 100,
            max_hp: 100,
            carried: 0,
            stamina_points: 16_000,
            interaction: None,
            build_refusal: None,
            buffs: WireBuffs { haste, swift },
        }
    }

    #[test]
    fn the_names_of_my_buffs_are_shown_while_they_last_and_never_those_of_an_ally() {
        let session = session_in_room();
        let shown = |haste, swift| {
            let me = player(YOU, alive_with_buffs(haste, swift));
            Hud::of(&session, Some(&frame(vec![me])), INVITE, EN).buffs
        };
        assert_eq!(shown(false, false), None, "no buff, no line");
        assert_eq!(shown(true, false).as_deref(), Some("HASTE"));
        assert_eq!(shown(false, true).as_deref(), Some("SWIFT"));
        assert_eq!(shown(true, true).as_deref(), Some("HASTE  SWIFT"));

        let ally = player(2, alive_with_buffs(true, true));
        let hud = Hud::of(
            &session,
            Some(&frame(vec![player(YOU, alive(100)), ally])),
            INVITE,
            EN,
        );
        assert_eq!(hud.buffs, None, "the buffs of an ally are not mine");

        assert_eq!(Hud::of(&session, None, INVITE, EN).buffs, None);
    }

    #[test]
    fn my_buffs_are_not_shown_in_the_result() {
        let session = session_in_room();
        let mut frame = frame(vec![player(YOU, alive_with_buffs(true, true))]);
        frame.phase = WirePhase::Debrief {
            outcome: WireOutcome::Victory,
            secs_left: 5.0,
            confirmed: vec![],
        };

        let hud = Hud::of(&session, Some(&frame), INVITE, EN);

        assert_eq!(hud.buffs, None);
    }

    #[test]
    fn the_stamina_of_another_player_is_not_shown() {
        let session = session_in_room();
        let tired_ally = player(2, alive_with_stamina(800));
        let hud = Hud::of(
            &session,
            Some(&frame(vec![player(YOU, alive(100)), tired_ally])),
            INVITE,
            EN,
        );
        assert_eq!(hud.stamina.unwrap().fraction, 1.0, "only mine");
        assert_eq!(hud.allies[0].meter.label, "P2  100 / 100");
    }

    #[test]
    fn a_bar_is_empty_when_the_maximum_is_zero_and_never_leaves_zero_to_one() {
        assert_eq!(bar_fraction(0, 0), 0.0);
        assert_eq!(bar_fraction(50, 0), 0.0);
        assert_eq!(bar_fraction(25, 100), 0.25);
        assert_eq!(bar_fraction(0, 100), 0.0);
        assert_eq!(bar_fraction(150, 100), 1.0);
    }

    #[test]
    fn a_player_on_my_team_is_listed_as_an_ally() {
        let session = session_in_room();
        let teammate = PlayerView {
            team: Team::CARAVAN,
            ..player(2, alive(40))
        };
        let hud = Hud::of(
            &session,
            Some(&frame(vec![player(YOU, alive(72)), teammate])),
            INVITE,
            EN,
        );
        let labels: Vec<&str> = hud.allies.iter().map(|a| a.meter.label.as_str()).collect();
        assert_eq!(labels, ["P2  40 / 100"]);
    }

    #[test]
    fn every_meter_and_camp_row_of_a_player_carries_the_seat_of_that_player_number() {
        let session = session_in_room();
        let players = vec![
            player(YOU, alive(72)),
            player(2, alive(40)),
            player(3, alive(60)),
        ];

        let expedition = Hud::of(&session, Some(&frame(players.clone())), INVITE, EN);
        assert_eq!(expedition.me.unwrap().seat, Seat::of(YOU));
        let ally_seats: Vec<Seat> = expedition.allies.iter().map(|ally| ally.seat).collect();
        assert_eq!(ally_seats, [Seat::of(2), Seat::of(3)]);

        let mut camp = camp_frame(vec![], None);
        camp.players = players;
        let in_camp = Hud::of(&session, Some(&camp), INVITE, KO);
        let row_seats: Vec<Seat> = in_camp
            .camp
            .unwrap()
            .rows
            .iter()
            .map(|row| row.seat)
            .collect();
        assert_eq!(
            row_seats,
            [Seat::of(YOU), Seat::of(2), Seat::of(3)],
            "the row of a player is in the colour of that player"
        );
    }

    #[test]
    fn the_seat_of_a_player_does_not_change_with_the_language_or_the_state_of_the_player() {
        let session = session_in_room();
        let downed = WireLife::Downed {
            bleed_secs_left: 20.0,
            revive_progress: None,
        };
        let seat_of_ally = |lang, life: WireLife| {
            let players = vec![player(YOU, alive(100)), player(2, life)];
            Hud::of(&session, Some(&frame(players)), INVITE, lang).allies[0].seat
        };

        let alive_en = seat_of_ally(EN, alive(100));
        assert_eq!(seat_of_ally(KO, alive(100)), alive_en);
        assert_eq!(seat_of_ally(EN, downed), alive_en);
        assert_eq!(seat_of_ally(EN, WireLife::Dead), alive_en);
    }

    #[test]
    fn a_player_on_a_hostile_team_is_not_listed_as_an_ally() {
        let session = session_in_room();
        let rival = PlayerView {
            team: Team(2),
            ..player(2, alive(40))
        };
        let hud = Hud::of(
            &session,
            Some(&frame(vec![player(YOU, alive(72)), rival])),
            INVITE,
            EN,
        );
        assert_eq!(hud.allies, []);
    }

    #[test]
    fn a_downed_ally_being_revived_shows_the_progress() {
        let session = session_in_room();
        let ally = player(
            2,
            WireLife::Downed {
                bleed_secs_left: 20.0,
                revive_progress: Some(0.4),
            },
        );
        let hud = Hud::of(
            &session,
            Some(&frame(vec![player(YOU, alive(100)), ally])),
            INVITE,
            EN,
        );
        assert_eq!(hud.allies[0].meter.label, "P2  REVIVING 40%");
    }

    #[test]
    fn while_downed_the_bleed_countdown_and_the_revive_bar_are_shown() {
        let session = session_in_room();
        let bleeding = player(
            YOU,
            WireLife::Downed {
                bleed_secs_left: 23.0,
                revive_progress: None,
            },
        );
        let hud_bleeding = Hud::of(&session, Some(&frame(vec![bleeding])), INVITE, EN);
        assert_eq!(
            hud_bleeding.bleed.as_deref(),
            Some("DOWNED  BLEEDING OUT IN 23s")
        );
        assert_eq!(hud_bleeding.action, None);
        assert_eq!(hud_bleeding.me.unwrap().meter.label, "YOU  DOWNED");

        let rescued = player(
            YOU,
            WireLife::Downed {
                bleed_secs_left: 23.0,
                revive_progress: Some(0.25),
            },
        );
        let hud_rescued = Hud::of(&session, Some(&frame(vec![rescued])), INVITE, EN);
        let action = hud_rescued.action.unwrap();
        assert_eq!(action.label, "BEING REVIVED");
        assert!((action.fraction - 0.25).abs() < 1e-6);
    }

    #[test]
    fn reviving_a_teammate_shows_a_progress_bar() {
        let session = session_in_room();
        let reviver = player(
            YOU,
            WireLife::Alive {
                hp: 100,
                max_hp: 100,
                carried: 0,
                stamina_points: 16_000,
                interaction: Some(WireInteraction::Reviving {
                    target: 2,
                    progress: 0.5,
                }),
                build_refusal: None,
                buffs: WireBuffs::NONE,
            },
        );
        let action = Hud::of(&session, Some(&frame(vec![reviver])), INVITE, EN)
            .action
            .unwrap();
        assert_eq!(action.label, "REVIVING P2");
        assert_eq!(action.fraction, 0.5);
    }

    #[test]
    fn repairing_the_tower_shows_its_hp_as_the_progress() {
        let session = session_in_room();
        let repairer = player(
            YOU,
            WireLife::Alive {
                hp: 100,
                max_hp: 100,
                carried: 0,
                stamina_points: 16_000,
                interaction: Some(WireInteraction::Repairing {
                    target: WireRepairTarget::Tower { tower: 1 },
                    stash_short: false,
                }),
                build_refusal: None,
                buffs: WireBuffs::NONE,
            },
        );
        let action = Hud::of(&session, Some(&frame(vec![repairer])), INVITE, EN)
            .action
            .unwrap();
        assert_eq!(action.label, "REPAIRING TOWER  250 / 300");
        assert!((action.fraction - 250.0 / 300.0).abs() < 1e-6);
    }

    #[test]
    fn repairing_the_wagon_shows_its_hp_as_the_progress() {
        let session = session_in_room();
        let repairer = player(
            YOU,
            WireLife::Alive {
                hp: 100,
                max_hp: 100,
                carried: 0,
                stamina_points: 16_000,
                interaction: Some(WireInteraction::Repairing {
                    target: WireRepairTarget::Wagon,
                    stash_short: false,
                }),
                build_refusal: None,
                buffs: WireBuffs::NONE,
            },
        );
        let mut frame = frame(vec![repairer]);
        frame.wagon = WireWagon {
            hp: 300,
            max_hp: 500,
        };
        let action = Hud::of(&session, Some(&frame), INVITE, EN).action.unwrap();
        assert_eq!(action.label, "REPAIRING WAGON  300 / 500");
        assert!((action.fraction - 0.6).abs() < 1e-6);
    }

    fn repairer_of_the_wagon(stash_short: bool) -> PlayerView {
        player(
            YOU,
            WireLife::Alive {
                hp: 100,
                max_hp: 100,
                carried: 0,
                stamina_points: 16_000,
                interaction: Some(WireInteraction::Repairing {
                    target: WireRepairTarget::Wagon,
                    stash_short,
                }),
                build_refusal: None,
                buffs: WireBuffs::NONE,
            },
        )
    }

    #[test]
    fn a_repair_the_stash_cannot_pay_says_so_and_keeps_showing_the_repair() {
        let session = session_in_room();
        let hud = Hud::of(
            &session,
            Some(&frame(vec![repairer_of_the_wagon(true)])),
            INVITE,
            EN,
        );

        assert_eq!(
            hud.refusal.as_deref(),
            Some("CANNOT REPAIR: NOT ENOUGH IN THE STASH")
        );
        assert_eq!(
            hud.action.map(|action| action.label).as_deref(),
            Some("REPAIRING WAGON  400 / 500"),
            "the bar still says what the player is trying to do"
        );
    }

    #[test]
    fn a_repair_the_stash_can_pay_shows_no_refusal() {
        let session = session_in_room();
        let hud = Hud::of(
            &session,
            Some(&frame(vec![repairer_of_the_wagon(false)])),
            INVITE,
            EN,
        );
        assert_eq!(hud.refusal, None);
    }

    #[test]
    fn a_repair_refusal_of_another_player_is_not_shown_to_me() {
        let session = session_in_room();
        let other = PlayerView {
            id: 2,
            ..repairer_of_the_wagon(true)
        };
        let hud = Hud::of(
            &session,
            Some(&frame(vec![player(YOU, alive(100)), other])),
            INVITE,
            EN,
        );
        assert_eq!(hud.refusal, None);
    }

    #[test]
    fn gathering_shows_what_is_left_in_the_node() {
        let session = session_in_room();
        let gatherer = player(
            YOU,
            WireLife::Alive {
                hp: 100,
                max_hp: 100,
                carried: 3,
                stamina_points: 16_000,
                interaction: Some(WireInteraction::Gathering { node: 1 }),
                build_refusal: None,
                buffs: WireBuffs::NONE,
            },
        );
        let action = Hud::of(&session, Some(&frame(vec![gatherer])), INVITE, EN)
            .action
            .unwrap();
        assert_eq!(action.label, "GATHERING  9 / 15");
        assert!((action.fraction - 9.0 / 15.0).abs() < 1e-6);
    }

    #[test]
    fn opening_a_chest_shows_how_far_the_opening_has_come() {
        let session = session_in_room();
        let opener = player(
            YOU,
            WireLife::Alive {
                hp: 100,
                max_hp: 100,
                carried: 0,
                stamina_points: 16_000,
                interaction: Some(WireInteraction::Opening {
                    chest: 3,
                    progress: 0.4,
                }),
                build_refusal: None,
                buffs: WireBuffs::NONE,
            },
        );

        let action = Hud::of(&session, Some(&frame(vec![opener])), INVITE, EN)
            .action
            .unwrap();

        assert_eq!(action.label, "OPENING CHEST");
        assert_eq!(action.fraction, 0.4);
    }

    #[test]
    fn a_full_load_says_where_to_take_it() {
        assert_eq!(carry_text(9, 10, EN), "CARRY  9 / 10");
        assert_eq!(
            carry_text(10, 10, EN),
            "CARRY  10 / 10  FULL - TAKE IT TO THE WAGON"
        );
    }

    #[test]
    fn what_i_carry_is_shown_against_the_capacity_only_while_i_am_alive() {
        let session = session_in_room();
        let carrying = player(
            YOU,
            WireLife::Alive {
                hp: 100,
                max_hp: 100,
                carried: 7,
                stamina_points: 16_000,
                interaction: None,
                build_refusal: None,
                buffs: WireBuffs::NONE,
            },
        );
        let hud = Hud::of(&session, Some(&frame(vec![carrying])), INVITE, EN);
        assert_eq!(hud.carry.as_deref(), Some("CARRY  7 / 10"));

        let downed = player(
            YOU,
            WireLife::Downed {
                bleed_secs_left: 20.0,
                revive_progress: None,
            },
        );
        assert_eq!(
            Hud::of(&session, Some(&frame(vec![downed])), INVITE, EN).carry,
            None
        );
        assert_eq!(Hud::of(&session, None, INVITE, EN).carry, None);
    }

    #[test]
    fn building_a_tower_shows_the_progress_of_the_site() {
        let session = session_in_room();
        let builder = player(
            YOU,
            WireLife::Alive {
                hp: 100,
                max_hp: 100,
                carried: 0,
                stamina_points: 16_000,
                interaction: Some(WireInteraction::Building { tower: 2 }),
                build_refusal: None,
                buffs: WireBuffs::NONE,
            },
        );
        let mut frame = frame(vec![builder]);
        frame.towers.push(WireTower {
            id: 2,
            tile: WireTile { x: 16, y: 11 },
            kind: WireStructureKind::Watchtower,
            state: WireTowerState::Building { progress: 0.4 },
        });
        let hud = Hud::of(&session, Some(&frame), INVITE, EN);
        let action = hud.action.unwrap();
        assert_eq!(action.label, "BUILDING TOWER");
        assert_eq!(action.fraction, 0.4);
        assert_eq!(hud.refusal, None);
    }

    #[test]
    fn every_reason_a_build_is_refused_has_its_own_text() {
        let session = session_in_room();
        let reasons = [
            (WireCannotBuild::NotEnoughStash, "NOT ENOUGH IN THE STASH"),
            (WireCannotBuild::TowerLimit, "TOWER LIMIT REACHED"),
            (WireCannotBuild::OutsideVillage, "TOO FAR FROM THE WAGON"),
            (WireCannotBuild::TileTaken, "THE TILE IS TAKEN"),
            (
                WireCannotBuild::WouldBlockPath,
                "IT WOULD BLOCK THE WAY TO THE WAGON",
            ),
            (WireCannotBuild::InCamp, "NOTHING CAN BE BUILT IN THE CAMP"),
        ];
        let mut texts = Vec::new();
        for (why, expected) in reasons {
            let refused = player(
                YOU,
                WireLife::Alive {
                    hp: 100,
                    max_hp: 100,
                    carried: 0,
                    stamina_points: 16_000,
                    interaction: None,
                    build_refusal: Some(WireBuildRefusal {
                        tile: WireTile { x: 3, y: 4 },
                        why,
                    }),
                    buffs: WireBuffs::NONE,
                },
            );
            let hud = Hud::of(&session, Some(&frame(vec![refused])), INVITE, EN);
            let text = hud.refusal.expect("the reason is shown");
            assert_eq!(text, format!("CANNOT BUILD: {expected}"));
            texts.push(text);
        }
        texts.sort();
        texts.dedup();
        assert_eq!(texts.len(), reasons.len(), "no two reasons share a text");
    }

    #[test]
    fn a_refusal_of_another_player_is_not_shown_to_me() {
        let session = session_in_room();
        let refused = player(
            2,
            WireLife::Alive {
                hp: 100,
                max_hp: 100,
                carried: 0,
                stamina_points: 16_000,
                interaction: None,
                build_refusal: Some(WireBuildRefusal {
                    tile: WireTile { x: 3, y: 4 },
                    why: WireCannotBuild::TileTaken,
                }),
                buffs: WireBuffs::NONE,
            },
        );
        let hud = Hud::of(
            &session,
            Some(&frame(vec![player(YOU, alive(100)), refused])),
            INVITE,
            EN,
        );
        assert_eq!(hud.refusal, None);
    }

    fn camp_frame(ready: Vec<u32>, starting_in: Option<f32>) -> Frame {
        let mut frame = frame(vec![
            player(YOU, alive(100)),
            player(2, alive(100)),
            player(3, alive(100)),
        ]);
        frame.expedition = 0;
        frame.phase = WirePhase::Camp {
            ready,
            starting_in,
            struck: vec![],
        };
        frame
    }

    #[test]
    fn the_camp_lists_every_player_with_who_is_ready_and_the_bar_says_what_r_does() {
        let session = session_in_room();

        let none_ready = Hud::of(&session, Some(&camp_frame(vec![], None)), INVITE, EN);
        let panel = none_ready.camp.clone().expect("the camp shows the list");
        assert_eq!(
            camp_lines(&panel),
            ["PLAYER 1  (YOU)  ...", "PLAYER 2  ...", "PLAYER 3  ..."]
        );
        assert_eq!(
            bar_cells(&none_ready).last().map(String::as_str),
            Some("R READY Active")
        );
        assert_eq!(panel.countdown, None);

        let two_ready = Hud::of(&session, Some(&camp_frame(vec![1, 3], None)), INVITE, EN);
        let panel = two_ready.camp.clone().unwrap();
        assert_eq!(
            camp_lines(&panel),
            ["PLAYER 1  (YOU)  READY", "PLAYER 2  ...", "PLAYER 3  READY"],
            "one ready does not hide the others"
        );
        assert_eq!(
            bar_cells(&two_ready).last().map(String::as_str),
            Some("R CANCEL Active"),
            "I am ready, so R takes it back"
        );
    }

    fn with_roster(session: Session, members: &[(u32, &str)]) -> Session {
        with_presence(
            session,
            &members
                .iter()
                .map(|&(id, name)| (id, name, true))
                .collect::<Vec<_>>(),
        )
    }

    /// 명단의 각 항목은 (플레이어 번호, 이름, 자리에 있는지)입니다.
    fn with_presence(mut session: Session, members: &[(u32, &str, bool)]) -> Session {
        let members = members
            .iter()
            .map(|&(id, name, here)| WireMember {
                id,
                name: name.to_string(),
                here,
            })
            .collect();
        session.on_event(ClientEvent::Message(ServerMsg::Roster(WireRoster {
            revision: 1,
            members,
        })));
        session
    }

    #[test]
    fn the_ready_list_shows_the_names_and_a_player_the_roster_lacks_keeps_a_number() {
        let session = with_roster(session_in_room(), &[(1, "KANG"), (2, "MIRO")]);

        let panel = Hud::of(&session, Some(&camp_frame(vec![2], None)), INVITE, EN)
            .camp
            .unwrap();

        assert_eq!(
            camp_lines(&panel),
            ["KANG  (YOU)  ...", "MIRO  READY", "PLAYER 3  ..."],
            "player 3 has no name in the roster yet"
        );
    }

    #[test]
    fn a_player_who_is_away_shows_as_away_whether_or_not_he_was_ready() {
        let session = with_presence(
            session_in_room(),
            &[(1, "KANG", true), (2, "MIRO", false), (3, "JUNE", false)],
        );

        let panel = Hud::of(&session, Some(&camp_frame(vec![1, 3], None)), INVITE, EN)
            .camp
            .unwrap();

        assert_eq!(
            camp_lines(&panel),
            ["KANG  (YOU)  READY", "MIRO  AWAY", "JUNE  AWAY"],
            "someone who is away does not hold up the others, so his ready does not matter"
        );
    }

    #[test]
    fn i_am_shown_as_away_when_the_server_counts_me_as_away() {
        let session = with_presence(session_in_room(), &[(1, "KANG", false), (2, "MIRO", true)]);

        let panel = Hud::of(&session, Some(&camp_frame(vec![], None)), INVITE, EN)
            .camp
            .unwrap();

        assert_eq!(camp_lines(&panel)[..2], ["KANG  (YOU)  AWAY", "MIRO  ..."]);
    }

    #[test]
    fn the_camp_shows_the_room_code_with_what_c_copies_and_the_expedition_shows_it_below() {
        let session = session_in_room();
        let camp_frame = camp_frame(vec![], None);
        let line = |kind, copied| {
            let hud = Hud::of(&session, Some(&camp_frame), Invite { kind, copied }, EN);
            assert_eq!(hud.room, None, "the camp has the room code in its list");
            hud.camp.unwrap().room_line
        };

        assert_eq!(line(InviteKind::Link, false), "ROOM test   C  COPY LINK");
        assert_eq!(line(InviteKind::Code, false), "ROOM test   C  COPY CODE");
        assert_eq!(line(InviteKind::Link, true), "ROOM test   LINK COPIED");
        assert_eq!(line(InviteKind::Code, true), "ROOM test   CODE COPIED");

        let expedition = Hud::of(
            &session,
            Some(&frame(vec![player(YOU, alive(100))])),
            INVITE,
            EN,
        );
        assert_eq!(expedition.room.as_deref(), Some("ROOM test"));
        assert_eq!(expedition.camp, None);
    }

    #[test]
    fn the_countdown_is_shown_only_while_everyone_is_ready_and_rounds_up() {
        let session = session_in_room();
        let shown = |starting_in| {
            Hud::of(
                &session,
                Some(&camp_frame(vec![1, 2, 3], starting_in)),
                INVITE,
                EN,
            )
            .camp
            .unwrap()
            .countdown
        };

        assert_eq!(shown(Some(3.0)), Some("STARTING IN 3".to_string()));
        assert_eq!(shown(Some(0.4)), Some("STARTING IN 1".to_string()));
        assert_eq!(shown(None), None);
    }

    #[test]
    fn the_camp_has_no_expedition_or_stash_and_other_stages_have_no_list() {
        let session = session_in_room();

        let camp = Hud::of(&session, Some(&camp_frame(vec![], None)), INVITE, EN);
        assert_eq!(camp.expedition, None);
        assert_eq!(camp.stash, None);
        assert_eq!(
            camp.carry, None,
            "what a player carries is the expedition's"
        );
        assert_eq!(camp.banner, None);

        let expedition = Hud::of(
            &session,
            Some(&frame(vec![player(YOU, alive(100))])),
            INVITE,
            EN,
        );
        assert_eq!(expedition.camp, None);
        assert!(expedition.stash.is_some());
        assert_eq!(expedition.carry.as_deref(), Some("CARRY  0 / 10"));
    }

    fn debrief_frame(outcome: WireOutcome, secs_left: f32, confirmed: Vec<u32>) -> Frame {
        let mut frame = frame(vec![player(YOU, alive(100)), player(2, alive(100))]);
        frame.phase = WirePhase::Debrief {
            outcome,
            secs_left,
            confirmed,
        };
        frame
    }

    /// 행은 (이름, 처치, 부활, 쓰러짐, 맡긴 자원)입니다.
    fn report_of_expedition(
        expedition: u32,
        elapsed_secs: u32,
        rows: &[(&str, [u32; 4])],
    ) -> WireReport {
        WireReport {
            expedition,
            day: 3,
            elapsed_secs,
            tower_kills: 41,
            rows: rows
                .iter()
                .map(
                    |&(name, [kills, revives, downs, deposited])| WireRecordRow {
                        name: name.to_string(),
                        kills,
                        revives,
                        downs,
                        deposited,
                    },
                )
                .collect(),
        }
    }

    fn with_report(mut session: Session, report: WireReport) -> Session {
        session.on_event(ClientEvent::Message(ServerMsg::Debrief(report)));
        session
    }

    #[test]
    fn the_result_is_shown_with_the_confirmations_and_the_time_until_the_camp() {
        let session = session_in_room();

        let failed = Hud::of(
            &session,
            Some(&debrief_frame(WireOutcome::Defeat, 59.6, vec![])),
            INVITE,
            EN,
        );
        let panel = failed.debrief.expect("the result screen has its panel");
        assert_eq!(panel.title, "EXPEDITION FAILED");
        assert_eq!(panel.action, "Enter  BACK TO CAMP  (0 / 2)");
        assert_eq!(panel.countdown, "BACK TO CAMP IN 60s");
        assert_eq!(panel.tone, BannerTone::Bad);
        assert_eq!(failed.banner, None);

        let other_confirmed = Hud::of(
            &session,
            Some(&debrief_frame(WireOutcome::Defeat, 40.0, vec![2])),
            INVITE,
            EN,
        )
        .debrief
        .unwrap();
        assert_eq!(
            other_confirmed.action, "Enter  BACK TO CAMP  (1 / 2)",
            "I still have to confirm"
        );
        assert_eq!(other_confirmed.countdown, "BACK TO CAMP IN 40s");

        let i_confirmed = Hud::of(
            &session,
            Some(&debrief_frame(WireOutcome::Defeat, 40.0, vec![1])),
            INVITE,
            EN,
        )
        .debrief
        .unwrap();
        assert_eq!(i_confirmed.action, "WAITING FOR THE OTHERS  (1 / 2)");

        let won = Hud::of(
            &session,
            Some(&debrief_frame(WireOutcome::Victory, 1.0, vec![])),
            INVITE,
            EN,
        );
        assert_eq!(won.camp, None);
        assert_eq!(won.day, None);
        let panel = won.debrief.unwrap();
        assert_eq!(panel.title, "EXPEDITION SUCCESS");
        assert_eq!(panel.tone, BannerTone::Good);

        let during_the_expedition = Hud::of(
            &session,
            Some(&frame(vec![player(YOU, alive(100))])),
            INVITE,
            EN,
        );
        assert_eq!(
            during_the_expedition.debrief, None,
            "only the result screen has the panel"
        );
    }

    #[test]
    fn the_result_does_not_wait_for_a_player_who_is_away() {
        let session = with_presence(session_in_room(), &[(1, "KANG", true), (2, "MIRO", false)]);

        let waiting = Hud::of(
            &session,
            Some(&debrief_frame(WireOutcome::Defeat, 40.0, vec![])),
            INVITE,
            EN,
        )
        .debrief
        .unwrap();
        assert_eq!(
            waiting.action, "Enter  BACK TO CAMP  (0 / 1)",
            "only the one who is here has to confirm"
        );

        let away_confirmed = Hud::of(
            &session,
            Some(&debrief_frame(WireOutcome::Defeat, 40.0, vec![2])),
            INVITE,
            EN,
        )
        .debrief
        .unwrap();
        assert_eq!(
            away_confirmed.action, "Enter  BACK TO CAMP  (0 / 1)",
            "a confirmation of someone who went away is not counted"
        );
    }

    #[test]
    fn the_summary_and_the_table_come_from_the_result_in_the_order_of_its_rows() {
        let session = with_report(
            session_in_room(),
            report_of_expedition(
                2,
                872,
                &[("KANG", [88, 2, 1, 34]), ("MIRO", [61, 0, 3, 52])],
            ),
        );
        let panel = Hud::of(
            &session,
            Some(&debrief_frame(WireOutcome::Victory, 50.0, vec![])),
            INVITE,
            EN,
        )
        .debrief
        .unwrap();

        assert_eq!(
            panel.summary.as_deref(),
            Some("DAYS 3 / 3    TIME 14:32    TOWER KILLS 41")
        );
        assert_eq!(
            panel.table,
            [
                "NAME   KILLS   REVIVES   DOWNS   DEPOSITED",
                "KANG      88         2       1          34",
                "MIRO      61         0       3          52",
            ]
        );
    }

    #[test]
    fn a_long_name_or_a_big_number_widens_its_column_and_every_line_keeps_the_same_columns() {
        let session = with_report(
            session_in_room(),
            report_of_expedition(
                2,
                872,
                &[
                    ("KANG", [1_234_567, 2, 1, 34]),
                    ("A_LONG_NAME", [61, 0, 12, 5]),
                ],
            ),
        );
        let panel = Hud::of(
            &session,
            Some(&debrief_frame(WireOutcome::Victory, 50.0, vec![])),
            INVITE,
            EN,
        )
        .debrief
        .unwrap();

        assert_eq!(
            panel.table,
            [
                "NAME            KILLS   REVIVES   DOWNS   DEPOSITED",
                "KANG          1234567         2       1          34",
                "A_LONG_NAME        61         0      12           5",
            ]
        );
    }

    #[test]
    fn the_days_survived_are_counted_against_the_days_of_the_expedition() {
        let mut report = report_of_expedition(2, 872, &[("KANG", [0, 0, 0, 0])]);
        report.day = 2;
        let session = with_report(session_in_room(), report);

        let panel = Hud::of(
            &session,
            Some(&debrief_frame(WireOutcome::Defeat, 50.0, vec![])),
            INVITE,
            EN,
        )
        .debrief
        .unwrap();

        assert_eq!(
            panel.summary.as_deref(),
            Some("DAYS 2 / 3    TIME 14:32    TOWER KILLS 41")
        );
    }

    #[test]
    fn the_time_is_minutes_and_seconds_with_two_digits_each() {
        let summary_of = |elapsed_secs| {
            let session = with_report(
                session_in_room(),
                report_of_expedition(2, elapsed_secs, &[("KANG", [0, 0, 0, 0])]),
            );
            Hud::of(
                &session,
                Some(&debrief_frame(WireOutcome::Defeat, 50.0, vec![])),
                INVITE,
                EN,
            )
            .debrief
            .unwrap()
            .summary
            .unwrap()
        };

        assert_eq!(summary_of(0), "DAYS 3 / 3    TIME 00:00    TOWER KILLS 41");
        assert_eq!(
            summary_of(307),
            "DAYS 3 / 3    TIME 05:07    TOWER KILLS 41"
        );
        assert_eq!(
            summary_of(3599),
            "DAYS 3 / 3    TIME 59:59    TOWER KILLS 41"
        );
        assert_eq!(
            summary_of(4000),
            "DAYS 3 / 3    TIME 66:40    TOWER KILLS 41",
            "an hour is counted in minutes"
        );
    }

    #[test]
    fn a_result_that_is_missing_or_belongs_to_another_expedition_leaves_the_summary_and_table_empty()
     {
        let frame = debrief_frame(WireOutcome::Defeat, 50.0, vec![]);

        let missing = Hud::of(&session_in_room(), Some(&frame), INVITE, EN)
            .debrief
            .unwrap();
        assert_eq!(missing.summary, None);
        assert!(missing.table.is_empty());
        assert_eq!(
            missing.action, "Enter  BACK TO CAMP  (0 / 2)",
            "the confirmations do not wait for the result"
        );

        let earlier = with_report(
            session_in_room(),
            report_of_expedition(1, 872, &[("KANG", [88, 2, 1, 34])]),
        );
        let stale = Hud::of(&earlier, Some(&frame), INVITE, EN).debrief.unwrap();
        assert_eq!(
            stale.summary, None,
            "the result of the first expedition is not the second one's"
        );
        assert!(stale.table.is_empty());
        assert_eq!(stale.title, "EXPEDITION FAILED");
    }

    #[test]
    fn the_result_hides_what_the_expedition_left_frozen() {
        let session = session_in_room();
        let debrief = WirePhase::Debrief {
            outcome: WireOutcome::Defeat,
            secs_left: 50.0,
            confirmed: vec![],
        };
        let mut downed = frame(vec![player(
            YOU,
            WireLife::Downed {
                bleed_secs_left: 20.0,
                revive_progress: None,
            },
        )]);
        assert!(Hud::of(&session, Some(&downed), INVITE, EN).bleed.is_some());
        downed.phase = debrief.clone();
        assert_eq!(Hud::of(&session, Some(&downed), INVITE, EN).bleed, None);

        let mut me = player(YOU, alive(100));
        me.prompt = Some(WirePrompt::OpenChest);
        let mut beside_a_chest = frame(vec![me]);
        let f_cell = |hud: &Hud| {
            bar_cells(hud)
                .into_iter()
                .find(|cell| cell.starts_with("F "))
                .expect("the bar has an F cell")
        };
        assert_eq!(
            f_cell(&Hud::of(&session, Some(&beside_a_chest), INVITE, EN)),
            "F OPEN CHEST Active"
        );
        beside_a_chest.phase = debrief;
        let hud = Hud::of(&session, Some(&beside_a_chest), INVITE, EN);
        assert_eq!(
            f_cell(&hud),
            "F OPEN CHEST Inactive",
            "the world is frozen, so F starts nothing"
        );
        assert_eq!(hud.action, None);
        assert!(hud.me.is_some(), "my own meter stays");
    }

    #[test]
    fn the_kind_i_build_and_its_cost_are_on_the_b_cell_during_the_expedition_and_follow_my_choice()
    {
        let session = session_in_room();
        let mut me = player(YOU, alive(100));
        let b_cell = |me: &PlayerView| {
            let hud = Hud::of(&session, Some(&frame(vec![me.clone()])), INVITE, EN);
            bar_cells(&hud)
                .into_iter()
                .find(|cell| cell.starts_with("B "))
                .expect("the bar has a B cell")
        };
        for (kind, label) in [
            (WireStructureKind::SlowTower, "B SLOW TOWER 15 [E] Inactive"),
            (WireStructureKind::StunTower, "B STUN TOWER 20 [E] Inactive"),
            (
                WireStructureKind::HasteTower,
                "B HASTE TOWER 15 [E] Inactive",
            ),
            (
                WireStructureKind::SwiftTower,
                "B SWIFT TOWER 15 [E] Inactive",
            ),
        ] {
            me.build_kind = kind;
            assert_eq!(
                b_cell(&me),
                label,
                "the test frame has an empty stash, so the cell is dark"
            );
        }
    }

    #[test]
    fn the_b_cell_is_plain_and_dark_in_the_camp_and_is_my_kind_and_not_an_allys() {
        let session = session_in_room();
        let hud = Hud::of(&session, Some(&camp_frame(vec![], None)), INVITE, EN);
        assert!(bar_cells(&hud).contains(&"B BUILD Inactive".to_string()));

        let mut ally = player(2, alive(100));
        ally.build_kind = WireStructureKind::StunTower;
        let allies = frame(vec![player(YOU, alive(100)), ally]);
        let hud = Hud::of(&session, Some(&allies), INVITE, EN);
        assert!(
            bar_cells(&hud).contains(&"B WATCHTOWER 10 [E] Inactive".to_string()),
            "{:?}",
            bar_cells(&hud)
        );
    }

    #[test]
    fn a_kind_the_welcome_does_not_list_is_shown_by_its_name_alone_and_is_dark() {
        let session = session_in_room_with(|welcome| {
            welcome
                .world
                .structure_kinds
                .retain(|info| info.kind != WireStructureKind::SlowTower);
        });
        let mut me = player(YOU, alive(100));
        me.build_kind = WireStructureKind::SlowTower;
        let mut rich = frame(vec![me]);
        rich.stash = 1000;
        let hud = Hud::of(&session, Some(&rich), INVITE, EN);
        assert!(
            bar_cells(&hud).contains(&"B SLOW TOWER [E] Inactive".to_string()),
            "no cost to compare with, so it cannot claim to be buildable: {:?}",
            bar_cells(&hud)
        );
    }

    #[test]
    fn the_repair_bar_reads_the_max_hp_of_the_tower_kind_from_the_welcome() {
        let session = session_in_room_with(|welcome| {
            for info in &mut welcome.world.structure_kinds {
                if info.kind == WireStructureKind::SlowTower {
                    info.max_hp = 500;
                }
            }
        });
        let repairer = player(
            YOU,
            WireLife::Alive {
                hp: 100,
                max_hp: 100,
                carried: 0,
                stamina_points: 16_000,
                interaction: Some(WireInteraction::Repairing {
                    target: WireRepairTarget::Tower { tower: 1 },
                    stash_short: false,
                }),
                build_refusal: None,
                buffs: WireBuffs::NONE,
            },
        );
        let mut frame = frame(vec![repairer]);
        frame.towers[0].kind = WireStructureKind::SlowTower;
        let action = Hud::of(&session, Some(&frame), INVITE, EN).action.unwrap();
        assert_eq!(action.label, "REPAIRING TOWER  250 / 500");
        assert_eq!(action.fraction, 0.5);
    }

    #[test]
    fn before_the_room_and_before_the_first_snapshot_a_waiting_notice_is_shown() {
        let connecting = Session::new(request("test"), DEFAULT_SERVER.to_string(), None);
        let banner = Hud::of(&connecting, None, INVITE, EN).banner.unwrap();
        assert_eq!(banner.title, "Connecting... (room test)");
        assert_eq!(banner.tone, BannerTone::Info);

        let in_room = session_in_room();
        let waiting = Hud::of(&in_room, None, INVITE, EN).banner.unwrap();
        assert_eq!(waiting.title, "Waiting for the first snapshot...");
    }

    fn boss_frame(hp: u32, step: WireNightStep) -> Frame {
        let mut frame = frame(vec![player(YOU, alive(100))]);
        frame.phase = WirePhase::Night {
            day: 3,
            wave_count: 3,
            step,
        };
        frame.monsters = vec![MonsterView {
            id: 9,
            kind: WireMonsterKind::Boss,
            effects: WireMonsterEffects::NONE,
            pos: Vec2::new(30.0, 40.0),
            facing: Vec2::new(1.0, 0.0),
            hp,
        }];
        frame
    }

    fn boss_step() -> WireNightStep {
        WireNightStep::Boss(WireBoss {
            max_hp: 12_000,
            aim: WireAim::Wagon,
            act: WireBossAct::Walking,
        })
    }

    #[test]
    fn while_the_boss_is_coming_the_screen_warns_with_the_seconds_left() {
        let session = session_in_room();
        let mut frame = frame(vec![player(YOU, alive(100))]);
        frame.phase = WirePhase::Night {
            day: 3,
            wave_count: 3,
            step: WireNightStep::Warning { secs_left: 4.2 },
        };

        let hud = Hud::of(&session, Some(&frame), INVITE, EN);

        let banner = hud.banner.expect("a warning");
        assert_eq!(banner.title, "THE BOSS IS COMING  5");
        assert_eq!(banner.tone, BannerTone::Bad);
        assert_eq!(hud.timer.as_deref(), Some("BOSS IN 5s"));
        assert_eq!(hud.boss, None, "no body yet");
    }

    #[test]
    fn an_ordinary_wave_has_no_warning_and_no_boss_bar() {
        let session = session_in_room();

        let hud = Hud::of(
            &session,
            Some(&frame(vec![player(YOU, alive(100))])),
            INVITE,
            EN,
        );

        assert_eq!(hud.banner, None);
        assert_eq!(hud.boss, None);
    }

    #[test]
    fn with_the_boss_on_the_field_a_bar_at_the_top_shows_its_hp_and_the_warning_is_gone() {
        let session = session_in_room();

        let hud = Hud::of(&session, Some(&boss_frame(9_000, boss_step())), INVITE, EN);

        let meter = hud.boss.expect("the boss bar");
        assert_eq!(meter.label, "BOSS  9000 / 12000");
        assert!((meter.fraction - 0.75).abs() < 1e-6);
        assert_eq!(meter.tone, Tone::Boss);
        assert_eq!(hud.banner, None);
        assert_eq!(hud.timer.as_deref(), Some("BOSS"));
    }

    #[test]
    fn without_the_boss_step_there_is_no_boss_bar_even_if_a_boss_body_lingers() {
        let session = session_in_room();

        let hud = Hud::of(
            &session,
            Some(&boss_frame(9_000, WireNightStep::Fighting { wave: 3 })),
            INVITE,
            EN,
        );

        assert_eq!(hud.boss, None);
    }

    fn with_the_leave_prompt_open(mut session: Session) -> Session {
        let Session::InRoom(joined) = &mut session else {
            panic!("in the room");
        };
        joined.leave_prompt = LeavePrompt::Open;
        session
    }

    #[test]
    fn the_leave_prompt_asks_and_names_both_keys_only_while_it_is_open() {
        let frame = frame(vec![player(YOU, alive(100))]);

        let closed = Hud::of(&session_in_room(), Some(&frame), INVITE, EN);
        assert_eq!(closed.leave, None);

        let session = with_the_leave_prompt_open(session_in_room());
        let open = Hud::of(&session, Some(&frame), INVITE, EN);
        assert_eq!(
            open.leave,
            Some(LeavePanel {
                title: "LEAVE THE ROOM?".to_string(),
                action: "Enter  LEAVE      Esc  STAY".to_string(),
            })
        );
    }

    #[test]
    fn the_leave_prompt_is_asked_in_every_part_of_the_room_and_the_game_behind_it_is_still_shown() {
        let session = with_the_leave_prompt_open(session_in_room());
        let phases = [
            WirePhase::Camp {
                ready: vec![],
                starting_in: None,
                struck: vec![],
            },
            WirePhase::Day {
                day: 1,
                secs_left: 60.0,
            },
            WirePhase::Debrief {
                outcome: WireOutcome::Defeat,
                secs_left: 5.0,
                confirmed: vec![],
            },
        ];
        for phase in phases {
            let mut frame = frame(vec![player(YOU, alive(100))]);
            frame.phase = phase.clone();

            let hud = Hud::of(&session, Some(&frame), INVITE, EN);

            assert!(hud.leave.is_some(), "{phase:?}");
            assert!(
                hud.wagon.is_some(),
                "the world goes on behind it: {phase:?}"
            );
        }
        assert!(
            Hud::of(&session, None, INVITE, EN).leave.is_some(),
            "before the first snapshot"
        );
    }

    /// 화면에 채워진 칸의 이름과 글자입니다. 채워진 칸만 있고, 칸마다 이름이 있어서 두 언어의 `Hud`가 같은 칸을 채웠는지 견줄 수 있습니다.
    fn cells(hud: &Hud) -> Vec<(String, String)> {
        let mut cells: Vec<(String, String)> = Vec::new();
        let mut put = |name: String, text: &str| cells.push((name, text.to_string()));
        if !hud.connection.is_empty() {
            put("connection".to_string(), &hud.connection);
        }
        for (name, text) in [
            ("room", &hud.room),
            ("expedition", &hud.expedition),
            ("day", &hud.day),
            ("timer", &hud.timer),
            ("stash", &hud.stash),
            ("carry", &hud.carry),
            ("keys", &hud.keys),
            ("goal", &hud.goal),
            ("buffs", &hud.buffs),
            ("bleed", &hud.bleed),
            ("refusal", &hud.refusal),
        ] {
            if let Some(text) = text {
                put(name.to_string(), text);
            }
        }
        if let Some(banner) = &hud.banner {
            put("banner".to_string(), &banner.title);
        }
        if let Some(camp) = &hud.camp {
            put("camp.room_line".to_string(), &camp.room_line);
            for (index, row) in camp.rows.iter().enumerate() {
                put(format!("camp.rows[{index}]"), &row.text);
            }
            if let Some(countdown) = &camp.countdown {
                put("camp.countdown".to_string(), countdown);
            }
        }
        if let Some(debrief) = &hud.debrief {
            put("debrief.title".to_string(), &debrief.title);
            if let Some(summary) = &debrief.summary {
                put("debrief.summary".to_string(), summary);
            }
            for (index, line) in debrief.table.iter().enumerate() {
                put(format!("debrief.table[{index}]"), line);
            }
            put("debrief.action".to_string(), &debrief.action);
            put("debrief.countdown".to_string(), &debrief.countdown);
        }
        if let Some(leave) = &hud.leave {
            put("leave.title".to_string(), &leave.title);
            put("leave.action".to_string(), &leave.action);
        }
        if let Some(help) = &hud.help {
            for (index, row) in help.rows.iter().enumerate() {
                put(format!("help.rows[{index}].what"), &row.what);
            }
        }
        if let Some(bar) = &hud.bar {
            for (index, cell) in bar.cells.iter().enumerate() {
                put(format!("bar[{index}].label"), &cell.label);
            }
        }
        for (name, meter) in [
            ("me", hud.me.as_ref().map(|seated| &seated.meter)),
            ("stamina", hud.stamina.as_ref()),
            ("wagon", hud.wagon.as_ref()),
            ("boss", hud.boss.as_ref()),
            ("action", hud.action.as_ref()),
        ] {
            if let Some(meter) = meter {
                put(format!("{name}.label"), &meter.label);
            }
        }
        for (index, ally) in hud.allies.iter().enumerate() {
            put(format!("allies[{index}].label"), &ally.meter.label);
        }
        cells
    }

    /// 막대마다 채움 비율과 색의 종류입니다. 글자와 관계없는 값이므로 두 언어에서 같아야 합니다.
    fn gauges(hud: &Hud) -> Vec<(f32, Tone)> {
        [
            hud.me.as_ref().map(|seated| &seated.meter),
            hud.stamina.as_ref(),
            hud.wagon.as_ref(),
            hud.boss.as_ref(),
            hud.action.as_ref(),
        ]
        .into_iter()
        .flatten()
        .chain(hud.allies.iter().map(|seated| &seated.meter))
        .map(|meter| (meter.fraction, meter.tone))
        .collect()
    }

    fn holding_everything() -> PlayerView {
        let mut me = player(
            YOU,
            WireLife::Alive {
                hp: 61,
                max_hp: 100,
                carried: 10,
                stamina_points: 6_400,
                interaction: None,
                build_refusal: Some(WireBuildRefusal {
                    tile: WireTile { x: 3, y: 4 },
                    why: WireCannotBuild::TileTaken,
                }),
                buffs: WireBuffs {
                    haste: true,
                    swift: true,
                },
            },
        );
        me.loadout = loadout(WireWeaponKind::Rifle, Some(WireWeaponKind::Greatsword));
        me.prompt = Some(WirePrompt::TakeWeapon(WireWeaponKind::Crossbow));
        me.build_kind = WireStructureKind::HasteTower;
        me
    }

    fn building_frame() -> Frame {
        let builder = player(YOU, alive_doing(WireInteraction::Building { tower: 2 }));
        let mut frame = frame(vec![builder]);
        frame.towers.push(WireTower {
            id: 2,
            tile: WireTile { x: 16, y: 11 },
            kind: WireStructureKind::Watchtower,
            state: WireTowerState::Building { progress: 0.4 },
        });
        frame
    }

    /// 한 가지씩 다른 상황의 접속 상태와 방의 모습입니다. 이름은 상황을 알려 주고, 사람이 입력한 값(이름)은 한글입니다.
    fn scenarios() -> Vec<(&'static str, Session, Option<Frame>)> {
        let named = |session| with_roster(session, &[(1, "기태"), (2, "미로"), (3, "하나")]);
        let phase = |phase: WirePhase| {
            let mut frame = frame(vec![player(YOU, alive(100))]);
            frame.phase = phase;
            Some(frame)
        };
        let doing = |interaction| Some(frame(vec![player(YOU, alive_doing(interaction))]));
        let tower_repair = |hp: u32| {
            let mut frame = frame(vec![player(
                YOU,
                alive_doing(WireInteraction::Repairing {
                    target: WireRepairTarget::Tower { tower: 1 },
                    stash_short: false,
                }),
            )]);
            frame.towers[0].state = WireTowerState::Standing {
                hp,
                last_shot: None,
            };
            Some(frame)
        };
        let downed = |revive_progress| {
            Some(frame(vec![
                player(
                    YOU,
                    WireLife::Downed {
                        bleed_secs_left: 22.4,
                        revive_progress,
                    },
                ),
                player(2, alive(40)),
            ]))
        };
        let with_allies = Some(frame(vec![
            player(YOU, alive(72)),
            player(2, alive(40)),
            player(
                3,
                WireLife::Downed {
                    bleed_secs_left: 22.4,
                    revive_progress: None,
                },
            ),
            player(
                4,
                WireLife::Downed {
                    bleed_secs_left: 9.0,
                    revive_progress: Some(0.4),
                },
            ),
        ]));
        let dead_ally = Some(frame(vec![
            player(YOU, alive(100)),
            player(2, WireLife::Dead),
        ]));
        let mut camp = camp_frame(vec![1, 3], Some(2.4));
        camp.players[1].prompt = None;
        let mut warning = frame(vec![player(YOU, alive(100))]);
        warning.phase = WirePhase::Night {
            day: 3,
            wave_count: 3,
            step: WireNightStep::Warning { secs_left: 4.2 },
        };
        let report = report_of_expedition(
            2,
            872,
            &[("기태", [88, 2, 1, 34]), ("미로", [61, 0, 3, 52])],
        );
        let away = vec![(1, "기태", true), (2, "미로", false), (3, "하나", true)];
        vec![
            (
                "connecting",
                Session::new(request("test"), DEFAULT_SERVER.to_string(), None),
                None,
            ),
            ("waiting for the first snapshot", session_in_room(), None),
            (
                "a night wave",
                named(session_in_room()),
                Some(frame(vec![player(YOU, alive(72))])),
            ),
            (
                "the first night",
                session_in_room(),
                phase(WirePhase::Night {
                    day: 1,
                    wave_count: 3,
                    step: WireNightStep::Waiting {
                        next_wave: 1,
                        secs_left: 3.2,
                    },
                }),
            ),
            (
                "a day",
                session_in_room(),
                phase(WirePhase::Day {
                    day: 1,
                    secs_left: 72.2,
                }),
            ),
            (
                "the dawn",
                session_in_room(),
                phase(WirePhase::Dawn {
                    next_day: 3,
                    secs_left: 0.4,
                }),
            ),
            (
                "everything on me",
                session_in_room(),
                Some(frame(vec![holding_everything()])),
            ),
            ("allies in every state", session_in_room(), with_allies),
            ("a dead ally", session_in_room(), dead_ally),
            ("downed and bleeding", session_in_room(), downed(None)),
            ("downed and revived", session_in_room(), downed(Some(0.25))),
            (
                "reviving",
                session_in_room(),
                doing(WireInteraction::Reviving {
                    target: 2,
                    progress: 0.5,
                }),
            ),
            (
                "repairing the wagon",
                session_in_room(),
                doing(WireInteraction::Repairing {
                    target: WireRepairTarget::Wagon,
                    stash_short: true,
                }),
            ),
            ("repairing a tower", session_in_room(), tower_repair(250)),
            (
                "gathering",
                session_in_room(),
                doing(WireInteraction::Gathering { node: 1 }),
            ),
            ("building", session_in_room(), Some(building_frame())),
            (
                "opening a chest",
                session_in_room(),
                doing(WireInteraction::Opening {
                    chest: 1,
                    progress: 0.2,
                }),
            ),
            ("the camp", named(session_in_room()), Some(camp)),
            (
                "the camp with someone away",
                with_presence(session_in_room(), &away),
                Some(camp_frame(vec![], None)),
            ),
            (
                "the result",
                with_report(named(session_in_room()), report.clone()),
                Some(debrief_frame(WireOutcome::Victory, 50.0, vec![1])),
            ),
            (
                "the result of a defeat",
                with_report(named(session_in_room()), report),
                Some(debrief_frame(WireOutcome::Defeat, 12.0, vec![])),
            ),
            (
                "a result that has not come",
                session_in_room(),
                Some(debrief_frame(WireOutcome::Defeat, 50.0, vec![])),
            ),
            ("the boss is coming", session_in_room(), Some(warning)),
            (
                "the boss fight",
                session_in_room(),
                Some(boss_frame(9_000, boss_step())),
            ),
            (
                "the leave prompt",
                with_the_leave_prompt_open(session_in_room()),
                Some(frame(vec![player(YOU, alive(100))])),
            ),
        ]
    }

    #[test]
    fn both_languages_fill_the_same_cells_in_every_situation_and_only_the_letters_differ() {
        for (name, session, frame) in scenarios() {
            let en = Hud::of(&session, frame.as_ref(), INVITE, EN);
            let ko = Hud::of(&session, frame.as_ref(), INVITE, KO);

            let cell_names = |hud: &Hud| -> Vec<String> {
                cells(hud).into_iter().map(|(cell, _)| cell).collect()
            };
            assert_eq!(cell_names(&en), cell_names(&ko), "{name}");
            assert!(!cell_names(&en).is_empty() || frame.is_none(), "{name}");
            assert_eq!(
                gauges(&en),
                gauges(&ko),
                "{name}: bars do not depend on the language"
            );
            assert_eq!(
                en.banner.map(|b| b.tone),
                ko.banner.map(|b| b.tone),
                "{name}"
            );
            for ((cell, in_english), (_, in_korean)) in
                cells(&Hud::of(&session, frame.as_ref(), INVITE, EN))
                    .into_iter()
                    .zip(cells(&Hud::of(&session, frame.as_ref(), INVITE, KO)))
            {
                let digits =
                    |text: &str| -> String { text.chars().filter(char::is_ascii_digit).collect() };
                if !cell.contains("table") && !cell.contains("rows") {
                    assert_eq!(
                        digits(&in_english),
                        digits(&in_korean),
                        "{name}: {cell} says the same numbers"
                    );
                }
            }
        }
    }

    /// 한국어의 화면에도 그대로 쓰는 영문자의 낱말입니다. 키의 이름과 플레이어 번호의 `P`, 그리고 이 시험의 방 코드입니다.
    const NOT_TRANSLATED: [&str; 17] = [
        "Enter", "Esc", "R", "Q", "F", "G", "C", "P", "V", "Tab", "H", "L", "B", "E", "WASD",
        "Shift", "test",
    ];

    #[test]
    fn the_korean_screen_has_no_english_in_any_situation_besides_key_names_and_the_room_code() {
        for (name, session, frame) in scenarios() {
            let ko = Hud::of(&session, frame.as_ref(), INVITE, KO);
            for (cell, text) in cells(&ko) {
                let english: Vec<&str> = text
                    .split(|c: char| !c.is_ascii_alphabetic())
                    .filter(|word| !word.is_empty() && !NOT_TRANSLATED.contains(word))
                    .collect();
                assert_eq!(
                    english,
                    Vec::<&str>::new(),
                    "{name}: {cell} is {text:?} in Korean"
                );
            }
        }
    }

    #[test]
    fn the_english_screen_has_no_hangul_besides_the_names_people_typed() {
        for (name, session, frame) in scenarios() {
            let en = Hud::of(&session, frame.as_ref(), INVITE, EN);
            for (cell, text) in cells(&en) {
                let names = ["기태", "미로", "하나"];
                let cleaned = names
                    .iter()
                    .fold(text.clone(), |text, name| text.replace(name, ""));
                assert!(
                    !cleaned.chars().any(|c| ('가'..='힣').contains(&c)),
                    "{name}: {cell} is {text:?} in English"
                );
            }
        }
    }

    #[test]
    fn the_day_wave_wagon_stash_and_room_are_shown_in_korean() {
        let session = session_in_room();
        let hud = Hud::of(
            &session,
            Some(&frame(vec![player(YOU, alive(72))])),
            INVITE,
            KO,
        );

        assert_eq!(hud.day.as_deref(), Some("밤 2 / 3"));
        assert_eq!(hud.timer.as_deref(), Some("무리 2 / 3"));
        assert_eq!(hud.expedition.as_deref(), Some("원정 2"));
        assert_eq!(hud.room.as_deref(), Some("방 test"));
        assert_eq!(hud.connection, "접속됨");
        assert_eq!(hud.wagon.unwrap().label, "마차  400 / 500");
        assert_eq!(hud.stash.as_deref(), Some("보관함  7"));
        assert_eq!(hud.me.unwrap().meter.label, "나  72 / 100");
        assert_eq!(hud.stamina.unwrap().label, "기력");
        assert_eq!(hud.carry.as_deref(), Some("소지  0 / 10"));
        assert_eq!(hud.keys.as_deref(), Some("H  조작법      Esc  나가기"));
    }

    #[test]
    fn every_step_of_the_day_is_in_korean_with_the_time_rounded_up() {
        let session = session_in_room();
        let shown = |phase| {
            let mut frame = frame(vec![player(YOU, alive(100))]);
            frame.phase = phase;
            let hud = Hud::of(&session, Some(&frame), INVITE, KO);
            (hud.day, hud.timer)
        };
        let text = |day: &str, timer: &str| (Some(day.to_string()), Some(timer.to_string()));

        assert_eq!(
            shown(WirePhase::Day {
                day: 1,
                secs_left: 72.2
            }),
            text("낮 1 / 3", "밤까지 73초")
        );
        assert_eq!(
            shown(WirePhase::Night {
                day: 2,
                wave_count: 3,
                step: WireNightStep::Waiting {
                    next_wave: 3,
                    secs_left: 3.2
                }
            }),
            text("밤 2 / 3", "무리 3 / 3  4초 뒤")
        );
        assert_eq!(
            shown(WirePhase::Dawn {
                next_day: 3,
                secs_left: 0.4
            }),
            text("새벽", "낮 3 / 3  1초 뒤")
        );
        assert_eq!(
            shown(WirePhase::Camp {
                ready: vec![],
                starting_in: None,
                struck: vec![]
            }),
            (Some("야영지".to_string()), None)
        );
    }

    #[test]
    fn the_meters_actions_and_hints_are_in_korean() {
        let session = session_in_room();
        let hud = Hud::of(
            &session,
            Some(&frame(vec![holding_everything()])),
            INVITE,
            KO,
        );
        let cells = bar_cells(&hud);
        assert_eq!(&cells[..2], ["- 소총 Held", "- 대검 Active"]);
        assert!(cells.contains(&"G 버리기 Active".to_string()), "{cells:?}");
        assert!(
            cells.contains(&"F 석궁 줍기 Active".to_string()),
            "{cells:?}"
        );
        assert_eq!(hud.buffs.as_deref(), Some("공속  이속"));
        assert_eq!(
            hud.refusal.as_deref(),
            Some("건설 불가: 이미 차 있는 칸입니다")
        );
        assert_eq!(
            hud.carry.as_deref(),
            Some("소지  10 / 10  가득 참. 마차로 가져가십시오")
        );

        let with_allies = Hud::of(
            &session,
            Some(&frame(vec![
                player(YOU, alive(72)),
                player(2, alive(40)),
                player(
                    3,
                    WireLife::Downed {
                        bleed_secs_left: 22.4,
                        revive_progress: None,
                    },
                ),
                player(4, WireLife::Dead),
            ])),
            INVITE,
            KO,
        );
        let labels: Vec<&str> = with_allies
            .allies
            .iter()
            .map(|a| a.meter.label.as_str())
            .collect();
        assert_eq!(
            labels,
            ["2P  40 / 100", "3P  쓰러짐 (23초 남음)", "4P  사망"]
        );

        let bleeding = player(
            YOU,
            WireLife::Downed {
                bleed_secs_left: 23.0,
                revive_progress: None,
            },
        );
        let hud = Hud::of(&session, Some(&frame(vec![bleeding])), INVITE, KO);
        assert_eq!(hud.bleed.as_deref(), Some("쓰러짐  23초 뒤 사망"));
        assert_eq!(hud.me.unwrap().meter.label, "나  쓰러짐");

        let hud = Hud::of(
            &session,
            Some(&frame(vec![repairer_of_the_wagon(true)])),
            INVITE,
            KO,
        );
        assert_eq!(
            hud.refusal.as_deref(),
            Some("수리 불가: 보관함의 자원이 모자랍니다")
        );
        assert_eq!(hud.action.unwrap().label, "마차 수리 중  400 / 500");
    }

    #[test]
    fn the_camp_is_in_korean_with_the_names_people_typed() {
        let session = with_roster(session_in_room(), &[(1, "기태"), (2, "미로")]);

        let hud = Hud::of(&session, Some(&camp_frame(vec![2], Some(2.4))), INVITE, KO);
        let panel = hud.camp.clone().unwrap();

        assert_eq!(
            camp_lines(&panel),
            ["기태  (나)  ...", "미로  준비 완료", "플레이어 3  ..."]
        );
        assert_eq!(
            bar_cells(&hud).last().map(String::as_str),
            Some("R 준비 Active")
        );
        assert_eq!(panel.countdown.as_deref(), Some("3초 뒤 출발"));
        assert_eq!(panel.room_line, "방 test   C  링크 복사");

        let ready = Hud::of(&session, Some(&camp_frame(vec![1], None)), INVITE, KO);
        assert_eq!(
            bar_cells(&ready).last().map(String::as_str),
            Some("R 준비 취소 Active")
        );

        let away = with_presence(session_in_room(), &[(1, "기태", true), (2, "미로", false)]);
        let panel = Hud::of(&away, Some(&camp_frame(vec![1, 2], None)), INVITE, KO)
            .camp
            .unwrap();
        assert_eq!(camp_lines(&panel)[1], "미로  자리 비움");

        let copied = Hud::of(
            &session,
            Some(&camp_frame(vec![], None)),
            Invite {
                kind: InviteKind::Code,
                copied: true,
            },
            KO,
        )
        .camp
        .unwrap();
        assert_eq!(copied.room_line, "방 test   코드를 복사했습니다");
    }

    #[test]
    fn the_result_is_in_korean_and_its_table_keeps_its_columns_with_two_cell_letters() {
        let session = with_report(
            session_in_room(),
            report_of_expedition(
                2,
                872,
                &[("기태", [88, 2, 1, 34]), ("미로 7", [61, 0, 3, 52])],
            ),
        );
        let panel = Hud::of(
            &session,
            Some(&debrief_frame(WireOutcome::Victory, 50.0, vec![1])),
            INVITE,
            KO,
        )
        .debrief
        .unwrap();

        assert_eq!(panel.title, "원정 성공");
        assert_eq!(
            panel.summary.as_deref(),
            Some("버틴 날 3 / 3    시간 14:32    포탑 처치 41")
        );
        assert_eq!(panel.action, "다른 사람을 기다리는 중  (1 / 2)");
        assert_eq!(panel.countdown, "50초 뒤 야영지로 돌아갑니다");
        assert_eq!(
            panel.table,
            [
                "이름     처치   부활   쓰러짐   맡김",
                "기태       88      2        1     34",
                "미로 7     61      0        3     52",
            ]
        );
        let widths: Vec<usize> = panel.table.iter().map(|line| display_width(line)).collect();
        assert!(
            widths.windows(2).all(|pair| pair[0] == pair[1]),
            "every line fills the same number of cells: {widths:?}"
        );

        let before_it_confirms = Hud::of(
            &session,
            Some(&debrief_frame(WireOutcome::Defeat, 40.0, vec![])),
            INVITE,
            KO,
        )
        .debrief
        .unwrap();
        assert_eq!(before_it_confirms.title, "원정 실패");
        assert_eq!(before_it_confirms.action, "Enter  야영지로  (0 / 2)");
    }

    #[test]
    fn a_table_of_names_of_different_scripts_lines_up_in_both_languages() {
        let session = with_report(
            session_in_room(),
            report_of_expedition(
                2,
                872,
                &[
                    ("기태", [1_234_567, 2, 1, 34]),
                    ("A_LONG_NAME", [61, 0, 12, 5]),
                    ("가나다라마바사아자차카타", [0, 0, 0, 0]),
                ],
            ),
        );
        for lang in [EN, KO] {
            let panel = Hud::of(
                &session,
                Some(&debrief_frame(WireOutcome::Victory, 50.0, vec![])),
                INVITE,
                lang,
            )
            .debrief
            .unwrap();
            let widths: Vec<usize> = panel.table.iter().map(|line| display_width(line)).collect();
            assert_eq!(panel.table.len(), 4);
            assert!(
                widths.windows(2).all(|pair| pair[0] == pair[1]),
                "{lang:?}: {widths:?}"
            );
        }
    }

    #[test]
    fn the_waiting_notice_and_the_leave_prompt_and_the_boss_are_in_korean() {
        let connecting = Session::new(request("test"), DEFAULT_SERVER.to_string(), None);
        assert_eq!(
            Hud::of(&connecting, None, INVITE, KO).banner.unwrap().title,
            "접속하는 중... (방 test)"
        );
        assert_eq!(
            Hud::of(&session_in_room(), None, INVITE, KO)
                .banner
                .unwrap()
                .title,
            "방의 상태를 기다리는 중..."
        );

        let session = with_the_leave_prompt_open(session_in_room());
        let open = Hud::of(
            &session,
            Some(&frame(vec![player(YOU, alive(100))])),
            INVITE,
            KO,
        );
        assert_eq!(
            open.leave,
            Some(LeavePanel {
                title: "방을 나가시겠습니까?".to_string(),
                action: "Enter  나가기      Esc  머무르기".to_string(),
            })
        );

        let hud = Hud::of(
            &session_in_room(),
            Some(&boss_frame(9_000, boss_step())),
            INVITE,
            KO,
        );
        assert_eq!(hud.boss.unwrap().label, "보스  9000 / 12000");
        assert_eq!(hud.timer.as_deref(), Some("보스"));

        let mut warning = frame(vec![player(YOU, alive(100))]);
        warning.phase = WirePhase::Night {
            day: 3,
            wave_count: 3,
            step: WireNightStep::Warning { secs_left: 4.2 },
        };
        let hud = Hud::of(&session_in_room(), Some(&warning), INVITE, KO);
        assert_eq!(hud.banner.unwrap().title, "보스가 다가옵니다  5");
        assert_eq!(hud.timer.as_deref(), Some("보스까지 5초"));
    }

    #[test]
    fn switching_the_language_changes_every_cell_of_the_next_hud_and_back_changes_it_back() {
        let session = session_in_room();
        let frame = frame(vec![player(YOU, alive(100))]);
        let before = Hud::of(&session, Some(&frame), INVITE, EN);
        let after = Hud::of(&session, Some(&frame), INVITE, KO);
        let back = Hud::of(&session, Some(&frame), INVITE, EN);

        assert_ne!(before, after);
        assert_eq!(before, back);
        for ((cell, in_english), (_, in_korean)) in cells(&before).into_iter().zip(cells(&after)) {
            assert_ne!(in_english, in_korean, "{cell} did not change");
        }
    }
}
