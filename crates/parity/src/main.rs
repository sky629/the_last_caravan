//! 입력의 열을 PC에서 돌려서 해시를 한 줄로 출력합니다(`scripts/wasm-parity.sh`가 wasm의 해시와 견줍니다). 열이 지나간 이동의 종류는 표준 오류로 출력합니다.

use caravan_parity::run;

fn main() {
    let report = run();
    eprintln!(
        "{} ticks: {} held back by a wall, wagon, tower or chest, {} sprinted, {} out of breath, {} knocked, {} crawled",
        report.ticks,
        report.held_back,
        report.sprinted,
        report.out_of_breath,
        report.knocked,
        report.crawled
    );
    println!("{:016x}", report.hash);
}
