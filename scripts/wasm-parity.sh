#!/bin/sh
# 같은 입력의 열(`crates/parity`)을 PC와 wasm에서 실행해서, 이동 계산의 결과가 같은지 견줍니다. 두 해시가 다르면 실패합니다.
#
# 서버는 PC의 빌드이고 웹 클라이언트는 wasm의 빌드이며, 클라이언트는 내 캐릭터의 이동을 서버와 같은 함수(`advance`)로 예측합니다.
# 같은 입력에서 값이 한 비트라도 다르면 예측이 서버와 어긋나므로, 입력의 열에서 Tick마다의 위치와 이동 상태의 비트를 하나의 해시로 줄여서 견줍니다.
#
# 순서: 도구 확인 -> PC용 실행 파일 빌드 -> wasm 모듈 빌드 -> PC에서 실행 -> node에서 wasm 모듈 실행 -> 두 해시 비교
# 두 빌드는 모두 릴리스입니다. 서버(`cargo build --release`)와 웹 클라이언트(`trunk build --release`)를 배포하는 빌드가 릴리스이므로(`scripts/playtest.sh`),
# 실제로 쓰이는 빌드와 같은 최적화 수준에서 견줍니다. 한쪽만 다른 최적화 수준으로 빌드하면 견주는 대상이 배포하는 빌드와 달라집니다.
#
# 실행: sh scripts/wasm-parity.sh
# 필요한 것: cargo와 node. node가 wasm 모듈을 직접 실행하므로 브라우저와 wasm-bindgen은 필요하지 않습니다.
# 환경 변수: CARGO_TARGET_DIR(빌드의 출력 폴더, 기본 target)
# 종료 코드: 두 해시가 같으면 0이고, 다르거나 도구가 없거나 빌드와 실행에 실패하면 0이 아닌 값입니다.

set -eu

ROOT=$(cd "$(dirname "$0")/.." && pwd)
TARGET=${CARGO_TARGET_DIR:-$ROOT/target}
case $TARGET in
/*) ;;
*) TARGET=$ROOT/$TARGET ;;
esac
export CARGO_TARGET_DIR="$TARGET"

require() {
    if ! command -v "$1" >/dev/null 2>&1; then
        echo "$1 is not installed. $2" >&2
        exit 1
    fi
}

require cargo "Install Rust from https://rustup.rs"
require node "Install Node.js from https://nodejs.org"

cd "$ROOT"

echo "building the sequence for this computer (release) ..."
cargo build --release --locked -p caravan_parity --bin caravan-parity
echo "building the sequence for wasm32-unknown-unknown (release) ..."
cargo build --release --locked -p caravan_parity --lib --target wasm32-unknown-unknown

echo "running on this computer ..."
native=$("$TARGET/release/caravan-parity")

# wasm 모듈은 `parity_hash` 하나를 내보내고 가져오는 것이 없으므로 빈 가져오기 목록으로 만듭니다. 반환값(u64)은 BigInt로 옵니다.
echo "running on wasm32 in node $(node --version) ..."
wasm=$(node - "$TARGET/wasm32-unknown-unknown/release/caravan_parity.wasm" <<'EOF'
const bytes = require("node:fs").readFileSync(process.argv[2]);
WebAssembly.instantiate(bytes, {})
    .then(({ instance }) => {
        const hash = BigInt.asUintN(64, instance.exports.parity_hash());
        console.log(hash.toString(16).padStart(16, "0"));
    })
    .catch((error) => {
        console.error(error);
        process.exit(1);
    });
EOF
)

echo "this computer: $native"
echo "wasm32:        $wasm"
if [ "$native" = "$wasm" ]; then
    echo "the same inputs give the same positions on this computer and on wasm32"
else
    echo "FAIL: the hashes differ, so the same inputs give different positions on this computer and on wasm32" >&2
    exit 1
fi
