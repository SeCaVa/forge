// A block field that opens Forge's own editors (searchable lists, the
// dialogue editor) instead of Blockly's inline text box.
import * as Blockly from "blockly/core";

export type PickKind = "text" | "item" | "species" | "trainer" | "music" | "sound" | "map" | "tile" | "flag" | "var" | "npc" | "actor" | "goods" | "movie";

export interface PickRequest {
  kind: PickKind;
  value: string;
  /** NPC whose scene holds the block (for "self"). */
  block: Blockly.Block | null;
}

type Opener = (req: PickRequest) => Promise<string | null>;
type Namer = (kind: PickKind, value: string) => string;

let opener: Opener = async () => null;
let namer: Namer = (_k, v) => v;

/** Connects the fields to the React side (editors and display names). */
export function setPickHandlers(open: Opener, name: Namer) {
  opener = open;
  namer = name;
}

export class FieldPick extends Blockly.FieldTextInput {
  kind: PickKind;

  constructor(kind: PickKind, value = "") {
    super(value);
    this.kind = kind;
    this.maxDisplayLength = kind === "text" ? 36 : 28;
  }

  static fromJson(options: Blockly.FieldTextInputFromJsonConfig & { kind?: PickKind; value?: string }): FieldPick {
    return new FieldPick(options.kind ?? "text", options.value ?? "");
  }

  protected override getText_(): string {
    const v = String(this.getValue() ?? "");
    const shown = namer(this.kind, v);
    return shown.replace(/\s+/g, " ") || "…";
  }

  protected override showEditor_(): void {
    const block = this.getSourceBlock();
    void opener({ kind: this.kind, value: String(this.getValue() ?? ""), block }).then((v) => {
      if (v !== null) this.setValue(v);
    });
  }
}

Blockly.fieldRegistry.register("field_pick", FieldPick);
