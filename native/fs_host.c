// Window, input and Direct3D 11 for src/host/host.blood. A Win32 window, one scene
// vertex buffer with depth, the sky, the 2D overlay with text and the border, screenshots.
// Only system libraries are used. The game itself is Blood.
#define _CRT_SECURE_NO_WARNINGS
#define COBJMACROS
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <windowsx.h>
#include <initguid.h>
#include <d3d11.h>
#include <dxgi.h>
#include <d3dcompiler.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define SAFE_RELEASE(x) do { if (x) { IUnknown_Release((IUnknown *)(x)); (x) = NULL; } } while (0)

// Same layout as the Blood struct Vertex.
typedef struct { float x, y, z; uint32_t colour, colour2; } Vertex;
// 2D vertex: pixels converted to clip space by the caller; tex 1 = border art, 0 = font/flat.
typedef struct { float x, y, u, v; uint32_t colour, tex; } Vert2;
typedef struct { float mvp[16]; float inv[16]; } FrameCB;

#define FONT_W 1024
#define FONT_H 512
#define FONT_PX 40
#define CELL_H (FONT_PX * 4 / 3)

static const wchar_t CLASS_NAME[] = L"FreescapeBlood";
static int g_class_registered;
static HWND g_hwnd;
static int g_width = 1280, g_height = 720, g_open, g_vsync = 1, g_hidden, g_captured, g_focus = 1, g_in_frame;
static ID3D11Device *g_dev;
static ID3D11DeviceContext *g_ctx;
static IDXGISwapChain *g_swap;
static UINT g_samples = 4;
static ID3D11RenderTargetView *g_rtv, *g_msaa_rtv;
static ID3D11Texture2D *g_msaa, *g_depth;
static ID3D11DepthStencilView *g_dsv;
static ID3D11ShaderResourceView *g_font_srv, *g_sky_srv, *g_border_srv;
static ID3D11VertexShader *g_vs_scene, *g_vs_sky, *g_vs_2d;
static ID3D11PixelShader *g_ps_scene, *g_ps_sky, *g_ps_2d;
static ID3D11InputLayout *g_il_scene, *g_il_2d;
static ID3D11Buffer *g_cb, *g_vb_scene, *g_vb_extra, *g_vb_2d;
static UINT g_scene_count, g_extra_cap, g_2d_cap;
static ID3D11RasterizerState *g_rs_nocull;
static ID3D11DepthStencilState *g_ds_on, *g_ds_off;
static ID3D11BlendState *g_bs_none, *g_bs_alpha;
static ID3D11SamplerState *g_smp_point, *g_smp_linear;
static float g_matrix[16], g_inv[16];
static Vertex *g_extra;
static size_t g_nextra, g_capextra;
static Vert2 *g_v2;
static size_t g_n2, g_cap2;
static LARGE_INTEGER g_qpf, g_qpc0;
static uint8_t g_key[256], g_key_edge[256], g_mouse[5], g_mouse_edge[5];
static int g_mx, g_my, g_dx, g_dy;
static char g_shot[1024];
static struct { float u0, v0, u1, v1, adv; } g_glyph[256];
static float g_white_u, g_white_v;

// ---------------------------------------------------------------- shaders

static const char *HLSL =
"cbuffer Frame : register(b0) { row_major float4x4 mvp; row_major float4x4 inv; };\n"
"Texture2D sky_tex : register(t0); Texture2D border_tex : register(t1); Texture2D font_tex : register(t2);\n"
"SamplerState smp_point : register(s0); SamplerState smp_linear : register(s1);\n"
"struct VIn { float3 p : POSITION; uint c : COLOR0; uint c2 : COLOR1; };\n"
"struct VOut { float4 pos : SV_Position; nointerpolation uint c : COLOR0; nointerpolation uint c2 : COLOR1; };\n"
"float4 unpack(uint c) { return float4(float(c & 255u), float((c >> 8) & 255u), float((c >> 16) & 255u), float(c >> 24)) / 255.0; }\n"
"VOut vs_scene(VIn i) { VOut o; float4 q = mul(mvp, float4(i.p, 1.0)); q.z = (q.z + q.w) * 0.5; o.pos = q; o.c = i.c; o.c2 = i.c2; return o; }\n"
"float4 ps_scene(VOut i) : SV_Target {\n"
"  if (i.c == i.c2) return unpack(i.c);\n"
"  int sx = (int)floor(i.pos.x); int sy = (int)floor(i.pos.y);\n"
"  int dy = ((sy - 2) % 32 + 32) % 32; int dx = (sx % 32 + 32) % 32;\n"
"  uint pat = (dy % 4 < 2) ? 0xAAu : 0x55u;\n"
"  uint bit = 1u << (uint)(7 - dx % 8);\n"
"  return unpack((pat & bit) != 0 ? i.c2 : i.c); }\n"
"struct SOut { float4 pos : SV_Position; float2 ndc : TEXCOORD0; };\n"
"SOut vs_sky(uint id : SV_VertexID) { SOut o; float2 p = float2((id << 1) & 2, id & 2); o.ndc = p * float2(2, -2) + float2(-1, 1); o.pos = float4(o.ndc, 0, 1); return o; }\n"
"float4 ps_sky(SOut i) : SV_Target {\n"
"  float4 a = mul(inv, float4(i.ndc, -1.0, 1.0)); float4 b = mul(inv, float4(i.ndc, 1.0, 1.0));\n"
"  float3 d = normalize(b.xyz / b.w - a.xyz / a.w);\n"
"  d /= max(max(abs(d.x), abs(d.z)), 1e-6);\n"
"  float u = (abs(d.x) >= abs(d.z) ? d.z : d.x) * 0.5 + 0.5; float v = d.y / 0.1;\n"
"  if (v < 0.0 || v > 1.0) discard;\n"
"  uint w, h; sky_tex.GetDimensions(w, h);\n"
"  float4 c = sky_tex.Load(int3(min((int)(u * (float)w), (int)w - 1), min((int)((1.0 - v) * (float)h), (int)h - 1), 0));\n"
"  if (c.a < 0.5) discard;\n"
"  return c; }\n"
"struct V2In { float2 p : POSITION; float2 uv : TEXCOORD0; uint c : COLOR0; uint t : TEXCOORD1; };\n"
"struct V2Out { float4 pos : SV_Position; float2 uv : TEXCOORD0; nointerpolation uint c : COLOR0; nointerpolation uint t : TEXCOORD1; };\n"
"V2Out vs_2d(V2In i) { V2Out o; o.pos = float4(i.p, 0, 1); o.uv = i.uv; o.c = i.c; o.t = i.t; return o; }\n"
"float4 ps_2d(V2Out i) : SV_Target {\n"
"  if (i.t == 1u) return border_tex.Sample(smp_point, i.uv);\n"
"  float4 col = unpack(i.c);\n"
"  return float4(col.rgb, col.a * font_tex.Sample(smp_linear, i.uv).a); }\n";

static ID3DBlob *compile(const char *entry, const char *target) {
    ID3DBlob *code = NULL, *err = NULL;
    HRESULT hr = D3DCompile(HLSL, strlen(HLSL), "fs", NULL, NULL, entry, target, D3DCOMPILE_OPTIMIZATION_LEVEL3, 0, &code, &err);
    if (FAILED(hr)) {
        fprintf(stderr, "fs_host: shader %s: %s\n", entry, err ? (char *)ID3D10Blob_GetBufferPointer(err) : "?");
        SAFE_RELEASE(err);
        return NULL;
    }
    SAFE_RELEASE(err);
    return code;
}

static int hr_ok(HRESULT hr, const char *what) {
    if (SUCCEEDED(hr)) return 1;
    fprintf(stderr, "fs_host: %s failed (0x%08lx)\n", what, (unsigned long)hr);
    return 0;
}

// ---------------------------------------------------------------- matrices

// 4x4 inverse of the flat array; the output has the input's layout.
static int mat_invert(float *out, const float *m) {
    float inv[16];
    inv[0] = m[5]*m[10]*m[15]-m[5]*m[11]*m[14]-m[9]*m[6]*m[15]+m[9]*m[7]*m[14]+m[13]*m[6]*m[11]-m[13]*m[7]*m[10];
    inv[4] = -m[4]*m[10]*m[15]+m[4]*m[11]*m[14]+m[8]*m[6]*m[15]-m[8]*m[7]*m[14]-m[12]*m[6]*m[11]+m[12]*m[7]*m[10];
    inv[8] = m[4]*m[9]*m[15]-m[4]*m[11]*m[13]-m[8]*m[5]*m[15]+m[8]*m[7]*m[13]+m[12]*m[5]*m[11]-m[12]*m[7]*m[9];
    inv[12] = -m[4]*m[9]*m[14]+m[4]*m[10]*m[13]+m[8]*m[5]*m[14]-m[8]*m[6]*m[13]-m[12]*m[5]*m[10]+m[12]*m[6]*m[9];
    inv[1] = -m[1]*m[10]*m[15]+m[1]*m[11]*m[14]+m[9]*m[2]*m[15]-m[9]*m[3]*m[14]-m[13]*m[2]*m[11]+m[13]*m[3]*m[10];
    inv[5] = m[0]*m[10]*m[15]-m[0]*m[11]*m[14]-m[8]*m[2]*m[15]+m[8]*m[3]*m[14]+m[12]*m[2]*m[11]-m[12]*m[3]*m[10];
    inv[9] = -m[0]*m[9]*m[15]+m[0]*m[11]*m[13]+m[8]*m[1]*m[15]-m[8]*m[3]*m[13]-m[12]*m[1]*m[11]+m[12]*m[3]*m[9];
    inv[13] = m[0]*m[9]*m[14]-m[0]*m[10]*m[13]-m[8]*m[1]*m[14]+m[8]*m[2]*m[13]+m[12]*m[1]*m[10]-m[12]*m[2]*m[9];
    inv[2] = m[1]*m[6]*m[15]-m[1]*m[7]*m[14]-m[5]*m[2]*m[15]+m[5]*m[3]*m[14]+m[13]*m[2]*m[7]-m[13]*m[3]*m[6];
    inv[6] = -m[0]*m[6]*m[15]+m[0]*m[7]*m[14]+m[4]*m[2]*m[15]-m[4]*m[3]*m[14]-m[12]*m[2]*m[7]+m[12]*m[3]*m[6];
    inv[10] = m[0]*m[5]*m[15]-m[0]*m[7]*m[13]-m[4]*m[1]*m[15]+m[4]*m[3]*m[13]+m[12]*m[1]*m[7]-m[12]*m[3]*m[5];
    inv[14] = -m[0]*m[5]*m[14]+m[0]*m[6]*m[13]+m[4]*m[1]*m[14]-m[4]*m[2]*m[13]-m[12]*m[1]*m[6]+m[12]*m[2]*m[5];
    inv[3] = -m[1]*m[6]*m[11]+m[1]*m[7]*m[10]+m[5]*m[2]*m[11]-m[5]*m[3]*m[10]-m[9]*m[2]*m[7]+m[9]*m[3]*m[6];
    inv[7] = m[0]*m[6]*m[11]-m[0]*m[7]*m[10]-m[4]*m[2]*m[11]+m[4]*m[3]*m[10]+m[8]*m[2]*m[7]-m[8]*m[3]*m[6];
    inv[11] = -m[0]*m[5]*m[11]+m[0]*m[7]*m[9]+m[4]*m[1]*m[11]-m[4]*m[3]*m[9]-m[8]*m[1]*m[7]+m[8]*m[3]*m[5];
    inv[15] = m[0]*m[5]*m[10]-m[0]*m[6]*m[9]-m[4]*m[1]*m[10]+m[4]*m[2]*m[9]+m[8]*m[1]*m[6]-m[8]*m[2]*m[5];
    float det = m[0]*inv[0]+m[1]*inv[4]+m[2]*inv[8]+m[3]*inv[12];
    if (fabsf(det) < 1e-20f) return 0;
    for (int i = 0; i < 16; i++) out[i] = inv[i] / det;
    return 1;
}

// ---------------------------------------------------------------- pictures and the font

// A 2D or sky picture: RGBA bytes, width x height, rows top to bottom.
static int make_srv(const uint8_t *px, size_t n, int w, int h, ID3D11ShaderResourceView **out) {
    if (w <= 0 || h <= 0 || n < (size_t)w * (size_t)h * 4) {
        fprintf(stderr, "fs_host: picture %dx%d needs %zu bytes, got %zu\n", w, h, (size_t)w * (size_t)h * 4, n);
        return 0;
    }
    D3D11_TEXTURE2D_DESC td;
    memset(&td, 0, sizeof td);
    td.Width = (UINT)w; td.Height = (UINT)h; td.MipLevels = 1; td.ArraySize = 1;
    td.Format = DXGI_FORMAT_R8G8B8A8_UNORM; td.SampleDesc.Count = 1;
    td.Usage = D3D11_USAGE_IMMUTABLE; td.BindFlags = D3D11_BIND_SHADER_RESOURCE;
    D3D11_SUBRESOURCE_DATA sd = { px, (UINT)w * 4, 0 };
    ID3D11Texture2D *t = NULL;
    if (!hr_ok(ID3D11Device_CreateTexture2D(g_dev, &td, &sd, &t), "picture texture")) return 0;
    HRESULT hr = ID3D11Device_CreateShaderResourceView(g_dev, (ID3D11Resource *)t, NULL, out);
    SAFE_RELEASE(t);
    return hr_ok(hr, "picture view");
}

// Draws the glyphs of Latin-1 with GDI at start; alpha is the coverage.
static int make_font(void) {
    BITMAPINFO bi;
    memset(&bi, 0, sizeof bi);
    bi.bmiHeader.biSize = sizeof(BITMAPINFOHEADER);
    bi.bmiHeader.biWidth = FONT_W; bi.bmiHeader.biHeight = -FONT_H;
    bi.bmiHeader.biPlanes = 1; bi.bmiHeader.biBitCount = 32;
    uint32_t *bits = NULL;
    HDC dc = CreateCompatibleDC(NULL);
    if (!dc) return 0;
    HBITMAP bm = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, (void **)&bits, NULL, 0);
    HFONT font = CreateFontA(-FONT_PX, 0, 0, 0, FW_SEMIBOLD, 0, 0, 0, ANSI_CHARSET, OUT_TT_PRECIS, 0, ANTIALIASED_QUALITY, 0, "Segoe UI");
    if (!bm || !bits || !font) {
        fprintf(stderr, "fs_host: font atlas\n");
        if (font) DeleteObject(font);
        if (bm) DeleteObject(bm);
        DeleteDC(dc);
        return 0;
    }
    SelectObject(dc, bm); SelectObject(dc, font);
    SetBkMode(dc, TRANSPARENT); SetTextColor(dc, RGB(255, 255, 255));
    int x = 8, y = 0, row = FONT_PX + 16;
    for (int c = 32; c < 256; c++) {
        wchar_t w = (wchar_t)c; SIZE sz;
        GetTextExtentPoint32W(dc, &w, 1, &sz);
        if (x + sz.cx + 4 >= FONT_W) { x = 2; y += row; }
        TextOutW(dc, x, y, &w, 1);
        g_glyph[c].u0 = (float)x / FONT_W; g_glyph[c].v0 = (float)y / FONT_H;
        g_glyph[c].u1 = (float)(x + sz.cx) / FONT_W; g_glyph[c].v1 = (float)(y + sz.cy) / FONT_H;
        g_glyph[c].adv = (float)sz.cx;
        x += sz.cx + 4;
    }
    GdiFlush();
    for (int i = 0; i < FONT_W * FONT_H; i++) bits[i] = ((bits[i] & 0xFF) << 24) | 0x00FFFFFF;
    // A solid texel in the bottom right corner: flat rectangles sample it.
    for (int yy = FONT_H - 6; yy < FONT_H; yy++) for (int xx = FONT_W - 6; xx < FONT_W; xx++) bits[yy * FONT_W + xx] = 0xFFFFFFFF;
    g_white_u = (FONT_W - 3.0f) / FONT_W; g_white_v = (FONT_H - 3.0f) / FONT_H;
    D3D11_TEXTURE2D_DESC td;
    memset(&td, 0, sizeof td);
    td.Width = FONT_W; td.Height = FONT_H; td.MipLevels = 1; td.ArraySize = 1;
    td.Format = DXGI_FORMAT_B8G8R8A8_UNORM; td.SampleDesc.Count = 1;
    td.Usage = D3D11_USAGE_IMMUTABLE; td.BindFlags = D3D11_BIND_SHADER_RESOURCE;
    D3D11_SUBRESOURCE_DATA sd = { bits, FONT_W * 4, 0 };
    ID3D11Texture2D *tex = NULL;
    HRESULT hr = ID3D11Device_CreateTexture2D(g_dev, &td, &sd, &tex);
    if (SUCCEEDED(hr)) {
        hr = ID3D11Device_CreateShaderResourceView(g_dev, (ID3D11Resource *)tex, NULL, &g_font_srv);
        SAFE_RELEASE(tex);
    }
    DeleteObject(font); DeleteObject(bm); DeleteDC(dc);
    return hr_ok(hr, "font texture");
}

// ---------------------------------------------------------------- window

static void set_capture(int on) {
    if (on == g_captured) return;
    g_captured = on;
    if (on) {
        RECT r; GetClientRect(g_hwnd, &r);
        MapWindowPoints(g_hwnd, NULL, (POINT *)&r, 2);
        ClipCursor(&r); while (ShowCursor(FALSE) >= 0) {}
        SetCursorPos((r.left + r.right) / 2, (r.top + r.bottom) / 2);
    } else {
        ClipCursor(NULL); while (ShowCursor(TRUE) < 0) {}
    }
}

static LRESULT CALLBACK wndproc(HWND h, UINT msg, WPARAM wp, LPARAM lp) {
    switch (msg) {
    case WM_CLOSE: case WM_DESTROY: g_open = 0; return 0;
    case WM_KEYDOWN: case WM_SYSKEYDOWN:
        if (!(lp & (1 << 30))) g_key_edge[wp & 255] = 1;
        g_key[wp & 255] = 1;
        if (msg == WM_SYSKEYDOWN && wp == VK_F4) g_open = 0;
        return 0;
    case WM_KEYUP: case WM_SYSKEYUP: g_key[wp & 255] = 0; return 0;
    case WM_LBUTTONDOWN: g_mouse[0] = 1; g_mouse_edge[0] = 1; SetCapture(h); return 0;
    case WM_LBUTTONUP: g_mouse[0] = 0; ReleaseCapture(); return 0;
    case WM_RBUTTONDOWN: g_mouse[1] = 1; g_mouse_edge[1] = 1; return 0;
    case WM_RBUTTONUP: g_mouse[1] = 0; return 0;
    case WM_MBUTTONDOWN: g_mouse[2] = 1; g_mouse_edge[2] = 1; return 0;
    case WM_MBUTTONUP: g_mouse[2] = 0; return 0;
    case WM_MOUSEMOVE: g_mx = GET_X_LPARAM(lp); g_my = GET_Y_LPARAM(lp); return 0;
    case WM_KILLFOCUS:
        g_focus = 0; memset(g_key, 0, sizeof g_key); memset(g_mouse, 0, sizeof g_mouse); set_capture(0);
        return 0;
    case WM_SETFOCUS: g_focus = 1; return 0;
    case WM_INPUT: {
        RAWINPUT ri; UINT sz = sizeof ri;
        if (GetRawInputData((HRAWINPUT)lp, RID_INPUT, &ri, &sz, sizeof(RAWINPUTHEADER)) != (UINT)-1
            && ri.header.dwType == RIM_TYPEMOUSE && !(ri.data.mouse.usFlags & MOUSE_MOVE_ABSOLUTE)) {
            g_dx += ri.data.mouse.lLastX; g_dy += ri.data.mouse.lLastY;
        }
        break;
    }
    }
    return DefWindowProcW(h, msg, wp, lp);
}

// ---------------------------------------------------------------- targets, pipeline

static void free_targets(void) {
    SAFE_RELEASE(g_rtv); SAFE_RELEASE(g_msaa_rtv); SAFE_RELEASE(g_msaa);
    SAFE_RELEASE(g_dsv); SAFE_RELEASE(g_depth);
}

static int make_targets(void) {
    ID3D11Texture2D *back = NULL;
    if (!hr_ok(IDXGISwapChain_GetBuffer(g_swap, 0, &IID_ID3D11Texture2D, (void **)&back), "back buffer")) return 0;
    HRESULT hr = ID3D11Device_CreateRenderTargetView(g_dev, (ID3D11Resource *)back, NULL, &g_rtv);
    SAFE_RELEASE(back);
    if (!hr_ok(hr, "back buffer view")) return 0;
    D3D11_TEXTURE2D_DESC td;
    memset(&td, 0, sizeof td);
    td.Width = (UINT)g_width; td.Height = (UINT)g_height; td.MipLevels = 1; td.ArraySize = 1;
    td.Format = DXGI_FORMAT_R8G8B8A8_UNORM; td.SampleDesc.Count = g_samples;
    td.Usage = D3D11_USAGE_DEFAULT; td.BindFlags = D3D11_BIND_RENDER_TARGET;
    if (!hr_ok(ID3D11Device_CreateTexture2D(g_dev, &td, NULL, &g_msaa), "scene target")) return 0;
    if (!hr_ok(ID3D11Device_CreateRenderTargetView(g_dev, (ID3D11Resource *)g_msaa, NULL, &g_msaa_rtv), "scene view")) return 0;
    td.Format = DXGI_FORMAT_D32_FLOAT; td.BindFlags = D3D11_BIND_DEPTH_STENCIL;
    if (!hr_ok(ID3D11Device_CreateTexture2D(g_dev, &td, NULL, &g_depth), "depth target")) return 0;
    return hr_ok(ID3D11Device_CreateDepthStencilView(g_dev, (ID3D11Resource *)g_depth, NULL, &g_dsv), "depth view");
}

static int make_pipeline(void) {
    ID3DBlob *vs = compile("vs_scene", "vs_5_0"), *vsk = compile("vs_sky", "vs_5_0"), *vs2 = compile("vs_2d", "vs_5_0");
    ID3DBlob *ps = compile("ps_scene", "ps_5_0"), *psk = compile("ps_sky", "ps_5_0"), *ps2 = compile("ps_2d", "ps_5_0");
    int ok = vs && vsk && vs2 && ps && psk && ps2;
    if (ok) {
        ok = hr_ok(ID3D11Device_CreateVertexShader(g_dev, ID3D10Blob_GetBufferPointer(vs), ID3D10Blob_GetBufferSize(vs), NULL, &g_vs_scene), "scene vertex shader")
          && hr_ok(ID3D11Device_CreateVertexShader(g_dev, ID3D10Blob_GetBufferPointer(vsk), ID3D10Blob_GetBufferSize(vsk), NULL, &g_vs_sky), "sky vertex shader")
          && hr_ok(ID3D11Device_CreateVertexShader(g_dev, ID3D10Blob_GetBufferPointer(vs2), ID3D10Blob_GetBufferSize(vs2), NULL, &g_vs_2d), "2D vertex shader")
          && hr_ok(ID3D11Device_CreatePixelShader(g_dev, ID3D10Blob_GetBufferPointer(ps), ID3D10Blob_GetBufferSize(ps), NULL, &g_ps_scene), "scene pixel shader")
          && hr_ok(ID3D11Device_CreatePixelShader(g_dev, ID3D10Blob_GetBufferPointer(psk), ID3D10Blob_GetBufferSize(psk), NULL, &g_ps_sky), "sky pixel shader")
          && hr_ok(ID3D11Device_CreatePixelShader(g_dev, ID3D10Blob_GetBufferPointer(ps2), ID3D10Blob_GetBufferSize(ps2), NULL, &g_ps_2d), "2D pixel shader");
    }
    if (ok) {
        D3D11_INPUT_ELEMENT_DESC el[] = {
            { "POSITION", 0, DXGI_FORMAT_R32G32B32_FLOAT, 0, 0, D3D11_INPUT_PER_VERTEX_DATA, 0 },
            { "COLOR", 0, DXGI_FORMAT_R32_UINT, 0, 12, D3D11_INPUT_PER_VERTEX_DATA, 0 },
            { "COLOR", 1, DXGI_FORMAT_R32_UINT, 0, 16, D3D11_INPUT_PER_VERTEX_DATA, 0 },
        };
        D3D11_INPUT_ELEMENT_DESC el2[] = {
            { "POSITION", 0, DXGI_FORMAT_R32G32_FLOAT, 0, 0, D3D11_INPUT_PER_VERTEX_DATA, 0 },
            { "TEXCOORD", 0, DXGI_FORMAT_R32G32_FLOAT, 0, 8, D3D11_INPUT_PER_VERTEX_DATA, 0 },
            { "COLOR", 0, DXGI_FORMAT_R32_UINT, 0, 16, D3D11_INPUT_PER_VERTEX_DATA, 0 },
            { "TEXCOORD", 1, DXGI_FORMAT_R32_UINT, 0, 20, D3D11_INPUT_PER_VERTEX_DATA, 0 },
        };
        ok = hr_ok(ID3D11Device_CreateInputLayout(g_dev, el, 3, ID3D10Blob_GetBufferPointer(vs), ID3D10Blob_GetBufferSize(vs), &g_il_scene), "scene input layout")
          && hr_ok(ID3D11Device_CreateInputLayout(g_dev, el2, 4, ID3D10Blob_GetBufferPointer(vs2), ID3D10Blob_GetBufferSize(vs2), &g_il_2d), "2D input layout");
    }
    SAFE_RELEASE(vs); SAFE_RELEASE(vsk); SAFE_RELEASE(vs2);
    SAFE_RELEASE(ps); SAFE_RELEASE(psk); SAFE_RELEASE(ps2);
    if (!ok) return 0;

    D3D11_BUFFER_DESC bd;
    memset(&bd, 0, sizeof bd);
    bd.ByteWidth = sizeof(FrameCB); bd.Usage = D3D11_USAGE_DYNAMIC;
    bd.BindFlags = D3D11_BIND_CONSTANT_BUFFER; bd.CPUAccessFlags = D3D11_CPU_ACCESS_WRITE;
    if (!hr_ok(ID3D11Device_CreateBuffer(g_dev, &bd, NULL, &g_cb), "constant buffer")) return 0;

    D3D11_RASTERIZER_DESC rd;
    memset(&rd, 0, sizeof rd);
    rd.FillMode = D3D11_FILL_SOLID; rd.CullMode = D3D11_CULL_NONE; rd.DepthClipEnable = TRUE; rd.MultisampleEnable = g_samples > 1;
    if (!hr_ok(ID3D11Device_CreateRasterizerState(g_dev, &rd, &g_rs_nocull), "rasterizer state")) return 0;

    D3D11_DEPTH_STENCIL_DESC dd;
    memset(&dd, 0, sizeof dd);
    dd.DepthEnable = TRUE; dd.DepthWriteMask = D3D11_DEPTH_WRITE_MASK_ALL; dd.DepthFunc = D3D11_COMPARISON_LESS;
    if (!hr_ok(ID3D11Device_CreateDepthStencilState(g_dev, &dd, &g_ds_on), "depth state")) return 0;
    dd.DepthEnable = FALSE;
    if (!hr_ok(ID3D11Device_CreateDepthStencilState(g_dev, &dd, &g_ds_off), "depth-off state")) return 0;

    D3D11_BLEND_DESC bl;
    memset(&bl, 0, sizeof bl);
    bl.RenderTarget[0].RenderTargetWriteMask = D3D11_COLOR_WRITE_ENABLE_ALL;
    if (!hr_ok(ID3D11Device_CreateBlendState(g_dev, &bl, &g_bs_none), "blend state")) return 0;
    bl.RenderTarget[0].BlendEnable = TRUE;
    bl.RenderTarget[0].SrcBlend = D3D11_BLEND_SRC_ALPHA; bl.RenderTarget[0].DestBlend = D3D11_BLEND_INV_SRC_ALPHA;
    bl.RenderTarget[0].BlendOp = D3D11_BLEND_OP_ADD;
    bl.RenderTarget[0].SrcBlendAlpha = D3D11_BLEND_ONE; bl.RenderTarget[0].DestBlendAlpha = D3D11_BLEND_INV_SRC_ALPHA;
    bl.RenderTarget[0].BlendOpAlpha = D3D11_BLEND_OP_ADD;
    if (!hr_ok(ID3D11Device_CreateBlendState(g_dev, &bl, &g_bs_alpha), "alpha blend state")) return 0;

    D3D11_SAMPLER_DESC sd;
    memset(&sd, 0, sizeof sd);
    sd.Filter = D3D11_FILTER_MIN_MAG_MIP_POINT;
    sd.AddressU = sd.AddressV = sd.AddressW = D3D11_TEXTURE_ADDRESS_CLAMP; sd.MaxLOD = D3D11_FLOAT32_MAX;
    if (!hr_ok(ID3D11Device_CreateSamplerState(g_dev, &sd, &g_smp_point), "point sampler")) return 0;
    sd.Filter = D3D11_FILTER_MIN_MAG_MIP_LINEAR;
    return hr_ok(ID3D11Device_CreateSamplerState(g_dev, &sd, &g_smp_linear), "linear sampler");
}

static void teardown(void) {
    if (g_ctx) ID3D11DeviceContext_ClearState(g_ctx);
    set_capture(0);
    SAFE_RELEASE(g_sky_srv); SAFE_RELEASE(g_border_srv); SAFE_RELEASE(g_font_srv);
    SAFE_RELEASE(g_vs_scene); SAFE_RELEASE(g_vs_sky); SAFE_RELEASE(g_vs_2d);
    SAFE_RELEASE(g_ps_scene); SAFE_RELEASE(g_ps_sky); SAFE_RELEASE(g_ps_2d);
    SAFE_RELEASE(g_il_scene); SAFE_RELEASE(g_il_2d);
    SAFE_RELEASE(g_cb); SAFE_RELEASE(g_vb_scene); SAFE_RELEASE(g_vb_extra); SAFE_RELEASE(g_vb_2d);
    SAFE_RELEASE(g_rs_nocull); SAFE_RELEASE(g_ds_on); SAFE_RELEASE(g_ds_off);
    SAFE_RELEASE(g_bs_none); SAFE_RELEASE(g_bs_alpha); SAFE_RELEASE(g_smp_point); SAFE_RELEASE(g_smp_linear);
    free_targets();
    SAFE_RELEASE(g_swap); SAFE_RELEASE(g_ctx); SAFE_RELEASE(g_dev);
    if (g_hwnd) { DestroyWindow(g_hwnd); g_hwnd = NULL; }
    if (g_class_registered) { UnregisterClassW(CLASS_NAME, GetModuleHandleW(NULL)); g_class_registered = 0; }
    free(g_extra); g_extra = NULL; g_nextra = g_capextra = 0;
    free(g_v2); g_v2 = NULL; g_n2 = g_cap2 = 0;
    g_scene_count = g_extra_cap = g_2d_cap = 0;
    g_open = 0; g_in_frame = 0; g_captured = 0; g_shot[0] = 0;
}

// flags: 1 = hidden window (tests, screenshots), 2 = no vsync. Returns 1 on success.
int32_t fs_open(int32_t width, int32_t height, const uint8_t *title, size_t n, int32_t flags) {
    if (g_hwnd || width <= 0 || height <= 0) { fprintf(stderr, "fs_host: window already open or bad size\n"); return 0; }
    SetProcessDPIAware();
    g_width = width; g_height = height;
    g_hidden = flags & 1;
    g_vsync = !(flags & 2) && !g_hidden;
    g_open = 0; g_focus = 1;
    memset(g_key, 0, sizeof g_key); memset(g_key_edge, 0, sizeof g_key_edge);
    memset(g_mouse, 0, sizeof g_mouse); memset(g_mouse_edge, 0, sizeof g_mouse_edge);
    g_dx = g_dy = 0;

    WNDCLASSW wc;
    memset(&wc, 0, sizeof wc);
    wc.lpfnWndProc = wndproc; wc.hInstance = GetModuleHandleW(NULL); wc.lpszClassName = CLASS_NAME;
    wc.hCursor = LoadCursorW(NULL, (LPCWSTR)IDC_ARROW);
    wc.hIcon = LoadIconW(NULL, (LPCWSTR)IDI_APPLICATION);
    if (!RegisterClassW(&wc)) {
        if (GetLastError() != ERROR_CLASS_ALREADY_EXISTS) { fprintf(stderr, "fs_host: window class\n"); return 0; }
    } else g_class_registered = 1;

    wchar_t wtitle[256];
    memset(wtitle, 0, sizeof wtitle);
    MultiByteToWideChar(CP_UTF8, 0, (const char *)title, (int)n, wtitle, 255);
    RECT r = { 0, 0, width, height };
    DWORD style = WS_OVERLAPPEDWINDOW;
    AdjustWindowRect(&r, style, FALSE);
    // No WS_VISIBLE: a hidden window is never shown.
    g_hwnd = CreateWindowExW(0, CLASS_NAME, wtitle, style, CW_USEDEFAULT, CW_USEDEFAULT,
                             r.right - r.left, r.bottom - r.top, NULL, NULL, wc.hInstance, NULL);
    if (!g_hwnd) { fprintf(stderr, "fs_host: CreateWindow failed\n"); teardown(); return 0; }

    DXGI_SWAP_CHAIN_DESC sc;
    memset(&sc, 0, sizeof sc);
    sc.BufferCount = 2;
    sc.BufferDesc.Width = width; sc.BufferDesc.Height = height; sc.BufferDesc.Format = DXGI_FORMAT_R8G8B8A8_UNORM;
    sc.BufferUsage = DXGI_USAGE_RENDER_TARGET_OUTPUT;
    sc.OutputWindow = g_hwnd; sc.SampleDesc.Count = 1; sc.Windowed = TRUE; sc.SwapEffect = DXGI_SWAP_EFFECT_DISCARD;
    D3D_FEATURE_LEVEL want = D3D_FEATURE_LEVEL_11_0;
    HRESULT hr = D3D11CreateDeviceAndSwapChain(NULL, D3D_DRIVER_TYPE_HARDWARE, NULL, 0, &want, 1, D3D11_SDK_VERSION,
                                               &sc, &g_swap, &g_dev, NULL, &g_ctx);
    if (FAILED(hr)) {
        // No GPU (or no driver): the software rasteriser of Windows.
        SAFE_RELEASE(g_swap); SAFE_RELEASE(g_ctx); SAFE_RELEASE(g_dev);
        hr = D3D11CreateDeviceAndSwapChain(NULL, D3D_DRIVER_TYPE_WARP, NULL, 0, &want, 1, D3D11_SDK_VERSION,
                                           &sc, &g_swap, &g_dev, NULL, &g_ctx);
    }
    if (!hr_ok(hr, "Direct3D 11 device")) { teardown(); return 0; }

    UINT quality = 0;
    if (FAILED(ID3D11Device_CheckMultisampleQualityLevels(g_dev, DXGI_FORMAT_R8G8B8A8_UNORM, 4, &quality)) || quality == 0)
        g_samples = 1;
    else
        g_samples = 4;

    if (!make_targets() || !make_pipeline() || !make_font()) { teardown(); return 0; }

    if (!g_hidden) {
        ShowWindow(g_hwnd, SW_SHOW);
        SetForegroundWindow(g_hwnd);
    }
    RAWINPUTDEVICE rid = { 1, 2, 0, g_hwnd };
    RegisterRawInputDevices(&rid, 1, sizeof rid);
    QueryPerformanceFrequency(&g_qpf); QueryPerformanceCounter(&g_qpc0);
    g_open = 1;
    return 1;
}

void fs_close(void) { teardown(); }

// Handles window messages. Returns 0 once the window has been closed.
int32_t fs_pump(void) {
    memset(g_key_edge, 0, sizeof g_key_edge);
    memset(g_mouse_edge, 0, sizeof g_mouse_edge);
    g_dx = g_dy = 0;
    MSG m;
    while (PeekMessageW(&m, NULL, 0, 0, PM_REMOVE)) { TranslateMessage(&m); DispatchMessageW(&m); }
    if (!g_hwnd) return 0;
    if (g_captured && g_focus) {
        RECT r; GetClientRect(g_hwnd, &r); MapWindowPoints(g_hwnd, NULL, (POINT *)&r, 2);
        SetCursorPos((r.left + r.right) / 2, (r.top + r.bottom) / 2);
    }
    RECT c; GetClientRect(g_hwnd, &c);
    int w = c.right - c.left, h = c.bottom - c.top;
    if (w > 0 && h > 0 && (w != g_width || h != g_height) && !IsIconic(g_hwnd)) {
        g_width = w; g_height = h;
        ID3D11DeviceContext_OMSetRenderTargets(g_ctx, 0, NULL, NULL);
        free_targets();
        if (hr_ok(IDXGISwapChain_ResizeBuffers(g_swap, 0, w, h, DXGI_FORMAT_UNKNOWN, 0), "resize"))
            make_targets();
    }
    return g_open;
}

int32_t fs_key_down(int32_t vk) { return g_key[vk & 255]; }
int32_t fs_key_pressed(int32_t vk) { return g_key_edge[vk & 255]; }
int32_t fs_mouse_pressed(int32_t b) { return b >= 0 && b < 5 ? g_mouse_edge[b] : 0; }
int32_t fs_mouse_dx(void) { return g_dx; }
int32_t fs_mouse_dy(void) { return g_dy; }
void fs_mouse_capture(int32_t on) { set_capture(on && g_focus && !g_hidden && g_hwnd != NULL); }
int32_t fs_mouse_captured(void) { return g_captured; }
int32_t fs_width(void) { return g_width; }
int32_t fs_height(void) { return g_height; }

uint64_t fs_time_us(void) {
    LARGE_INTEGER now;
    if (!g_qpf.QuadPart) return 0;
    QueryPerformanceCounter(&now);
    uint64_t d = (uint64_t)(now.QuadPart - g_qpc0.QuadPart), f = (uint64_t)g_qpf.QuadPart;
    return (d / f) * 1000000u + (d % f) * 1000000u / f;
}

// ---------------------------------------------------------------- 3D

// Copies the triangles into a buffer that can hold `n` vertices.
static int fill_dynamic(ID3D11Buffer **buf, UINT *cap, const void *data, size_t n, size_t stride) {
    if (n > *cap) {
        UINT want = (UINT)(n > 2 * (size_t)*cap ? n : 2 * (size_t)*cap);
        SAFE_RELEASE(*buf);
        D3D11_BUFFER_DESC bd;
        memset(&bd, 0, sizeof bd);
        bd.ByteWidth = want * (UINT)stride; bd.Usage = D3D11_USAGE_DYNAMIC;
        bd.BindFlags = D3D11_BIND_VERTEX_BUFFER; bd.CPUAccessFlags = D3D11_CPU_ACCESS_WRITE;
        if (!hr_ok(ID3D11Device_CreateBuffer(g_dev, &bd, NULL, buf), "vertex buffer")) { *cap = 0; return 0; }
        *cap = want;
    }
    D3D11_MAPPED_SUBRESOURCE ms;
    if (!hr_ok(ID3D11DeviceContext_Map(g_ctx, (ID3D11Resource *)*buf, 0, D3D11_MAP_WRITE_DISCARD, 0, &ms), "map vertices")) return 0;
    memcpy(ms.pData, data, n * stride);
    ID3D11DeviceContext_Unmap(g_ctx, (ID3D11Resource *)*buf, 0);
    return 1;
}

// The scene: triangles kept until the next call.
void fs_scene(const Vertex *v, size_t n) {
    if (!g_dev) return;
    SAFE_RELEASE(g_vb_scene);
    g_scene_count = 0;
    if (n == 0) return;
    D3D11_BUFFER_DESC bd;
    memset(&bd, 0, sizeof bd);
    bd.ByteWidth = (UINT)(n * sizeof(Vertex)); bd.Usage = D3D11_USAGE_IMMUTABLE; bd.BindFlags = D3D11_BIND_VERTEX_BUFFER;
    D3D11_SUBRESOURCE_DATA sd = { v, 0, 0 };
    if (!hr_ok(ID3D11Device_CreateBuffer(g_dev, &bd, &sd, &g_vb_scene), "scene vertices")) return;
    g_scene_count = (UINT)n;
}

// Triangles for this frame only: drawn over the scene, dropped at the end of the frame.
void fs_extra(const Vertex *v, size_t n) {
    if (g_nextra + n > g_capextra) {
        size_t want = g_nextra + n > 2 * g_capextra ? g_nextra + n : 2 * g_capextra;
        Vertex *p = realloc(g_extra, want * sizeof(Vertex));
        if (!p) { fprintf(stderr, "fs_host: out of memory\n"); return; }
        g_extra = p; g_capextra = want;
    }
    memcpy(g_extra + g_nextra, v, n * sizeof(Vertex));
    g_nextra += n;
}

// Starts a frame: the backdrop clears the picture. `matrix` maps world to clip, row by row.
void fs_begin(const float *m, size_t n, uint32_t backdrop) {
    if (!g_ctx || n != 16) { fprintf(stderr, "fs_host: fs_begin needs 16 matrix numbers\n"); return; }
    memcpy(g_matrix, m, sizeof g_matrix);
    if (!mat_invert(g_inv, g_matrix)) {
        memset(g_inv, 0, sizeof g_inv);
        g_inv[0] = g_inv[5] = g_inv[10] = g_inv[15] = 1.0f;
    }
    float c[4] = { (backdrop & 255) / 255.0f, ((backdrop >> 8) & 255) / 255.0f, ((backdrop >> 16) & 255) / 255.0f, (backdrop >> 24) / 255.0f };
    ID3D11DeviceContext_ClearRenderTargetView(g_ctx, g_msaa_rtv, c);
    ID3D11DeviceContext_ClearDepthStencilView(g_ctx, g_dsv, D3D11_CLEAR_DEPTH, 1.0f, 0);
    g_in_frame = 1;
}

// Sky behind everything: the picture stands on each of four walls round the eye, column 0 at
// the wall's negative end, from the horizon up to 0.1 of the wall's distance (spawn_skybox).
// Clear pixels show the backdrop. Empty = none.
void fs_sky(const uint8_t *rgba, size_t n, int32_t w, int32_t h) {
    SAFE_RELEASE(g_sky_srv);
    if (n == 0 || !g_dev) return;
    make_srv(rgba, n, w, h, &g_sky_srv);
}

// The border art, stretched over the window by fs_border.
void fs_border_art(const uint8_t *rgba, size_t n, int32_t w, int32_t h) {
    SAFE_RELEASE(g_border_srv);
    if (n == 0 || !g_dev) return;
    make_srv(rgba, n, w, h, &g_border_srv);
}

// ---------------------------------------------------------------- 2D overlay (pixels, origin top left, colour 0xAABBGGRR)

static void push2(float x, float y, float u, float v, uint32_t c, uint32_t tex) {
    if (g_n2 == g_cap2) {
        size_t want = g_cap2 ? g_cap2 * 2 : 4096;
        Vert2 *p = realloc(g_v2, want * sizeof(Vert2));
        if (!p) { fprintf(stderr, "fs_host: out of memory\n"); return; }
        g_v2 = p; g_cap2 = want;
    }
    Vert2 *p = &g_v2[g_n2++];
    p->x = x / g_width * 2.0f - 1.0f; p->y = 1.0f - y / g_height * 2.0f;
    p->u = u; p->v = v; p->colour = c; p->tex = tex;
}

static void push_quad(float x, float y, float w, float h, float u0, float v0, float u1, float v1, uint32_t c, uint32_t tex) {
    push2(x, y, u0, v0, c, tex); push2(x + w, y, u1, v0, c, tex); push2(x + w, y + h, u1, v1, c, tex);
    push2(x, y, u0, v0, c, tex); push2(x + w, y + h, u1, v1, c, tex); push2(x, y + h, u0, v1, c, tex);
}

void fs_rect(float x, float y, float w, float h, uint32_t c) {
    push_quad(x, y, w, h, g_white_u, g_white_v, g_white_u, g_white_v, c, 0);
}

// The border art over the whole window, point sampled. Nothing without art.
void fs_border(void) {
    if (!g_border_srv) return;
    push_quad(0, 0, (float)g_width, (float)g_height, 0, 0, 1, 1, 0xFFFFFFFFu, 1);
}

static uint32_t next_cp(const uint8_t *s, size_t n, size_t *i) {
    uint8_t c = s[(*i)++];
    if (c < 0x80) return c;
    int more = c >= 0xF0 ? 3 : c >= 0xE0 ? 2 : 1;
    uint32_t cp = c & (0x3F >> more);
    while (more-- && *i < n) cp = (cp << 6) | (s[(*i)++] & 0x3F);
    return cp < 256 ? cp : '?';
}

float fs_text_width(const uint8_t *s, size_t n, float size) {
    float w = 0, k = size / (float)CELL_H;
    for (size_t i = 0; i < n;) { uint32_t c = next_cp(s, n, &i); if (c >= 32) w += g_glyph[c].adv * k; }
    return w;
}

// Size is the height of the line in pixels.
void fs_text(float x, float y, float size, uint32_t colour, const uint8_t *s, size_t n) {
    float k = size / (float)CELL_H;
    for (size_t i = 0; i < n;) {
        uint32_t c = next_cp(s, n, &i);
        if (c < 32) continue;
        float w = (g_glyph[c].u1 - g_glyph[c].u0) * FONT_W * k, h = (g_glyph[c].v1 - g_glyph[c].v0) * FONT_H * k;
        push_quad(x, y, w, h, g_glyph[c].u0, g_glyph[c].v0, g_glyph[c].u1, g_glyph[c].v1, colour, 0);
        x += g_glyph[c].adv * k;
    }
}

// ---------------------------------------------------------------- frame

// The next fs_end also writes the picture as a BMP file (24 bit).
void fs_screenshot(const uint8_t *path, size_t n) {
    if (n >= sizeof g_shot) return;
    memcpy(g_shot, path, n); g_shot[n] = 0;
}

static void write_shot(ID3D11Texture2D *back) {
    if (!g_shot[0]) return;
    ID3D11Texture2D *copy = NULL;
    D3D11_TEXTURE2D_DESC td;
    ID3D11Texture2D_GetDesc(back, &td);
    td.Usage = D3D11_USAGE_STAGING; td.BindFlags = 0; td.CPUAccessFlags = D3D11_CPU_ACCESS_READ; td.MiscFlags = 0;
    td.SampleDesc.Count = 1; td.SampleDesc.Quality = 0;
    if (!hr_ok(ID3D11Device_CreateTexture2D(g_dev, &td, NULL, &copy), "screenshot buffer")) { g_shot[0] = 0; return; }
    ID3D11DeviceContext_CopyResource(g_ctx, (ID3D11Resource *)copy, (ID3D11Resource *)back);
    D3D11_MAPPED_SUBRESOURCE map;
    if (SUCCEEDED(ID3D11DeviceContext_Map(g_ctx, (ID3D11Resource *)copy, 0, D3D11_MAP_READ, 0, &map))) {
        FILE *f = fopen(g_shot, "wb");
        if (f) {
            int w = (int)td.Width, h = (int)td.Height, row = (w * 3 + 3) & ~3;
            BITMAPFILEHEADER fh;
            BITMAPINFOHEADER ih;
            memset(&fh, 0, sizeof fh); memset(&ih, 0, sizeof ih);
            fh.bfType = 0x4D42; fh.bfSize = (DWORD)(54 + row * h); fh.bfOffBits = 54;
            ih.biSize = sizeof ih; ih.biWidth = w; ih.biHeight = h; ih.biPlanes = 1; ih.biBitCount = 24;
            fwrite(&fh, 14, 1, f); fwrite(&ih, 40, 1, f);
            uint8_t *line = calloc(1, (size_t)row);
            if (line) {
                for (int y = h - 1; y >= 0; y--) {
                    const uint8_t *s = (const uint8_t *)map.pData + (size_t)y * map.RowPitch;
                    for (int x = 0; x < w; x++) { line[x * 3] = s[x * 4 + 2]; line[x * 3 + 1] = s[x * 4 + 1]; line[x * 3 + 2] = s[x * 4]; }
                    fwrite(line, 1, (size_t)row, f);
                }
                free(line);
            }
            fclose(f);
        } else fprintf(stderr, "fs_host: cannot write %s\n", g_shot);
        ID3D11DeviceContext_Unmap(g_ctx, (ID3D11Resource *)copy, 0);
    }
    SAFE_RELEASE(copy);
    g_shot[0] = 0;
}

static void draw_list(ID3D11Buffer *vb, UINT count, UINT stride) {
    UINT offset = 0;
    ID3D11DeviceContext_IASetVertexBuffers(g_ctx, 0, 1, &vb, &stride, &offset);
    ID3D11DeviceContext_Draw(g_ctx, count, 0);
}

// Draws the sky, the scene and the extra triangles, resolves, then the 2D list in call order.
void fs_end(void) {
    if (!g_in_frame || !g_ctx) {
        g_n2 = 0; g_nextra = 0;
        return;
    }
    g_in_frame = 0;
    FrameCB cb;
    memcpy(cb.mvp, g_matrix, sizeof cb.mvp);
    memcpy(cb.inv, g_inv, sizeof cb.inv);
    D3D11_MAPPED_SUBRESOURCE ms;
    if (SUCCEEDED(ID3D11DeviceContext_Map(g_ctx, (ID3D11Resource *)g_cb, 0, D3D11_MAP_WRITE_DISCARD, 0, &ms))) {
        memcpy(ms.pData, &cb, sizeof cb);
        ID3D11DeviceContext_Unmap(g_ctx, (ID3D11Resource *)g_cb, 0);
    }
    ID3D11Buffer *cbs[1] = { g_cb };
    ID3D11DeviceContext_VSSetConstantBuffers(g_ctx, 0, 1, cbs);
    ID3D11DeviceContext_PSSetConstantBuffers(g_ctx, 0, 1, cbs);
    ID3D11SamplerState *smps[2] = { g_smp_point, g_smp_linear };
    ID3D11DeviceContext_PSSetSamplers(g_ctx, 0, 2, smps);
    ID3D11DeviceContext_IASetPrimitiveTopology(g_ctx, D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
    ID3D11DeviceContext_OMSetRenderTargets(g_ctx, 1, &g_msaa_rtv, g_dsv);
    ID3D11DeviceContext_RSSetState(g_ctx, g_rs_nocull);
    ID3D11DeviceContext_OMSetBlendState(g_ctx, g_bs_none, NULL, 0xFFFFFFFFu);
    D3D11_VIEWPORT vp = { 0, 0, (float)g_width, (float)g_height, 0, 1 };
    ID3D11DeviceContext_RSSetViewports(g_ctx, 1, &vp);

    // Sky first, depth off: the scene covers it.
    if (g_sky_srv) {
        ID3D11ShaderResourceView *srv[1] = { g_sky_srv };
        ID3D11DeviceContext_PSSetShaderResources(g_ctx, 0, 1, srv);
        ID3D11DeviceContext_OMSetDepthStencilState(g_ctx, g_ds_off, 0);
        ID3D11DeviceContext_IASetInputLayout(g_ctx, NULL);
        ID3D11DeviceContext_VSSetShader(g_ctx, g_vs_sky, NULL, 0);
        ID3D11DeviceContext_PSSetShader(g_ctx, g_ps_sky, NULL, 0);
        ID3D11DeviceContext_Draw(g_ctx, 3, 0);
        ID3D11ShaderResourceView *none[1] = { NULL };
        ID3D11DeviceContext_PSSetShaderResources(g_ctx, 0, 1, none);
    }

    // Scene and extra triangles with depth.
    ID3D11DeviceContext_OMSetDepthStencilState(g_ctx, g_ds_on, 0);
    ID3D11DeviceContext_IASetInputLayout(g_ctx, g_il_scene);
    ID3D11DeviceContext_VSSetShader(g_ctx, g_vs_scene, NULL, 0);
    ID3D11DeviceContext_PSSetShader(g_ctx, g_ps_scene, NULL, 0);
    if (g_scene_count) draw_list(g_vb_scene, g_scene_count, sizeof(Vertex));
    if (g_nextra && fill_dynamic(&g_vb_extra, &g_extra_cap, g_extra, g_nextra, sizeof(Vertex)))
        draw_list(g_vb_extra, (UINT)g_nextra, sizeof(Vertex));

    // Resolve into the back buffer.
    ID3D11Texture2D *back = NULL;
    if (SUCCEEDED(IDXGISwapChain_GetBuffer(g_swap, 0, &IID_ID3D11Texture2D, (void **)&back))) {
        if (g_samples > 1)
            ID3D11DeviceContext_ResolveSubresource(g_ctx, (ID3D11Resource *)back, 0, (ID3D11Resource *)g_msaa, 0, DXGI_FORMAT_R8G8B8A8_UNORM);
        else
            ID3D11DeviceContext_CopyResource(g_ctx, (ID3D11Resource *)back, (ID3D11Resource *)g_msaa);
    }

    // 2D over the picture, in the order of the calls.
    ID3D11DeviceContext_OMSetRenderTargets(g_ctx, 1, &g_rtv, NULL);
    ID3D11DeviceContext_OMSetDepthStencilState(g_ctx, g_ds_off, 0);
    ID3D11DeviceContext_OMSetBlendState(g_ctx, g_bs_alpha, NULL, 0xFFFFFFFFu);
    ID3D11DeviceContext_IASetInputLayout(g_ctx, g_il_2d);
    ID3D11DeviceContext_VSSetShader(g_ctx, g_vs_2d, NULL, 0);
    ID3D11DeviceContext_PSSetShader(g_ctx, g_ps_2d, NULL, 0);
    ID3D11ShaderResourceView *tex[3] = { NULL, g_border_srv, g_font_srv };
    ID3D11DeviceContext_PSSetShaderResources(g_ctx, 0, 3, tex);
    if (g_n2 && fill_dynamic(&g_vb_2d, &g_2d_cap, g_v2, g_n2, sizeof(Vert2)))
        draw_list(g_vb_2d, (UINT)g_n2, sizeof(Vert2));

    if (back) {
        write_shot(back);
        SAFE_RELEASE(back);
    }
    ID3D11ShaderResourceView *none3[3] = { NULL, NULL, NULL };
    ID3D11DeviceContext_PSSetShaderResources(g_ctx, 0, 3, none3);
    ID3D11DeviceContext_OMSetRenderTargets(g_ctx, 0, NULL, NULL);
    IDXGISwapChain_Present(g_swap, g_vsync ? 1 : 0, 0);
    g_n2 = 0;
    g_nextra = 0;
}
