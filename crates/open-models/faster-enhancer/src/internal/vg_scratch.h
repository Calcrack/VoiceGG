/* VoiceGG: every work buffer upstream kept in globals, now one set per model. vg_run points the
 * calling thread at the set of its model, so two models can run at once without a lock. */
#ifndef VG_SCRATCH_H
#define VG_SCRATCH_H
#include <stdint.h>
#include "qgemm/qgemm_arch.h"

/* Sizes are the largest of any instruction set: every file must see the same layout. */
typedef struct {
    _Alignas(64) int16_t avx2_a_i16[256 * FE_QGEMM_MAX_K];
    _Alignas(64) int8_t avx2_b_kpair[16 * FE_QGEMM_MAX_K];
    _Alignas(64) int16_t gru_x_i16[FE_QGEMM_MAX_GRU_D * FE_QGEMM_MAX_GRU_D];
    _Alignas(64) int16_t gru_h_i16[FE_QGEMM_MAX_GRU_D * FE_QGEMM_MAX_GRU_D];
    _Alignas(64) int8_t gru_wih_kpair[3 * FE_QGEMM_MAX_GRU_D * FE_QGEMM_MAX_GRU_D];
    _Alignas(64) int8_t gru_whh_kpair[3 * FE_QGEMM_MAX_GRU_D * FE_QGEMM_MAX_GRU_D];
    _Alignas(64) float gru_r_band[16 * FE_QGEMM_MAX_GRU_D];
    _Alignas(64) float gru_z_band[16 * FE_QGEMM_MAX_GRU_D];
    _Alignas(64) float ih_tile[16 * FE_QGEMM_MAX_GRU_D3];
    _Alignas(64) float gru_combined_ih[FE_QGEMM_MAX_GRU_D3];
    _Alignas(64) float gru_bias_eff_ih[FE_QGEMM_MAX_GRU_D3];
    _Alignas(64) float gru_combined_hh[FE_QGEMM_MAX_GRU_D3];
    _Alignas(64) float gru_bias_eff_hh[FE_QGEMM_MAX_GRU_D3];
    _Alignas(64) float combined_scale[FE_QGEMM_MAX_GRU_D3];
    _Alignas(64) float bias_eff[FE_QGEMM_MAX_GRU_D3];
    int8_t *wino_dq;
    int32_t *wino_U;
} VgScratch;

extern __thread VgScratch *vg_scratch;
#endif
