// Everything but the ground of the small map is drawn with one texture and one call, straight with the device of the engine: hundreds of calls of the engine for
// single polygons would take several milliseconds.
#include <Windows.h>
#include <Union/Hook.h>
#include <ZenGin/zGothicAPI.h>
#include "Questie.h"
#include <vector>

namespace ENGINE {

static zCTexture* g_atlas = nullptr;
static float g_scale = 0;

// The same way as the engine makes its textures: a picture in memory first, then everything at once
zCTexture* MakeTexture(int size, int format, const std::function<void(unsigned char*)>& write) {
  zCTextureConvert* memory = zrenderer->CreateTextureConvert();
  zCTexture* texture = zrenderer->CreateTexture();
  if (!memory || !texture) return nullptr;
  zCTextureInfo info;
  info.texFormat = (zTRnd_TextureFormat)format;
  info.sizeX = info.refSizeX = size;
  info.sizeY = info.refSizeY = size;
  info.numMipMap = 1;
  // 2 = to write
  memory->Lock(2);
  bool fine = memory->SetTextureInfo(info) != 0;
  if (!fine) Log("!!! format or size refused, supported: %d", zrenderer->SupportsTextureFormat(info.texFormat));
  void* to = nullptr;
  int pitch = 0;
  fine = fine && memory->GetTextureBuffer(0, to, pitch) && to;
  if (!fine) Log("!!! no memory for the picture");
  if (fine) write((unsigned char*)to);
  memory->Unlock();
  // the engine must not look for a file with it, and it would wait for that file
  texture->cacheState = zRES_CACHED_IN;
  fine = fine && zCTextureExchange::CopyContents(memory, texture);
  delete memory;
  if (!fine) {
    static bool said = false;
    if (!said) Log("!!! the renderer does not take the picture");
    said = true;
    return nullptr;
  }
  return texture;
}

static zCTexture* MakeAtlas(QuestieCore* core) {
  const int size = (int)questie_atlas_size(core);
  zCTexture* texture = MakeTexture(size, zRND_TEX_FORMAT_DXT3, [&](unsigned char* to) { questie_atlas(core, to); });
  if (!texture) return nullptr;
  texture->hasAlpha = TRUE;
  questie_atlas_done(core);
  Log("atlas %d x %d for scale %.2f", size, size, questie_scale(core));
  return texture;
}

// GD3D11 leaves out lists of triangles, only its newest versions take them. It says who it is by the functions it has for plugins
static bool OnlyFans() {
  static const bool only = [] {
    HMODULE m = GetModuleHandleA("ddraw.dll");
    const bool gd = (m && GetProcAddress(m, "GDX_SetFogColor")) || GetModuleHandleA("g2a.dll") || GetModuleHandleA("g2a_avx2.dll") ||
                    GetModuleHandleA("g1.dll") || GetModuleHandleA("g1_avx.dll") || GetModuleHandleA("g2a_avx.dll");
    if (gd) Log("GD3D11: every polygon is drawn by itself");
    return gd;
  }();
  return only;
}

bool DrawPicture(QuestieCore* core, const QuestieVertex* v, unsigned count) {
  // a renderer that is still busy with a load refuses it: try again for a while
  static int failed = 0;
  if (failed > 200 || !zrenderer || !count) return false;
  if (!g_atlas || g_scale != questie_scale(core)) {
    if (g_atlas) g_atlas->Release();
    g_scale = questie_scale(core);
    g_atlas = MakeAtlas(core);
    if (!g_atlas) {
      failed++;
      return false;
    }
  }
  return DrawTriangles(g_atlas, v, count);
}

bool DrawTriangles(zCTexture* texture, const QuestieVertex* v, unsigned count) {
  IDirect3DDevice7* device = zCRnd_D3D::xd3d_pd3dDevice7;
  if (!device) return false;

  const zTRnd_AlphaBlendFunc oldBlend = zrenderer->GetAlphaBlendFunc();
  const zTRnd_ZBufferCmp oldCompare = zrenderer->GetZBufferCompare();
  const int oldWrite = zrenderer->GetZBufferWriteEnabled();
  zrenderer->SetAlphaBlendFunc(zRND_ALPHA_FUNC_BLEND);
  zrenderer->SetZBufferCompare(zRND_ZBUFFER_CMP_ALWAYS);
  zrenderer->SetZBufferWriteEnabled(FALSE);

  // Every state is set in here, with the functions of the engine, so that it knows about them. Nothing is left from a polygon of
  // the engine: newer versions of GD3D11 draw those in a way of their own
  zCRnd_D3D* d3d = (zCRnd_D3D*)zrenderer;
  const struct {
    D3DRENDERSTATETYPE state;
    unsigned long value;
  } states[] = {
    { D3DRENDERSTATE_ALPHABLENDENABLE, TRUE },
    { D3DRENDERSTATE_SRCBLEND, D3DBLEND_SRCALPHA },
    { D3DRENDERSTATE_DESTBLEND, D3DBLEND_INVSRCALPHA },
    { D3DRENDERSTATE_ALPHATESTENABLE, FALSE },
    { D3DRENDERSTATE_ZENABLE, TRUE },
    { D3DRENDERSTATE_ZWRITEENABLE, FALSE },
    { D3DRENDERSTATE_ZFUNC, D3DCMP_ALWAYS },
    { D3DRENDERSTATE_CULLMODE, D3DCULL_NONE },
    { D3DRENDERSTATE_FOGENABLE, FALSE },
    { D3DRENDERSTATE_SPECULARENABLE, FALSE },
    { D3DRENDERSTATE_LIGHTING, FALSE },
  };
  constexpr int kStates = sizeof(states) / sizeof(states[0]);
  unsigned long before[kStates];
  for (int i = 0; i < kStates; i++) {
    before[i] = d3d->xd3d_actRenderState[states[i].state];
    d3d->XD3D_SetRenderState(states[i].state, states[i].value);
  }
  const struct {
    D3DTEXTURESTAGESTATETYPE state;
    unsigned long value;
  } stages[] = {
    { D3DTSS_COLOROP, D3DTOP_MODULATE },
    { D3DTSS_COLORARG1, D3DTA_TEXTURE },
    { D3DTSS_COLORARG2, D3DTA_DIFFUSE },
    { D3DTSS_ALPHAOP, D3DTOP_MODULATE },
    { D3DTSS_ALPHAARG1, D3DTA_TEXTURE },
    { D3DTSS_ALPHAARG2, D3DTA_DIFFUSE },
    { D3DTSS_ADDRESSU, D3DTADDRESS_CLAMP },
    { D3DTSS_ADDRESSV, D3DTADDRESS_CLAMP },
    { D3DTSS_MINFILTER, D3DTFN_LINEAR },
    { D3DTSS_MAGFILTER, D3DTFG_LINEAR },
    { D3DTSS_TEXCOORDINDEX, 0 },
    { D3DTSS_TEXTURETRANSFORMFLAGS, D3DTTFF_DISABLE },
  };
  constexpr int kStages = sizeof(stages) / sizeof(stages[0]);
  unsigned long stageBefore[kStages], secondBefore[2] = {};
  for (int i = 0; i < kStages; i++) {
    // GD3D11 does not answer: then what the engine normally has
    stageBefore[i] = stages[i].state == D3DTSS_ADDRESSU || stages[i].state == D3DTSS_ADDRESSV ? D3DTADDRESS_WRAP : stages[i].value;
    device->GetTextureStageState(0, stages[i].state, &stageBefore[i]);
    device->SetTextureStageState(0, stages[i].state, stages[i].value);
  }
  device->GetTextureStageState(1, D3DTSS_COLOROP, &secondBefore[0]);
  device->GetTextureStageState(1, D3DTSS_ALPHAOP, &secondBefore[1]);
  device->SetTextureStageState(1, D3DTSS_COLOROP, D3DTOP_DISABLE);
  device->SetTextureStageState(1, D3DTSS_ALPHAOP, D3DTOP_DISABLE);
  d3d->SetTexture(0, texture);
  constexpr unsigned kMost = 3 * 2000;
  for (unsigned at = 0; at < count; at += kMost) {
    if (OnlyFans()) {
      for (unsigned i = at; i + 6 <= count && i < at + kMost; i += 6) {
        QuestieVertex p[4] = { v[i], v[i + 2], v[i + 1], v[i + 4] };
        device->DrawPrimitive(D3DPT_TRIANGLEFAN, D3DFVF_TLVERTEX, p, 4, 0);
      }
      continue;
    }
    device->DrawPrimitive(D3DPT_TRIANGLELIST, D3DFVF_TLVERTEX, (void*)(v + at), (std::min)(kMost, count - at), 0);
  }
  d3d->SetTexture(0, nullptr);
  for (int i = 0; i < kStages; i++) device->SetTextureStageState(0, stages[i].state, stageBefore[i]);
  device->SetTextureStageState(1, D3DTSS_COLOROP, secondBefore[0] ? secondBefore[0] : D3DTOP_DISABLE);
  device->SetTextureStageState(1, D3DTSS_ALPHAOP, secondBefore[1] ? secondBefore[1] : D3DTOP_DISABLE);
  for (int i = 0; i < kStates; i++) d3d->XD3D_SetRenderState(states[i].state, before[i]);

  zrenderer->SetAlphaBlendFunc(oldBlend);
  zrenderer->SetZBufferCompare(oldCompare);
  zrenderer->SetZBufferWriteEnabled(oldWrite);
  return true;
}

// top to bottom, 4 bytes for each pixel
static bool WriteBmp(const char* path, int w, int h, const void* bits) {
  BITMAPFILEHEADER file{};
  BITMAPINFOHEADER head{};
  file.bfType = 0x4D42;
  file.bfOffBits = sizeof(file) + sizeof(head);
  file.bfSize = file.bfOffBits + (DWORD)w * h * 4;
  head.biSize = sizeof(head);
  head.biWidth = w;
  head.biHeight = -h;
  head.biPlanes = 1;
  head.biBitCount = 32;
  FILE* f = fopen(path, "wb");
  if (!f) return false;
  fwrite(&file, sizeof(file), 1, f);
  fwrite(&head, sizeof(head), 1, f);
  fwrite(bits, 4, (size_t)w * h, f);
  fclose(f);
  return true;
}

// The way the game makes the small pictures of its saves
static bool SaveBuffer(const char* path) {
  zCTextureConvert* copy = zrenderer->CreateTextureConvert();
  if (!copy || !zrenderer->Vid_GetFrontBufferCopy(*copy)) return false;
  const zTRnd_TextureFormat format = zRND_TEX_FORMAT_BGRA_8888;
  copy->ConvertToNewFormat(format);
  const zCTextureInfo info = copy->GetTextureInfo();
  // 1 = to read
  copy->Lock(1);
  void* from = nullptr;
  int pitch = 0;
  std::vector<unsigned char> rows((size_t)info.sizeX * info.sizeY * 4);
  const bool got = copy->GetTextureBuffer(0, from, pitch) && from;
  for (int y = 0; got && y < info.sizeY; y++) memcpy(&rows[(size_t)y * info.sizeX * 4], (char*)from + (size_t)y * pitch, (size_t)info.sizeX * 4);
  copy->Unlock();
  delete copy;
  return got && WriteBmp(path, info.sizeX, info.sizeY, rows.data());
}

// A picture of the window of the game and of nothing else, for tests. The buffers of the engine are empty with some renderers
bool SavePicture(const char* path) {
  HWND window = nullptr;
  EnumWindows(
      [](HWND w, LPARAM to) -> BOOL {
        DWORD process = 0;
        GetWindowThreadProcessId(w, &process);
        if (process != GetCurrentProcessId() || !IsWindowVisible(w)) return TRUE;
        RECT r{};
        GetClientRect(w, &r);
        if (r.right >= 640 && !*(HWND*)to) *(HWND*)to = w;
        return TRUE;
      },
      (LPARAM)&window);
  RECT r{};
  if (!window || !GetClientRect(window, &r)) {
    Log("!!! no window");
    return false;
  }
  const int w = r.right, h = r.bottom;
  BITMAPINFO info{};
  info.bmiHeader.biSize = sizeof(info.bmiHeader);
  info.bmiHeader.biWidth = w;
  // from top to bottom
  info.bmiHeader.biHeight = -h;
  info.bmiHeader.biPlanes = 1;
  info.bmiHeader.biBitCount = 32;
  void* bits = nullptr;
  HDC dc = CreateCompatibleDC(nullptr);
  HBITMAP bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &bits, nullptr, 0);
  HGDIOBJ old = SelectObject(dc, bitmap);
  // 1 = without the frame, 2 = also what the graphics card has drawn
  const bool got = PrintWindow(window, dc, 3) != 0;
  GdiFlush();
  // Some renderers show nothing to Windows
  bool black = got;
  for (int i = 0; black && i < w * h; i += 97) black = !(((unsigned*)bits)[i] & 0xFFFFFF);
  const bool wrote = black ? SaveBuffer(path) : got && WriteBmp(path, w, h, bits);
  SelectObject(dc, old);
  DeleteObject(bitmap);
  DeleteDC(dc);
  Log("picture %d x %d, in front %d%s", w, h, GetForegroundWindow() == window, black ? ", from the buffer" : "");
  return wrote;
}

}  // namespace ENGINE
