#!/usr/bin/env bash
# Tests the pages of the browser test on a PC: a login with curl, and requests that aren't as they should be. Needs a C compiler and curl.
set -euo pipefail
cd "$(dirname "$0")"
WORK="$(mktemp -d)"
trap 'exec 4>&- || true; rm -rf "$WORK"' EXIT
"${CC:-cc}" -std=gnu11 -g -Wall -Wextra -Werror -fsanitize=address,undefined -pthread test.c server.c -o "$WORK/test"
coproc SERVER { "$WORK/test"; }
exec 3<&"${SERVER[0]}" 4>&"${SERVER[1]}"
eval "exec ${SERVER[1]}>&-"
read -r URL <&3
[[ "$URL" == http://* ]] || { echo "$URL"; exit 1; }
ROOT_URL="${URL%/*/}"
is() { [ "$2" = "$3" ] || { echo "FAILED $1: $2 instead of $3"; exit 1; }; }
status() { curl --noproxy '*' -s -A Tester -o /dev/null -w '%{http_code}' --max-time 5 "$@"; }

is "without the code" "$(status "$ROOT_URL/form")" 404
is "with a wrong code" "$(status "$ROOT_URL/0000000/form")" 404
is "not logged in" "$(status "${URL}welcome")" 403
is "a wrong password" "$(status -d 'user=test&password=no' "${URL}login")" 403
is "without the word" "$(status -d 'user=test&password=test&word=' "${URL}login")" 302
is "too long" "$(status -H "X: $(head -c 9000 /dev/zero | tr '\0' x)" "${URL}form" || true)" 000
# Silent connections, more than there are places for.
PORT="${ROOT_URL##*:}"
for _ in $(seq 10); do exec {silent}<>"/dev/tcp/127.0.0.1/$PORT"; done
is "beside silent ones" "$(status "${URL}form")" 200
# A request in two pieces.
exec 5<>"/dev/tcp/127.0.0.1/$PORT"
printf 'GET /%s/fo' "$(basename "$URL")" >&5; sleep 0.3; printf 'rm HTTP/1.1\r\n\r\n' >&5
read -r first <&5
is "in two pieces" "${first%$'\r'}" "HTTP/1.1 200 OK"
is "the login, with its redirect" "$(curl --noproxy '*' -s -L -A Tester -c "$WORK/jar" -d 'user=test&password=test&word=Manga+' "${URL}login" | grep -o 'You are logged in' | head -1)" "You are logged in"
is "cookies that the browser got" "$(grep -c asobi_ "$WORK/jar" || true)" 0
is "the script's result" "$(status "${URL}script?sum=5050")" 200
is "a wrong result" "$(status "${URL}script?sum=1")" 404
exec 4>&-
read -r END <&3
is "what it saw" "${END#* }" "form=1 login=1 welcome=1 typed=1 kept=1 leaked=0 script=1 agent=Tester"
echo "the pages of the browser test: all passed"
