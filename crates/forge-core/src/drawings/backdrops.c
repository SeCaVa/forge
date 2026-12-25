static const struct ForgeFondo *Buscar(u32 environment)
{
    u32 mapa = gSaveBlock1Ptr->location.mapNum | (gSaveBlock1Ptr->location.mapGroup << 8);
    u32 i;

    // El del Frente Batalla y el de jugar por cable no son de ningún lugar.
    if (environment == BATTLE_ENVIRONMENT_FRONTIER)
        return NULL;
    for (i = 0; i < ARRAY_COUNT(sSitios); i++)
    {
        if ((sSitios[i].mapa == mapa || sSitios[i].mapa == EN_TODOS)
         && (sSitios[i].terreno == environment || sSitios[i].terreno == EN_TODOS))
            return &sFondos[sSitios[i].fondo];
    }
    return NULL;
}

// Pone el fondo del proyecto para ese terreno, o lo que se pide de él. FALSE si no hay: va el del juego.
bool32 ForgeFondo(u32 environment, u32 parts)
{
    const struct ForgeFondo *fondo = Buscar(environment);

    if (fondo == NULL)
        return FALSE;
    if (parts & FORGE_FONDO_CUADRITOS)
        DecompressDataWithHeaderVram(fondo->cuadritos, (void *)(BG_CHAR_ADDR(2)));
    if (parts & FORGE_FONDO_MAPA)
        DecompressDataWithHeaderVram(fondo->mapa, (void *)(BG_SCREEN_ADDR(26)));
    if (parts & FORGE_FONDO_COLORES)
        LoadPalette(fondo->colores, BG_PLTT_ID(2), 3 * PLTT_SIZE_4BPP);
    return TRUE;
}

// La hierba o el agua que se aparta al empezar tiene los colores del fondo del juego: con uno propio no sale nada.
bool32 ForgeFondoEntrada(u32 environment)
{
    if (Buscar(environment) == NULL)
        return FALSE;
    CpuFill32(0, (void *)(BG_CHAR_ADDR(1)), TILE_SIZE_4BPP);
    CpuFill32(0, (void *)(BG_SCREEN_ADDR(28)), BG_SCREEN_SIZE);
    return TRUE;
}
