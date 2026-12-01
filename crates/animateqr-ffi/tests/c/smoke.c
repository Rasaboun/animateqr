/* Generates a PNG through the C API, checks that it scans, frees everything.
 * Returns non-zero on any failure. */
#include <stdio.h>
#include "animateqr.h"

static int fail(const char *step) {
  const char *msg = animateqr_last_error();
  fprintf(stderr, "%s failed: %s\n", step, msg ? msg : "(no message)");
  return 1;
}

int main(void) {
  const char *text = "https://example.com/?q=animateqr&lang=c";
  AnimateqrRenderer *renderer = animateqr_renderer_new();
  if (!renderer) return fail("animateqr_renderer_new");
  AnimateqrOptions options = animateqr_options_default();
  AnimateqrBuffer png = {NULL, 0};
  if (animateqr_generate(renderer, text, &options, 0, 90, &png) != ANIMATEQR_OK)
    return fail("animateqr_generate");
  bool passed = false;
  if (animateqr_check(png.data, png.len, text, &passed) != ANIMATEQR_OK)
    return fail("animateqr_check");
  if (!passed) {
    fprintf(stderr, "generated PNG did not scan\n");
    return 1;
  }
  animateqr_buffer_free(png);
  if (animateqr_generate(renderer, NULL, &options, 0, 90, &png) != ANIMATEQR_INVALID_ARGUMENT ||
      png.data != NULL || animateqr_last_error() == NULL) {
    fprintf(stderr, "NULL text was not refused\n");
    return 1;
  }
  animateqr_renderer_free(renderer);
  puts("animateqr C smoke test: ok");
  return 0;
}
