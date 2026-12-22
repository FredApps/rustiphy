#include <stdio.h>
#include "util/ring.h"

/* A pair.
 * Second line. */
typedef struct point {
    int x;
} point_t;

enum color { RED, GREEN };

#define MAX_ITEMS 32
#define SQUARE(x) ((x) * (x))

int declared_only(int a);

static int helper(int a) {
    return SQUARE(a);
}

int *compute(struct point *p) {
    ring_push(p->x);
    p->cb(3);
    return helper(p->x);
}
