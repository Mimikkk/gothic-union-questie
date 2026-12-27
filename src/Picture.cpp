// Everything is drawn with one texture and one call, straight with the device of the engine: hundreds of calls of the engine for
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
static zCTexture* MakeAtlas(QuestieCore* core) {
  const int size = (int)questie_atlas_size(core);
  zCTextureConvert* memory = zrenderer->CreateTextureConvert();
  zCTexture* texture = zrenderer->CreateTexture();
  if (!memory || !texture) return nullptr;
  zCTextureInfo info;
  info.texFormat = zRND_TEX_FORMAT_DXT3;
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
  if (fine) questie_atlas(core, (unsigned char*)to);
  memory->Unlock();
  // the engine must not look for a file with it, and it would wait for that file
  texture->cacheState = zRES_CACHED_IN;
  fine = fine && zCTextureExchange::CopyContents(memory, texture);
  delete memory;
  if (!fine) { static bool said = false; if (!said) Log("!!! the renderer does not take the picture with the letters"); said = true; return nullptr; }
  texture->hasAlpha = TRUE;
  Log("atlas %d x %d for scale %.2f", size, size, questie_scale(core));
  return texture;
}

bool DrawPicture(QuestieCore* core, const QuestieVertex* v, unsigned count) {
  // a renderer that is still busy with a load refuses it: try again for a while
  static int failed = 0;
  if (failed > 200 || !zrenderer || !count) return false;
  if (!g_atlas || g_scale != questie_scale(core)) {
    if (g_atlas) g_atlas->Release();
    g_scale = questie_scale(core);
    g_atlas = MakeAtlas(core);
    if (!g_atlas) { failed++; return false; }
  }
  IDirect3DDevice7* device = zCRnd_D3D::xd3d_pd3dDevice7;
  if (!device) return false;

  const zTRnd_AlphaBlendFunc oldBlend = zrenderer->GetAlphaBlendFunc();
  const zTRnd_ZBufferCmp oldCompare = zrenderer->GetZBufferCompare();
  const int oldWrite = zrenderer->GetZBufferWriteEnabled();
  zrenderer->SetAlphaBlendFunc(zRND_ALPHA_FUNC_BLEND);
  zrenderer->SetZBufferCompare(zRND_ZBUFFER_CMP_ALWAYS);
  zrenderer->SetZBufferWriteEnabled(FALSE);

  // One polygon that nobody sees: the engine sets the texture and every state for it, and the rest follows with the same ones
  zTRndSimpleVertex p[3];
  for (int i = 0; i < 3; i++) {
    p[i].pos[0] = i == 1 ? 1.0f : 0.0f;
    p[i].pos[1] = i == 2 ? 1.0f : 0.0f;
    p[i].z = 1;
    p[i].uv[0] = p[i].uv[1] = 0;
    p[i].color.r = p[i].color.g = p[i].color.b = 0;
    p[i].color.alpha = 0;
  }
  zrenderer->DrawPolySimple(g_atlas, p, 3);
  // between the pixels of the atlas, and nothing from its other side
  DWORD oldU = 0, oldV = 0;
  device->GetTextureStageState(0, D3DTSS_ADDRESSU, &oldU);
  device->GetTextureStageState(0, D3DTSS_ADDRESSV, &oldV);
  device->SetTextureStageState(0, D3DTSS_ADDRESSU, D3DTADDRESS_CLAMP);
  device->SetTextureStageState(0, D3DTSS_ADDRESSV, D3DTADDRESS_CLAMP);
  constexpr unsigned kMost = 3 * 2000;
  for (unsigned at = 0; at < count; at += kMost) {
    device->DrawPrimitive(D3DPT_TRIANGLELIST, D3DFVF_TLVERTEX, (void*)(v + at), (std::min)(kMost, count - at), 0);
  }
  device->SetTextureStageState(0, D3DTSS_ADDRESSU, oldU);
  device->SetTextureStageState(0, D3DTSS_ADDRESSV, oldV);

  zrenderer->SetAlphaBlendFunc(oldBlend);
  zrenderer->SetZBufferCompare(oldCompare);
  zrenderer->SetZBufferWriteEnabled(oldWrite);
  return true;
}

// A picture of the window of the game and of nothing else, for tests. The buffers of the engine are empty with some renderers
bool SavePicture(const char* path) {
  HWND window = nullptr;
  EnumWindows([](HWND w, LPARAM to) -> BOOL {
    DWORD process = 0;
    GetWindowThreadProcessId(w, &process);
    if (process != GetCurrentProcessId() || !IsWindowVisible(w)) return TRUE;
    RECT r{};
    GetClientRect(w, &r);
    if (r.right >= 640 && !*(HWND*)to) *(HWND*)to = w;
    return TRUE;
  }, (LPARAM)&window);
  RECT r{};
  if (!window || !GetClientRect(window, &r)) { Log("!!! no window"); return false; }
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
  BITMAPFILEHEADER file{};
  file.bfType = 0x4D42;
  file.bfOffBits = sizeof(file) + sizeof(info.bmiHeader);
  file.bfSize = file.bfOffBits + (DWORD)w * h * 4;
  if (FILE* f = got ? fopen(path, "wb") : nullptr) {
    fwrite(&file, sizeof(file), 1, f);
    fwrite(&info.bmiHeader, sizeof(info.bmiHeader), 1, f);
    fwrite(bits, 4, (size_t)w * h, f);
    fclose(f);
  }
  SelectObject(dc, old);
  DeleteObject(bitmap);
  DeleteDC(dc);
  Log("picture %d x %d, in front %d", w, h, GetForegroundWindow() == window);
  return got;
}

} // namespace ENGINE
