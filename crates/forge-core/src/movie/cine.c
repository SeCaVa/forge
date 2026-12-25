// Generado por SeCaVa Forge. No lo edites a mano: se rehace en cada compilación.
// Las películas: la intro propia y las que pone una escena. Todo viene ya pintado de Forge, hasta las letras; aquí
// solo se copia a la memoria de vídeo y se mueve.
#include "global.h"
#include "main.h"
#include "credits.h"
#include "credits_frlg.h"
#include "gpu_regs.h"
#include "m4a.h"
#include "malloc.h"
#include "overworld.h"
#include "palette.h"
#include "scanline_effect.h"
#include "script.h"
#include "sound.h"
#include "sprite.h"
#include "task.h"
#include "title_screen.h"
#include "constants/rgb.h"
#include "constants/songs.h"
#include "forge.h"

// Cómo entra o sale una escena.
enum { CORTE, NEGRO, BLANCO, DESLIZA, PERSIANA };

// Una imagen: sus cuadros de 8×8 con 256 colores y qué cuadro va en cada sitio.
struct ForgeImagen
{
    const u32 *cuadros;
    const u32 *mapa;
    u32 bytes;
};

// Una postura durante unos fotogramas.
struct ForgePaso
{
    u8 postura;
    u8 espejo;
    u8 dura;
};

// Quien sale delante.
struct ForgeFigura
{
    const u32 *cuadros;
    const u32 *colores;
    const struct ForgePaso *quieta;
    const struct ForgePaso *anda;
    u16 bytes;
    u8 cuadrosPorPostura;
    u8 forma;
    u8 tamano;
    u8 ancho;
    u8 pasosQuieta;
    u8 pasosAnda;
    s16 x[2];
    s16 y;
    u16 cuando[2];
    u8 aparece;
};

struct ForgeEscena
{
    struct ForgeImagen imagenes[3];
    const u32 *colores;
    const u32 *letras;
    const u32 *texto;
    const struct ForgeFigura *figura;
    u16 bytesLetras;
    u16 cada;
    u16 entra;
    u16 esta;
    u16 sale;
    u8 cuantas;
    u8 comoEntra;
    u8 comoSale;
    u8 espera;
    u8 ancha;
    u8 tiembla;
    s8 de[2];
    s8 hasta[2];
    u8 flecha[2];
};

struct ForgePelicula
{
    const struct ForgeEscena *escenas;
    MainCallback despues;
    u16 musica;
    u8 cuantas;
    u8 seSalta;
    u8 saltaABlanco;
    u8 enElJuego;
    u8 calla;
};

struct ForgeCopia
{
    const u32 *de;
    void *a;
    u32 bytes;
};

// Dónde va cada cosa en la memoria de vídeo.
#define FORGE_LETRAS     ((void *)(BG_CHAR_ADDR(3) + 64 * TILE_SIZE_4BPP))
#define FORGE_TEXTO      ((void *)BG_SCREEN_ADDR(29))
#define FORGE_MAPA       ((void *)BG_SCREEN_ADDR(30))
#define FORGE_FLECHA     1023
#define FORGE_FIGURA(n)  (((n) & 1) * 480)
#define FORGE_NADIE      0xFF

// Lo que se va a ver en el próximo fotograma. Se calcula con calma y se pone todo junto en el descanso de la pantalla,
// sin pasar por SetGpuReg: así lo que se copia y lo que se mueve cambian a la vez.
static EWRAM_DATA struct ForgeCine
{
    const struct ForgePelicula *pelicula;
    struct ForgeCopia copias[9];
    u32 cuenta;
    u16 fuera;
    u8 escena;
    u8 imagen;
    u8 salto;
    u8 figura;
    u8 cuantasCopias;
    bool8 listo;
    bool8 acabada;
    bool8 persiana;
    bool8 alBlanco;
    u8 linea;
    u16 dispcnt;
    u16 bg1cnt;
    u16 bg0hofs;
    u16 bg1hofs;
    u16 bg1vofs;
    u16 bldcnt;
    u16 bldalpha;
    u16 bldy;
    u16 win0h;
} sCine = {0};

// Lo que tiembla una imagen, para el temblor más pequeño dos veces.
static const s8 sForgeTiembla[8][2] = {{2, 0}, {-2, 1}, {1, -2}, {-1, 2}, {2, -1}, {-1, -2}, {-2, 1}, {1, 0}};
static const u8 sForgeBota[4] = {0, 1, 2, 1};
// La flecha que pide un botón, y sus colores.
static const u32 sForgeFlecha[] = {0x22222222, 0x21111112, 0x21111112, 0x02111120, 0x02111120, 0x00211200, 0x00211200, 0x00022000};
static const u32 sForgeFlechaColores[] = {RGB(31, 31, 31) << 16, RGB(4, 4, 6)};

static void ForgeCopia(const u32 *de, void *a, u32 bytes)
{
    struct ForgeCopia *copia = &sCine.copias[sCine.cuantasCopias++];

    copia->de = de;
    copia->a = a;
    copia->bytes = bytes;
}

static void VBlankCB_ForgeCine(void)
{
    u32 i;

    if (!sCine.listo)
        return;
    DmaStop(0);
    REG_DISPCNT = sCine.dispcnt;
    REG_BG0CNT = BGCNT_PRIORITY(0) | BGCNT_CHARBASE(3) | BGCNT_SCREENBASE(29) | BGCNT_16COLOR | BGCNT_TXT256x256;
    REG_BG1CNT = sCine.bg1cnt;
    REG_BG0HOFS = sCine.bg0hofs;
    REG_BG0VOFS = 0;
    REG_BG1HOFS = sCine.bg1hofs;
    REG_BG1VOFS = sCine.bg1vofs;
    REG_WIN0H = sCine.win0h;
    REG_WIN0V = WIN_RANGE(0, DISPLAY_HEIGHT);
    REG_WININ = WININ_WIN0_ALL;
    REG_WINOUT = WINOUT_WIN01_CLR;
    REG_BLDCNT = sCine.bldcnt;
    REG_BLDALPHA = sCine.bldalpha;
    REG_BLDY = sCine.bldy;
    if (sCine.persiana)
    {
        // La primera línea se pone aquí, y cada una de las demás al acabar la de antes.
        REG_BLDY = gScanlineEffectRegBuffers[sCine.linea][0];
        DmaSet(0, &gScanlineEffectRegBuffers[sCine.linea][1], &REG_BLDY, SCANLINE_EFFECT_DMACNT_16BIT);
    }
    LoadOam();
    // Las imágenes van las últimas y de arriba abajo: si no diera tiempo, la pantalla aún no habría llegado.
    for (i = 0; i < sCine.cuantasCopias; i++)
        DmaCopy32(3, sCine.copias[i].de, sCine.copias[i].a, sCine.copias[i].bytes);
    sCine.cuantasCopias = 0;
    sCine.listo = FALSE;
}

static void ForgeTraeFigura(u32 escena)
{
    const struct ForgeFigura *figura = sCine.pelicula->escenas[escena].figura;

    if (figura == NULL || sCine.figura == escena)
        return;
    sCine.figura = escena;
    ForgeCopia(figura->colores, (void *)(OBJ_PLTT + (escena & 1) * PLTT_SIZE_4BPP), PLTT_SIZE_4BPP);
    ForgeCopia(figura->cuadros, (void *)(OBJ_VRAM0 + FORGE_FIGURA(escena) * TILE_SIZE_4BPP), figura->bytes);
}

// Trae a la memoria de vídeo lo que hace falta y todavía no está.
static void ForgeTrae(const struct ForgeEscena *escena)
{
    u32 imagen = escena->cuantas > 1 ? (sCine.cuenta / escena->cada) % escena->cuantas : 0;
    const struct ForgeImagen *esta = &escena->imagenes[imagen];

    if (sCine.cuenta == 0)
    {
        ForgeCopia(escena->colores, (void *)BG_PLTT, BG_PLTT_SIZE);
        ForgeTraeFigura(sCine.escena);
        if (escena->texto != NULL)
        {
            ForgeCopia(escena->texto, FORGE_TEXTO, 32 * 20 * 2);
            ForgeCopia(escena->letras, FORGE_LETRAS, escena->bytesLetras);
        }
    }
    else if (imagen == sCine.imagen)
    {
        // Quien sale en la escena siguiente se trae ahora, que hay tiempo.
        if (sCine.cuenta == 1 && sCine.escena + 1 < sCine.pelicula->cuantas)
            ForgeTraeFigura(sCine.escena + 1);
        return;
    }
    ForgeCopia(esta->mapa, FORGE_MAPA, escena->ancha ? 2 * BG_SCREEN_SIZE : BG_SCREEN_SIZE);
    if (sCine.cuenta == 0 || esta->cuadros != escena->imagenes[sCine.imagen].cuadros)
        ForgeCopia(esta->cuadros, (void *)BG_CHAR_ADDR(0), esta->bytes);
    sCine.imagen = imagen;
}

static const struct ForgePaso *ForgePasoDe(const struct ForgePaso *pasos, u32 cuantos, u32 cuenta)
{
    u32 i, todos = 0;

    for (i = 0; i < cuantos; i++)
        todos += pasos[i].dura;
    cuenta %= todos;
    for (i = 0; cuenta >= pasos[i].dura; i++)
        cuenta -= pasos[i].dura;
    return &pasos[i];
}

// Pone a quien sale delante. Devuelve cuánto se le ve, de 0 a 16.
static u32 ForgePonFigura(const struct ForgeFigura *figura, s32 lado, bool32 fundido)
{
    struct OamData *oam = &gMain.oamBuffer[1];
    const struct ForgePaso *paso;
    u32 cuenta = sCine.cuenta, de = figura->cuando[0], a = figura->cuando[1], seVe = 16;
    s32 x = figura->x[1];

    if (cuenta < de)
        x = figura->x[0];
    else if (cuenta < a)
        x = figura->x[0] + (figura->x[1] - figura->x[0]) * (s32)(cuenta - de) / (s32)(a - de);
    if (figura->aparece && cuenta < a)
        seVe = cuenta < de ? 0 : 16 * (cuenta - de) / (a - de);
    // Las dos cosas a la vez no pueden ser: en un fundido, o se le ve o no.
    if (fundido)
        seVe = seVe < 8 ? 0 : 16;
    x += lado;
    if (seVe == 0 || x <= -figura->ancho || x >= DISPLAY_WIDTH)
        return 16;
    if (figura->pasosAnda != 0 && cuenta >= de && cuenta < a)
        paso = ForgePasoDe(figura->anda, figura->pasosAnda, cuenta - de);
    else
        paso = ForgePasoDe(figura->quieta, figura->pasosQuieta, cuenta);
    *oam = gDummyOamData;
    oam->y = figura->y & 0xFF;
    oam->x = x & 0x1FF;
    oam->affineMode = ST_OAM_AFFINE_OFF;
    oam->objMode = seVe < 16 ? ST_OAM_OBJ_BLEND : ST_OAM_OBJ_NORMAL;
    oam->shape = figura->forma;
    oam->size = figura->tamano;
    oam->matrixNum = paso->espejo ? ST_OAM_HFLIP : 0;
    oam->tileNum = FORGE_FIGURA(sCine.escena) + paso->postura * figura->cuadrosPorPostura;
    oam->priority = 1;
    oam->paletteNum = sCine.escena & 1;
    return seVe;
}

static void ForgePonFlecha(const struct ForgeEscena *escena)
{
    struct OamData *oam = &gMain.oamBuffer[0];

    *oam = gDummyOamData;
    oam->y = escena->flecha[1] + sForgeBota[(sCine.cuenta / 8) % 4];
    oam->x = escena->flecha[0];
    oam->affineMode = ST_OAM_AFFINE_OFF;
    oam->shape = ST_OAM_SQUARE;
    oam->size = 0;
    oam->tileNum = FORGE_FLECHA;
    oam->priority = 0;
    oam->paletteNum = 15;
}

// Calcula el fotograma en el que va la escena.
static void ForgePinta(const struct ForgeEscena *escena)
{
    u32 total = escena->entra + escena->esta + escena->sale;
    u32 hecho = min(sCine.cuenta, total);
    u32 como = CORTE, a = 1, b = 1, i, nivel, abre = 16, seVe = 16;
    s32 x, y, lado = 0;

    if (sCine.cuenta < escena->entra)
    {
        como = escena->comoEntra;
        a = sCine.cuenta;
        b = escena->entra;
    }
    else if (sCine.fuera != 0)
    {
        como = escena->comoSale;
        a = escena->sale - sCine.fuera;
        b = escena->sale;
    }

    // La imagen.
    x = escena->de[0] + (escena->hasta[0] - escena->de[0]) * (s32)hecho / (s32)total;
    y = escena->de[1] + (escena->hasta[1] - escena->de[1]) * (s32)hecho / (s32)total;
    if (escena->tiembla != 0)
    {
        x = sForgeTiembla[(sCine.cuenta / 2) % 8][0] * escena->tiembla / 2;
        y = sForgeTiembla[(sCine.cuenta / 2) % 8][1] * escena->tiembla / 2;
    }

    // Cuánto se ve de todo.
    nivel = como == NEGRO || como == BLANCO ? 16 - 16 * a / b : 0;
    if (sCine.salto > nivel)
        nivel = sCine.salto;
    if (como == NEGRO || como == PERSIANA)
        sCine.alBlanco = FALSE;
    else if (como == BLANCO)
        sCine.alBlanco = TRUE;
    else
        sCine.alBlanco = sCine.salto != 0 && sCine.pelicula->saltaABlanco;
    sCine.win0h = WIN_RANGE(0, DISPLAY_WIDTH);
    if (como == DESLIZA)
    {
        lado = DISPLAY_WIDTH - DISPLAY_WIDTH * a / b;
        if (sCine.fuera != 0)
        {
            lado = -lado;
            sCine.win0h = WIN_RANGE(0, DISPLAY_WIDTH + lado);
        }
        else
        {
            sCine.win0h = WIN_RANGE(lado, DISPLAY_WIDTH);
        }
    }
    sCine.persiana = como == PERSIANA;
    if (sCine.persiana)
    {
        abre = 16 * a / b;
        sCine.linea ^= 1;
        for (i = 0; i < DISPLAY_HEIGHT + 1; i++)
            gScanlineEffectRegBuffers[sCine.linea][i] = i % 16 < abre ? nivel : 16;
    }

    gMain.oamBuffer[0] = gMain.oamBuffer[1] = gDummyOamData;
    if (escena->figura != NULL)
        seVe = ForgePonFigura(escena->figura, lado, nivel != 0 || sCine.persiana);
    if (escena->espera && sCine.cuenta >= escena->entra && sCine.fuera == 0 && sCine.salto == 0)
        ForgePonFlecha(escena);

    sCine.dispcnt = DISPCNT_MODE_0 | DISPCNT_OBJ_1D_MAP | DISPCNT_WIN0_ON;
    // En el primer paso de estas dos aún no se ve nada, y en el último ya no.
    if (a != 0 || (como != DESLIZA && como != PERSIANA))
        sCine.dispcnt |= DISPCNT_BG1_ON | DISPCNT_OBJ_ON | (escena->texto != NULL ? DISPCNT_BG0_ON : 0);
    sCine.bg1cnt = BGCNT_PRIORITY(2) | BGCNT_CHARBASE(0) | BGCNT_SCREENBASE(30) | BGCNT_256COLOR
                 | (escena->ancha ? BGCNT_TXT512x256 : BGCNT_TXT256x256);
    sCine.bg0hofs = -lado & 0x1FF;
    sCine.bg1hofs = (x - lado) & 0x1FF;
    sCine.bg1vofs = y & 0x1FF;
    sCine.bldy = nivel;
    sCine.bldalpha = BLDALPHA_BLEND(seVe, 16 - seVe);
    if (seVe < 16)
        sCine.bldcnt = BLDCNT_EFFECT_BLEND | BLDCNT_TGT2_BG1 | BLDCNT_TGT2_BD;
    else if (nivel != 0 || sCine.persiana)
        sCine.bldcnt = BLDCNT_TGT1_ALL | (sCine.alBlanco ? BLDCNT_EFFECT_LIGHTEN : BLDCNT_EFFECT_DARKEN);
    else
        sCine.bldcnt = 0;
}

static void ForgeSiguiente(void)
{
    sCine.cuenta = 0;
    sCine.fuera = 0;
    if (++sCine.escena == sCine.pelicula->cuantas)
        sCine.acabada = TRUE;
}

static void ForgeSeVa(const struct ForgeEscena *escena)
{
    if (escena->sale == 0)
    {
        ForgeSiguiente();
        return;
    }
    sCine.fuera = 1;
    // La música se va con la última escena.
    if (sCine.escena + 1 == sCine.pelicula->cuantas && sCine.pelicula->calla)
        FadeOutBGM(max(escena->sale / 16, 1));
}

static void ForgeBotones(const struct ForgeEscena *escena)
{
    u32 siguen = A_BUTTON | B_BUTTON | (sCine.pelicula->seSalta ? 0 : START_BUTTON);

    if (sCine.salto != 0)
        return;
    if (escena->espera && sCine.fuera == 0)
    {
        if (gMain.newKeys & siguen)
        {
            if (sCine.cuenta > escena->entra)
                ForgeSeVa(escena);
            return;
        }
    }
    if (sCine.pelicula->seSalta && gMain.newKeys != 0 && (!escena->espera || (gMain.newKeys & (START_BUTTON | SELECT_BUTTON))))
    {
        sCine.salto = 1;
        if (sCine.pelicula->calla)
            FadeOutBGM(1);
    }
}

static void ForgeAcaba(void)
{
    static const u8 registros[] = {
        REG_OFFSET_DISPCNT, REG_OFFSET_BG0CNT, REG_OFFSET_BG1CNT, REG_OFFSET_BG0HOFS, REG_OFFSET_BG0VOFS,
        REG_OFFSET_BG1HOFS, REG_OFFSET_BG1VOFS, REG_OFFSET_WIN0H, REG_OFFSET_WIN0V, REG_OFFSET_WININ,
        REG_OFFSET_WINOUT, REG_OFFSET_BLDCNT, REG_OFFSET_BLDALPHA, REG_OFFSET_BLDY,
    };
    u32 i;

    SetVBlankCallback(NULL);
    SetHBlankCallback(NULL);
    ScanlineEffect_Stop();
    for (i = 0; i < ARRAY_COUNT(registros); i++)
        SetGpuReg(registros[i], 0);
    ResetTasks();
    ResetSpriteData();
    FreeAllSpritePalettes();
    ResetPaletteFade();
}

static void CB2_ForgeCine(void)
{
    const struct ForgeEscena *escena;

    if (sCine.listo)
        return;
    if (!sCine.acabada)
        ForgeBotones(&sCine.pelicula->escenas[sCine.escena]);
    if (sCine.acabada)
    {
        // Lo que venga ahora se encuentra la pantalla vacía, del color en el que se fue la última escena.
        *(vu16 *)BG_PLTT = sCine.alBlanco ? RGB_WHITE : RGB_BLACK;
        ForgeAcaba();
        if (sCine.pelicula->calla)
        {
            m4aMPlayAllStop();
            // Si no, el juego cree que la canción del mapa sigue sonando y no la vuelve a poner.
            ResetMapMusic();
        }
        SetMainCallback2(sCine.pelicula->despues);
        return;
    }

    escena = &sCine.pelicula->escenas[sCine.escena];
    ForgeTrae(escena);
    ForgePinta(escena);
    sCine.listo = TRUE;

    if (sCine.salto != 0)
    {
        // Mientras se salta, la escena se queda quieta.
        if (++sCine.salto > 16)
            sCine.acabada = TRUE;
        return;
    }
    sCine.cuenta++;
    if (sCine.fuera != 0)
    {
        if (++sCine.fuera > escena->sale)
            ForgeSiguiente();
    }
    else if (!escena->espera && sCine.cuenta >= escena->entra + escena->esta)
    {
        ForgeSeVa(escena);
    }
}

static void CB2_ForgeEmpieza(void)
{
    const struct ForgePelicula *pelicula = sCine.pelicula;

    if (pelicula->enElJuego)
        CleanupOverworldWindowsAndTilemaps();
    ForgeAcaba();
    CpuFill32(0, &sCine, sizeof(sCine));
    sCine.pelicula = pelicula;
    sCine.figura = FORGE_NADIE;
    *(vu16 *)BG_PLTT = RGB_BLACK;
    CpuCopy32(sForgeFlecha, (void *)(OBJ_VRAM0 + FORGE_FLECHA * TILE_SIZE_4BPP), sizeof(sForgeFlecha));
    CpuCopy32(sForgeFlechaColores, (void *)(OBJ_PLTT + 15 * PLTT_SIZE_4BPP), sizeof(sForgeFlechaColores));
    if (pelicula->musica != MUS_NONE)
        PlayBGM(pelicula->musica);
    SetVBlankCallback(VBlankCB_ForgeCine);
    SetMainCallback2(CB2_ForgeCine);
}
