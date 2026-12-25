// What the code of the movies needs of an engine, as small as it can be, to run it on any computer: its tests say
// what the screen would show in each frame. The numbers are the ones of the console.
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef uint8_t u8;
typedef uint16_t u16;
typedef uint32_t u32;
typedef int8_t s8;
typedef int16_t s16;
typedef int32_t s32;
typedef u8 bool8;
typedef u32 bool32;
typedef volatile u16 vu16;
typedef void (*MainCallback)(void);

#define TRUE 1
#define FALSE 0
#define EWRAM_DATA
#define ARRAY_COUNT(array) (sizeof(array) / sizeof((array)[0]))
#define min(a, b) ((a) < (b) ? (a) : (b))
#define max(a, b) ((a) >= (b) ? (a) : (b))
#define DISPLAY_WIDTH 240
#define DISPLAY_HEIGHT 160
#define TILE_SIZE_4BPP 32
#define PLTT_SIZE_4BPP 32
#define BG_PLTT_SIZE 0x200
#define BG_SCREEN_SIZE 0x800
#define RGB(r, g, b) ((r) | ((g) << 5) | ((b) << 10))
#define RGB_BLACK RGB(0, 0, 0)
#define RGB_WHITE RGB(31, 31, 31)

static u32 sMemory[0x18000 / 4], sColours[0x400 / 4];
#define VRAM ((u8 *)sMemory)
#define PLTT ((u8 *)sColours)
#define BG_PLTT PLTT
#define OBJ_PLTT (PLTT + BG_PLTT_SIZE)
#define OBJ_VRAM0 (VRAM + 0x10000)
#define BG_CHAR_ADDR(n) (VRAM + 0x4000 * (n))
#define BG_SCREEN_ADDR(n) (VRAM + 0x800 * (n))

static u16 REG_DISPCNT, REG_BG0CNT, REG_BG1CNT, REG_BG0HOFS, REG_BG0VOFS, REG_BG1HOFS, REG_BG1VOFS;
static u16 REG_WIN0H, REG_WIN0V, REG_WININ, REG_WINOUT, REG_BLDCNT, REG_BLDALPHA, REG_BLDY;
enum {
    REG_OFFSET_DISPCNT, REG_OFFSET_BG0CNT, REG_OFFSET_BG1CNT, REG_OFFSET_BG0HOFS, REG_OFFSET_BG0VOFS,
    REG_OFFSET_BG1HOFS, REG_OFFSET_BG1VOFS, REG_OFFSET_WIN0H, REG_OFFSET_WIN0V, REG_OFFSET_WININ,
    REG_OFFSET_WINOUT, REG_OFFSET_BLDCNT, REG_OFFSET_BLDALPHA, REG_OFFSET_BLDY,
};
#define DISPCNT_MODE_0 0
#define DISPCNT_OBJ_1D_MAP 0x40
#define DISPCNT_BG0_ON 0x100
#define DISPCNT_BG1_ON 0x200
#define DISPCNT_OBJ_ON 0x1000
#define DISPCNT_WIN0_ON 0x2000
#define BGCNT_PRIORITY(n) (n)
#define BGCNT_CHARBASE(n) ((n) << 2)
#define BGCNT_SCREENBASE(n) ((n) << 8)
#define BGCNT_16COLOR 0
#define BGCNT_256COLOR 0x80
#define BGCNT_TXT256x256 0
#define BGCNT_TXT512x256 0x4000
#define WIN_RANGE(a, b) (((a) << 8) | (b))
#define WININ_WIN0_ALL 0x3F
#define WINOUT_WIN01_CLR 0x20
#define BLDCNT_TGT1_ALL 0x3F
#define BLDCNT_TGT2_BG1 0x200
#define BLDCNT_TGT2_BD 0x2000
#define BLDCNT_EFFECT_BLEND 0x40
#define BLDCNT_EFFECT_LIGHTEN 0x80
#define BLDCNT_EFFECT_DARKEN 0xC0
#define BLDALPHA_BLEND(a, b) (((b) << 8) | (a))

struct OamData
{
    u32 y:8, affineMode:2, objMode:2, mosaic:1, bpp:1, shape:2, x:9, matrixNum:5, size:2;
    u16 tileNum:10, priority:2, paletteNum:4;
    u16 affineParam;
};
enum { ST_OAM_AFFINE_OFF, ST_OAM_AFFINE_ERASE = 2 };
enum { ST_OAM_OBJ_NORMAL, ST_OAM_OBJ_BLEND };
#define ST_OAM_SQUARE 0
#define ST_OAM_HFLIP 8
static const struct OamData gDummyOamData = {.y = 160, .affineMode = ST_OAM_AFFINE_ERASE, .x = 304, .priority = 3};

static struct Main
{
    MainCallback callback2, vblankCallback;
    u16 newKeys;
    struct OamData oamBuffer[128];
} gMain;
struct ScriptContext { int unused; };
enum { A_BUTTON = 1, B_BUTTON = 2, SELECT_BUTTON = 4, START_BUTTON = 8 };

static u16 gScanlineEffectRegBuffers[2][0x3C0];
#define SCANLINE_EFFECT_DMACNT_16BIT 1
#define DmaStop(n) ((void)0)
#define DmaSet(n, from, to, how) ((void)(from), (void)(to))
#define DmaCopy32(n, from, to, bytes) memcpy(to, from, bytes)
#define CpuCopy32(from, to, bytes) memcpy(to, from, bytes)
#define CpuFill32(value, to, bytes) memset(to, value, bytes)

#define MUS_NONE 0xFFFF
#define MUS_TOY 7
#define MUS_MAP 9
#define HEAP_SIZE 4
static __attribute__((unused)) u8 gHeap[HEAP_SIZE];
static const char *sEnd;
static int sSong = MUS_MAP, sMapSong = MUS_MAP, sFading;

static void SetVBlankCallback(MainCallback f) { gMain.vblankCallback = f; }
static void SetHBlankCallback(MainCallback f) { (void)f; }
static void SetMainCallback2(MainCallback f) { gMain.callback2 = f; }
static void SetGpuReg(u8 reg, u16 value) { if (reg == REG_OFFSET_DISPCNT) REG_DISPCNT = value; }
static void ScanlineEffect_Stop(void) {}
static void ResetTasks(void) {}
static void ResetSpriteData(void) {}
static void FreeAllSpritePalettes(void) {}
static void ResetPaletteFade(void) {}
static void LoadOam(void) {}
static void CleanupOverworldWindowsAndTilemaps(void) {}
static void PlayBGM(u16 song) { sSong = song; }
static void FadeOutBGM(u8 speed) { sFading = speed; }
static void m4aMPlayAllStop(void) { sSong = 0; }
static __attribute__((unused)) void ResetMapMusic(void) { sMapSong = 0; }
#define ENDING(name) static __attribute__((unused)) void name(void) { sEnd = #name; }
ENDING(CB2_InitTitleScreen)
ENDING(DoSoftReset)
ENDING(CB2_ReturnToFieldContinueScript)
// The song of the map starts only if it is not the one that is believed to be sounding.
static __attribute__((unused)) void CB2_ReturnToFieldContinueScriptPlayMapMusic(void)
{
    if (sMapSong != MUS_MAP)
        sSong = sMapSong = MUS_MAP;
    sEnd = "CB2_ReturnToFieldContinueScriptPlayMapMusic";
}
ENDING(CB2_StartCreditsSequence)
static __attribute__((unused)) void InitHeap(void *start, u32 size) { (void)start; (void)size; }
