#!/bin/sh
# 효과음과 음악 파일을 OpenAssets(https://openvfx.ai/assets/, 모든 파일이 CC0 1.0)에서 받아서 crates/client/assets/sound/에 놓습니다.
# 받은 파일은 저장소에 들어 있으므로, 빌드할 때는 이 스크립트를 실행하지 않습니다. 소리를 바꿀 때만 실행합니다.
#
# 실행: sh scripts/sound-files.sh
# 필요한 도구: curl, unzip
# 출력: crates/client/assets/sound/<이름>.ogg (Ogg Vorbis)와 SOURCES.txt(파일마다의 출처)
#
# 소리를 바꾸는 방법: 아래 목록에서 그 줄의 오른쪽 값(팩/파일)을 바꾸고 다시 실행합니다.
# 왼쪽 값은 코드(crates/client/src/sound.rs)가 읽는 파일 이름이므로 바꾸지 않습니다.
# 팩과 파일의 이름은 https://openvfx.ai/assets/ 의 검색에서 찾습니다(주소는 https://openvfx.ai/assets/files/<팩>/<파일>.wav).
# 사이트는 효과음을 22.05kHz 모노로, 음악을 44.1kHz 스테레오 96kbps로 줄여서 줍니다.

set -eu

ROOT=$(cd "$(dirname "$0")/.." && pwd)
OUT=$ROOT/crates/client/assets/sound

# 효과음입니다. 한 번에 받을 수 있는 파일은 30개입니다.
CUES="
sword_swing wave9-sfx-combat-weapons/sfx-sword-slash-light
great_swing wave9-sfx-combat-weapons/sfx-sword-slash-heavy
spear_thrust wave15-sfx-melee-impacts/sfx-melee-spear-thrust-whoosh
bow_shot wave19-sfx-archery-crossbows/sfx-arch-shortbow-quick-shot
crossbow_shot hr7-sfx-medieval-siege-battlefield-cmd/sfx-hr7-str-crossbow-bolt-snap-01
rifle_shot h7-sfx-pirate-maritime-naval/h7-nav-flintlock-pistol-crack
tower_shot wave9-sfx-combat-weapons/sfx-arrow-whoosh-flyby
stun_zap wave9-sfx-combat-weapons/sfx-stun-taser-arc
monster_hit wave15-sfx-melee-impacts/sfx-melee-flesh-cut-impact
monster_death medieval-goblin-battle-sfx/sfx-goblin-death-groan
boss_arrival wave21-sfx-dragon-monsters-roars/sfx-drg-ancient-wyrm-roar
boss_roar wave9-sfx-creatures-droids/sfx-dragon-roar-majestic
boss_slam wave21-sfx-dragon-monsters-roars/sfx-drg-behemoth-stomp-quake
boss_dash wave9-sfx-footsteps-locomotion/sfx-dash-whoosh-quick
boss_death wave21-sfx-dragon-monsters-roars/sfx-drg-death-collapse-thud
player_hit wave9-sfx-combat-weapons/sfx-impact-armor-dent
player_down wave19-sfx-horror-gore-bones/sfx-gore-visceral-impact-thud
revive wave9-sfx-magic-arcane/sfx-resurrect-revive
tower_built wave15-sfx-crafting/sfx-craft-hammer-nail-wood
tower_hit common-game-impacts-ui-sfx/wood-hit-thud-01
tower_wreck wave17-sfx-medieval-siege/sfx-siege-palisade-collapse
wagon_hit common-game-impacts-ui-sfx/wood-gate-hit-01
wagon_wreck wave15-sfx-explosions/sfx-boom-timber-splinter-crash
pickup wave15-sfx-loot-pickups/sfx-pick-crystal-shard-collect
chest_open procedural-game-sounds/sfx-world-chest-open
deposit wave10-sfx-medieval-foley/sfx-med-coin-pouch-jingle
night_horn wave17-sfx-medieval-siege/sfx-siege-war-horn-charge
firework wave10-sfx-crowd-city-loops/sfx-amb-firework-crackle-burst
"

# 음악입니다. 앞의 넷은 되풀이하고, 뒤의 둘은 원정의 결과가 나올 때 한 번 납니다.
TRACKS="
music_camp wave14-music-cozy-tavern-craft/w14-starry-campsite-lute
music_day music-fantasy-rpg/enchanted-forest
music_night music-fantasy-rpg/standard-battle
music_boss music-fantasy-rpg/heroic-boss
music_victory wave17-sfx-musical-stingers/sfx-sting-victory-brass-grand
music_defeat wave17-sfx-musical-stingers/sfx-sting-defeat-sad-cadence
"

for tool in curl unzip; do
    if ! command -v "$tool" >/dev/null 2>&1; then
        echo "$tool is not installed." >&2
        exit 1
    fi
done

WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
mkdir -p "$OUT"
: >"$WORK/sources"

# 목록 하나를 한 번의 요청으로 받아서 풀고, 파일마다 정한 이름으로 옮깁니다.
fetch() {
    label=$1
    list=$2
    ids=$(printf '%s\n' "$list" | awk 'NF == 2 { printf "%s%s", sep, $2; sep = "," }')
    mkdir "$WORK/$label"
    curl -fsSL --retry 3 --retry-all-errors -A "the-last-caravan-sound-files" \
        -o "$WORK/$label.zip" "https://openvfx.ai/api/assets/bundle?ids=$ids&format=zip&audio=ogg"
    unzip -q "$WORK/$label.zip" -d "$WORK/$label"
    printf '%s\n' "$list" | while read -r name id; do
        [ -n "$name" ] || continue
        file=$WORK/$label/$id.ogg
        if [ "$(head -c 4 "$file" 2>/dev/null)" != "OggS" ]; then
            echo "the download has no Ogg file for $name ($id)" >&2
            exit 1
        fi
        cp "$file" "$OUT/$name.ogg"
        echo "$name.ogg  https://openvfx.ai/assets/files/$id.wav" >>"$WORK/sources"
    done
}

fetch cues "$CUES"
fetch tracks "$TRACKS"

{
    echo "The sound files in this folder come from OpenAssets (https://openvfx.ai/assets/)."
    echo "Every file is dedicated to the public domain under CC0 1.0 (https://creativecommons.org/publicdomain/zero/1.0/)."
    echo "scripts/sound-files.sh downloads them as Ogg Vorbis. The address beside each file is its original."
    echo
    cat "$WORK/sources"
} >"$OUT/SOURCES.txt"

echo "wrote $(find "$OUT" -name '*.ogg' | wc -l | tr -d ' ') files to $OUT"
