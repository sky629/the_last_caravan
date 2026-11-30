//! 클라이언트의 접속 상태입니다. 상태 하나를 열거형 하나로 표현하므로 화면에는 항상 상태 하나만 표시됩니다.
//!
//! ```text
//! Connecting --Connected--> Joining --Welcome--> InRoom
//!     |                        |
//!     |                        +--JoinRejected--> Rejected
//!     |                        +--(상한을 넘은 Welcome)--> Failed
//!     +--Disconnected--> Unreachable   (접속이 한 번도 열리지 않았습니다)
//! InRoom --SeatTakenOver--> TakenOver   (같은 표식의 다른 접속이 자리를 이어받았습니다)
//! InRoom --(확인을 통과하지 못한 Snapshot)--> Disconnected   (해석하지 못한 메시지와 같은 사유입니다)
//! (그 밖의 모든 상태) --Disconnected--> Disconnected   (Rejected, Failed, Unreachable, TakenOver는 사유를 유지합니다)
//! ```
//!
//! 방에 들어간 뒤에 필요한 값(입장 안내, 명단, 스냅샷, 입력 순서 번호, 나가기 확인 창)은 `InRoom`에만 있습니다.
//! 그래서 입장하기 전에 스냅샷을 그리거나 입력을 보내는 일은 값이 없어서 일어날 수 없습니다.
//! 끝난 상태(Rejected, Disconnected, Unreachable, Failed, TakenOver)가 되면 `Flow`가 접속을 버리고 시작 화면으로 돌아갑니다.

use caravan_protocol::{
    ClientEvent, ClientMsg, Disconnect, PROTOCOL_VERSION, PlayerName, RejectReason, RoomCode,
    RoomCodeError, SeatToken, ServerMsg, Snapshot, Welcome, WireMember, WireReport, WireRoster,
    check_snapshot, check_welcome,
};
use caravan_rules::{MotionTuning, Vec2};

use crate::goal::GoalLine;
use crate::help::HelpWindow;
use crate::input::{Controls, InputSender};
use crate::interp::{Frame, SnapshotBuffer};
use crate::leave::LeavePrompt;
use crate::predict::Predictor;
use crate::start::JoinRequest;
use crate::text::Phrase;

#[derive(Clone, Debug, PartialEq)]
pub enum Session {
    /// 접속이 열리기를 기다립니다. 열리지 않고 끝나면 어느 서버에 접속하려 했는지 알려야 하므로 `server`를 가집니다.
    /// `token`은 이 기기가 기억하는 그 방의 내 자리의 표식이고, 있으면 `Join`에 실어서 같은 자리로 돌아갑니다.
    Connecting {
        request: JoinRequest,
        server: String,
        token: Option<SeatToken>,
    },
    /// `Join`을 보내고 `Welcome`이나 `JoinRejected`를 기다립니다.
    Joining {
        request: JoinRequest,
        /// 입장 안내보다 먼저 도착한 명단입니다. 브라우저는 메시지를 보낸 순서와 다르게 넘겨줄 수 있으므로, 버리지 않고 입장한 뒤에 씁니다.
        early_roster: Option<WireRoster>,
        /// 입장 안내보다 먼저 도착한 결과입니다. 결과 화면 중에 입장하면 결과가 입장 안내 다음에 오는데, 명단과 같은 까닭으로 입장한 뒤에 씁니다.
        early_report: Option<WireReport>,
    },
    /// 방에 들어간 뒤의 값은 다른 상태보다 훨씬 크므로 `Box`에 둡니다. 상태 하나를 옮길 때마다 가장 큰 상태의 크기를 복사하지 않게 합니다.
    InRoom(Box<Joined>),
    Rejected {
        reason: RejectReason,
    },
    /// 열려 있던 접속이 끝났습니다. 자동 재접속은 없습니다.
    Disconnected {
        reason: Disconnect,
    },
    /// 접속이 한 번도 열리지 않고 끝났습니다. 서버가 꺼져 있거나 주소가 틀린 경우도 있고, 서버가 응답했지만 접속을 받지 않은 경우도 있습니다.
    /// 접속 방식이 알려 준 이유는 `reason`에 보관해서 시도한 서버 주소와 함께 보여 줍니다.
    /// 브라우저는 이유를 알려 주지 않고 접속 방식이 일반적인 문구를 채우므로, 이 경우 `reason`은 `None`입니다.
    Unreachable {
        server: String,
        reason: Option<Disconnect>,
    },
    /// 서버가 보낸 입장 안내를 믿을 수 없어서 입장하지 못했습니다.
    Failed {
        fault: WelcomeFault,
    },
    /// 같은 표식의 새 접속이 이 접속의 자리를 이어받았습니다. 서버는 이 접속을 닫지 않으므로, 이유를 읽은 쪽이 닫습니다.
    TakenOver,
}

/// 방에 들어간 뒤의 상태입니다.
#[derive(Clone, Debug, PartialEq)]
pub struct Joined {
    /// 들어간 방의 코드입니다. 방 코드를 비우고 입장했으면 서버가 만든 코드이므로, 입장 안내에서 읽습니다.
    pub room: RoomCode,
    pub name: PlayerName,
    /// 서버가 입장할 때 알려 준 값입니다. 내 플레이어 번호, 진영, Tick 속도, 고정된 세계가 들어 있습니다.
    pub welcome: Welcome,
    /// 방에 있는 사람입니다. 서버가 `Roster`를 보낼 때마다 바뀝니다.
    pub roster: Vec<WireMember>,
    /// 서버가 가장 최근에 보낸 결과입니다. 결과 화면이 열릴 때 오고, 결과에는 몇 번째 원정의 것인지가 있어서
    /// 지금 그리는 원정(`Frame::expedition`)의 것인지 화면이 알아봅니다. 결과 화면이 아닐 때에도 마지막 결과가 남아 있지만 그리지 않습니다.
    pub report: Option<WireReport>,
    /// 방을 나가기 전에 묻는 확인 창입니다. 방에 들어간 뒤의 상태에만 있으므로, 방을 나가거나 접속이 끊겨서 `Joined`가 사라지면 창도 사라집니다.
    pub(crate) leave_prompt: LeavePrompt,
    /// 조작법 창입니다. 나가기 확인 창과 같이 방에 들어간 뒤의 상태에만 있고, 두 창은 함께 떠 있지 않습니다(`Flow`).
    pub(crate) help_window: HelpWindow,
    /// 새 단계가 시작될 때 화면 위쪽에 잠시 보이는 할 일 한 줄입니다.
    pub(crate) goal: GoalLine,
    /// 받아들인 명단의 번호입니다. 아직 받아들인 명단이 없으면 0입니다.
    roster_revision: u32,
    snapshots: SnapshotBuffer,
    inputs: InputSender,
    /// 내 캐릭터의 이동 예측입니다. `Session::frame`이 그리는 모습에서 내 플레이어의 위치와 보는 방향만 이 값으로 바꿉니다.
    predictor: Predictor,
}

impl Joined {
    /// `welcome`은 `check_welcome`을 통과한 입장 안내이고, `motion`은 그 안내에서 만든 이동의 수치입니다.
    fn new(room: RoomCode, name: PlayerName, welcome: Welcome, motion: MotionTuning) -> Joined {
        Joined {
            room,
            name,
            roster: Vec::new(),
            report: None,
            leave_prompt: LeavePrompt::default(),
            help_window: HelpWindow::default(),
            goal: GoalLine::default(),
            roster_revision: 0,
            snapshots: SnapshotBuffer::new(welcome.tick_hz),
            inputs: InputSender::new(welcome.tick_hz),
            predictor: Predictor::new(&welcome, motion),
            welcome,
        }
    }
}

impl Joined {
    /// 서버가 보낸 명단을 받아들입니다. 이미 받아들인 것보다 오래된 명단과, 이름이 규칙에 맞지 않거나 방의 정원보다 긴 명단은 버립니다.
    /// 이름은 화면에 그대로 그리므로, 서버가 보낸 값이라도 믿기 전에 확인합니다.
    fn take_roster(&mut self, roster: WireRoster) {
        let usable = roster.members.len() <= self.welcome.capacity as usize
            && roster
                .members
                .iter()
                .all(|member| PlayerName::parse(&member.name).is_ok());
        if usable && roster.revision > self.roster_revision {
            self.roster_revision = roster.revision;
            self.roster = roster.members;
        }
    }

    /// 서버가 보낸 스냅샷을 보관합니다. 이미 받은 것보다 오래되었거나 같은 Tick의 스냅샷은 버립니다(`SnapshotBuffer::push`).
    /// 받아들인 스냅샷에 적힌, 서버가 내 입력을 어디까지 처리했는지를 입력을 보내는 쪽에 알리고, 예측은 그 스냅샷에서 다시 계산합니다.
    /// 내 플레이어가 없는 스냅샷은 내 입력을 확인하지 않고 예측을 멈춥니다.
    fn take_snapshot(&mut self, snapshot: Snapshot) {
        if !self.snapshots.push(snapshot) {
            return;
        }
        let Some(newest) = self.snapshots.newest() else {
            return;
        };
        let mine = newest
            .players
            .iter()
            .find(|player| player.id == self.welcome.you);
        if let Some(player) = mine {
            self.inputs.confirm(player.last_input_seq);
        }
        self.predictor.on_snapshot(newest, &self.welcome.world);
    }

    /// 서버가 보낸 결과를 받아들입니다. 이름이 규칙에 맞지 않거나 방의 정원보다 긴 결과는 버립니다. 이름은 화면에 그대로 그리기 때문입니다.
    fn take_report(&mut self, report: WireReport) {
        let usable = report.rows.len() <= self.welcome.capacity as usize
            && report
                .rows
                .iter()
                .all(|row| PlayerName::parse(&row.name).is_ok());
        if usable {
            self.report = Some(report);
        }
    }
}

impl Session {
    pub fn new(request: JoinRequest, server: String, token: Option<SeatToken>) -> Session {
        Session::Connecting {
            request,
            server,
            token,
        }
    }

    /// 이벤트 하나를 처리합니다. 서버에 답으로 보낼 메시지가 있으면 돌려줍니다.
    pub fn on_event(&mut self, event: ClientEvent) -> Option<ClientMsg> {
        match (&mut *self, event) {
            (Session::Connecting { request, token, .. }, ClientEvent::Connected) => {
                let join = ClientMsg::Join {
                    version: PROTOCOL_VERSION,
                    room: request.room.as_ref().map(|room| room.as_str().to_string()),
                    name: request.name.as_str().to_string(),
                    token: *token,
                };
                *self = Session::Joining {
                    request: request.clone(),
                    early_roster: None,
                    early_report: None,
                };
                Some(join)
            }
            (
                Session::Joining {
                    request,
                    early_roster,
                    early_report,
                },
                ClientEvent::Message(ServerMsg::Welcome(welcome)),
            ) => {
                // 서버가 보낸 값을 처음 믿기 전에 확인합니다. 여기를 통과한 값은 화면 코드가 다시 확인하지 않습니다.
                *self = match checked_room(&welcome) {
                    Ok((room, motion)) => {
                        let mut joined = Joined::new(room, request.name.clone(), *welcome, motion);
                        if let Some(roster) = early_roster.take() {
                            joined.take_roster(roster);
                        }
                        if let Some(report) = early_report.take() {
                            joined.take_report(report);
                        }
                        Session::InRoom(Box::new(joined))
                    }
                    Err(fault) => Session::Failed { fault },
                };
                None
            }
            (Session::Joining { .. }, ClientEvent::Message(ServerMsg::JoinRejected { reason })) => {
                *self = Session::Rejected { reason };
                None
            }
            (Session::InRoom(joined), ClientEvent::Message(ServerMsg::Snapshot(snapshot))) => {
                // 예측은 스냅샷의 위치와 밀려나는 걸음으로 이동을 계산하므로, 스냅샷도 쓰기 전에 확인합니다. 여기를 통과한 값은 화면 코드와 예측이 다시 확인하지 않습니다.
                // 믿을 수 없는 스냅샷은 해석하지 못한 메시지처럼 접속을 끝내고 그 이유를 화면에 보입니다. 버리고 이어 가면 화면이 아무 말 없이 멈춥니다.
                match check_snapshot(&snapshot, &joined.welcome.world) {
                    Ok(()) => joined.take_snapshot(*snapshot),
                    Err(detail) => {
                        *self = Session::Disconnected {
                            reason: Disconnect::BadMessage { detail },
                        }
                    }
                }
                None
            }
            (Session::InRoom(joined), ClientEvent::Message(ServerMsg::Roster(roster))) => {
                joined.take_roster(roster);
                None
            }
            (Session::InRoom(joined), ClientEvent::Message(ServerMsg::Debrief(report))) => {
                joined.take_report(report);
                None
            }
            (Session::InRoom(_), ClientEvent::Message(ServerMsg::SeatTakenOver)) => {
                *self = Session::TakenOver;
                None
            }
            (
                Session::Joining { early_roster, .. },
                ClientEvent::Message(ServerMsg::Roster(roster)),
            ) => {
                let newer = early_roster
                    .as_ref()
                    .is_none_or(|held| roster.revision > held.revision);
                if newer {
                    *early_roster = Some(roster);
                }
                None
            }
            (
                Session::Joining { early_report, .. },
                ClientEvent::Message(ServerMsg::Debrief(report)),
            ) => {
                *early_report = Some(report);
                None
            }
            (Session::Connecting { server, .. }, ClientEvent::Disconnected { reason }) => {
                *self = Session::Unreachable {
                    server: server.clone(),
                    reason: useful_reason(reason),
                };
                None
            }
            (
                Session::Rejected { .. }
                | Session::Failed { .. }
                | Session::Unreachable { .. }
                | Session::TakenOver,
                ClientEvent::Disconnected { .. },
            ) => None,
            (_, ClientEvent::Disconnected { reason }) => {
                *self = Session::Disconnected { reason };
                None
            }
            // 순서에 맞지 않는 메시지(입장 전의 스냅샷 등)는 무시합니다.
            _ => None,
        }
    }

    /// 입장이 거절되었거나, 접속이 끊겼거나, 접속하지 못했거나, 시작하지 못했거나, 자리를 다른 접속에 내주어서 더 할 일이 없는 상태입니다.
    /// 이때 접속 방식을 닫아도 됩니다. `Flow`가 접속을 버리고 시작 화면으로 돌아갑니다.
    pub fn is_over(&self) -> bool {
        matches!(
            self,
            Session::Rejected { .. }
                | Session::Disconnected { .. }
                | Session::Unreachable { .. }
                | Session::Failed { .. }
                | Session::TakenOver
        )
    }

    /// 방에 들어갔을 때의 상태입니다.
    pub fn joined(&self) -> Option<&Joined> {
        match self {
            Session::InRoom(joined) => Some(joined.as_ref()),
            _ => None,
        }
    }

    /// 프레임마다 부릅니다. 재생 시각을 프레임 시간만큼 앞으로 보내고, 할 일 한 줄의 남은 시간을 줄입니다.
    /// 할 일 한 줄은 서버가 가장 최근에 알려 준 단계로 정하므로, 화면에 그리는 모습보다 100ms 앞섭니다.
    pub fn advance(&mut self, dt_secs: f64) {
        if let Session::InRoom(joined) = self {
            joined.snapshots.advance(dt_secs);
            joined.goal.advance(
                dt_secs,
                joined.snapshots.newest().map(|snapshot| &snapshot.phase),
            );
        }
    }

    /// 지금 화면에 그릴 방의 모습입니다. 첫 스냅샷을 받고 `advance`를 부르기 전에는 없습니다.
    /// 다른 개체는 100ms 전의 보간한 모습이고, 내 플레이어의 위치와 보는 방향만 예측한 값입니다(`Predictor::show`).
    pub fn frame(&self) -> Option<Frame> {
        let joined = self.joined()?;
        let mut frame = joined.snapshots.frame()?;
        joined.predictor.show(&mut frame);
        Some(frame)
    }

    /// 내 캐릭터의 예측을 끄거나 켜고, 켜졌으면 참을 돌려줍니다. 끄면 내 캐릭터도 다른 개체처럼 100ms 전의 보간한 모습으로 그려집니다.
    /// 예측이 있는 화면과 없는 화면을 견주는 개발용 키가 부릅니다. 방에 들어가기 전에는 아무 일도 하지 않고 없음을 돌려줍니다.
    pub fn toggle_prediction(&mut self) -> Option<bool> {
        let Session::InRoom(joined) = self else {
            return None;
        };
        let enabled = !joined.predictor.enabled();
        joined.predictor.set_enabled(enabled);
        Some(enabled)
    }

    /// 지금까지 보낸 입력을 모두 계산한 내 위치입니다. 보내기 전에 모으고 있는 입력은 들어 있지 않습니다. 내 플레이어가 실린 스냅샷을 받기 전에는 없습니다.
    /// 화면은 읽지 않습니다. 예측이 서버와 같은지 재는 시험이 다른 크레이트(`caravan_mock_link`)에 있으므로 공개합니다.
    pub fn predicted_position(&self) -> Option<Vec2> {
        self.joined()?.predictor.predicted()
    }

    /// 서버가 가장 최근에 보낸 스냅샷입니다. 화면에 그리는 것보다 100ms 앞서 있습니다.
    pub fn newest_snapshot(&self) -> Option<&Snapshot> {
        self.joined()?.snapshots.newest()
    }

    /// 프레임마다 부릅니다. 이 프레임의 조작을 모으고, 입력을 보낼 때가 되었으면 입력 메시지를 돌려줍니다. 서버가 처리했다고 알려 오지 않은 입력이 한 창만큼 쌓이면
    /// 확인이 따라올 때까지 입력을 하나씩만 보냅니다(`InputSender`). 내 캐릭터의 예측도 이 프레임의 조작만큼 진행하므로(`Predictor::frame`),
    /// 다음에 `frame`이 그리는 내 캐릭터는 이 프레임에 누른 키를 이미 반영합니다.
    /// `now_secs`는 앱이 시작된 뒤 지난 시간(초)이고, `me`는 내 캐릭터가 화면에 그려진 지면 위치입니다.
    pub fn input_due(
        &mut self,
        now_secs: f64,
        controls: &Controls,
        me: Option<Vec2>,
    ) -> Option<ClientMsg> {
        let Session::InRoom(joined) = self else {
            return None;
        };
        joined
            .predictor
            .frame(&mut joined.inputs, now_secs, controls, me)
            .map(ClientMsg::Input)
    }

    /// 끝난 상태(`is_over`)의 이유입니다. `Flow`가 시작 화면으로 돌아가면서 안내 한 줄로 보여 주고, 접속 상태(`status`)도 이 값으로 만듭니다.
    /// 그 밖의 상태에서는 없습니다.
    pub fn problem(&self) -> Option<Problem> {
        match self {
            Session::Rejected { reason } => Some(Problem::Rejected(*reason)),
            Session::Disconnected { reason } => Some(Problem::Disconnected(reason.clone())),
            Session::Unreachable { server, reason } => Some(Problem::Unreachable {
                server: server.clone(),
                reason: reason.clone(),
            }),
            Session::Failed { fault } => Some(Problem::Failed {
                fault: fault.clone(),
            }),
            Session::TakenOver => Some(Problem::TakenOver),
            _ => None,
        }
    }

    /// 화면의 접속 상태 표시줄에 쓰는 문구입니다. 어느 언어로 보일지는 그리는 쪽이 정합니다.
    pub fn status(&self) -> Phrase {
        match (self, self.problem()) {
            (_, Some(problem)) => Phrase::Problem(problem),
            (Session::Connecting { request, .. }, None) => Phrase::Connecting {
                room: request.room.as_ref().map(ToString::to_string),
            },
            (Session::Joining { request, .. }, None) => Phrase::Joining {
                room: request.room.as_ref().map(ToString::to_string),
            },
            _ => Phrase::Connected,
        }
    }
}

/// 입장 안내를 믿을 수 없는 이유입니다. 종류와 값만 가지고 있으므로, 글자로 바꾸는 일은 화면의 언어를 아는 `text` 모듈이 합니다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WelcomeFault {
    /// 값이 점검용 상한을 넘었거나 말이 되지 않습니다. 설명은 프로토콜의 `check_welcome`이 영어 문장으로 만든 것이고, 번역하지 않고 그대로 보여 줍니다.
    OverLimit(String),
    /// 서버가 알려 준 방 코드가 방 코드의 규칙에 맞지 않습니다.
    BadRoomCode(RoomCodeError),
}

/// 입장 안내를 처음 믿기 전에 하는 확인입니다. 통과하면 서버가 알려 준 방 코드와 이동의 수치를 돌려줍니다.
/// 이동의 수치는 이 확인을 통과한 입장 안내에서 한 번만 만들고, 예측이 접속이 끝날 때까지 씁니다.
fn checked_room(welcome: &Welcome) -> Result<(RoomCode, MotionTuning), WelcomeFault> {
    check_welcome(welcome).map_err(WelcomeFault::OverLimit)?;
    let motion = welcome.motion_tuning().map_err(WelcomeFault::OverLimit)?;
    let room = RoomCode::parse(&welcome.room).map_err(WelcomeFault::BadRoomCode)?;
    Ok((room, motion))
}

/// 접속 방식이 알려 준 이유 중 사용자에게 도움이 되는 것만 남깁니다.
/// 브라우저가 이유를 모를 때 접속 방식이 채우는 `Unknown error`와 빈 문자열은 정보가 없으므로 버립니다.
fn useful_reason(reason: Disconnect) -> Option<Disconnect> {
    match reason {
        Disconnect::Transport(text)
            if text.trim().is_empty() || text.trim().eq_ignore_ascii_case("Unknown error") =>
        {
            None
        }
        Disconnect::Transport(text) => Some(Disconnect::Transport(text.trim().to_string())),
        other => Some(other),
    }
}

/// 끝난 상태의 이유입니다. 문구로 바꾸는 일(제목과 이유의 글자)은 `text` 모듈이 합니다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// 서버가 입장을 거절했습니다.
    Rejected(RejectReason),
    /// 열려 있던 접속이 끊겼습니다.
    Disconnected(Disconnect),
    /// 접속이 한 번도 열리지 않았습니다. 시도한 서버 주소와, 접속 방식이 알려 준 쓸 만한 이유입니다.
    Unreachable {
        server: String,
        reason: Option<Disconnect>,
    },
    /// 서버가 보낸 입장 안내를 믿을 수 없습니다.
    Failed { fault: WelcomeFault },
    /// 같은 표식의 다른 접속이 이 자리를 이어받았습니다.
    TakenOver,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::Lang;
    use caravan_protocol::{InputMsg, WireInteraction, WireLife, WireRecordRow, WireVec2};
    use caravan_rules::{Seed, Sim, Start, Tuning};

    fn room() -> RoomCode {
        RoomCode::parse("test").unwrap()
    }

    /// 접속 상태 표시줄의 글자를 영어로 읽습니다.
    fn said(session: &Session) -> String {
        Lang::En.say(&session.status())
    }

    const SERVER: &str = "ws://127.0.0.1:7777";

    fn request() -> JoinRequest {
        JoinRequest {
            name: PlayerName::parse("KANG").unwrap(),
            room: Some(room()),
        }
    }

    fn connecting() -> Session {
        Session::new(request(), SERVER.to_string(), None)
    }

    fn snapshot(tick: u64) -> Snapshot {
        let mut snapshot = Snapshot::from_sim(&Sim::new(Tuning::default(), Seed(1)));
        snapshot.tick = tick;
        snapshot
    }

    /// 플레이어 번호가 `you`인 입장 안내입니다.
    fn welcome(you: u32) -> ServerMsg {
        let mut sim = Sim::new(Tuning::default(), Seed(1));
        let first = sim.add_player().unwrap();
        let mut welcome = Welcome::from_sim(
            &sim,
            sim.player(first).unwrap(),
            &room(),
            SeatToken([7; 16]),
        );
        welcome.you = you;
        ServerMsg::Welcome(Box::new(welcome))
    }

    fn message(msg: ServerMsg) -> ClientEvent {
        ClientEvent::Message(msg)
    }

    fn in_room() -> Session {
        let mut session = connecting();
        session.on_event(ClientEvent::Connected);
        session.on_event(message(welcome(3)));
        session
    }

    fn seq_of(msg: Option<ClientMsg>) -> Option<u32> {
        match msg {
            Some(ClientMsg::Input(InputMsg { seq, .. })) => Some(seq),
            _ => None,
        }
    }

    #[test]
    fn connecting_sends_join_with_the_room_code_and_protocol_version() {
        let mut session = connecting();
        assert_eq!(
            session.on_event(ClientEvent::Connected),
            Some(ClientMsg::Join {
                version: PROTOCOL_VERSION,
                room: Some("test".to_string()),
                name: "KANG".to_string(),
                token: None,
            })
        );
        assert_eq!(
            session,
            Session::Joining {
                request: request(),
                early_roster: None,
                early_report: None
            }
        );
    }

    #[test]
    fn the_remembered_seat_token_goes_with_the_join() {
        let token = SeatToken([5; 16]);
        let mut session = Session::new(request(), SERVER.to_string(), Some(token));

        assert_eq!(
            session.on_event(ClientEvent::Connected),
            Some(ClientMsg::Join {
                version: PROTOCOL_VERSION,
                room: Some("test".to_string()),
                name: "KANG".to_string(),
                token: Some(token),
            })
        );
    }

    #[test]
    fn welcome_enters_the_room_and_keeps_what_the_server_said() {
        let session = in_room();

        let joined = session.joined().expect("in the room");
        assert_eq!(joined.room, room());
        assert_eq!(joined.welcome.you, 3);
        assert_eq!(joined.welcome.tick_hz, 20);
        let tuning = Tuning::default();
        assert_eq!(
            joined.welcome.world.obstacles.len(),
            tuning.map.obstacles.len()
        );
        assert_eq!(joined.welcome.world.tower_limit, tuning.village.tower_limit);
    }

    #[test]
    fn a_welcome_over_a_limit_fails_the_session_with_a_reason() {
        let mut session = connecting();
        session.on_event(ClientEvent::Connected);
        let ServerMsg::Welcome(mut hostile) = welcome(3) else {
            unreachable!("welcome() builds a Welcome");
        };
        hostile.capacity = u32::MAX;

        session.on_event(message(ServerMsg::Welcome(hostile)));

        let Session::Failed {
            fault: WelcomeFault::OverLimit(detail),
        } = &session
        else {
            panic!("expected Failed over a limit, got {session:?}");
        };
        assert!(detail.contains("capacity"), "{detail}");
        assert!(session.is_over());
        assert!(session.joined().is_none());
        // 닫히는 접속이 거절 이유를 지우지 않고, 이후의 스냅샷은 그려지지 않습니다.
        session.on_event(ClientEvent::Disconnected {
            reason: Disconnect::Closed,
        });
        session.on_event(message(ServerMsg::Snapshot(Box::new(snapshot(1)))));
        assert!(matches!(session, Session::Failed { .. }));
        assert!(session.frame().is_none());
    }

    #[test]
    fn a_welcome_with_a_room_code_that_is_not_valid_says_why_in_words() {
        let mut session = connecting();
        session.on_event(ClientEvent::Connected);
        let ServerMsg::Welcome(mut hostile) = welcome(3) else {
            unreachable!("welcome() builds a Welcome");
        };
        hostile.room = "k7!".to_string();

        session.on_event(message(ServerMsg::Welcome(hostile)));

        assert_eq!(
            session,
            Session::Failed {
                fault: WelcomeFault::BadRoomCode(RoomCodeError::BadChar('!'))
            }
        );
        let problem = Phrase::Problem(session.problem().expect("the session is over"));
        assert_eq!(
            Lang::En.say(&problem),
            "Cannot start: the server sent an unusable welcome: room code contains '!'; use a-z, 0-9, - or _"
        );
        assert_eq!(
            Lang::Ko.say(&problem),
            "시작할 수 없습니다: 서버가 보낸 입장 안내를 쓸 수 없습니다: 방 코드에 쓸 수 없는 글자가 있습니다 ('!'). a-z, 0-9, -, _만 쓸 수 있습니다",
            "a bad room code in the welcome is told in the language of the screen"
        );
    }

    #[test]
    fn a_link_that_closes_before_it_opens_keeps_the_reason_and_names_the_server() {
        let mut session = connecting();
        session.on_event(ClientEvent::Disconnected {
            reason: Disconnect::Transport("Handshake not finished".to_string()),
        });

        assert_eq!(
            session,
            Session::Unreachable {
                server: SERVER.to_string(),
                reason: Some(Disconnect::Transport("Handshake not finished".to_string())),
            }
        );
        assert!(session.is_over());
        assert_eq!(
            session.problem(),
            Some(Problem::Unreachable {
                server: SERVER.to_string(),
                reason: Some(Disconnect::Transport("Handshake not finished".to_string())),
            })
        );

        // 이어서 닫힘이 다시 알려져도 이유가 바뀌지 않습니다.
        session.on_event(ClientEvent::Disconnected {
            reason: Disconnect::Closed,
        });
        assert_eq!(
            said(&session),
            "Cannot reach the server: Could not open ws://127.0.0.1:7777 (Handshake not finished). Check the address and that the server is running."
        );
        assert_eq!(
            Lang::Ko.say(&session.status()),
            "서버에 접속할 수 없습니다: ws://127.0.0.1:7777에 접속하지 못했습니다 (Handshake not finished). 주소가 맞는지, 서버가 켜져 있는지 확인하십시오"
        );
    }

    #[test]
    fn a_placeholder_or_empty_reason_is_hidden() {
        for reason in ["Unknown error", "unknown error", "", "  "] {
            let mut session = connecting();
            session.on_event(ClientEvent::Disconnected {
                reason: Disconnect::Transport(reason.to_string()),
            });

            assert_eq!(
                session,
                Session::Unreachable {
                    server: SERVER.to_string(),
                    reason: None,
                },
                "reason {reason:?}"
            );
            assert_eq!(
                said(&session),
                "Cannot reach the server: Could not open ws://127.0.0.1:7777. Check the address and that the server is running.",
                "reason {reason:?}"
            );
        }
    }

    #[test]
    fn a_link_that_closes_after_it_opened_keeps_the_reason_it_gave() {
        let mut waiting_for_welcome = connecting();
        waiting_for_welcome.on_event(ClientEvent::Connected);
        waiting_for_welcome.on_event(ClientEvent::Disconnected {
            reason: Disconnect::Closed,
        });

        assert_eq!(
            said(&waiting_for_welcome),
            "Disconnected: the server closed the connection"
        );
        assert_eq!(
            Lang::Ko.say(&waiting_for_welcome.status()),
            "접속이 끊겼습니다: 서버가 접속을 닫았습니다"
        );
    }

    #[test]
    fn only_a_finished_session_is_over() {
        assert!(!connecting().is_over());
        assert!(!in_room().is_over());
        let mut disconnected = in_room();
        disconnected.on_event(ClientEvent::Disconnected {
            reason: Disconnect::Closed,
        });
        assert!(disconnected.is_over());
    }

    #[test]
    fn snapshots_are_buffered_and_an_older_one_is_dropped() {
        let mut session = in_room();
        assert!(
            session.frame().is_none(),
            "nothing to draw before a snapshot"
        );

        session.on_event(message(ServerMsg::Snapshot(Box::new(snapshot(5)))));
        session.on_event(message(ServerMsg::Snapshot(Box::new(snapshot(4)))));
        session.on_event(message(ServerMsg::Snapshot(Box::new(snapshot(6)))));
        session.advance(0.016);

        assert_eq!(session.newest_snapshot().map(|s| s.tick), Some(6));
        assert!(session.frame().is_some());
    }

    fn roster(revision: u32, names: &[&str]) -> ClientEvent {
        let members = names
            .iter()
            .enumerate()
            .map(|(index, name)| WireMember {
                id: index as u32 + 1,
                name: name.to_string(),
                here: true,
            })
            .collect();
        message(ServerMsg::Roster(WireRoster { revision, members }))
    }

    fn names(session: &Session) -> Vec<&str> {
        let Session::InRoom(joined) = session else {
            panic!("not in a room: {session:?}");
        };
        joined.roster.iter().map(|m| m.name.as_str()).collect()
    }

    fn report(expedition: u32, names: &[&str]) -> WireReport {
        WireReport {
            expedition,
            day: 3,
            elapsed_secs: 872,
            tower_kills: 41,
            rows: names
                .iter()
                .map(|name| WireRecordRow {
                    name: name.to_string(),
                    kills: 88,
                    revives: 2,
                    downs: 1,
                    deposited: 34,
                })
                .collect(),
        }
    }

    fn report_of(session: &Session) -> Option<&WireReport> {
        let Session::InRoom(joined) = session else {
            panic!("not in a room: {session:?}");
        };
        joined.report.as_ref()
    }

    #[test]
    fn the_result_the_server_sends_is_kept_until_the_next_one_replaces_it() {
        let mut session = in_room();
        assert_eq!(
            report_of(&session),
            None,
            "no result before an expedition ends"
        );

        session.on_event(message(ServerMsg::Debrief(report(1, &["KANG", "MIRO"]))));
        assert_eq!(report_of(&session), Some(&report(1, &["KANG", "MIRO"])));

        session.on_event(message(ServerMsg::Debrief(report(2, &["KANG"]))));
        assert_eq!(report_of(&session), Some(&report(2, &["KANG"])));
    }

    #[test]
    fn a_result_that_arrives_before_the_welcome_is_kept_for_the_room() {
        let mut session = connecting();
        session.on_event(ClientEvent::Connected);
        session.on_event(message(ServerMsg::Debrief(report(3, &["KANG", "MIRO"]))));

        session.on_event(message(welcome(1)));

        assert_eq!(report_of(&session), Some(&report(3, &["KANG", "MIRO"])));
    }

    #[test]
    fn a_result_with_a_name_against_the_rules_or_more_rows_than_the_room_holds_is_dropped() {
        let mut session = in_room();
        session.on_event(message(ServerMsg::Debrief(report(1, &["KANG"]))));

        session.on_event(message(ServerMsg::Debrief(report(
            2,
            &["KANG", "not a name!"],
        ))));
        session.on_event(message(ServerMsg::Debrief(report(
            3,
            &["A", "B", "C", "D", "E"],
        ))));

        assert_eq!(report_of(&session), Some(&report(1, &["KANG"])));
    }

    #[test]
    fn a_roster_that_arrives_before_the_welcome_is_kept_for_the_room() {
        let mut session = connecting();
        session.on_event(ClientEvent::Connected);
        session.on_event(roster(1, &["KANG"]));
        session.on_event(roster(2, &["KANG", "MIRO"]));
        session.on_event(roster(1, &["KANG"]));

        session.on_event(message(welcome(1)));

        assert_eq!(names(&session), ["KANG", "MIRO"], "the newest one is used");
    }

    #[test]
    fn a_roster_older_than_the_one_in_use_is_dropped() {
        let mut session = in_room();
        session.on_event(roster(2, &["KANG", "MIRO"]));

        session.on_event(roster(1, &["KANG"]));
        assert_eq!(names(&session), ["KANG", "MIRO"]);

        session.on_event(roster(3, &["MIRO"]));
        assert_eq!(names(&session), ["MIRO"]);
    }

    #[test]
    fn a_roster_with_a_name_against_the_rules_or_more_members_than_the_room_holds_is_dropped() {
        let mut session = in_room();
        session.on_event(roster(1, &["KANG"]));

        session.on_event(roster(2, &["KANG", "not a name!"]));
        session.on_event(roster(3, &["A", "B", "C", "D", "E"]));

        assert_eq!(names(&session), ["KANG"]);
    }

    #[test]
    fn a_snapshot_before_welcome_is_ignored() {
        let mut session = connecting();
        session.on_event(ClientEvent::Connected);
        assert_eq!(
            session.on_event(message(ServerMsg::Snapshot(Box::new(snapshot(1))))),
            None
        );
        assert_eq!(
            session,
            Session::Joining {
                request: request(),
                early_roster: None,
                early_report: None
            }
        );
        assert!(session.newest_snapshot().is_none());
    }

    #[test]
    fn a_rejection_stays_on_screen_after_the_server_closes() {
        let mut session = connecting();
        session.on_event(ClientEvent::Connected);
        let reason = RejectReason::RoomFull { capacity: 4 };
        session.on_event(message(ServerMsg::JoinRejected { reason }));
        session.on_event(ClientEvent::Disconnected {
            reason: Disconnect::Closed,
        });
        assert_eq!(session, Session::Rejected { reason });
        assert_eq!(said(&session), "Join rejected: Room is full (4 / 4)");
        assert_eq!(
            Lang::Ko.say(&session.status()),
            "입장이 거절되었습니다: 방이 가득 찼습니다 (4 / 4)"
        );
    }

    #[test]
    fn every_rejection_reason_is_explained_on_screen() {
        for (reason, expected) in [
            (RejectReason::BadRoomCode, "room code is not valid"),
            (RejectReason::BadName, "Name must be"),
            (RejectReason::VersionMismatch { server: 9 }, "protocol 9"),
        ] {
            let text = said(&Session::Rejected { reason });
            assert!(text.contains(expected), "{text}");
        }
    }

    #[test]
    fn losing_the_connection_in_the_room_ends_the_session() {
        let mut session = in_room();
        session.on_event(ClientEvent::Disconnected {
            reason: Disconnect::Closed,
        });
        assert_eq!(
            session,
            Session::Disconnected {
                reason: Disconnect::Closed
            }
        );
        assert_eq!(
            said(&session),
            "Disconnected: the server closed the connection"
        );
        assert_eq!(
            session.on_event(message(ServerMsg::Snapshot(Box::new(snapshot(9))))),
            None
        );
        assert!(session.frame().is_none());
    }

    #[test]
    fn inputs_are_sent_only_in_the_room_one_per_server_tick() {
        let idle = Controls::default();
        let mut session = connecting();
        assert_eq!(session.input_due(0.0, &idle, None), None);
        session.on_event(ClientEvent::Connected);
        session.on_event(message(welcome(3)));

        assert_eq!(seq_of(session.input_due(1.000, &idle, None)), Some(1));
        assert_eq!(seq_of(session.input_due(1.020, &idle, None)), None);
        assert_eq!(seq_of(session.input_due(1.051, &idle, None)), Some(2));
    }

    /// 플레이어 `player`가 서버가 처리한 마지막 입력의 순서 번호 `seq`를 가진 스냅샷입니다.
    fn snapshot_confirming(player: u32, seq: u32) -> ServerMsg {
        let mut sim = Sim::new(Tuning::default(), Seed(1));
        sim.add_player().unwrap();
        let mut snapshot = Snapshot::from_sim(&sim);
        snapshot.players[0].id = player;
        snapshot.players[0].last_input_seq = seq;
        ServerMsg::Snapshot(Box::new(snapshot))
    }

    /// 확인을 받지 못한 채로 한 창만큼 입력을 보낸 방의 상태입니다. 입력은 1.0초부터 서버 Tick 간격으로 나가고, 마지막 입력의 번호를 함께 돌려줍니다.
    fn with_a_full_window_of_inputs() -> (Session, u32) {
        let mut session = in_room();
        let mut last = 0;
        for step in 0..20 {
            let now = 1.0 + f64::from(step) * 0.051;
            last =
                seq_of(session.input_due(now, &Controls::default(), None)).expect("a free window");
        }
        assert_eq!(
            seq_of(session.input_due(2.1, &Controls::default(), None)),
            None
        );
        (session, last)
    }

    #[test]
    fn a_snapshot_that_confirms_my_inputs_lets_the_session_send_again() {
        let (mut session, last) = with_a_full_window_of_inputs();

        session.on_event(message(snapshot_confirming(3, last)));

        assert_eq!(
            seq_of(session.input_due(2.1, &Controls::default(), None)),
            Some(last + 1)
        );
    }

    #[test]
    fn a_confirmation_of_another_player_or_none_at_all_does_not_open_the_window() {
        let (mut session, last) = with_a_full_window_of_inputs();

        session.on_event(message(snapshot_confirming(4, last)));
        session.on_event(message(ServerMsg::Snapshot(Box::new(snapshot(9)))));

        assert_eq!(
            seq_of(session.input_due(2.1, &Controls::default(), None)),
            None,
            "my number is 3 and these snapshots confirm nothing of mine"
        );
    }

    #[test]
    fn the_prompt_does_not_hold_back_the_other_keys() {
        let mut session = in_room();
        let Session::InRoom(joined) = &mut session else {
            panic!("in the room");
        };
        joined.leave_prompt = LeavePrompt::Open;
        let busy = Controls {
            attack: true,
            switch_weapon: true,
            right: true,
            ..Controls::default()
        };

        session.input_due(0.98, &busy, None);
        let Some(ClientMsg::Input(input)) = session.input_due(1.04, &busy, None) else {
            panic!("an input is due");
        };

        assert!(
            input.attack && input.switch_weapon,
            "the game does not stop"
        );
        assert!(input.move_dir.x != 0.0 || input.move_dir.y != 0.0);
    }

    /// 두 플레이어가 있는 원정의 낮에 들어가서 첫 스냅샷을 받은 세션과 그 방입니다. 내 번호와 다른 플레이어의 번호를 돌려줍니다.
    fn in_a_party() -> (Session, Sim, u32, u32) {
        let mut tuning = Tuning::default();
        tuning.camp.start = Start::AtOnce;
        let mut sim = Sim::new(tuning, Seed(1));
        let me = sim.add_player().unwrap();
        let other = sim.add_player().unwrap();
        sim.step(&Default::default());
        let welcome = Welcome::from_sim(&sim, sim.player(me).unwrap(), &room(), SeatToken([7; 16]));
        let mut session = connecting();
        session.on_event(ClientEvent::Connected);
        session.on_event(message(ServerMsg::Welcome(Box::new(welcome))));
        session.on_event(message(ServerMsg::Snapshot(Box::new(Snapshot::from_sim(
            &sim,
        )))));
        session.advance(0.0);
        (session, sim, me.0, other.0)
    }

    /// 화면 아래 방향(지면의 남서쪽)을 `frames`프레임 동안 누릅니다. 조준은 그 프레임에 그린 내 위치에서 시작합니다.
    fn walk_down(session: &mut Session, me: u32, frames: u32) {
        let down = Controls {
            down: true,
            aim_at: Some(Vec2::new(0.0, 0.0)),
            ..Controls::default()
        };
        for frame in 0..frames {
            session.advance(1.0 / 60.0);
            let at = session.frame().and_then(|f| f.player(me).map(|p| p.pos));
            session.input_due(1.0 + f64::from(frame) / 60.0, &down, at);
        }
    }

    #[test]
    fn the_frame_shows_my_player_where_the_prediction_is_and_everything_else_as_interpolated() {
        let (mut session, _, me, other) = in_a_party();
        let before = session.frame().unwrap();
        walk_down(&mut session, me, 12);

        let frame = session.frame().unwrap();
        let interpolated = session.joined().unwrap().snapshots.frame().unwrap();

        let mine = frame.player(me).unwrap();
        assert!(
            mine.pos.distance(before.player(me).unwrap().pos) > 0.1,
            "my player walked on the screen without a new snapshot"
        );
        assert!(
            mine.facing.x < 0.0 && mine.facing.y < 0.0,
            "my player faces the cursor at once: {:?}",
            mine.facing
        );
        let mut rest = frame.clone();
        rest.players.retain(|player| player.id != me);
        let mut interpolated_rest = interpolated.clone();
        interpolated_rest.players.retain(|player| player.id != me);
        assert_eq!(rest, interpolated_rest, "everything else is interpolated");
        assert!(frame.player(other).is_some());
        let mut my_view = interpolated.player(me).unwrap().clone();
        my_view.pos = mine.pos;
        my_view.facing = mine.facing;
        assert_eq!(mine, &my_view, "only my position and facing change");
    }

    #[test]
    fn with_the_prediction_off_the_frame_is_the_interpolated_one_and_turning_it_on_brings_the_walk_back()
     {
        let (mut session, _, me, _) = in_a_party();
        walk_down(&mut session, me, 12);
        let predicted = session.frame().unwrap();

        assert_eq!(session.toggle_prediction(), Some(false));
        let plain = session.frame().unwrap();
        assert_eq!(plain, session.joined().unwrap().snapshots.frame().unwrap());
        assert_ne!(plain.player(me), predicted.player(me));

        assert_eq!(session.toggle_prediction(), Some(true));
        assert_eq!(session.frame().unwrap(), predicted);
        assert_eq!(
            connecting().toggle_prediction(),
            None,
            "nothing to turn off outside a room"
        );
    }

    /// 확인을 통과하지 못한 스냅샷은 화면에도 예측에도 들어가지 않고 접속을 끝내며, 화면에 보이는 이유는 해석하지 못한 메시지와 같습니다.
    #[test]
    fn a_snapshot_with_a_value_that_is_not_finite_ends_the_session_as_a_bad_message() {
        let (mut session, sim, me, _) = in_a_party();
        walk_down(&mut session, me, 12);
        let mut finite = session.clone();
        let knocked = |step: f32| {
            let mut snapshot = Snapshot::from_sim(&sim);
            snapshot.tick += 1;
            for player in &mut snapshot.players {
                player.last_input_seq = 3;
                if let WireLife::Alive { interaction, .. } = &mut player.life {
                    *interaction = Some(WireInteraction::Knocked {
                        step: WireVec2::new(step, 0.0),
                        ticks_left: 4,
                    });
                }
            }
            ServerMsg::Snapshot(Box::new(snapshot))
        };

        session.on_event(message(knocked(f32::NAN)));

        assert!(
            matches!(
                &session,
                Session::Disconnected {
                    reason: Disconnect::BadMessage { detail }
                } if detail.contains("not a finite number")
            ),
            "{session:?}"
        );
        assert!(session.is_over(), "the flow goes back to the start screen");
        let before = finite.clone();
        finite.on_event(message(knocked(0.25)));
        assert_ne!(
            finite, before,
            "the same snapshot with a finite push is taken"
        );
        assert!(finite.joined().is_some(), "and the room goes on");
    }

    #[test]
    fn a_snapshot_that_is_not_newer_changes_neither_the_confirmation_nor_the_prediction() {
        let (mut session, _, me, _) = in_a_party();
        walk_down(&mut session, me, 12);
        let before = session.clone();

        let mut old = session.newest_snapshot().unwrap().clone();
        old.players
            .iter_mut()
            .for_each(|player| player.last_input_seq = 9);
        session.on_event(message(ServerMsg::Snapshot(Box::new(old))));

        assert_eq!(session, before);
    }
}
