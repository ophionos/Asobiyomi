# The emulator runs for `main`, not for every build

(2027-01-01) The emulator ran for an hour after every Switch build of every branch, and told the owner each time that it failed. Now it runs
after each build of `main`, and `main` is built each night that it changed. A branch asks for it with `[nro] [emulator]` in a commit message. What
breaks only in the emulator is found a day later at most, which is soon enough: the same scripts run on a PC for each pull request.
