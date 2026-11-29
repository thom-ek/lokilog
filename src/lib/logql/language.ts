import { autocompletion, type Completion, type CompletionContext, type CompletionResult } from "@codemirror/autocomplete";
import { HighlightStyle, StreamLanguage, syntaxHighlighting, type StringStream } from "@codemirror/language";
import { tags as t } from "@lezer/highlight";

const PARSERS = ["json", "logfmt", "pattern", "regexp", "unpack", "line_format", "label_format", "drop", "keep", "decolorize"];
const FUNCTIONS = [
  "rate", "count_over_time", "bytes_over_time", "bytes_rate", "sum_over_time", "avg_over_time", "max_over_time",
  "min_over_time", "quantile_over_time", "absent_over_time", "sum", "avg", "min", "max", "count", "topk", "bottomk", "sort", "sort_desc",
];
const KEYWORDS = ["by", "without", "unwrap", "offset", "bool", "on", "ignoring", "and", "or", "unless"];
const WORDS = new Set([...PARSERS, ...FUNCTIONS, ...KEYWORDS]);

interface State {
  inBraces: boolean;
}

export const logqlLanguage = StreamLanguage.define<State>({
  name: "logql",
  startState: () => ({ inBraces: false }),
  token(stream: StringStream, state: State) {
    if (stream.eatSpace()) return null;
    if (stream.match("#")) {
      stream.skipToEnd();
      return "comment";
    }
    if (stream.match(/^"(?:[^"\\]|\\.)*"?/) || stream.match(/^`[^`]*`?/)) return "string";
    if (stream.match("{")) {
      state.inBraces = true;
      return "brace";
    }
    if (stream.match("}")) {
      state.inBraces = false;
      return "brace";
    }
    if (stream.match(/^\[[0-9a-z]+\]/)) return "number";
    if (stream.match(/^(\|=|\|~|!=|!~|=~|>=|<=|==|[|=<>!])/)) return "operator";
    if (stream.match(/^-?[0-9][0-9a-zA-Z.]*/)) return "number";
    const word = stream.match(/^[A-Za-z_][A-Za-z0-9_.]*/) as RegExpMatchArray | null;
    if (word) {
      if (state.inBraces) return "labelName";
      return WORDS.has(word[0]) ? "keyword" : "propertyName";
    }
    stream.next();
    return null;
  },
  tokenTable: { labelName: t.labelName },
});

export const logqlHighlight = syntaxHighlighting(
  HighlightStyle.define([
    { tag: t.string, class: "tok-string" },
    { tag: t.keyword, class: "tok-keyword" },
    { tag: t.operator, class: "tok-operator" },
    { tag: t.number, class: "tok-number" },
    { tag: t.labelName, class: "tok-label" },
    { tag: t.propertyName, class: "tok-field" },
    { tag: t.brace, class: "tok-brace" },
    { tag: t.comment, class: "tok-comment" },
  ]),
);

export interface CompletionSources {
  labels(): Promise<string[]>;
  values(label: string): Promise<string[]>;
  /** Field names seen in current results (for `| field=...`). */
  fields(): string[];
}

/** Determines where the cursor is: inside `{...}` (label name or value) or in the pipeline. */
function logqlCompletion(sources: CompletionSources) {
  return async (ctx: CompletionContext): Promise<CompletionResult | null> => {
    const before = ctx.state.sliceDoc(0, ctx.pos);
    const open = before.lastIndexOf("{");
    const inBraces = open > before.lastIndexOf("}");

    if (inBraces) {
      const value = /([A-Za-z_][\w.]*)\s*(=~|!~|!=|=)\s*"([^"]*)$/.exec(before);
      if (value) {
        const values = await sources.values(value[1]);
        const isRegex = value[2].includes("~");
        return {
          from: ctx.pos - value[3].length,
          options: values.map((v) => ({
            label: v,
            type: "text",
            apply: isRegex ? v.replace(/[.*+?^${}()|[\]\\]/g, "\\\\$&") : v.replace(/["\\]/g, "\\$&"),
          })),
          validFor: /^[^"]*$/,
        };
      }
      const name = /(?:[{,]\s*)([A-Za-z_][\w.]*)?$/.exec(before);
      if (name) {
        const labels = await sources.labels();
        return {
          from: ctx.pos - (name[1]?.length ?? 0),
          options: labels.map((l) => ({ label: l, type: "property", apply: `${l}="` })),
          validFor: /^[\w.]*$/,
        };
      }
      return null;
    }

    const word = ctx.matchBefore(/[A-Za-z_][\w.]*/);
    const afterPipe = /\|\s*([A-Za-z_][\w.]*)?$/.test(before);
    if (!word && !afterPipe && !ctx.explicit) return null;
    const options: Completion[] = afterPipe
      ? [
          ...PARSERS.map((p) => ({ label: p, type: "keyword" })),
          ...sources.fields().map((f) => ({ label: f, type: "property", apply: `${f}="` })),
        ]
      : [...FUNCTIONS.map((f) => ({ label: f, type: "function" })), ...KEYWORDS.map((k) => ({ label: k, type: "keyword" }))];
    return { from: word?.from ?? ctx.pos, options, validFor: /^[\w.]*$/ };
  };
}

export function logqlAutocomplete(sources: CompletionSources) {
  return autocompletion({ override: [logqlCompletion(sources)], activateOnTyping: true });
}
