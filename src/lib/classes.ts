/** What the engine puts before the name of one of the person's own kinds of trainer. */
const OWN = "TRAINER_CLASS_FORGE_";

/** Letters the name of one can have. */
export const CLASS_LETTERS = 12;

export const isOwnClass = (id: string) => id.startsWith(OWN);
