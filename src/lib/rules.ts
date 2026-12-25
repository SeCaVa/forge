// «Las reglas»: what the person ticks and answers in the wizard, and the rules that come out of it.
import type { RuleAsked, Rules, RulesView } from "./api";
import { t } from "../i18n";

/** What there is to choose from in the first question. What is not ticked is as in the original game. */
export const TOPICS = ["difficulty", "cap", "share", "hms", "machines", "poison", "shiny", "speed", "walk", "light", "follow"] as const;
export type Topic = (typeof TOPICS)[number];

const NEEDS: Record<Topic, RuleAsked[]> = {
  difficulty: ["wits", "items", "level", "no_bag"],
  cap: ["cap"],
  share: ["share"],
  hms: ["free_hms", "forget_hms"],
  machines: ["lasting_machines"],
  poison: ["poison"],
  shiny: ["shiny"],
  speed: ["speed"],
  walk: ["walk_indoors"],
  light: ["same_light"],
  follow: ["follow"],
};

/** The ones the engine of the project has. */
export const topicsOf = (view: Pick<RulesView, "available">): Topic[] => TOPICS.filter((x) => NEEDS[x].every((n) => view.available.includes(n)));

export const DIFFICULTIES = ["easy", "hard", "hardest", "own"] as const;
export type Difficulty = (typeof DIFFICULTIES)[number];
export type Wits = NonNullable<NonNullable<Rules["rivals"]>["wits"]>;

type Hard = Pick<Rules, "rivals" | "no_bag">;
const PRESETS: Record<Exclude<Difficulty, "own">, Hard> = {
  easy: { rivals: { wits: "simple", no_items: true, level: -15 } },
  hard: { rivals: { wits: "clever", level: 10 } },
  hardest: { rivals: { wits: "expert", level: 25 }, no_bag: true },
};

export type HmWay = "free" | "forget" | "both";

/** Everything the wizard asks, as it is being answered. */
export interface Answers {
  topics: Set<Topic>;
  difficulty: Difficulty;
  /** `null`: each one as the game says. */
  wits: Wits | null;
  no_items: boolean;
  level: number;
  no_bag: boolean;
  /** As they are typed: with no badge, with one… and with the eight of them. */
  levels: string[];
  little: boolean;
  share: NonNullable<Rules["share"]>;
  hms: HmWay;
  poison: NonNullable<Rules["poison"]>;
  shiny: number;
  speed: NonNullable<Rules["speed"]>;
}

const same = (a: Hard, b: Hard) => {
  const flat = (h: Hard) => JSON.stringify([h.rivals?.wits ?? null, !!h.rivals?.no_items, h.rivals?.level ?? 0, !!h.no_bag]);
  return flat(a) === flat(b);
};

/** A level with so much more, in a hundred, as the game works it out. */
export const raised = (level: number, more: number): number => Math.min(100, Math.max(1, Math.floor((level * (100 + more) + 50) / 100)));

/** The levels of the leaders of the project, that go up and down with everybody else's. */
export const leadersNow = (view: Pick<RulesView, "leaders">, more: number): string[] => view.leaders.map((n) => String(Math.max(2, raised(n, more))));

/** What the rules of the project answer to each question. */
export function answersOf({ rules, leaders, shinies }: Pick<RulesView, "rules" | "leaders" | "shinies">): Answers {
  const hard: Hard = { rivals: rules.rivals, no_bag: rules.no_bag };
  const plain = same(hard, {});
  const preset = (["easy", "hard", "hardest"] as const).find((d) => same(PRESETS[d], hard));
  const topics = new Set<Topic>();
  if (!plain) topics.add("difficulty");
  if (rules.cap) topics.add("cap");
  if (rules.share) topics.add("share");
  if (rules.free_hms || rules.forget_hms) topics.add("hms");
  if (rules.lasting_machines) topics.add("machines");
  if (rules.poison) topics.add("poison");
  if (rules.shiny) topics.add("shiny");
  if (rules.speed) topics.add("speed");
  if (rules.walk_indoors) topics.add("walk");
  if (rules.same_light) topics.add("light");
  if (rules.follow !== undefined) topics.add("follow");
  return {
    topics,
    difficulty: plain ? "hard" : (preset ?? "own"),
    wits: rules.rivals?.wits ?? null,
    no_items: !!rules.rivals?.no_items,
    level: rules.rivals?.level ?? 0,
    no_bag: !!rules.no_bag,
    levels: (rules.cap?.levels ?? leaders).map(String),
    little: !!rules.cap?.little,
    share: rules.share ?? "team",
    hms: rules.free_hms && rules.forget_hms ? "both" : rules.forget_hms ? "forget" : "free",
    poison: rules.poison ?? "up_to_one",
    shiny: rules.shiny ?? shinies[1] ?? shinies[0],
    speed: rules.speed ?? "fast",
  };
}

const hardOf = (a: Answers): Hard => (a.difficulty === "own" ? { rivals: { ...(a.wits ? { wits: a.wits } : {}), ...(a.no_items ? { no_items: true } : {}), ...(a.level ? { level: a.level } : {}) }, no_bag: a.no_bag } : PRESETS[a.difficulty]);

/** How much more level the rivals have with what has been answered so far, in a hundred. */
export const levelOf = (a: Answers): number => (a.topics.has("difficulty") ? (hardOf(a).rivals?.level ?? 0) : 0);

/** The rules that come out of the answers: only what is not as in the original game. */
export function rulesOf(a: Answers, view: Pick<RulesView, "follows">): Rules {
  const on = (x: Topic) => a.topics.has(x);
  const hard = on("difficulty") ? hardOf(a) : {};
  return {
    ...(Object.keys(hard.rivals ?? {}).length > 0 ? { rivals: hard.rivals } : {}),
    ...(hard.no_bag ? { no_bag: true } : {}),
    ...(on("cap") ? { cap: { levels: a.levels.map(Number), little: a.little } } : {}),
    ...(on("share") ? { share: a.share } : {}),
    ...(on("hms") && a.hms !== "forget" ? { free_hms: true } : {}),
    ...(on("hms") && a.hms !== "free" ? { forget_hms: true } : {}),
    ...(on("machines") ? { lasting_machines: true } : {}),
    ...(on("poison") ? { poison: a.poison } : {}),
    ...(on("shiny") ? { shiny: a.shiny } : {}),
    ...(on("speed") ? { speed: a.speed } : {}),
    ...(on("walk") ? { walk_indoors: true } : {}),
    ...(on("light") ? { same_light: true } : {}),
    ...(on("follow") ? { follow: !view.follows } : {}),
  };
}

export type RuleStep = "what" | "difficulty" | "wits" | "items" | "level" | "bag" | "cap" | "capHow" | "share" | "hms" | "poison" | "shiny" | "speed" | "summary";

/** The questions there are, by what is ticked. The ones that are a yes or a no have been answered by ticking them. */
export function ruleSteps(a: Pick<Answers, "topics" | "difficulty">): RuleStep[] {
  const more: Record<Topic, RuleStep[]> = {
    difficulty: a.difficulty === "own" ? ["difficulty", "wits", "items", "level", "bag"] : ["difficulty"],
    cap: ["cap", "capHow"],
    share: ["share"],
    hms: ["hms"],
    machines: [],
    poison: ["poison"],
    shiny: ["shiny"],
    speed: ["speed"],
    walk: [],
    light: [],
    follow: [],
  };
  return ["what", ...TOPICS.filter((x) => a.topics.has(x)).flatMap((x) => more[x]), "summary"];
}

/** What is wrong with the levels nobody goes past: a key under `datos.rules.issue.*`. */
export function levelsProblem(levels: string[]): "cap_level" | "cap_order" | null {
  if (levels.some((l) => !/^\d{1,3}$/.test(l.trim()) || Number(l) < 2 || Number(l) > 100)) return "cap_level";
  return levels.some((l, i) => i > 0 && Number(l) < Number(levels[i - 1])) ? "cap_order" : null;
}

/** What each rule that is not as in the original game does, in words. */
export function ruleWords(rules: Rules): [Topic, string][] {
  const out: [Topic, string][] = [];
  const say = (topic: Topic, ...words: (string | false | undefined)[]) => {
    const said = words.filter(Boolean);
    if (said.length > 0) out.push([topic, said.join(" ")]);
  };
  const level = rules.rivals?.level ?? 0;
  say(
    "difficulty",
    rules.rivals?.wits && t(`datos.rules.wits.${rules.rivals.wits}Sum`),
    rules.rivals?.no_items && t("datos.rules.items.noSum"),
    level !== 0 && `${t(level > 0 ? "datos.rules.level.more" : "datos.rules.level.less", { n: Math.abs(level) })}.`,
    rules.no_bag && t("datos.rules.bag.noSum"),
  );
  if (rules.cap) say("cap", t(rules.cap.little ? "datos.rules.cap.sumLittle" : "datos.rules.cap.sum", { first: rules.cap.levels[0], last: rules.cap.levels[8] }));
  if (rules.share) say("share", t(`datos.rules.share.${rules.share}Sum`));
  say("hms", rules.free_hms && t("datos.rules.hms.freeSum"), rules.forget_hms && t("datos.rules.hms.forgetSum"));
  if (rules.lasting_machines) say("machines", t("datos.rules.what.machinesSum"));
  if (rules.poison) say("poison", t(`datos.rules.poison.${rules.poison}Sum`));
  if (rules.shiny) say("shiny", t("datos.rules.shiny.sum", { n: rules.shiny }));
  if (rules.speed) say("speed", t(`datos.rules.speed.${rules.speed}Sum`));
  if (rules.walk_indoors) say("walk", t("datos.rules.what.walkSum"));
  if (rules.same_light) say("light", t("datos.rules.what.lightSum"));
  if (rules.follow !== undefined) say("follow", t(rules.follow ? "datos.rules.what.followOn" : "datos.rules.what.followOff"));
  return out;
}

/** What the project does now in «Las reglas», in a line. */
export function rulesLine(view: RulesView): string {
  const names = ruleWords(view.rules).map(([topic]) => t(`datos.rules.topic.${topic}`));
  if (names.length === 0) return t("journey.original");
  return t("datos.rules.line", { list: names.length === 1 ? names[0] : t("journey.coverAnd", { list: names.slice(0, -1).join(", "), last: names[names.length - 1] }) });
}
