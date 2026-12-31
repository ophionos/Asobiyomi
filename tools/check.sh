#!/usr/bin/env bash
# The quick checks that GitHub does first (.github/workflows/pc.yml), in a few seconds. Run it before each push.
set -uo pipefail
cd "$(dirname "$0")/.."
wrong=0
python3 tools/check-docs.py || wrong=1           # the documents are consistent
python3 tools/check-labels.py || wrong=1         # no label is missing or unused
python3 tools/notices.py --check || wrong=1      # the notices name every library
for script in $(git ls-files --cached --others --exclude-standard 'tools/*.sh' 'switch/*.sh'); do
    [ ! -f "$script" ] || bash -n "$script" || wrong=1
done
[ $wrong = 0 ] && echo "ok    ready to push" || echo "WRONG see above"
exit $wrong
