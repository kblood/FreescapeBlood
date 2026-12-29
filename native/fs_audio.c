// Sound for src/host/host.blood.
#include <stddef.h>
#include <stdint.h>

int32_t fs_audio_open(void) { return 0; }
void fs_audio_close(void) { }
void fs_audio_stop(void) { }
void fs_audio_play(const float *samples, size_t samples_len) { }
