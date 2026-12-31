# What a script asks of the world outside the app, for test-screens.sh and run-emulator.sh, which source this: a picture, a finger, or a phone.
# grant_wish LOG NUMBER PICTURE-PREFIX does wish NUMBER of the log. Fails when there is none yet.
grant_wish() {
    local wish kind a b c d
    wish="$(grep -E '^(picture|tap|swipe|phone) ' "$1" 2>/dev/null | sed -n "$2p" || true)"
    [ -n "$wish" ] || return 1
    read -r kind a b c d <<< "$wish"
    case "$kind" in
        picture)
            sleep 0.8
            pictures=$((pictures + 1))
            import -window root "$3$(printf %02d $pictures)-$a.png" || true ;;
        phone)
            # A login must not be in the log, so the script only says which. crates/asobi-testsites/src/tracking.rs accepts this one.
            [ "$a" != right ] || a="https://anilist.co/api/v2/oauth/pin#access_token=invented-token&expires_in=9"
            curl -s --noproxy 127.0.0.1 -o /dev/null --data-urlencode "login=$a" \
                "http://$(sed -n 's/^.*screen login: //p' "$1" | tail -1)" || true ;;
        tap)
            xdotool mousemove "$a" "$b" sleep 0.2 mousedown 1 sleep 0.1 mouseup 1 || true ;;
        swipe)
            xdotool mousemove "$a" "$b" sleep 0.2 mousedown 1 || true
            for i in 1 2 3 4 5 6 7 8; do xdotool mousemove $((a + (c - a) * i / 8)) $((b + (d - b) * i / 8)) sleep 0.02 || true; done
            xdotool mouseup 1 || true ;;
    esac
}
