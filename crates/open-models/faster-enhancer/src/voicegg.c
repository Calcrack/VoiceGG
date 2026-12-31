/* VoiceGG's entry points, in place of upstream's fe_pipeline.c. Differences:
 * - each model has its own weights, state and work buffers (vg_scratch.h), so models can be loaded
 *   and run on different threads at once. Only vg_open must not overlap with another vg_open;
 * - the flush-to-zero mode is set for the call and put back, whatever thread it comes from;
 * - no warm-up here: the caller does it frame by frame. */
#include "fe.h"
#include "fe_internal.h"
#include "qgemm/qgemm_dispatch.h"

#include "vg_scratch.h"

__thread VgScratch *vg_scratch;

#include <stdlib.h>
#include <string.h>
#include <malloc.h>
#include <xmmintrin.h>

typedef struct {
    VgScratch work;
    FeWeights w;
    FeState *s;
} Model;

#define FLUSH 0x8040u /* flush-to-zero and denormals-are-zero */

void vg_close(Model *m) {
    if (!m) return;
    if (m->s) fe_state_destroy(m->s);
    fe_free_weights(&m->w);
    _aligned_free(m);
}

/* The weights must stay in memory until vg_close. NULL if the processor lacks AVX2. */
Model *vg_open(const void *weights, size_t size) {
    Model *m = _aligned_malloc(sizeof(*m), 64);
    if (!m) return NULL;
    memset(m, 0, sizeof(*m));
    vg_scratch = &m->work;
    if (fe_qgemm_init() == 0 && fe_load_weights(&m->w, weights, size) == 0) {
        fe_weights_finalize_for_tier(&m->w, fe_qgemm_ops.tier);
        m->s = fe_state_create();
        if (m->s) return m;
    }
    vg_scratch = NULL;
    vg_close(m);
    return NULL;
}

void vg_run(Model *m, const float *in, float *out) {
    unsigned before = _mm_getcsr();
    _mm_setcsr(before | FLUSH);
    vg_scratch = &m->work;
    fe_winograd_set_scratch(m->s->wino_U, m->s->wino_dq);
    fe_process_frame(m->s, &m->w, in, out);
    _mm_setcsr(before);
}

void vg_reset(Model *m) {
    for (int b = 0; b < FE_RF_BLOCKS; ++b)
        memset(m->s->gru_h[b], 0, sizeof(m->s->gru_h[b]));
    memset(m->s->cache_stft, 0, sizeof(m->s->cache_stft));
    memset(m->s->cache_istft, 0, sizeof(m->s->cache_istft));
}
