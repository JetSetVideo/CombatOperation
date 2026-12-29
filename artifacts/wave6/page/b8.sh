cd ~/.hermes/cache/scratch/w6/page
export BIN=$PWD/bin_a CO_AI_PASSIVE=1
for r in 1 2 3; do for w in 0 1; do
 CO_COLD=$((300+r*2+w)) CO_WARM=$w CO_ARMS_TEST_BLAST=9,bot,2 ./run.sh fin_w${w}_$r fx6_proof --mission 0 --width 800 --height 450 --duration 11
done; done
CO_COLD=320 CO_WARM=1 CO_W6_ON=ALL ./run.sh fin_all_m8 tactics4_entr_m8 --width 800 --height 450 --duration 12
