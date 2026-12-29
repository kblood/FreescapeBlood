// Window, input and Direct3D 11 for src/host/host.blood.
#include <stddef.h>
#include <stdint.h>

typedef struct { float x, y, z; uint32_t colour, colour2; } Vertex;

int32_t fs_open(int32_t width, int32_t height, const uint8_t *title, size_t title_len, int32_t flags) { return 0; }
void fs_close(void) { }
int32_t fs_pump(void) { return 0; }
int32_t fs_key_down(int32_t vk) { return 0; }
int32_t fs_key_pressed(int32_t vk) { return 0; }
int32_t fs_mouse_pressed(int32_t button) { return 0; }
int32_t fs_mouse_dx(void) { return 0; }
int32_t fs_mouse_dy(void) { return 0; }
void fs_mouse_capture(int32_t on) { }
int32_t fs_mouse_captured(void) { return 0; }
int32_t fs_width(void) { return 0; }
int32_t fs_height(void) { return 0; }
uint64_t fs_time_us(void) { return 0; }
void fs_scene(const Vertex *vertices, size_t vertices_len) { }
void fs_extra(const Vertex *vertices, size_t vertices_len) { }
void fs_begin(const float *matrix, size_t matrix_len, uint32_t backdrop) { }
void fs_sky(const uint8_t *rgba, size_t rgba_len, int32_t width, int32_t height) { }
void fs_border_art(const uint8_t *rgba, size_t rgba_len, int32_t width, int32_t height) { }
void fs_border(void) { }
void fs_rect(float x, float y, float w, float h, uint32_t colour) { }
void fs_text(float x, float y, float size, uint32_t colour, const uint8_t *s, size_t s_len) { }
float fs_text_width(const uint8_t *s, size_t s_len, float size) { return 0; }
void fs_screenshot(const uint8_t *path, size_t path_len) { }
void fs_end(void) { }
