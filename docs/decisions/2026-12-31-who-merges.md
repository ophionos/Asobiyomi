# Sessions merge what nobody can see

(2026-12-31, the owner) Every pull request waited for the owner twice, to leave draft and to be merged, also when there was nothing for them
to judge. Meanwhile it blocked others and ran into conflicts. Now a session may merge its own work when nothing visible changes, the stored
library isn't affected, and all checks pass. The exact conditions are in CLAUDE.md. Everything else still waits for the owner's yes.

Until 1.0, [another rule](2027-01-01-green-is-enough-for-now.md) stands in its place.
