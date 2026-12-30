//! 클라이언트에서 Bevy가 필요하지 않은 로직입니다. 이 크레이트의 테스트는 Bevy를 컴파일하지 않고 실행됩니다.
//!
//! - `launch`: 실행 인자(PC)나 페이지 주소의 값(웹)을 `LaunchOptions`로 해석합니다.
//! - `page`: 웹 페이지가 열린 곳에서 기본 서버의 주소와 초대 링크의 앞부분을 정합니다.
//! - `text`: 화면에 보이는 모든 문구입니다. 문구의 종류(`Phrase`)를 한국어와 영어의 글자로 바꾸고, 표의 칸을 맞추는 글자 폭을 셉니다.
//! - `start`: 시작 화면의 입력 칸과 키 처리입니다. `hangul`: 자모로 풀어 쓴 한글을 완성형으로 합쳐서, 붙여 넣은 이름을 칸이 받게 합니다.
//!   `memory`: 이 기기가 기억하는 이름과 화면의 언어와 마지막 방 코드입니다.
//! - `flow`: 시작 화면과 방 안의 접속 상태 가운데 어느 쪽인지, 화면의 언어, 그리고 접속, 저장, 복사처럼 클라이언트가 해야 할 일(`Command`)을 정합니다.
//! - `session`: 접속 방식의 이벤트에 따라 바뀌는 접속 상태입니다. 입장한 뒤에는 명단, 스냅샷 보관, 입력 순서 번호, 내 캐릭터의 예측, 나가기 확인 창의 상태를 가집니다.
//! - `leave`: 방을 나가기 전에 한 번 더 묻는 확인 창입니다. 창이 떠 있는지와 Esc와 Enter가 무엇을 하는지를 정합니다.
//! - `fps`: 프레임 속도를 1초마다 알려 주는 계수기입니다.
//! - `hud`: 화면 위에 표시할 문구와 막대의 비율을 접속 상태와 `Frame`에서 정합니다.
//! - `bar`: 화면 아래의 조작 바입니다. 칸마다 키와 하는 일을 적고, 서버가 지금 받아 주는 조작을 밝게 정합니다.
//! - `help`: 조작법 창이 떠 있는지와 `H`가 하는 일입니다.
//! - `goal`: 새 단계가 시작될 때 화면 위쪽에 4초 동안 보이는 할 일 한 줄입니다.
//! - `boss`: 보스의 HP 막대, 노려지는 플레이어, 위험한 영역(내려찍기의 원, 돌진의 띠, 포효의 고리)과 경고의 남은 시간을 `Frame`에서 정합니다.
//! - `input`: 키보드와 마우스의 상태를 입력 메시지로 바꾸고, 서버 Tick마다 하나씩 내보냅니다.
//! - `iso`: 지면 좌표를 쿼터뷰 화면 좌표로 바꾸는 투영과 그리는 순서입니다.
//! - `lag`: 보내고 받는 메시지를 정한 시간만큼 늦추는 접속 방식입니다. 실행 옵션(`--lag`, `?lag=`)이 클라이언트의 접속을 감싸는 데 쓰고, 모의 연결의 시험이 왕복 지연을 만드는 데도 씁니다.
//! - `camera`: 카메라가 내 캐릭터를 따라가는 방식과, 화면 밖에 있는 마차와 보스를 가리키는 표시의 자리입니다.
//! - `interp`: 스냅샷을 보관하고 100ms 이전의 방 모습을 보간해서 `Frame`으로 만듭니다.
//! - `fx`: 직전에 그린 `Frame`과 지금 그릴 `Frame`을 견줘서, 이펙트 그림과 소리를 낼 일(공격, 맞음, 처치, 보스의 행동, 포탑의 사격, 포탑과 마차의 피해, 줍기, 부활, 밤이 됨, 원정의 결과)과 그 때와 자리를 찾습니다.
//! - `sound`: `fx`가 찾은 일마다 낼 효과음과 크기(거리, 같은 소리의 간격)를 정하고, 지금의 단계에 맞는 음악을 정합니다.
//! - `predict`: 내 캐릭터의 이동을 서버와 같은 계산(`advance`)으로 예측하고, `Frame`의 내 위치와 보는 방향을 예측한 값으로 바꿉니다.
//! - `preview`: 건설 키를 누르면 포탑이 놓일 타일을 서버와 같은 함수로 구하고, 범위를 미리 보여 줄 때와 자리를 정합니다.
//! - `seat`: 플레이어 번호에서 정하는 자리입니다. 자리마다 색이 하나이고, 같은 플레이어는 모든 화면에서 같은 색입니다.
//! - `sprite`: 그림으로 그리는 개체가 걷는 동안의 칸, 바라보는 방향, 자세, 입힐 색을 상태에서 정합니다.
//! - `ranges`: 화면에 그릴 포탑의 범위를 정합니다. 범위형 포탑의 원과 건설 미리 보기의 원입니다.

mod bar;
mod boss;
pub mod camera;
mod flow;
mod fps;
mod fx;
mod goal;
mod hangul;
mod help;
mod hud;
mod input;
mod interp;
mod iso;
mod lag;
mod launch;
mod leave;
mod memory;
mod page;
mod predict;
mod preview;
mod ranges;
mod seat;
mod session;
mod sound;
mod sprite;
mod start;
mod text;

pub use bar::{BarCell, CellState, ControlBar, SLOT_CELLS, SLOT_COUNT};
pub use boss::{BossView, Danger, boss_view, lane_corners, warning_secs};
pub use flow::{Command, Flow, Screen};
pub use fps::FpsMeter;
pub use fx::{Burst, BurstKind, FxWatch, Spot};
pub use goal::Goal;
pub use hud::{
    Banner, BannerTone, CampPanel, CampRow, DebriefPanel, HelpPanel, HelpRow, Hud, Invite,
    InviteKind, LeavePanel, Meter, SeatedMeter, Tone, bar_fraction,
};
pub use input::Controls;
pub use interp::{
    AttackView, Frame, MonsterView, PlayerView, ProjectileView, Setting, ShownEffect,
    effect_progress,
};
pub use iso::{
    TILE_HEIGHT_PX, TILE_WIDTH_PX, circle_to_screen_radii, depth, ground_to_screen,
    screen_dir_to_ground, screen_to_ground, tile_centers,
};
pub use lag::{Lag, Lagged};
pub use launch::{DEFAULT_SERVER, LaunchError, LaunchOptions};
pub use leave::{LeavePrompt, PromptStep, RoomKey};
pub use memory::Memory;
pub use page::Page;
pub use preview::{build_preview, range_preview};
pub use ranges::{RangeRing, range_rings};
pub use seat::{SEAT_COUNT, Seat};
pub use session::{Joined, Problem, Session, WelcomeFault};
pub use sound::{Cue, Heard, SoundDesk, Track, track};
pub use sprite::{
    FACING_DEAD_ZONE, Gait, Posture, Tint, WALK_CELL_SECS, WALK_HOLD_SECS, faces_left,
    monster_tint, player_figure, shaded, walk_cell,
};
pub use start::{Field, Focus, FormKey, JoinRequest, StartForm, TextField};
pub use text::{
    Control, Lang, NamedControl, Phrase, RecordColumn, display_width, pad_end, pad_start,
};
