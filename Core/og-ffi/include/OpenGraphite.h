#ifndef OPEN_GRAPHITE_C_API_H
#define OPEN_GRAPHITE_C_API_H
#include <stddef.h>
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif

typedef struct OGWindow OGWindow;
typedef struct OGBuffer {
    const uint8_t *bytes;
    size_t len;
} OGBuffer;

/*
 * One opaque handle per window, serialized by its owner. The request and
 * response are UTF-8 JSON, with byte lengths, no trailing NUL. The caller
 * owns the request. Release every response with og_free, including failures.
 */
OGWindow *og_new(const uint8_t *config, size_t len);
OGBuffer og_call(OGWindow *window, const uint8_t *request, size_t len);
void og_free(OGBuffer response);
void og_drop(OGWindow *window);

#ifdef __cplusplus
}
#endif
#endif
