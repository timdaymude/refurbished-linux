#!/bin/sh
# Simulated startup tests for usr/lib/refurb/session-compositor.
#
# A stub compositor stands in for labwc and a fake library stands in for
# wlroots. These tests prove the retry rules, the log, the recovery marker and
# the loop guard. They do not prove that graphics work on real hardware.
set -u

ROOT=$(cd "$(dirname "$0")/.." && pwd)
COMP="$ROOT/distro/config/includes.chroot/usr/lib/refurb/session-compositor"
[ -f "$COMP" ] || { echo "missing $COMP" >&2; exit 1; }

TMP=$(mktemp -d) || exit 1
trap 'rm -rf "$TMP"' EXIT INT TERM
pass=0
fail=0
ok()  { pass=$((pass + 1)); printf '  ok   %s\n' "$*"; }
bad() { fail=$((fail + 1)); printf '  FAIL %s\n' "$*"; }

# Fake wlroots libraries: one that exports the pixman renderer, one that does
# not.
printf 'wlr_pixman_renderer_create\n' >"$TMP/libwlroots-pixman.so"
printf 'no software renderer here\n' >"$TMP/libwlroots-nopixman.so"

# Stub compositor. Each call takes one line from $PLAN, formatted as
# "exit:<status>:<sleep-seconds>", and records the renderer it was given.
cat >"$TMP/labwc" <<'STUB'
#!/bin/sh
printf '%s\n' "${WLR_RENDERER:-hardware}" >>"$ATTEMPTS"
line=$(head -n 1 "$PLAN" 2>/dev/null || true)
[ -n "$line" ] || line="exit:1:0"
tail -n +2 "$PLAN" >"$PLAN.tmp" 2>/dev/null && mv "$PLAN.tmp" "$PLAN" 2>/dev/null || true
status=${line#exit:}
status=${status%%:*}
delay=${line##*:}
sleep "$delay" 2>/dev/null || true
exit "$status"
STUB
chmod +x "$TMP/labwc"

# Start one case with a clean home, runtime directory and plan.
case_start() {
    rm -rf "$TMP/home" "$TMP/run" "$TMP/state" "$TMP/recovery"
    mkdir -p "$TMP/home" "$TMP/run" "$TMP/state" "$TMP/recovery"
    : >"$TMP/attempts"
    printf '%s\n' "$@" >"$TMP/plan"
    OUT="$TMP/out"
    STATUS=0
}

run_comp() {
    HOME="$TMP/home" XDG_RUNTIME_DIR="$TMP/run" XDG_STATE_HOME="$TMP/state" \
    XDG_SESSION_TYPE=wayland WLR_RENDERER_ALLOW_SOFTWARE=1 \
    ATTEMPTS="$TMP/attempts" PLAN="$TMP/plan" \
    REFURB_LABWC="$TMP/labwc" \
    REFURB_RECOVERY_DIR="${RECOVERY:-$TMP/recovery}" \
    REFURB_STARTUP_WINDOW="${WINDOW:-1}" \
    REFURB_WLROOTS_LIB="${WLROOTS:-$TMP/libwlroots-pixman.so}" \
    sh "$COMP" >"$OUT" 2>&1
    STATUS=$?
}

attempts() { cat "$TMP/attempts" 2>/dev/null; }
marker()   { [ -e "$TMP/recovery/session-failed-$(id -u)" ]; }
log()      { cat "$TMP/state/refurb/session.log" 2>/dev/null; }
attempt_count() { grep -c . "$TMP/attempts" 2>/dev/null || true; }

echo "== session-compositor simulated startup tests"

# 1. Normal startup: hardware GL first, no retry, no marker.
case_start "exit:0:0"
run_comp
if [ "$STATUS" -eq 0 ] && [ "$(attempt_count)" = 1 ] && \
   [ "$(attempts)" = hardware ] && ! marker; then
    ok "normal startup uses hardware GL once and leaves no recovery marker"
else
    bad "normal startup (status=$STATUS attempts=$(attempts | tr '\n' ' '))"
fi

# 2. Renderer initialization failure, then the software retry starts.
case_start "exit:1:0" "exit:0:0"
run_comp
if [ "$STATUS" -eq 0 ] && \
   [ "$(attempts | tr '\n' ' ')" = "hardware pixman " ] && ! marker && \
   log | grep -q 'retrying once with WLR_RENDERER=pixman'; then
    ok "startup failure retries once with pixman and the fallback session starts"
else
    bad "renderer failure fallback (status=$STATUS attempts=$(attempts | tr '\n' ' '))"
fi

# 3. Repeated startup failure: exactly two attempts, marker, clear recovery text.
case_start "exit:1:0" "exit:1:0" "exit:0:0"
run_comp
if [ "$STATUS" -ne 0 ] && [ "$(attempt_count)" = 2 ] && \
   [ "$(attempts | tr '\n' ' ')" = "hardware pixman " ] && marker && \
   grep -q 'could not start the desktop' "$OUT" && \
   grep -q 'refurb-session' "$OUT" && grep -q 'refurb-diag' "$OUT" && \
   log | grep -q 'compositor startup failed; leaving a text console'; then
    ok "repeated failure stops after two attempts, writes the marker and gives recovery steps"
else
    bad "repeated failure (status=$STATUS attempts=$(attempts | tr '\n' ' '))"
fi

# 3b. The marker must survive the removal of XDG_RUNTIME_DIR. logind removes
# /run/user/<uid> when the failed login session ends, before the next tty1
# automatic login runs; a marker stored there would vanish and the machine
# would repeat the failed start faster than a user could read the message.
if marker; then
    rm -rf "$TMP/run"/*
    if marker; then
        ok "the recovery marker survives removal of the runtime directory"
    else
        bad "the recovery marker disappears with XDG_RUNTIME_DIR"
    fi
else
    bad "no marker to test across runtime-directory removal"
fi

# 4. No pixman renderer in the installed wlroots: no retry, recovery written.
case_start "exit:1:0" "exit:0:0"
WLROOTS="$TMP/libwlroots-nopixman.so" run_comp
unset WLROOTS
if [ "$STATUS" -ne 0 ] && [ "$(attempt_count)" = 1 ] && \
   [ "$(attempts)" = hardware ] && marker && \
   log | grep -q 'software renderer (pixman) is not available'; then
    ok "unsupported pixman renderer skips the retry and reports it"
else
    bad "unsupported renderer (status=$STATUS attempts=$(attempts | tr '\n' ' '))"
fi

# 5. Failure after the startup window: no retry, no recovery marker.
case_start "exit:1:2" "exit:0:0"
WINDOW=1 run_comp
unset WINDOW
if [ "$STATUS" -eq 1 ] && [ "$(attempt_count)" = 1 ] && \
   [ "$(attempts)" = hardware ] && ! marker && \
   log | grep -q 'ended after startup'; then
    ok "a compositor that ran past the startup window is not retried"
else
    bad "post-startup failure (status=$STATUS attempts=$(attempts | tr '\n' ' '))"
fi

# 6. Clean exit after a longer run: no retry, no marker.
case_start "exit:0:2" "exit:1:0"
WINDOW=1 run_comp
unset WINDOW
if [ "$STATUS" -eq 0 ] && [ "$(attempt_count)" = 1 ] && ! marker; then
    ok "clean shutdown ends the session without a retry"
else
    bad "clean shutdown (status=$STATUS attempts=$(attempts | tr '\n' ' '))"
fi

# 7. A manual retry after both failures clears the old marker.
case_start "exit:1:0" "exit:1:0"
run_comp
if marker; then
    case_start "exit:0:0"
    run_comp
    if [ "$STATUS" -eq 0 ] && ! marker && [ "$(attempts)" = hardware ]; then
        ok "a new start clears the recovery marker and starts hardware GL first again"
    else
        bad "manual retry after recovery (status=$STATUS attempts=$(attempts | tr '\n' ' '))"
    fi
else
    bad "manual retry setup did not create a marker"
fi

echo
if [ "$fail" -eq 0 ]; then
    printf 'session-compositor tests: %s passed, 0 failed\n' "$pass"
    exit 0
fi
printf 'session-compositor tests: %s passed, %s failed\n' "$pass" "$fail"
exit 1
