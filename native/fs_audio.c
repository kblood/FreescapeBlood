// Sound for src/host/host.blood: a small software mixer on WinMM waveOut. Mono, 16 bit, 44100 Hz.
// Each play keeps its own copy of the samples; one thread mixes up to 16 voices into blocks.
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <mmsystem.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#define RATE 44100
#define BLOCK 1024
#define BLOCKS 4
#define VOICES 16

typedef struct {
    float *samples;
    size_t len, at;
    int active;
    uint64_t serial;
} Voice;

static Voice g_voice[VOICES];
static uint64_t g_serial;
static HWAVEOUT g_out;
static HANDLE g_thread, g_event;
static CRITICAL_SECTION g_lock;
static volatile LONG g_run;
static int16_t g_buf[BLOCKS][BLOCK];
static WAVEHDR g_hdr[BLOCKS];

// Mixes the next block of every voice into out and clips it. The caller holds g_lock.
static void mix_block(int16_t *out) {
    float acc[BLOCK];
    memset(acc, 0, sizeof acc);
    for (int i = 0; i < VOICES; i++) {
        Voice *v = &g_voice[i];
        if (!v->active) continue;
        size_t n = v->len - v->at < BLOCK ? v->len - v->at : BLOCK;
        for (size_t f = 0; f < n; f++) acc[f] += v->samples[v->at + f];
        v->at += n;
        if (v->at >= v->len) {
            free(v->samples);
            v->samples = NULL;
            v->active = 0;
        }
    }
    for (int f = 0; f < BLOCK; f++) {
        float x = acc[f] * 32767.0f;
        if (x > 32767.0f) x = 32767.0f;
        if (x < -32768.0f) x = -32768.0f;
        out[f] = (int16_t)(x < 0 ? x - 0.5f : x + 0.5f);
    }
}

// Frees every voice. The caller holds g_lock.
static void silence_locked(void) {
    for (int i = 0; i < VOICES; i++) {
        free(g_voice[i].samples);
        g_voice[i].samples = NULL;
        g_voice[i].len = g_voice[i].at = 0;
        g_voice[i].active = 0;
    }
}

// Queues a block whenever one is free. Mixing and waveOutWrite happen under g_lock, so that
// fs_audio_stop, which resets the device under the same lock, cannot be followed by old sound.
static DWORD WINAPI feed(LPVOID arg) {
    (void)arg;
    while (g_run) {
        for (int i = 0; i < BLOCKS; i++) {
            if (g_hdr[i].dwFlags & WHDR_INQUEUE) continue;
            EnterCriticalSection(&g_lock);
            mix_block(g_buf[i]);
            waveOutWrite(g_out, &g_hdr[i], sizeof(WAVEHDR));
            LeaveCriticalSection(&g_lock);
        }
        WaitForSingleObject(g_event, 20);
    }
    return 0;
}

void fs_audio_close(void);

// Returns 1 when a sound device is open; 0 without one, and then the other calls do nothing.
int32_t fs_audio_open(void) {
    if (g_out) return 1;
    WAVEFORMATEX f = { WAVE_FORMAT_PCM, 1, RATE, RATE * 2, 2, 16, 0 };
    InitializeCriticalSection(&g_lock);
    g_event = CreateEventW(NULL, FALSE, FALSE, NULL);
    if (!g_event || waveOutOpen(&g_out, WAVE_MAPPER, &f, (DWORD_PTR)g_event, 0, CALLBACK_EVENT) != MMSYSERR_NOERROR) {
        g_out = NULL;
        if (g_event) CloseHandle(g_event);
        g_event = NULL;
        DeleteCriticalSection(&g_lock);
        return 0;
    }
    for (int i = 0; i < BLOCKS; i++) {
        memset(&g_hdr[i], 0, sizeof(WAVEHDR));
        g_hdr[i].lpData = (LPSTR)g_buf[i];
        g_hdr[i].dwBufferLength = BLOCK * sizeof(int16_t);
        waveOutPrepareHeader(g_out, &g_hdr[i], sizeof(WAVEHDR));
    }
    g_run = 1;
    g_thread = CreateThread(NULL, 0, feed, NULL, 0, NULL);
    if (!g_thread) {
        fs_audio_close();
        return 0;
    }
    return 1;
}

void fs_audio_close(void) {
    if (!g_out) return;
    InterlockedExchange(&g_run, 0);
    SetEvent(g_event);
    if (g_thread) {
        WaitForSingleObject(g_thread, INFINITE);
        CloseHandle(g_thread);
        g_thread = NULL;
    }
    EnterCriticalSection(&g_lock);
    waveOutReset(g_out);
    for (int i = 0; i < BLOCKS; i++) waveOutUnprepareHeader(g_out, &g_hdr[i], sizeof(WAVEHDR));
    waveOutClose(g_out);
    g_out = NULL;
    silence_locked();
    LeaveCriticalSection(&g_lock);
    DeleteCriticalSection(&g_lock);
    CloseHandle(g_event);
    g_event = NULL;
}

// Cuts every sound, including the blocks already queued on the device.
void fs_audio_stop(void) {
    if (!g_out) return;
    EnterCriticalSection(&g_lock);
    silence_locked();
    waveOutReset(g_out);
    LeaveCriticalSection(&g_lock);
}

// Plays a copy of the samples, mono from -1 to 1. When all 16 voices are busy the oldest gives way.
void fs_audio_play(const float *samples, size_t samples_len) {
    if (!g_out || samples_len == 0) return;
    float *copy = malloc(samples_len * sizeof *copy);
    if (!copy) return;
    memcpy(copy, samples, samples_len * sizeof *copy);
    EnterCriticalSection(&g_lock);
    Voice *v = NULL;
    for (int i = 0; i < VOICES && !v; i++) {
        if (!g_voice[i].active) v = &g_voice[i];
    }
    if (!v) {
        v = &g_voice[0];
        for (int i = 1; i < VOICES; i++) {
            if (g_voice[i].serial < v->serial) v = &g_voice[i];
        }
        free(v->samples);
    }
    v->samples = copy;
    v->len = samples_len;
    v->at = 0;
    v->active = 1;
    v->serial = ++g_serial;
    LeaveCriticalSection(&g_lock);
}
