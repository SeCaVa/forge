import { readFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { has, setLanguage } from "../i18n";
import { advance, doing, downloaded, settled, shown, STAGES, stepName, steps, type Progress, type Stage, type Task, type Track } from "./progress";

const at = (stage: Stage, part: number | null = null, bytes: number | null = null, size: number | null = null): Progress => ({ stage, part, bytes, size });
/** A task that says one thing after another, one each second. */
const run = (task: Task, said: Progress[], every = 1000): Track => said.reduce<Track | null>((track, p, i) => advance(track, task, p, i * every), null)!;
/** A download at this many bytes a second, for this many seconds. */
const coming = (speed: number, seconds: number, size: number | null = 68_700_000) =>
  Array.from({ length: seconds + 1 }, (_, i) => at("fetch", size === null ? 0.1 : (speed * i) / size, speed * i, size));

afterEach(() => setLanguage("es"));

describe("cuánto lleva la barra", () => {
  it("las partes de cada tarea la llenan entera", () => {
    for (const [task, stages] of Object.entries(STAGES)) expect(stages.reduce((sum, [, share]) => sum + share, 0), task).toBe(100);
  });

  it("no dice un porcentaje hasta que algo se puede medir", () => {
    expect(shown(run("setup", [at("wsl")]))).toBeNull();
    expect(shown(run("setup", [at("wsl"), at("ask")]))).toBeNull();
    expect(shown(run("setup", [at("ask"), at("ask", 0)]))).toBe(0);
    // A game that was already made: nobody knows how much of it will be made again.
    expect(shown(run("game", [at("ready"), at("pieces"), at("join")]))).toBeNull();
  });

  it("junta las partes", () => {
    expect(shown(run("setup", [at("ask", 1), at("fetch", 0.5)]))).toBe(30);
    expect(shown(run("setup", [at("fetch", 1), at("install", 0.2)]))).toBe(64);
    expect(shown(run("game", [at("ready"), at("pieces", 0.5)]))).toBe(51);
  });

  it("nunca va hacia atrás", () => {
    const track = run("download", [at("fetch", 1), at("place", 0.9), at("place", 0.1)]);
    expect(shown(track)).toBe(99);
    // The base game comes a second time: it stays where it was, and shows that something is being done.
    const again = advance(track, "download", at("place", null, 5e6, 68.7e6), 9000);
    expect([shown(again), again.blind]).toEqual([99, true]);
  });

  it("no dice que está al 100 % antes de acabar", () => {
    expect(shown(run("setup", [at("install", 1)]))).toBe(99);
    expect(shown(run("game", [at("pieces", 1), at("join")]))).toBe(97);
  });

  it("al empezar otra vez no se acuerda de la anterior", () => {
    expect(shown(advance(null, "setup", at("ask"), 0))).toBeNull();
  });
});

describe("las partes de una tarea", () => {
  it("dicen cuál está hecha, cuál se hace y cuáles faltan", () => {
    expect(steps(run("setup", [at("ask"), at("fetch", 0.1)]))).toEqual([
      { stage: "ask", state: "done" },
      { stage: "fetch", state: "now" },
      { stage: "install", state: "next" },
    ]);
  });

  it("Ubuntu solo sale si ha hecho falta", () => {
    expect(steps(run("setup", [at("wsl")]))[0]).toEqual({ stage: "wsl", state: "now" });
    expect(steps(run("setup", [at("wsl"), at("ask"), at("fetch", 0)])).map((s) => s.state)).toEqual(["done", "done", "now", "next"]);
  });

  it("todas tienen su nombre y su frase en los dos idiomas", () => {
    for (const lang of ["es", "en"] as const) {
      setLanguage(lang);
      for (const [task, stages] of Object.entries(STAGES) as [Task, [Stage, number][]][]) {
        for (const [stage] of stages) {
          expect(stepName(task, stage), `${lang} ${task} ${stage}`).not.toMatch(/^progress\./);
          for (const part of [null, 0.5]) expect(doing(run(task, [at(stage, part)])), `${lang} ${task} ${stage}`).not.toMatch(/^progress\./);
        }
      }
    }
  });

  it("al compilar otra vez dice que solo es lo que ha cambiado", () => {
    expect(doing(run("game", [at("ready"), at("pieces")]))).toBe("Haciendo otra vez lo que ha cambiado…");
    expect(doing(run("game", [at("ready"), at("pieces", 0.1)]))).toMatch(/dibujos, música, mapas/);
    expect(doing(run("export", [at("join")]))).toMatch(/versión final/);
  });

  it("no se le dice a nadie nada de dentro", () => {
    const words = readFileSync(join(__dirname, "../locales/es.json"), "utf8").match(/ {2}"progress": \{[\s\S]*?\n {2}\},/)![0];
    expect(has("progress.start") && words.length).toBeGreaterThan(1000);
    expect(words).not.toMatch(/\b(git|clonar|clon|apt|paquetes?|objetos|repositorio|compilador|make|wsl)\b(?!":)/i);
  });
});

describe("lo que se descarga", () => {
  const said = (track: Track, later = 0) => downloaded(track, track.said + later);

  it("no dice lo que falta en los primeros segundos", () => {
    expect(said(run("download", coming(1e6, 5)))).toBe("5 de 69 MB");
    expect(said(run("download", coming(1e6, 9)))).toBe("9 de 69 MB · 1 MB por segundo · queda un minuto de descarga, más o menos");
  });

  it("lo dice en minutos enteros", () => {
    expect(said(run("setup", coming(3.4e6, 10, 854e6)))).toBe("34 de 854 MB · 3,4 MB por segundo · quedan unos 4 minutos de descarga");
    expect(said(run("setup", coming(20e6, 10, 854e6)))).toMatch(/20 MB por segundo · queda menos de un minuto/);
    expect(said(run("setup", coming(0.1e6, 10, 854e6)))).toMatch(/más de una hora/);
    setLanguage("en");
    expect(said(run("setup", coming(3.4e6, 10, 854e6)))).toBe("34 of 854 MB · 3.4 MB per second · about 4 minutes of downloading left");
  });

  it("sin saber cuánto hay, dice lo que lleva y a cuánto va", () => {
    expect(said(run("download", coming(2e6, 12, null)))).toBe("24 MB descargados · 2 MB por segundo");
  });

  it("al ir a trompicones no da saltos", () => {
    // Half of the seconds nothing comes, and the others the double.
    let bytes = 0;
    const jumpy = Array.from({ length: 60 }, (_, i) => at("fetch", 0.1, (bytes += i % 2 ? 0 : 4e6), 854e6));
    const [speeds, minutes] = [new Set<string>(), new Set<number | null>()];
    jumpy.reduce<Track | null>((track, p, i) => {
      const next = advance(track, "setup", p, i * 1000);
      if (i > 10) speeds.add(((next.speed ?? 0) / 1e6).toFixed(0)), minutes.add(next.minutes);
      return next;
    }, null);
    expect([...speeds]).toEqual(["2"]);
    expect(minutes.size).toBeLessThanOrEqual(2);
  });

  it("si deja de llegar no sigue diciendo lo de antes", () => {
    const track = run("download", coming(1e6, 20));
    expect(downloaded(track, track.grew + 7_000)).toBe("20 de 69 MB");
    expect(downloaded(track, track.grew + 20_000)).toMatch(/no llega nada de internet/);
    // It has all come: what is missing is not the internet.
    const all = advance(track, "download", at("fetch", 1, 68.7e6, 68.7e6), 21_000);
    expect(downloaded(all, 60_000)).toBe("69 de 69 MB");
  });

  it("lo que ya no se descarga no dice cuánto", () => {
    expect(downloaded(run("download", [at("fetch", 1, 68e6, 68e6), at("place", 0.5)]), 2000)).toBe("");
  });

  it("los minutos solo cambian cuando está claro", () => {
    const told: number[] = [];
    let now: number | null = null;
    for (const seconds of [130, 100, 140, 95, 150, 80, 70, 74, 62, 50, 40, 30, 10]) told.push((now = settled(now, seconds)));
    expect(told).toEqual([2, 2, 2, 2, 2, 2, 1, 1, 1, 1, 1, 0, 0]);
    expect(settled(null, 20)).toBe(0);
    expect(settled(0, 90)).toBe(2);
  });
});
