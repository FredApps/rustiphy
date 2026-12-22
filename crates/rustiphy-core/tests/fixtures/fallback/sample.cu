#include "kernels.h"

static __device__ float saturate(float x) {
    return fminf(x, 1.0f);
}

__global__ void apply(float *data, int n) {
    int i = blockIdx.x;
    if (i < n) {
        data[i] = saturate(data[i]);
    }
}
