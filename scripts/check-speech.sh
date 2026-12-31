#!/bin/bash
# Reading aloud against speech-dispatcher itself: a server of our own, with a
# "voice" that makes no sound and takes four seconds, while another program (as
# Orca does) speaks over ours. Every verse has to be said whole, and our Stop
# may not cut the other off. Needs speech-dispatcher and xvfb.
set -eu
cd "$(dirname "$0")/.."
T=$(cargo test -p bible-app --no-run 2>&1 | sed -n 's/.*(\(.*bible_app-[0-9a-f]*\)).*/\1/p' | head -1)
D=$(mktemp -d)
trap 'kill $SD 2>/dev/null || true; rm -rf "$D"' EXIT
mkdir -p "$D/conf/modules" "$D/run"; chmod 700 "$D/run"
printf 'pcm.!default { type null }\n' > "$D/.asoundrc"
printf 'AudioOutputMethod "alsa"\nLogLevel 3\nAddModule "fake" "sd_generic" "fake.conf"\nDefaultModule fake\nDefaultLanguage "en"\n' > "$D/conf/speechd.conf"
printf '#!/bin/sh\necho "$(date +%%s.%%1N | cut -c7-) begin $1" >> %s\nsleep 4\necho "$(date +%%s.%%1N | cut -c7-) end $1" >> %s\n' "$D/log" "$D/log" > "$D/voice.sh"; chmod +x "$D/voice.sh"
printf "GenericExecuteSynth \"$D/voice.sh '\$DATA'\"\nAddVoice \"en\" \"MALE1\" \"en\"\n" > "$D/conf/modules/fake.conf"
export XDG_RUNTIME_DIR="$D/run" PULSE_SERVER=none
HOME="$D" speech-dispatcher -s -C "$D/conf" -L "$D/run" -t 0 > "$D/sd.out" 2>&1 & SD=$!
sleep 2
(cd app && xvfb-run -a "../${T#../}" --ignored with_the_real_service) || { cat "$D/log" "$D/sd.out"; exit 1; }
cat "$D/log"
for w in "verse one" "verse two" "verse three" "orca names a button" "orca goes on"; do
  grep -q "end $w" "$D/log" || { echo "never said whole: $w"; exit 1; }
done
# (it did talk over ours, or this proves nothing)
[ "$(grep -c 'begin verse two' "$D/log")" -ge 2 ] || { echo "verse two was never cut off"; exit 1; }
echo "Every verse whole, and nobody silenced"
