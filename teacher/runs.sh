# The self-play runs that the teacher learns from, and the files it never sees.
D=../chess-data
R="run-14336014/task-0[0-4]?"
for r in 14373707 14385268 14399703 14462366 14475834 14500409 14511645 14520098; do
  R="$R run-$r/task-0[0-2]? run-$r/task-030 run-$r/task-031"; done
R="$R run-14413951/task-00? run-14413951/task-01[0-3]"
H="run-14336014/task-050"
for r in 14399703 14462366 14500409 14511645 14520098; do H="$H run-$r/task-032"; done
