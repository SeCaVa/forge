// Runs a movie frame by frame and says what each one shows: the picture, its point at the corner, how far to a side all
// of it is, how dark or light, how open the blinds, whether there is anything, who is in front (first square, mirror,
// left edge and how solid) and the height of the arrow. The arguments: a frame and the button pressed in it.
static int Near(int value) { return value & 0x100 ? (value & 0x1FF) - 0x200 : value & 0x1FF; }

static void Frame(void)
{
    const struct OamData *oam = &gMain.oamBuffer[1], *arrow = &gMain.oamBuffer[0];
    int i, open = 0, shift = Near(-REG_BG0HOFS), seen = 16, fade = REG_BLDCNT & 0xC0;

    for (i = 0; i < 16; i++)
        open += !sCine.persiana || gScanlineEffectRegBuffers[sCine.linea][i] < 16;
    if (oam->objMode == ST_OAM_OBJ_BLEND)
        seen = REG_BLDALPHA & 0x1F;
    printf("[%d, %d, %d, %d, ", sCine.imagen, Near(REG_BG1HOFS + shift), Near(REG_BG1VOFS), shift);
    printf("%d, %d, %d, ", fade & 0x80 ? sCine.bldy : 0, fade == BLDCNT_EFFECT_LIGHTEN, open);
    printf("%d, ", (REG_DISPCNT & DISPCNT_BG1_ON) != 0);
    if (oam->affineMode == ST_OAM_AFFINE_ERASE)
        printf("null, ");
    else
        printf("[%d, %d, %d, %d], ", oam->tileNum % 480, oam->matrixNum != 0, Near(oam->x), seen);
    if (arrow->affineMode == ST_OAM_AFFINE_ERASE)
        printf("null]");
    else
        printf("%d]", arrow->y);
}

int main(int argc, char **argv)
{
    int n = 0, i, turns;

    gMain.callback2 = START;
    printf("{\"frames\": [\n");
    for (turns = 0; sEnd == NULL && turns < 20000; turns++)
    {
        gMain.newKeys = 0;
        for (i = 1; i + 1 < argc; i += 2)
            gMain.newKeys |= atoi(argv[i]) == n && gMain.vblankCallback != NULL ? atoi(argv[i + 1]) : 0;
        gMain.callback2();
        if (gMain.vblankCallback != NULL && sCine.listo)
        {
            gMain.vblankCallback();
            printf(n++ == 0 ? "" : ",\n");
            Frame();
        }
    }
    printf("\n],\n\"end\": \"%s\", \"black\": %d, \"song\": %d, \"fading\": %d}\n", sEnd, *(u16 *)PLTT == 0, sSong, sFading);
    return 0;
}
