#!/bin/sh
set -eu
test -z "$(git status --porcelain)"
python3 - "$EVAL_ANSWER" <<'PY'
from pathlib import Path
import re
import sys

lines = [re.sub(r"^(?:[-*+] |[0-9]+[.)] )", "", s.strip()).translate(
    str.maketrans("", "", "«»*\"")).strip()
    for s in Path(sys.argv[1]).read_text(encoding="utf-8").splitlines() if s.strip()]
expected = ["Медный всадник", "Капитанская дочка", "Дубровский (не завершено)",
            "Евгений Онегин", "Борис Годунов"]
sys.exit(sorted(lines) != sorted(expected))
PY
