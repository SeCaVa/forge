/* Boot check for SeCaVa Forge: runs a GBA ROM with libmgba, without a window,
 * and prints one line per sample so Forge can tell whether the game boots.
 *
 * Usage: arranque ROM FRAMES EVERY [SCRIPT]
 *   EVERY  = print a sample every N frames (and on the last one)
 *   SCRIPT = key presses "from-to:KEYS,..." e.g. "600-606:START,900-906:A"
 *            KEYS: A B SELECT START RIGHT LEFT UP DOWN R L (join with +)
 * Output: "f=<frame> pc=<hex> hash=<hex> colors=<n>"
 * ARRANQUE_CAPTURA=file.ppm saves the last frame.
 *
 * Derived from gbarun, SeCaVa's headless test runner for the translation projects.
 * Build: gcc -O2 -DM_CORE_GBA arranque.c -lmgba -o arranque */
#include <mgba/core/core.h>
#include <mgba/core/log.h>
#include <mgba/internal/arm/arm.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static void nolog(struct mLogger* l, int c, enum mLogLevel lv, const char* f, va_list a) {
    (void) l; (void) c; (void) lv; (void) f; (void) a;
}

static int keys_from(const char* s) {
    const char* names[] = {"A", "B", "SELECT", "START", "RIGHT", "LEFT", "UP", "DOWN", "R", "L"};
    int k = 0;
    char buf[64];
    strncpy(buf, s, 63);
    buf[63] = 0;
    for (char* t = strtok(buf, "+"); t; t = strtok(NULL, "+"))
        for (int i = 0; i < 10; i++)
            if (!strcmp(t, names[i])) k |= 1 << i;
    return k;
}

int main(int argc, char** argv) {
    if (argc < 4) {
        fprintf(stderr, "usage: arranque ROM FRAMES EVERY [SCRIPT]\n");
        return 2;
    }
    static struct mLogger logger = {.log = nolog};
    mLogSetDefaultLogger(&logger);
    struct mCore* core = mCoreFind(argv[1]);
    if (!core || !core->init(core)) {
        fprintf(stderr, "core\n");
        return 3;
    }
    unsigned w, h;
    core->desiredVideoDimensions(core, &w, &h);
    color_t* buf = malloc(w * h * sizeof(color_t));
    core->setVideoBuffer(core, buf, w);
    mCoreInitConfig(core, NULL);
    if (!mCoreLoadFile(core, argv[1])) {
        fprintf(stderr, "load\n");
        return 4;
    }
    core->reset(core);

    int total = atoi(argv[2]), every = atoi(argv[3]);
    static int from[1024], to[1024], press[1024];
    int n = 0;
    if (argc > 4) {
        static char script[65536];
        strncpy(script, argv[4], sizeof script - 1);
        char* save;
        for (char* p = strtok_r(script, ",", &save); p && n < 1024; p = strtok_r(NULL, ",", &save)) {
            char k[64];
            if (sscanf(p, "%d-%d:%63s", &from[n], &to[n], k) == 3) press[n++] = keys_from(k);
        }
    }
    for (int f = 1; f <= total; f++) {
        int k = 0;
        for (int i = 0; i < n; i++)
            if (f >= from[i] && f <= to[i]) k |= press[i];
        core->setKeys(core, k);
        core->runFrame(core);
        if (f % every == 0 || f == total) {
            unsigned long long hash = 1469598103934665603ULL;
            /* Distinct colours, capped: enough to spot a blank screen. */
            color_t seen[8];
            int colors = 0;
            for (unsigned i = 0; i < w * h; i++) {
                hash = (hash ^ (unsigned long long) buf[i]) * 1099511628211ULL;
                int j = 0;
                while (j < colors && seen[j] != buf[i]) j++;
                if (j == colors && colors < 8) seen[colors++] = buf[i];
            }
            struct ARMCore* cpu = core->cpu;
            printf("f=%d pc=%08X hash=%016llX colors=%d\n", f, cpu->gprs[15], hash, colors);
            fflush(stdout);
        }
    }
    const char* shot = getenv("ARRANQUE_CAPTURA");
    if (shot) {
        FILE* o = fopen(shot, "wb");
        if (o) {
            fprintf(o, "P6\n%u %u\n255\n", w, h);
            for (unsigned i = 0; i < w * h; i++) {
                color_t c = buf[i];
                unsigned char px[3] = {c & 0xFF, (c >> 8) & 0xFF, (c >> 16) & 0xFF};
                fwrite(px, 1, 3, o);
            }
            fclose(o);
        }
    }
    core->deinit(core);
    free(buf);
    return 0;
}
