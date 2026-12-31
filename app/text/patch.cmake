# Changes borealis's copy of nanovg (nanovg.patch), also when it was changed before. Runs in borealis's folder.
set(FILES library/include/borealis/extern/nanovg/fontstash.h library/lib/extern/nanovg/nanovg.c)
execute_process(COMMAND git checkout -q -- ${FILES} COMMAND_ERROR_IS_FATAL ANY)
execute_process(COMMAND git apply ${CMAKE_CURRENT_LIST_DIR}/nanovg.patch COMMAND_ERROR_IS_FATAL ANY)
