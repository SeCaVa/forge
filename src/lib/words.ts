// «Las palabras del mundo»: what the person ticks and types, and the words that come out of it.
import type { Word, WordKind, Words, WordsView } from "./api";
import { t } from "../i18n";

/** What there is to call something else: one of the engine's words, the name inside the file, or any other word. */
export type WordTopic = WordKind | "title" | "others";

/** One of the words, as it is being typed. */
export interface TypedWord {
  one: string;
  many: string;
  her: string;
  /** `null`: going by how it ends. */
  feminine: boolean | null;
  article: boolean;
}

export interface WordAnswers {
  topics: Set<WordTopic>;
  words: Record<WordKind, TypedWord>;
  others: { from: string; to: string }[];
  title: string;
}

const NONE: TypedWord = { one: "", many: "", her: "", feminine: null, article: false };

export const topicsOf = (view: WordsView): WordTopic[] => [...view.known.map((k) => k.kind), "title", "others"];

export function answersOf(view: WordsView): WordAnswers {
  const said = view.words.words ?? {};
  const typed = (w?: Word): TypedWord => (w ? { one: w.one, many: w.many ?? "", her: w.her ?? "", feminine: w.feminine ?? null, article: !!w.article } : { ...NONE });
  const topics: WordTopic[] = view.known.map((k) => k.kind).filter((k) => said[k]);
  if (view.words.title) topics.push("title");
  if (view.words.others?.length) topics.push("others");
  return {
    topics: new Set(topics),
    words: Object.fromEntries(view.known.map((k) => [k.kind, typed(said[k.kind])])) as Record<WordKind, TypedWord>,
    others: view.words.others ?? [],
    title: view.words.title ?? "",
  };
}

/** What is kept of what has been typed: nothing of what is not ticked. */
export function wordsOf(a: WordAnswers, view: WordsView): Words {
  const words: Words["words"] = {};
  for (const { kind } of view.known) {
    const w = a.words[kind];
    if (!a.topics.has(kind) || !w.one.trim()) continue;
    const word: Word = { one: w.one.trim() };
    if (w.many.trim()) word.many = w.many.trim();
    if (kind === "trainer" && w.her.trim()) word.her = w.her.trim();
    if (w.feminine !== null) word.feminine = w.feminine;
    if (kind === "region" && w.article) word.article = true;
    words[kind] = word;
  }
  const out: Words = {};
  if (Object.keys(words).length > 0) out.words = words;
  const others = a.topics.has("others") ? a.others.filter((o) => o.from.trim() && o.to.trim()) : [];
  if (others.length > 0) out.others = others;
  if (a.topics.has("title") && a.title.trim()) out.title = a.title.trim();
  return out;
}

export type WordStep = "what" | WordTopic | "look";

export const wordSteps = (a: WordAnswers, view: WordsView): WordStep[] => ["what", ...topicsOf(view).filter((x) => a.topics.has(x)), "look"];

/** Letters that would be read as an order inside of a text of the game. */
const ORDERS = /[{}\\"~$]/;

/** What is wrong with what has been typed in a step: a key under `mundo.words.issue.*`. */
export function wordProblem(step: WordStep, a: WordAnswers, view: WordsView): "empty" | "letter" | "long" | "title" | null {
  if (step === "what" || step === "look") return null;
  if (step === "title") return /^[A-Z0-9 ]+$/.test(a.title.trim()) && a.title.trim().length <= view.most_title ? null : "title";
  const typed = step === "others" ? a.others.flatMap((o) => [o.from, o.to]) : [a.words[step].one, a.words[step].many, step === "trainer" ? a.words[step].her : ""];
  const needed = step === "others" ? typed : typed.slice(0, 1);
  if (needed.length === 0 || needed.some((s) => !s.trim())) return "empty";
  if (typed.some((s) => ORDERS.test(s))) return "letter";
  return typed.some((s) => [...s.trim()].length > view.most) ? "long" : null;
}

/** The name inside the file only has capital letters without accents and numbers: what is typed is put like that. */
export const asTitle = (typed: string): string =>
  typed
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toUpperCase()
    .replace(/[^A-Z0-9 ]/g, "");

/** Whether a word is said of «ella», going by how it ends. The core says the same (`sounds_feminine`). */
export function soundsFeminine(word: string): boolean {
  const first = word.trim().split(" ")[0].toLowerCase();
  return ["a", "as", "dad", "tad", "ción", "sión", "ez", "triz", "tud"].some((end) => first.endsWith(end));
}

/** Something is not called as in the original game. */
export const wordsChanged = ({ words }: WordsView): boolean => Object.values(words.words ?? {}).some(Boolean) || !!words.title || !!words.others?.length;

/** What the project calls the things of its world now, in a line. */
export function wordsLine(view: WordsView): string {
  const said = view.known.flatMap(({ kind, name }) => {
    const word = view.words.words?.[kind];
    return word ? [t("mundo.words.lineOne", { from: name, to: word.one })] : [];
  });
  if (view.words.title) said.push(t("mundo.words.lineTitle", { title: view.words.title }));
  if (view.words.others?.length) said.push(t(view.words.others.length === 1 ? "mundo.words.lineOther" : "mundo.words.lineOthers", { n: view.words.others.length }));
  if (said.length === 0) return t("journey.original");
  return said.length === 1 ? `${said[0]}.` : `${t("journey.coverAnd", { list: said.slice(0, -1).join(", "), last: said[said.length - 1] })}.`;
}
