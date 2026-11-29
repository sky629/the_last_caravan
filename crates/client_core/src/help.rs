//! 조작법 창입니다. 창이 떠 있는지와 `H`가 무엇을 하는지만 정하고, 창에 적을 글은 `Hud`가 만들고 그리는 일은 Bevy 쪽이 합니다.
//!
//! ```text
//!   Closed --H--> Open --H--> Closed
//! ```
//!
//! 서버가 게임을 진행하므로 창이 떠 있는 동안에도 이동과 공격은 그대로 서버에 갑니다. 나가기 확인 창과 같은 방식입니다.
//! 이 기기에서 처음 야영지에 들어갈 때는 `Flow`가 창을 한 번 자동으로 엽니다.
//! 창은 방에 들어간 뒤의 상태(`Joined`)에만 있으므로, 방을 나가거나 접속이 끊겨서 상태가 바뀌면 함께 사라집니다.

/// 조작법 창의 상태입니다.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HelpWindow {
    #[default]
    Closed,
    Open,
}

impl HelpWindow {
    pub fn is_open(self) -> bool {
        self == HelpWindow::Open
    }

    /// `H`를 누른 뒤의 상태입니다. 닫혀 있으면 열리고 열려 있으면 닫힙니다.
    pub fn toggled(self) -> HelpWindow {
        match self {
            HelpWindow::Closed => HelpWindow::Open,
            HelpWindow::Open => HelpWindow::Closed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_starts_closed_and_h_opens_and_closes_it() {
        assert_eq!(HelpWindow::default(), HelpWindow::Closed);
        assert!(!HelpWindow::default().is_open());
        assert_eq!(HelpWindow::Closed.toggled(), HelpWindow::Open);
        assert_eq!(HelpWindow::Open.toggled(), HelpWindow::Closed);
        assert!(HelpWindow::Closed.toggled().is_open());
    }
}
