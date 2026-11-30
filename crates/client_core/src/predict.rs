//! 내 캐릭터의 이동 예측입니다. 이동의 계산은 서버와 같은 `caravan_rules::advance` 하나이고, 이 파일에는 이동의 식도 수치도 없습니다.
//!
//! 스냅샷이 올 때마다 서버가 보낸 내 이동 상태(`WirePlayer::to_motion`)와 타일 지도(`Snapshot::tile_map`)에서 시작해서,
//! 보냈지만 서버가 처리했다고 알려 오지 않은 입력(`last_input_seq`보다 번호가 큰 입력)을 차례로 다시 계산합니다. 이 값이 `settled`이고,
//! 입력을 보낼 때마다 그 입력을 한 번 더 계산해서 더합니다. 서버가 입력이 늦은 Tick에 직전의 입력을 다시 쓰거나 입력 둘을 한 Tick에 합친 일,
//! 밀려남, 쓰러짐, 일의 시작과 끝, 길에 새로 놓인 포탑과 상자는 서버만 아는 일이고, 그 일이 들어 있는 스냅샷이 오면 다시 계산한 값이 서버를 따라잡습니다.
//! 일을 하는 동안에는 서버가 보낸 상태(`Work::Busy`)에서 `advance`가 움직이지 않으므로 예측도 멈춥니다.
//! 결과 화면에서는 서버가 플레이어를 움직이지 않으므로 다시 계산하지 않고 서버의 상태를 그대로 씁니다.
//!
//! 프레임마다 보내기 전에 모으고 있는 입력(`InputSender::in_progress`)도 계산해서 더한 값이 그 프레임의 예측(`target`)입니다.
//! 모으는 입력의 이동 방향은 그 입력 간격 안에서 키를 누른 시간에 비례하므로, 예측은 입력을 보내는 50ms를 기다리지 않고 프레임마다 움직입니다.
//! 밀려나는 걸음처럼 키와 관계없이 서버가 한 Tick에 옮기는 거리는 그 간격에서 지난 시간의 비율만큼만 더하므로, 밀려나는 동안에도 예측이 프레임마다 고르게 움직입니다.
//!
//! 화면에 그리는 위치(`shown`)는 예측을 따라갑니다. 예측이 걸은 만큼 걷고, 예측이 고쳐져서 벌어진 차이는 `CORRECTION_SECS`의 시간 상수로 줄입니다.
//! 예측이 움직이는 프레임에 화면의 걸음은 예측의 걸음과, 그 프레임의 시간 동안 걷는 속도로 걷는 거리 가운데 긴 것의 1.5배를 넘지 않습니다.
//! 그래서 예측이 걷는 속도 이상으로 움직이는 동안에는 화면의 걸음이 예측의 걸음의 0.5배에서 1.5배 안에 있고 뒤로 가지 않습니다.
//! 예측이 그보다 느리게 움직이는 프레임(기기, 벽을 따라 미끄러짐, 입력 간격보다 긴 프레임)에는 화면이 걷는 속도의 1.5배까지 움직여서 차이를 줄입니다.
//! 긴 프레임에서 예측은 입력 간격 하나만큼만 걷고 서버는 그동안 직전의 입력을 다시 쓰므로, 걷는 속도로 걷는 동안에는 그 차이가 화면이 멈춰 있던 그 프레임 안에서 거의 다 줄어들고, 남은 차이는 다음 프레임들에서 따라갑니다.
//! 예측이 서 있는 프레임에는 차이를 걷는 속도보다 느리게 줄이지 않으므로, 멈추면 차이가 정해진 시간 안에 0이 되어 화면의 위치가 예측과 같아집니다.
//! 그 프레임에는 서버가 나를 옮길 수 있는 가장 빠른 속도(`Live::fastest`)보다 빠르게 줄이지도 않으므로, 밀려난 차이는 밀려나는 속도로 이어서 줄어듭니다.
//! 화면의 위치는 예측에서 남은 차이만큼을 `slide`로 옮긴 곳이므로 막힌 타일 안에 있지 않고, 예측과의 사이에 막힌 타일을 두지 않습니다.
//! 화면의 위치에 포탑이 서면 다음 프레임에 그 포탑의 예측 쪽 면으로 옮겨집니다.
//! 세계가 다시 놓이거나 차이가 `TELEPORT_TILES`보다 크면 따라가지 않고 예측으로 건너뜁니다.
//!
//! 화면이 쓰는 내 위치와 보는 방향은 `show`가 `Frame`의 내 플레이어에 덮어쓰는 값뿐입니다(`Session::frame`).
//! 카메라, 조준, 건설 미리 보기, 캐릭터의 그림과 그림자, 이름표가 모두 `Frame`에서 내 위치를 읽으므로 같은 값을 씁니다.
//! 내 공격의 연출은 예측하지 않으므로, 연출이 향하는 방향은 서버가 그 공격을 판정한 Tick의 보는 방향이고 연출이 시작되는 자리만 화면의 내 위치입니다.

use std::collections::VecDeque;

use caravan_protocol::{INPUT_WINDOW_SECS, InputMsg, Snapshot, Welcome, WirePhase, WorldInfo};
use caravan_rules::{
    Condition, Motion, MotionTuning, MoveDir, PlayerInput, TileMap, Vec2, Work, advance, slide,
};

use crate::input::{Controls, InProgress, InputSender};
use crate::interp::{Frame, Setting};

/// 화면의 위치가 예측과의 차이를 줄이는 시간 상수(초)입니다. 이 시간마다 차이가 `1/e`로 줄어듭니다.
const CORRECTION_SECS: f32 = 0.12;
/// 예측이 움직이는 프레임에 화면의 걸음은 예측의 걸음과, 그 프레임의 시간 동안 걷는 속도로 걷는 거리 가운데 긴 것의 `1 + 이 값`배를 넘지 않습니다.
/// 예측이 걷는 속도 이상으로 움직이면 화면의 걸음이 예측의 걸음의 `1 ± 이 값`배 안에 있게 합니다.
const MAX_SHARE_OF_STEP: f32 = 0.5;
/// 화면의 위치와 예측의 차이가 이 거리(타일)보다 크면 따라가지 않고 예측으로 건너뜁니다.
/// 같은 세계에서 서버는 내 캐릭터를 걸음과 밀어내기로만 옮기므로, 서버만 아는 일 하나가 여는 차이는 이보다 작습니다.
/// 모의 연결에서 가장 큰 것은 이동 속도 버프를 받고 달리다가 보스의 돌진에 밀려난 차이(고르지 않은 왕복 300ms에서 약 5.3타일)입니다.
/// 이보다 큰 차이는 서버와 예측이 오래 서로 다른 입력을 처리한 뒤(네트워크가 오래 멈춘 뒤, 긴 프레임이 잇달아 이어진 뒤)에 생기고, 걷는 동안 따라가면 3.5초가 넘게 걸립니다.
const TELEPORT_TILES: f32 = 7.0;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Predictor {
    you: u32,
    motion: MotionTuning,
    /// 보냈지만 서버가 처리했다고 알려 오지 않은 입력입니다. 앞이 가장 오래된 입력이고, `capacity`개를 넘지 않습니다.
    pending: VecDeque<PlayerInput>,
    /// 다시 계산하는 입력의 상한입니다. 확인받지 못한 채로 Tick마다 보낼 수 있는 입력의 수(1초 분량)와 같으므로, 스냅샷 하나를 받을 때 다시 계산하는 입력이 1초 분량을 넘지 않습니다.
    /// 상한을 넘는 것은 확인을 기다리는 동안 1초마다 보내는 입력이 더해질 때뿐이고, 그때 가장 오래된 입력을 버립니다. 그 입력은 1초 넘게 확인되지 않은 입력입니다.
    /// 스냅샷이 1초 넘게 오지 못한 것이면 서버는 그 입력을 이미 처리했으므로, 다음 스냅샷에서 시작하는 예측은 버린 입력과 관계없이 서버와 같습니다.
    /// 입력이 1초 넘게 서버에 닿지 못한 것이면 서버는 그동안 직전의 입력을 다시 쓰고 늦게 온 입력을 합쳐서 처리하므로, 버리지 않아도 예측은 그 입력을 처리한 스냅샷이 올 때까지 서버와 다릅니다.
    capacity: usize,
    /// 꺼져 있으면 `show`가 화면을 바꾸지 않습니다. 계산은 계속하므로 다시 켜면 곧바로 이어집니다.
    enabled: bool,
    /// 내 플레이어가 실린 스냅샷을 받은 뒤의 예측입니다.
    live: Option<Live>,
}

#[derive(Clone, Debug, PartialEq)]
struct Live {
    /// 가장 최근 스냅샷이 그리는 세계입니다. 바뀌면 화면의 위치가 따라가지 않고 건너뜁니다.
    setting: Setting,
    /// 서버가 가장 최근 스냅샷의 단계에서 플레이어를 움직이는지입니다.
    moving: bool,
    tiles: TileMap,
    /// 서버의 상태에서 보낸 입력을 모두 다시 계산한 이동 상태입니다.
    settled: Motion,
    /// 화면에 그리는 위치입니다.
    shown: Vec2,
    /// 화면에 그리는 보는 방향입니다. 조준을 바꾼 프레임에 바로 바뀝니다.
    facing: Vec2,
    /// 다음 프레임에 화면의 위치가 따라가지 않고 예측으로 건너뜁니다. 처음이거나 세계가 다시 놓였습니다.
    jump: bool,
    /// 화면의 위치가 예측에 마지막으로 닿은 뒤 받은 스냅샷에서 서버가 나를 밀어낸 가장 빠른 속도(초당 타일)입니다. 닿으면 0입니다.
    pushed_at: f32,
    /// 내 마지막 공격을 판정한 서버 Tick과 그 Tick의 보는 방향입니다. 그 Tick의 스냅샷을 받았을 때만 있습니다.
    attack: Option<(u64, Vec2)>,
}

impl Live {
    /// 서버가 나를 옮길 수 있는 가장 빠른 속도(초당 타일)입니다. 스스로 움직이는 가장 빠른 속도(입장 안내의 수치)와, 따라잡는 중인 밀려남의 속도(스냅샷의 밀려나는 걸음) 가운데 큰 값입니다.
    fn fastest(&self, motion: &MotionTuning) -> f32 {
        motion.fastest_speed().max(self.pushed_at)
    }
}

impl Predictor {
    /// `welcome`은 `check_welcome`을 통과한 입장 안내이고, `motion`은 그 안내에서 만든 이동의 수치입니다.
    pub(crate) fn new(welcome: &Welcome, motion: MotionTuning) -> Predictor {
        let capacity = (welcome.tick_hz * INPUT_WINDOW_SECS) as usize;
        Predictor {
            you: welcome.you,
            motion,
            pending: VecDeque::with_capacity(capacity + 1),
            capacity,
            enabled: true,
            live: None,
        }
    }

    pub(crate) fn enabled(&self) -> bool {
        self.enabled
    }

    pub(crate) fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// 보낸 입력을 모두 계산한 내 위치입니다. 모으고 있는 입력은 들어 있지 않습니다. 내 플레이어가 실린 스냅샷을 받기 전에는 없습니다.
    pub(crate) fn predicted(&self) -> Option<Vec2> {
        self.live.as_ref().map(|live| live.settled.pos)
    }

    /// 서버가 보낸 스냅샷에서 다시 계산합니다. `world`는 같은 접속의 입장 안내에 있던 세계이고, 스냅샷은 `check_snapshot`을 통과한 것입니다.
    /// 스냅샷에 내 플레이어가 없으면 예측을 멈춥니다.
    pub(crate) fn on_snapshot(&mut self, snapshot: &Snapshot, world: &WorldInfo) {
        let Some(me) = snapshot.players.iter().find(|player| player.id == self.you) else {
            self.live = None;
            return;
        };
        self.pending.retain(|input| input.seq > me.last_input_seq);
        let setting = Setting::of(snapshot.expedition, &snapshot.phase);
        let moving = moves_players(&snapshot.phase);
        let tiles = snapshot.tile_map(world);
        let base = me.to_motion(&self.motion);
        let mut settled = base;
        if moving {
            for input in &self.pending {
                advance(&mut settled, input, &tiles, &self.motion);
            }
        }
        let pushed = match base.condition {
            Condition::Alive {
                work: Work::Knocked { step, .. },
                ..
            } => step.length() * self.motion.parts().tick_hz as f32,
            _ => 0.0,
        };
        let attack = me
            .last_attack
            .filter(|attack| attack.tick == snapshot.tick)
            .map(|attack| (attack.tick, me.facing.to_direction()));
        self.live = Some(match self.live.take() {
            Some(live) => Live {
                jump: live.jump || live.setting != setting,
                setting,
                moving,
                tiles,
                settled,
                pushed_at: live.pushed_at.max(pushed),
                attack: attack.or(live.attack),
                ..live
            },
            None => Live {
                setting,
                moving,
                tiles,
                settled,
                shown: base.pos,
                facing: base.facing,
                jump: true,
                pushed_at: pushed,
                attack,
            },
        });
    }

    /// 프레임 하나를 진행합니다. `sender`가 이 프레임의 조작을 모으고, 보낼 때가 되었으면 입력을 돌려줍니다.
    /// 예측은 보낸 입력을 더하고, 화면의 위치를 이 프레임에 예측이 걸은 만큼 옮기면서 벌어진 차이를 조금 줄입니다.
    /// `me`는 이 프레임에 그린 내 위치이고, 조준의 방향을 정합니다.
    pub(crate) fn frame(
        &mut self,
        sender: &mut InputSender,
        now_secs: f64,
        controls: &Controls,
        me: Option<Vec2>,
    ) -> Option<InputMsg> {
        let dt_secs = sender
            .polled_at()
            .map_or(0.0, |at| (now_secs - at).max(0.0)) as f32;
        let before = self.target(sender.in_progress(controls, me).as_ref());
        let sent = sender.poll(now_secs, controls, me);
        if let Some(input) = &sent {
            self.commit(input);
        }
        let after = self.target(sender.in_progress(controls, me).as_ref());
        if let (Some(before), Some(after)) = (before, after) {
            self.follow(before, after, dt_secs);
        }
        sent
    }

    /// 입력을 서버에 보냈습니다. 서버가 처리했다고 알려 올 때까지 이 입력을 다시 계산합니다.
    fn commit(&mut self, input: &InputMsg) {
        let input = input.into_rules();
        self.pending.push_back(input);
        while self.pending.len() > self.capacity {
            self.pending.pop_front();
        }
        if let Some(live) = &mut self.live
            && live.moving
        {
            advance(&mut live.settled, &input, &live.tiles, &self.motion);
        }
    }

    /// 보낸 입력에 모으고 있는 입력 `partial`까지 계산한 이동 상태입니다.
    /// 모으는 입력의 이동 방향은 그 간격에 키를 누른 시간만큼이지만, 밀려나는 걸음은 입력과 관계없이 한 Tick에 한 걸음입니다.
    /// 그래서 이동 키를 누르지 않은 같은 입력으로 계산한 걸음을 서버가 옮기는 걸음으로 보고, 그 걸음 가운데 간격에서 아직 지나지 않은 몫을 되돌립니다.
    fn target(&self, partial: Option<&InProgress>) -> Option<Motion> {
        let live = self.live.as_ref()?;
        let mut motion = live.settled;
        if live.moving
            && let Some(partial) = partial
        {
            let input = partial.input.into_rules();
            advance(&mut motion, &input, &live.tiles, &self.motion);
            let mut unmoved = live.settled;
            let still = PlayerInput {
                move_dir: MoveDir::default(),
                ..input
            };
            advance(&mut unmoved, &still, &live.tiles, &self.motion);
            let carried = unmoved.pos - live.settled.pos;
            if carried != Vec2::ZERO {
                motion.pos = slide(
                    motion.pos,
                    carried * (partial.elapsed - 1.0),
                    &live.tiles,
                    &self.motion,
                );
            }
        }
        Some(motion)
    }

    /// 화면의 위치를 한 프레임 옮깁니다. `before`와 `after`는 이 프레임의 조작을 더하기 전과 뒤의 예측이고, 둘의 차이가 이 프레임에 예측이 걸은 거리입니다.
    fn follow(&mut self, before: Motion, after: Motion, dt_secs: f32) {
        let parts = self.motion.parts();
        let Some(live) = &mut self.live else {
            return;
        };
        live.facing = after.facing;
        let gap = live.shown - before.pos;
        let distance = gap.length();
        if live.jump || distance > TELEPORT_TILES {
            live.shown = after.pos;
            live.jump = false;
            live.pushed_at = 0.0;
            return;
        }
        let fastest = live.fastest(&self.motion);
        let walked = (after.pos - before.pos).length();
        let eased = distance * (1.0 - (-dt_secs / CORRECTION_SECS).exp());
        let closing = if walked > 0.0 {
            let pace = walked.max(parts.walk_speed * dt_secs);
            eased.min(pace * (1.0 + MAX_SHARE_OF_STEP) - walked)
        } else {
            eased.max(parts.walk_speed * dt_secs).min(fastest * dt_secs)
        };
        if closing >= distance {
            live.shown = after.pos;
            live.pushed_at = 0.0;
            return;
        }
        // 화면의 위치는 예측에서 남은 차이만큼 떨어진 곳이고, 예측에서 그곳까지 `slide`로 옮겨서 정합니다. 화면의 위치에서 옮기면
        // 예측과 화면의 위치 사이에 새로 선 포탑 건너편에 화면의 위치가 남아서 예측을 따라가지 못합니다. 예측에서 옮기면 포탑의 예측 쪽 면에 놓입니다.
        live.shown = slide(
            after.pos,
            gap * (1.0 - closing / distance),
            &live.tiles,
            &self.motion,
        );
    }

    /// 화면의 내 플레이어를 예측한 위치와 보는 방향으로 바꾸고, 내 마지막 공격의 연출이 향하는 방향을 서버가 그 공격을 판정한 Tick의 보는 방향으로 바꿉니다.
    /// 꺼져 있거나, 예측이 아직 없거나, 그리는 모습이 예측과 다른 세계의 것(세계가 다시 놓인 직후의 100ms)이면 보간한 모습을 그대로 둡니다.
    pub(crate) fn show(&self, frame: &mut Frame) {
        let Some(live) = self.live.as_ref().filter(|_| self.enabled) else {
            return;
        };
        if live.setting != frame.setting() {
            return;
        }
        if let Some(view) = frame
            .players
            .iter_mut()
            .find(|player| player.id == self.you)
        {
            view.pos = live.shown;
            view.facing = live.facing;
            if let (Some(attack), Some((tick, facing))) = (&mut view.last_attack, live.attack)
                && attack.tick == tick
            {
                attack.facing = facing;
            }
        }
    }
}

/// 서버가 이 단계의 Tick에 플레이어를 움직이는지입니다. 결과 화면에서는 확인만 기다리고 아무도 움직이지 않습니다.
fn moves_players(phase: &WirePhase) -> bool {
    match phase {
        WirePhase::Camp { .. }
        | WirePhase::Day { .. }
        | WirePhase::Night { .. }
        | WirePhase::Dawn { .. } => true,
        WirePhase::Debrief { .. } => false,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, VecDeque};
    use std::f32::consts::FRAC_1_SQRT_2;

    use caravan_protocol::{
        RoomCode, SeatToken, WireAngle, WireAttack, WireInteraction, WireLife, WireOutcome,
        WirePlayer, WirePos, WireStructureKind, WireTile, WireTower, WireTowerState, WireVec2,
        WireWeaponKind,
    };
    use caravan_rules::{PlayerId, PlayerInputs, Seed, Sim, Start, Tuning};

    use super::*;
    use crate::interp::SnapshotBuffer;

    const GRID: f32 = 1.0 / 128.0;
    const FRAME_SECS: f64 = 1.0 / 60.0;
    /// 맵의 좌표(30타일 안팎)에서 `f32` 위치 둘의 차이가 가지는 반올림 오차보다 큰 값입니다. 프레임의 걸음을 견줄 때 씁니다.
    const ROUNDING: f32 = 1e-5;

    /// 낮에 시작하는 원정입니다. 몬스터와 상자는 없고, 플레이어는 한 명입니다.
    fn quiet() -> Tuning {
        let mut tuning = Tuning::default();
        tuning.camp.start = Start::AtOnce;
        tuning.guards.per_node = 0;
        tuning.guards.per_chest = 0;
        tuning.loot.chests_per_day = 0;
        tuning
    }

    /// 한 Tick을 진행한 방과 그 방에 들어간 플레이어 한 명의 입장 안내, 그 플레이어의 예측입니다. 예측은 첫 스냅샷을 받았습니다.
    fn joined() -> (Sim, PlayerId, WorldInfo, Predictor) {
        let mut sim = Sim::new(quiet(), Seed(1));
        let me = sim.add_player().expect("the room has space");
        let room = RoomCode::parse("test").expect("a valid room code");
        let welcome = Welcome::from_sim(
            &sim,
            sim.player(me).expect("the player is in the room"),
            &room,
            SeatToken([7; 16]),
        );
        let motion = welcome.motion_tuning().expect("the tuning is valid");
        let mut predictor = Predictor::new(&welcome, motion);
        sim.step(&PlayerInputs::new());
        predictor.on_snapshot(&Snapshot::from_sim(&sim), &welcome.world);
        (sim, me, welcome.world, predictor)
    }

    fn walk(x: f32, y: f32, sprint: bool) -> InputMsg {
        InputMsg {
            move_dir: WireVec2::new(x, y),
            sprint,
            ..InputMsg::default()
        }
    }

    /// 실제 `Sim`을 서버로 쓰는 시험 장치입니다. 입력과 스냅샷이 각각 `lag` Tick 늦게 도착하고, 서버는 Tick마다 도착한 입력 하나를 처리합니다.
    struct Duel {
        sim: Sim,
        me: PlayerId,
        world: WorldInfo,
        predictor: Predictor,
        lag: u64,
        tick: u64,
        seq: u32,
        inputs_in_flight: VecDeque<(u64, InputMsg)>,
        snapshots_in_flight: VecDeque<(u64, Snapshot)>,
        /// 입력마다 그 입력까지 보낸 때의 예측한 위치입니다.
        predicted: BTreeMap<u32, Vec2>,
        /// 서버가 입력을 처리한 스냅샷마다 견준 예측과 서버의 거리 가운데 가장 큰 값과, 견준 수입니다.
        worst_gap: f32,
        compared: usize,
    }

    impl Duel {
        fn new(lag: u64) -> Duel {
            let (sim, me, world, predictor) = joined();
            Duel {
                sim,
                me,
                world,
                predictor,
                lag,
                tick: 0,
                seq: 0,
                inputs_in_flight: VecDeque::new(),
                snapshots_in_flight: VecDeque::new(),
                predicted: BTreeMap::new(),
                worst_gap: 0.0,
                compared: 0,
            }
        }

        /// 서버 Tick 하나입니다. 클라이언트가 `input`을 보내고, 서버가 도착한 입력을 처리하고, 도착한 스냅샷을 클라이언트가 받습니다.
        fn tick(&mut self, mut input: InputMsg) {
            self.tick += 1;
            self.seq += 1;
            input.seq = self.seq;
            self.predictor.commit(&input);
            let predicted = self.predictor.predicted().expect("predicting");
            self.predicted.insert(input.seq, predicted);
            self.inputs_in_flight
                .push_back((self.tick + self.lag, input));

            let mut inputs = PlayerInputs::new();
            if self
                .inputs_in_flight
                .front()
                .is_some_and(|(arrives, _)| *arrives <= self.tick)
                && let Some((_, arrived)) = self.inputs_in_flight.pop_front()
            {
                inputs.insert(self.me, arrived.into_rules());
            }
            self.sim.step(&inputs);
            self.snapshots_in_flight
                .push_back((self.tick + self.lag, Snapshot::from_sim(&self.sim)));
            while self
                .snapshots_in_flight
                .front()
                .is_some_and(|(arrives, _)| *arrives <= self.tick)
                && let Some((_, snapshot)) = self.snapshots_in_flight.pop_front()
            {
                let me = mine(&snapshot, self.me.0);
                if let Some(predicted) = self.predicted.get(&me.last_input_seq) {
                    let server = Vec2::new(me.pos.x, me.pos.y);
                    self.worst_gap = self.worst_gap.max(server.distance(*predicted));
                    self.compared += 1;
                }
                self.predictor.on_snapshot(&snapshot, &self.world);
            }
        }
    }

    fn mine(snapshot: &Snapshot, id: u32) -> &WirePlayer {
        snapshot
            .players
            .iter()
            .find(|player| player.id == id)
            .expect("the player is in the snapshot")
    }

    /// 걷고, 달리고, 게이지가 다 떨어지고, 마차와 장애물을 따라 미끄러지는 조작입니다. 방향과 달리기가 몇 Tick마다 바뀝니다.
    fn script(tick: u64) -> InputMsg {
        let (x, y) = match (tick / 17) % 5 {
            0 => (1.0, 0.0),
            1 => (FRAC_1_SQRT_2, FRAC_1_SQRT_2),
            2 => (0.0, 1.0),
            3 => (-FRAC_1_SQRT_2, FRAC_1_SQRT_2),
            _ => (0.0, 0.0),
        };
        walk(x, y, (tick / 11).is_multiple_of(3))
    }

    #[test]
    fn replaying_the_unconfirmed_inputs_on_each_snapshot_reaches_the_position_the_server_reaches() {
        for lag in [0, 3, 8] {
            let mut duel = Duel::new(lag);
            for tick in 0..400 {
                duel.tick(script(tick));
            }
            assert!(
                duel.worst_gap <= GRID,
                "lag {lag}: the prediction and the server differ by {} tiles",
                duel.worst_gap
            );
            assert!(duel.compared > 380, "lag {lag}: {}", duel.compared);
        }
    }

    /// 입장한 직후의 예측과 입력을 보내는 쪽입니다. 서버는 진행하지 않고, 시험이 고친 스냅샷을 보냅니다.
    struct Walker {
        sim: Sim,
        me: u32,
        world: WorldInfo,
        predictor: Predictor,
        sender: InputSender,
        now: f64,
    }

    impl Walker {
        fn new() -> Walker {
            let (sim, me, world, predictor) = joined();
            Walker {
                sim,
                me: me.0,
                world,
                predictor,
                sender: InputSender::new(20),
                now: 1.0,
            }
        }

        /// 화면의 프레임 하나를 `dt`초 동안 진행하고, 보낸 입력이 있으면 돌려줍니다. 스냅샷은 받지 않습니다.
        fn frame_of(&mut self, controls: &Controls, dt: f64) -> Option<InputMsg> {
            self.now += dt;
            let me = Some(self.shown());
            self.predictor
                .frame(&mut self.sender, self.now, controls, me)
        }

        /// 60fps의 프레임 하나를 진행하고, 화면에 그릴 내 위치를 돌려줍니다.
        fn frame(&mut self, controls: &Controls) -> Vec2 {
            self.frame_of(controls, FRAME_SECS);
            self.shown()
        }

        fn shown(&self) -> Vec2 {
            self.predictor.live.as_ref().expect("predicting").shown
        }

        /// 모으고 있는 입력까지 계산한 예측입니다.
        fn target(&self, controls: &Controls) -> Vec2 {
            let partial = self.sender.in_progress(controls, Some(self.shown()));
            self.predictor
                .target(partial.as_ref())
                .expect("predicting")
                .pos
        }

        fn gap(&self, controls: &Controls) -> f32 {
            self.shown().distance(self.target(controls))
        }

        /// 서버가 내 상태를 `change`로 바꾼 스냅샷을 보냈다고 하고 예측에 알립니다. 서버가 처리한 입력이 아직 없으므로 보낸 입력을 모두 다시 계산합니다.
        fn server_says(&mut self, change: impl FnOnce(&mut Snapshot, usize)) {
            let mut snapshot = Snapshot::from_sim(&self.sim);
            let index = snapshot
                .players
                .iter()
                .position(|player| player.id == self.me)
                .expect("the player is in the snapshot");
            change(&mut snapshot, index);
            self.predictor.on_snapshot(&snapshot, &self.world);
        }

        fn blocked(&self, pos: Vec2) -> bool {
            let live = self.predictor.live.as_ref().expect("predicting");
            slide(pos, Vec2::ZERO, &live.tiles, &self.predictor.motion) != pos
        }
    }

    fn held(right: bool, down: bool, sprint: bool) -> Controls {
        Controls {
            right,
            down,
            sprint,
            ..Controls::default()
        }
    }

    fn idle() -> Controls {
        Controls::default()
    }

    /// 화면 아래 방향입니다. 지면에서는 남서쪽이고, 시작 자리에서 5타일 넘게 막힌 것이 없습니다.
    fn steady() -> Controls {
        held(false, true, false)
    }

    /// 지면에서 걸어가는 방향(남서쪽)으로 잰 거리입니다.
    fn along(v: Vec2) -> f32 {
        v.dot(Vec2::new(-FRAC_1_SQRT_2, -FRAC_1_SQRT_2))
    }

    fn walk_speed(walker: &Walker) -> f32 {
        walker.predictor.motion.parts().walk_speed
    }

    #[test]
    fn the_shown_position_moves_in_the_frame_after_a_key_is_pressed_without_a_snapshot_or_the_next_input()
     {
        let mut walker = Walker::new();
        while walker.frame_of(&idle(), FRAME_SECS).is_none() {}
        let standing = walker.shown();

        let sent = walker.frame_of(&held(true, false, false), FRAME_SECS);

        assert_eq!(sent, None, "the next input is not due yet");
        assert!(
            walker.shown().distance(standing) > 0.0,
            "the key moves the shown position in the very next frame: {standing:?} to {:?}",
            walker.shown()
        );
    }

    #[test]
    fn a_held_key_moves_the_shown_position_the_same_distance_in_every_frame_at_any_frame_rate() {
        for fps in [60.0, 144.0, 50.0] {
            let mut walker = Walker::new();
            for _ in 0..10 {
                walker.frame_of(&idle(), 1.0 / fps);
            }
            let expected = walk_speed(&walker) / fps as f32;
            walker.frame_of(&steady(), 1.0 / fps);
            let mut last = walker.shown();
            for _ in 0..(fps as usize / 2) {
                walker.frame_of(&steady(), 1.0 / fps);
                let step = along(walker.shown()) - along(last);
                last = walker.shown();
                assert!(
                    (step - expected).abs() < expected * 0.01,
                    "{fps} fps: a frame walked {step} instead of {expected} tiles"
                );
            }
        }
    }

    /// 걷는 방향으로 `offset`타일 옮긴 서버의 내 위치입니다.
    fn moved_along(walker: &mut Walker, offset: f32) {
        let each = -offset * FRAC_1_SQRT_2;
        walker.server_says(|snapshot, me| {
            let pos = &mut snapshot.players[me].pos;
            *pos = WireVec2::new(pos.x + each, pos.y + each);
        });
    }

    /// 걷는 동안 예측이 `offset`타일 고쳐진 뒤 40프레임의 화면의 걸음입니다. 뒤로 간 프레임이 있으면 실패합니다.
    fn steps_after_a_correction(offset: f32) -> (Walker, Vec<f32>) {
        let mut walker = Walker::new();
        for _ in 0..10 {
            walker.frame(&steady());
        }
        moved_along(&mut walker, offset);
        let mut last = walker.shown();
        let mut steps = Vec::new();
        for _ in 0..40 {
            let next = walker.frame(&steady());
            let step = along(next) - along(last);
            assert!(
                step > 0.0,
                "offset {offset}: a frame went {step} tiles backwards"
            );
            steps.push(step);
            last = next;
        }
        (walker, steps)
    }

    #[test]
    fn a_correction_while_walking_is_closed_over_frames_that_walk_half_to_one_and_a_half_steps() {
        for offset in [0.3, -0.3, 1.4, -1.4] {
            let (walker, steps) = steps_after_a_correction(offset);
            let walking = walk_speed(&walker) / 60.0;
            assert!(
                steps
                    .iter()
                    .all(|step| *step >= walking * 0.5 - ROUNDING
                        && *step <= walking * 1.5 + ROUNDING),
                "offset {offset}: {steps:?} against {walking}"
            );
            if offset.abs() < 1.0 {
                assert!(
                    walker.gap(&steady()) < 0.01,
                    "offset {offset}: the gap closed to {}",
                    walker.gap(&steady())
                );
            }
        }
    }

    /// 서 있는 동안 고쳐진 예측은 스스로 움직이는 가장 빠른 속도보다 빠르지 않게 따라가고, 정해진 시간 안에 화면의 위치가 예측과 같아져서 더는 바뀌지 않습니다.
    #[test]
    fn a_correction_while_standing_is_closed_no_faster_than_the_fastest_speed_and_ends_exactly_on_the_prediction()
     {
        let mut walker = Walker::new();
        for _ in 0..20 {
            walker.frame(&idle());
        }
        let fastest = walker.predictor.motion.fastest_speed();
        walker.server_says(|snapshot, me| snapshot.players[me].pos.x += 2.0);
        let mut last = walker.shown();
        let mut reached = None;
        for frame in 0..60 {
            let next = walker.frame(&idle());
            assert!(
                next.distance(last) <= fastest / 60.0 + ROUNDING,
                "frame {frame}: {} tiles",
                next.distance(last)
            );
            if reached.is_none() && next == walker.target(&idle()) {
                reached = Some(frame);
            }
            last = next;
        }
        let reached = reached.expect("the shown position reached the prediction");
        assert!(reached < 24, "it took {reached} frames");
        assert_eq!(walker.shown(), walker.target(&idle()), "and stays on it");
    }

    /// 서버만 아는 일이 여는 차이는 서버가 확인하지 않은 입력이 거의 없어도 따라가고, 네트워크가 오래 멈춘 뒤처럼 그보다 훨씬 큰 차이는 한 프레임에 건너뜁니다.
    /// 따라가는 차이는 서버만 아는 일 하나가 연 가장 큰 차이(이동 속도 버프를 받고 달리다가 보스의 돌진에 밀려난 차이, 고르지 않은 왕복 300ms에서 약 5.3타일)보다 큰 6타일이고, 건너뛰는 차이는 8타일입니다.
    /// 걷는 방향의 앞과 뒤로 고쳐진 경우를 모두 봅니다. 프레임의 시간이 0이므로 따라가는 프레임은 화면의 위치를 옮기지 않습니다.
    #[test]
    fn a_correction_as_wide_as_a_push_is_followed_and_a_far_wider_one_is_crossed_at_once() {
        for (offset, jumps) in [(6.0, false), (-6.0, false), (8.0, true), (-8.0, true)] {
            let mut walker = Walker::new();
            for _ in 0..4 {
                walker.frame(&steady());
            }
            assert!(
                walker.predictor.pending.len() <= 2,
                "almost nothing is unconfirmed"
            );
            moved_along(&mut walker, offset);
            walker.frame_of(&steady(), 0.0);
            assert_eq!(
                walker.gap(&steady()) == 0.0,
                jumps,
                "a correction of {offset} tiles: gap {}",
                walker.gap(&steady())
            );
        }
    }

    /// 원정이 시작되면 서버가 캐릭터를 다른 자리로 옮깁니다. 차이가 작아도 세계가 다시 놓였으므로 건너뜁니다.
    #[test]
    fn when_the_world_is_set_again_the_shown_position_jumps_even_for_a_small_gap() {
        let mut walker = Walker::new();
        for _ in 0..10 {
            walker.frame(&steady());
        }
        walker.server_says(|snapshot, me| {
            snapshot.expedition += 1;
            snapshot.players[me].pos.x -= 1.0;
        });

        walker.frame(&steady());

        assert!(walker.gap(&steady()) < 0.01, "the shown position jumped");
    }

    #[test]
    fn a_frame_of_another_setting_keeps_its_interpolated_player() {
        let mut walker = Walker::new();
        for _ in 0..10 {
            walker.frame(&steady());
        }
        walker.server_says(|snapshot, _| snapshot.expedition += 1);
        let mut buffer = SnapshotBuffer::new(20);
        buffer.push(Snapshot::from_sim(&walker.sim));
        buffer.advance(0.0);
        let mut old_world = buffer.frame().expect("a frame");
        let interpolated = old_world.clone();

        walker.predictor.show(&mut old_world);

        assert_eq!(old_world, interpolated, "my player is left as interpolated");
    }

    /// 예측이 벽 건너편으로 고쳐지면 화면의 위치는 벽에 막혀 남지 않고 한 프레임에 예측 쪽으로 옮겨진 뒤 예측에 닿습니다. 벽 안에 놓이는 프레임은 없습니다.
    #[test]
    fn a_prediction_moved_behind_a_wall_takes_the_shown_position_to_its_side_and_never_into_the_wall()
     {
        let mut walker = Walker::new();
        walker.frame(&idle());
        // 마을 북쪽의 가로로 긴 장애물(35..40, 38..39)의 남쪽과 북쪽입니다.
        walker.server_says(|snapshot, me| {
            snapshot.players[me].pos = WireVec2::new(37.5, 37.5);
        });
        walker.frame(&idle());
        walker.server_says(|snapshot, me| {
            snapshot.players[me].pos = WireVec2::new(37.5, 39.5);
        });

        for frame in 0..90 {
            let shown = walker.frame(&idle());
            assert!(!walker.blocked(shown), "{shown:?} is inside a blocked tile");
            assert!(
                shown.y > 39.0,
                "frame {frame}: {shown:?} stayed behind the wall"
            );
        }
        assert!(
            walker.gap(&idle()) < GRID,
            "the shown position reached the prediction"
        );
    }

    #[test]
    fn a_tower_put_on_the_shown_position_pushes_it_out_in_the_next_frame() {
        let mut walker = Walker::new();
        walker.frame(&idle());
        let here = walker.shown();
        walker.server_says(|snapshot, _| {
            snapshot.towers.push(WireTower {
                id: 77,
                tile: WireTile {
                    x: here.x as u8,
                    y: here.y as u8,
                },
                kind: WireStructureKind::Watchtower,
                state: WireTowerState::Building { progress: 0.0 },
            });
        });
        assert!(
            walker.blocked(here),
            "the tower stands on the shown position"
        );

        let shown = walker.frame(&idle());

        assert!(
            !walker.blocked(shown),
            "{shown:?} is still in the tower's tile"
        );
    }

    /// 걷던 화면의 위치가 서버가 세운 포탑을 지나간 뒤에 포탑의 소식이 오는 경우입니다. 화면의 위치는 포탑 건너편에 남지 않고 예측 쪽으로 옮겨진 뒤 예측에 닿습니다.
    #[test]
    fn a_tower_put_between_the_shown_position_and_the_prediction_does_not_keep_them_apart() {
        let mut walker = Walker::new();
        walker.frame(&idle());
        walker.server_says(|snapshot, me| snapshot.players[me].pos = WireVec2::new(36.6, 29.5));
        for _ in 0..90 {
            walker.frame(&idle());
        }
        assert_eq!(
            walker.shown(),
            walker.target(&idle()),
            "the shown position is at x 36.6"
        );
        walker.server_says(|snapshot, me| {
            snapshot.players[me].pos = WireVec2::new(33.65, 29.5);
            snapshot.towers.push(WireTower {
                id: 77,
                tile: WireTile { x: 34, y: 29 },
                kind: WireStructureKind::Watchtower,
                state: WireTowerState::Building { progress: 0.0 },
            });
        });

        let shown = walker.frame(&idle());
        assert!(shown.x < 34.0, "{shown:?} is on the side of the prediction");
        for _ in 0..60 {
            let shown = walker.frame(&idle());
            assert!(!walker.blocked(shown), "{shown:?} is inside a blocked tile");
        }
        assert!(
            walker.gap(&idle()) < GRID,
            "the shown position reached the prediction"
        );
    }

    #[test]
    fn a_push_the_server_decided_is_replayed_from_the_snapshot_step_by_step() {
        let mut walker = Walker::new();
        for _ in 0..8 {
            walker.frame(&idle());
        }
        let started = walker.predictor.predicted().expect("predicting");
        let sent = walker.predictor.pending.len();
        assert!(sent >= 2, "the walker sent some inputs");
        walker.server_says(|snapshot, me| {
            if let WireLife::Alive { interaction, .. } = &mut snapshot.players[me].life {
                *interaction = Some(WireInteraction::Knocked {
                    step: WireVec2::new(0.0, -0.25),
                    ticks_left: 4,
                });
            }
        });

        let replayed = walker.predictor.predicted().expect("predicting");

        let steps = sent.min(4) as f32;
        assert!(
            (replayed.y - (started.y - 0.25 * steps)).abs() < 1e-5,
            "{steps} pushed steps from {started:?} reach {replayed:?}"
        );
        assert_eq!(replayed.x, started.x, "the push has no sideways part");
    }

    /// 서버가 나를 밀어내는 동안 모으는 입력에는 밀려나는 걸음 가운데 그 입력 간격에서 지난 시간의 몫만 들어갑니다.
    /// 그래서 예측이 프레임마다 밀려나는 속도로 고르게 움직이고, 입력 간격의 처음에 한 걸음을 한꺼번에 건너뛰지 않습니다.
    #[test]
    fn while_the_server_pushes_me_the_prediction_moves_at_the_push_speed_in_every_frame() {
        for fps in [60.0, 144.0, 30.0] {
            let mut walker = Walker::new();
            walker.frame_of(&idle(), 1.0 / fps);
            walker.server_says(|snapshot, me| {
                if let WireLife::Alive { interaction, .. } = &mut snapshot.players[me].life {
                    *interaction = Some(WireInteraction::Knocked {
                        step: WireVec2::new(0.0, -0.25),
                        ticks_left: 30,
                    });
                }
            });
            let expected = 0.25 * 20.0 / fps as f32;
            let mut last = walker.target(&idle());
            for frame in 0..(fps as usize / 4) {
                walker.frame_of(&idle(), 1.0 / fps);
                let next = walker.target(&idle());
                let step = last.y - next.y;
                assert!(
                    (step - expected).abs() < expected * 0.01,
                    "{fps} fps frame {frame}: the prediction was pushed {step} instead of {expected} tiles"
                );
                last = next;
            }
        }
    }

    /// 밀려난 차이는 서 있는 동안 밀려나는 속도(스냅샷의 밀려나는 걸음)로 줄어듭니다. 그 속도가 스스로 움직이는 가장 빠른 속도보다 빨라도 그렇습니다.
    /// 화면의 위치가 예측에 닿으면 그 속도를 잊으므로, 그 뒤에 고쳐진 차이는 스스로 움직이는 가장 빠른 속도까지만 줄어듭니다.
    #[test]
    fn a_push_is_caught_up_at_the_push_speed_which_is_forgotten_once_caught_up() {
        let mut walker = Walker::new();
        for _ in 0..20 {
            walker.frame(&idle());
        }
        let fastest = walker.predictor.motion.fastest_speed();
        let push_speed = 0.5 * 20.0;
        assert!(push_speed > fastest, "{push_speed} against {fastest}");
        walker.server_says(|snapshot, me| {
            if let WireLife::Alive { interaction, .. } = &mut snapshot.players[me].life {
                *interaction = Some(WireInteraction::Knocked {
                    step: WireVec2::new(0.0, -0.5),
                    ticks_left: 3,
                });
            }
        });
        let largest_step = |walker: &mut Walker| {
            let mut last = walker.shown();
            let mut largest: f32 = 0.0;
            for _ in 0..30 {
                let next = walker.frame(&idle());
                largest = largest.max(next.distance(last));
                last = next;
            }
            largest
        };

        let pushed = largest_step(&mut walker);
        assert!(
            pushed > fastest / 60.0 + ROUNDING && pushed <= push_speed / 60.0 + ROUNDING,
            "the push was caught up by {pushed} tiles in a frame"
        );
        assert_eq!(walker.shown(), walker.target(&idle()), "and reached");
        walker.server_says(|snapshot, me| snapshot.players[me].pos.x += 2.0);
        let corrected = largest_step(&mut walker);
        assert!(
            corrected <= fastest / 60.0 + ROUNDING,
            "a later correction moved {corrected} tiles in a frame"
        );
    }

    /// 달리다가 Shift를 떼면 그 입력 간격의 남은 시간도 달리고 다음 간격부터 걷습니다. 화면이 이미 그린 걸음을 되돌리지 않으므로,
    /// 예측과 화면의 위치가 뒤로 가지 않고 화면의 걸음이 걷는 걸음보다 짧아지지 않습니다. Shift를 떼는 때를 입력 간격 안에서 여러 곳으로 바꿉니다.
    #[test]
    fn letting_go_of_shift_never_takes_back_a_step_already_drawn() {
        for fps in [60.0_f64, 144.0, 50.0, 30.0] {
            for fifth in 0..5 {
                let mut walker = Walker::new();
                let sprinting = held(false, true, true);
                let mut sprint_secs = 0.3 + 0.01 * f64::from(fifth);
                while sprint_secs > 0.0 {
                    let dt = (1.0 / fps).min(sprint_secs);
                    walker.frame_of(&sprinting, dt);
                    sprint_secs -= dt;
                }
                let walk = walk_speed(&walker) / fps as f32;
                let (mut shown, mut target) = (walker.shown(), walker.target(&steady()));
                for frame in 0..(fps as usize / 4) {
                    walker.frame_of(&steady(), 1.0 / fps);
                    let shown_step = along(walker.shown()) - along(shown);
                    let target_step = along(walker.target(&steady())) - along(target);
                    assert!(
                        shown_step >= walk - ROUNDING && target_step >= walk - ROUNDING,
                        "{fps} fps, Shift up {fifth}0 ms into the interval, frame {frame}: the shown position walked {shown_step} and the prediction {target_step} against {walk} tiles"
                    );
                    (shown, target) = (walker.shown(), walker.target(&steady()));
                }
            }
        }
    }

    /// 내 공격의 연출은 서버가 그 공격을 판정한 Tick의 보는 방향을 향합니다. 그 뒤에 조준을 돌려서 예측한 보는 방향이 바뀌어도,
    /// 그리는 시각이 그 Tick과 다음 Tick 사이여서 보간한 방향이 두 방향의 사이여도 그렇습니다.
    /// 사격 선의 끝은 서버가 정한 자리이고, 연출이 시작되는 내 위치만 예측한 화면의 위치입니다.
    #[test]
    fn my_attack_is_drawn_toward_the_facing_the_server_judged_it_with_from_where_my_player_is_drawn()
     {
        let mut walker = Walker::new();
        for _ in 0..10 {
            walker.frame(&steady());
        }
        let mut judged = Snapshot::from_sim(&walker.sim);
        let tick = judged.tick;
        let me = judged
            .players
            .iter()
            .position(|player| player.id == walker.me)
            .expect("the player is in the snapshot");
        let east = WireAngle::from_direction(Vec2::new(1.0, 0.0));
        let end = WirePos::from_tiles(Vec2::new(44.0, 30.0));
        judged.players[me].facing = east;
        judged.players[me].last_attack = Some(WireAttack {
            tick,
            weapon: WireWeaponKind::Rifle,
            trace_end: Some(end),
        });
        let mut after = judged.clone();
        after.tick = tick + 1;
        after.players[me].facing = WireAngle::from_direction(Vec2::new(0.0, 1.0));
        walker.predictor.on_snapshot(&judged, &walker.world);
        walker.predictor.on_snapshot(&after, &walker.world);
        let aiming = Controls {
            aim_at: Some(walker.shown() + Vec2::new(-3.0, -3.0)),
            ..steady()
        };
        walker.frame(&aiming);
        let mut buffer = SnapshotBuffer::new(20);
        buffer.push(judged);
        buffer.push(after);
        let mut frame = buffer.sample_at(tick as f64 + 0.5).expect("a frame");
        let between = frame.player(walker.me).expect("my player").facing;

        walker.predictor.show(&mut frame);

        let drawn = frame.player(walker.me).expect("my player");
        let attack = drawn.last_attack.expect("my attack is drawn");
        assert_eq!(
            attack.facing,
            east.to_direction(),
            "the facing of the judged tick"
        );
        assert_ne!(attack.facing, between, "not the interpolated facing");
        assert!(
            drawn.facing.dot(attack.facing) < 0.0,
            "my player faces the cursor: {:?}",
            drawn.facing
        );
        assert_eq!(
            attack.trace_end,
            Some(end.to_tiles()),
            "the end the server set"
        );
        assert_eq!(drawn.pos, walker.shown(), "from where my player is drawn");
    }

    /// 서버가 내 플레이어를 움직이지 않는 동안(일을 하는 중, 결과 화면) 걷는 키를 누르면, 예측이 서버의 자리에 머물고 화면도 그 자리로 갑니다.
    fn stays_where_the_server_holds_me(change: impl FnOnce(&mut Snapshot, usize)) {
        let mut walker = Walker::new();
        walker.frame(&idle());
        walker.server_says(change);
        let server = walker.predictor.predicted().expect("predicting");
        for _ in 0..30 {
            walker.frame(&steady());
            assert_eq!(walker.target(&steady()), server);
        }
        assert!(walker.shown().distance(server) < GRID);
    }

    #[test]
    fn while_the_server_says_i_am_at_work_the_prediction_stays_where_the_server_holds_me() {
        stays_where_the_server_holds_me(|snapshot, me| {
            if let WireLife::Alive { interaction, .. } = &mut snapshot.players[me].life {
                *interaction = Some(WireInteraction::Gathering { node: 1 });
            }
        });
    }

    #[test]
    fn in_the_result_screen_the_prediction_stays_where_the_server_holds_me() {
        stays_where_the_server_holds_me(|snapshot, _| {
            snapshot.phase = WirePhase::Debrief {
                outcome: WireOutcome::Victory,
                secs_left: 10.0,
                confirmed: Vec::new(),
            };
        });
    }

    /// 확인받지 못한 입력이 한 창(1초, 20개)만큼 쌓인 때의 계산 시간입니다. 스냅샷 하나를 받을 때는 타일 지도를 만들고 20개를 다시 계산합니다.
    /// 프레임 하나에서는 모으고 있는 입력까지 예측을 두 번 계산하고 화면의 위치를 한 걸음 옮깁니다. 창이 찬 동안에는 모으는 입력이 없어서 더 가벼우므로, 프레임은 창이 열린 채로 잽니다.
    /// 시간은 기기와 빌드마다 다르므로 값을 출력하고, 시험은 둘을 합친 1초 분량(스냅샷 20개와 60fps의 프레임 60개)이 1초의 0.1%를 넘지 않는지만 봅니다.
    #[test]
    fn the_cpu_time_of_the_prediction_with_a_full_window_of_unconfirmed_inputs_is_a_tiny_part_of_a_second()
     {
        let sprinting = held(true, true, true);
        let mut full = Walker::new();
        let snapshot = Snapshot::from_sim(&full.sim);
        for _ in 0..80 {
            full.frame(&sprinting);
        }
        assert_eq!(
            full.predictor.pending.len(),
            20,
            "a full window is unconfirmed"
        );
        let mut open = Walker::new();
        open.frame(&sprinting);
        open.frame(&sprinting);
        assert!(open.sender.in_progress(&sprinting, None).is_some());
        let rounds = 20_000_u32;

        let started = std::time::Instant::now();
        for _ in 0..rounds {
            full.predictor.on_snapshot(&snapshot, &full.world);
        }
        let per_snapshot = started.elapsed().as_secs_f64() / f64::from(rounds);
        let started = std::time::Instant::now();
        for _ in 0..rounds {
            std::hint::black_box(snapshot.tile_map(&full.world));
        }
        let per_tile_map = started.elapsed().as_secs_f64() / f64::from(rounds);
        let started = std::time::Instant::now();
        for _ in 0..rounds {
            open.frame_of(&sprinting, 0.0);
        }
        let per_frame = started.elapsed().as_secs_f64() / f64::from(rounds);

        let per_second = 20.0 * per_snapshot + 60.0 * per_frame;
        println!(
            "prediction with 20 unconfirmed inputs: {:.2} us per snapshot ({:.2} us of it builds the tile map), {:.2} us per frame, {:.1} us per second at 20 snapshots and 60 frames",
            per_snapshot * 1e6,
            per_tile_map * 1e6,
            per_frame * 1e6,
            per_second * 1e6
        );
        assert!(per_second < 0.001, "{per_second} s of every second");
    }
}
