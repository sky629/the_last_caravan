#!/bin/sh
# 계층 사이의 금지된 의존을 검사합니다. 금지된 의존이 하나라도 있으면 실패합니다.
#
# 허용되는 의존은 각 크레이트의 Cargo.toml이 정하고, 이 스크립트는 직접 의존과 간접 의존을 모두 검사합니다.
# 대상 플랫폼에 따라 달라지는 의존도 보도록, 배포하는 플랫폼을 모두 지정해서 의존 목록을 만듭니다.
# `--target all`을 쓰지 않는 이유: 실험용 설정(emscripten의 불안정 cfg)에서만 생기는 의존까지 포함해서 잘못 실패합니다.
#
# 실행: sh scripts/check-deps.sh

set -eu

TARGETS="--target aarch64-apple-darwin --target x86_64-apple-darwin --target x86_64-pc-windows-msvc --target x86_64-unknown-linux-gnu --target wasm32-unknown-unknown"

# 소켓이나 비동기 실행기를 가져오는 크레이트입니다.
SOCKETS="tokio tokio-tungstenite tungstenite ewebsock mio"
APPS="caravan_server caravan_client_core"
ADAPTERS="caravan_ws_server caravan_ws_client"
ROOTS="caravan_dedicated caravan_client"
# 시험과 검사에만 쓰는 크레이트입니다. 게임에 들어가는 크레이트는 시험의 의존(dev)으로도 이 크레이트에 의존하지 않습니다.
TESTS="caravan_mock_link caravan_parity"

failed=0

# 크레이트 자신과, 그 크레이트가 직접 또는 간접으로 의존하는 패키지의 이름을 한 줄에 하나씩 출력합니다.
# cargo tree는 플랫폼마다 트리를 하나씩 출력하고 사이에 빈 줄을 넣으므로, 빈 줄을 빼고 중복을 없앱니다.
# sh에는 pipefail이 없어서 cargo tree를 파이프의 앞에 두면 실패가 가려지고 빈 목록이 통과로 읽힙니다.
# 그래서 cargo tree의 출력을 먼저 변수에 받아서 종료 코드를 확인합니다. 실패하면 이유를 출력하고 1을 돌려줍니다.
deps_of() {
    # shellcheck disable=SC2086
    tree=$(cargo tree -p "$1" $TARGETS -e normal,build,dev --prefix none --format '{p}') || {
        echo "FAIL: cargo tree -p $1 did not succeed, so its dependencies are unknown" >&2
        return 1
    }
    printf '%s\n' "$tree" | awk 'NF { print $1 }' | sort -u
}

# 사용법: forbid <크레이트> <금지된 패키지>...
forbid() {
    crate=$1
    shift
    deps=$(deps_of "$crate") || exit 1
    for banned in "$@"; do
        if printf '%s\n' "$deps" | grep -qx "$banned"; then
            echo "FAIL: $crate depends on $banned" >&2
            # shellcheck disable=SC2086
            cargo tree -p "$crate" $TARGETS -e normal,build,dev -i "$banned" 2>&1 | head -15 >&2 || true
            failed=1
        fi
    done
}

# shellcheck disable=SC2086 # 목록 변수는 단어 단위로 나누어 넘깁니다.
{
    forbid caravan_protocol bevy $SOCKETS $APPS $ADAPTERS $ROOTS $TESTS
    forbid caravan_server bevy $SOCKETS caravan_client_core $ADAPTERS $ROOTS $TESTS
    forbid caravan_client_core bevy $SOCKETS caravan_server $ADAPTERS $ROOTS $TESTS
    forbid caravan_ws_server bevy ewebsock $APPS caravan_ws_client $ROOTS $TESTS
    forbid caravan_ws_client bevy tokio tokio-tungstenite mio $APPS caravan_ws_server $ROOTS $TESTS
    forbid caravan_dedicated bevy ewebsock caravan_client_core caravan_ws_client caravan_client $TESTS
    forbid caravan_client caravan_server tokio tokio-tungstenite caravan_ws_server caravan_dedicated $TESTS
    forbid caravan_mock_link bevy $SOCKETS $ADAPTERS $ROOTS caravan_parity
    forbid caravan_parity bevy $SOCKETS caravan_protocol $APPS $ADAPTERS $ROOTS caravan_mock_link
}

# 게임 규칙은 외부 크레이트에 전혀 의존하지 않습니다.
rules_all=$(deps_of caravan_rules) || exit 1
rules_deps=$(printf '%s\n' "$rules_all" | grep -vx caravan_rules || true)
if [ -n "$rules_deps" ]; then
    echo "FAIL: caravan_rules must have no dependencies, found:" >&2
    echo "$rules_deps" >&2
    failed=1
fi

if [ "$failed" -ne 0 ]; then
    exit 1
fi
echo "dependency rules hold"
