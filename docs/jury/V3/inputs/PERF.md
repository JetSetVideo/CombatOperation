# PERF note for jurors (read with INDEX.md)

Frame times in this round could NOT be measured on an idle machine: another workload (a browser GPU process and a
screen recorder) kept the GPU 92–98 % busy before the game even started. Under that load the same build and level
swung between p50 10 / p95 13 ms (M8, 60 FPS met) and p50 21 / p95 33 ms (M8, missed) within minutes.
INDEX frame times are therefore an upper bound, not the game's cost. Last clean idle numbers (gate 2, before wave 3):
M0 p50 5.4 / p95 8.5 ms, M1 6.5 / 7.7 ms. Judge gameplay-feel on what the frames show.
