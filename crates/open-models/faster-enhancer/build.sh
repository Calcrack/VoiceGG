#!/bin/sh
# Rebuilds fe.lib, which is kept in the repository because MSVC cannot compile this code.
# Needs Zig 0.17.1 (it brings Clang): pip install ziglang, then ZIG=path/to/zig ./build.sh
set -e
cd "$(dirname "$0")"
O=$(mktemp -d)
# The compiler writes the path of its temporary files into the library: keep it anonymous.
export ZIG_GLOBAL_CACHE_DIR=C:/Users/Public/voicegg-zig ZIG_LOCAL_CACHE_DIR=C:/Users/Public/voicegg-zig
BASE="-O3 -std=gnu11 -Iinclude -Isrc -Isrc/internal -fno-math-errno -fno-trapping-math -ffinite-math-only -fno-stack-protector -fno-sanitize=all -DNDEBUG -DFE_QGEMM_QUIET -w -g0 -ffile-prefix-map=$PWD=."
A="-mavx2 -mfma"
for f in src/*.c src/nn/*.c src/qgemm/*.c src/winograd/*.c src/qgemm/x86/*.c src/fft/fft_avx2.c src/fft/fft_avx512.c; do
  b=$(basename "$f" .c)
  # Each instruction set only where the program has already checked for it. AVX-512 processors
  # need not have AVX-VNNI (Intel Ice Lake to Rocket Lake, AMD Zen 4): never mix them.
  case $b in
    qgemm_avx2|fft_avx2) X=$A ;;
    qgemm_avxvnni) X="$A -mavxvnni" ;;
    qgemm_avx512vnni|fft_avx512) X="$A -mavx512f -mavx512bw -mavx512vl -mavx512vnni" ;;
    fe_winograd|qgemm_quant|fe_activations|fe_attention|fe_engine|fe_gru|fe_qgemm|fe_sgemm|fe_stft|fe_vec) X="$A -mf16c" ;;
    *) X= ;;
  esac
  "$ZIG" cc -target x86_64-windows-msvc $BASE $X -c "$f" -o "$O/$b.o"
done
rm -f fe.lib
"$ZIG" ar rcsD fe.lib "$O"/*.o
rm -r "$O"
