import { deserializeMd, serializeMd } from "@platejs/markdown";
import type { TElement } from "platejs";
import { createSlateEditor } from "platejs";
import { Plate, usePlateEditor } from "platejs/react";
import { type MutableRefObject, useEffect, useRef, useState } from "react";

import { EditorKit } from "@/features/editor/kits/editor-kit";
import { Editor, EditorContainer } from "@/features/editor/nodes/editor";
import { useErrorStore } from "@/lib/error-store";
import { sameContent, splitFrontmatter, tidyMarkdown } from "@/lib/notes";

const SAVE_DELAY = 500;
const EMPTY_VALUE: TElement[] = [{ type: "p", children: [{ text: "" }] }];

function markdownToValue(markdown: string): TElement[] {
  if (!markdown.trim()) return EMPTY_VALUE;
  const value = deserializeMd(createSlateEditor({ plugins: EditorKit }), markdown);
  return value.length > 0 ? (value as TElement[]) : EMPTY_VALUE;
}

interface PlateEditorProps {
  /** Text to start from. Give the component a new `key` to load different text. */
  initialMarkdown: string;
  placeholder?: string;
  /** Called on the first change after a save, so the page can show that saving is due. */
  onDirty?: () => void;
  /** Called shortly after typing stops, and when the editor closes with changes unsaved. */
  onSave?: (markdown: string) => void;
  /** Filled with a function that saves what was typed right now, for a page that can't wait. */
  flushRef?: MutableRefObject<() => void>;
  readOnly?: boolean;
}

/** What the editor would write back for a text. */
export function roundTrip(markdown: string): string {
  const editor = createSlateEditor({ plugins: EditorKit });
  return tidyMarkdown(serializeMd(editor, { value: markdownToValue(markdown) }));
}

export function PlateEditor(props: PlateEditorProps) {
  // Notes come from Obsidian and can hold things the rich editor drops, like footnotes. Those are
  // edited as plain text, because one keystroke in the rich editor would save the damaged version.
  const [start] = useState(() => {
    const [frontmatter, body] = splitFrontmatter(props.initialMarkdown);
    try {
      if (props.readOnly || sameContent(body, roundTrip(body)))
        return { frontmatter, value: markdownToValue(body) };
    } catch {
      // Markdown it can't read at all.
    }
    return null;
  });
  return start ? <Inner {...props} {...start} /> : <PlainEditor {...props} />;
}

/** Saves shortly after the last change, and at once when the editor or the app closes. */
function useDelayedSave(
  read: () => string,
  { onDirty, onSave, flushRef }: Pick<PlateEditorProps, "onDirty" | "onSave" | "flushRef">,
) {
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const save = () => {
    if (!timer.current) return;
    clearTimeout(timer.current);
    timer.current = null;
    try {
      onSave?.(read());
    } catch (err) {
      useErrorStore.getState().pushError(String(err), "Note not saved");
    }
  };
  const latestSave = useRef(save);
  latestSave.current = save;
  if (flushRef) flushRef.current = () => latestSave.current();

  useEffect(() => {
    const flush = () => latestSave.current();
    window.addEventListener("pagehide", flush);
    return () => {
      window.removeEventListener("pagehide", flush);
      flush();
    };
  }, []);

  return () => {
    if (timer.current) clearTimeout(timer.current);
    else onDirty?.();
    timer.current = setTimeout(() => latestSave.current(), SAVE_DELAY);
  };
}

function PlainEditor(props: PlateEditorProps) {
  const [text, setText] = useState(props.initialMarkdown);
  const latest = useRef(text);
  const changed = useDelayedSave(() => latest.current, props);
  return (
    <div className="p-4">
      <p className="mb-2 text-xs text-muted-foreground">
        Shown as plain text, because this note uses markdown the rich editor would change.
      </p>
      <textarea
        aria-label="Note as plain text"
        value={text}
        readOnly={props.readOnly}
        rows={Math.max(12, text.split("\n").length + 1)}
        onChange={(e) => {
          latest.current = e.target.value;
          setText(e.target.value);
          changed();
        }}
        className="w-full resize-y bg-transparent font-mono text-xs leading-relaxed focus-visible:outline-none"
      />
    </div>
  );
}

function Inner({
  frontmatter,
  value,
  placeholder = "Start writing notes...",
  readOnly,
  ...saving
}: PlateEditorProps & { frontmatter: string; value: TElement[] }) {
  const editor = usePlateEditor({ plugins: EditorKit, value });
  const read = () => tidyMarkdown(serializeMd(editor));
  // The editor also reports changes it makes itself while opening. Those are not edits, and saving
  // them would rewrite notes that were only looked at.
  const [opened] = useState(read);
  const edited = useRef(false);
  const changed = useDelayedSave(() => frontmatter + read(), saving);

  return (
    <Plate
      editor={editor}
      readOnly={readOnly}
      onValueChange={() => {
        if (!edited.current && read() === opened) return;
        edited.current = true;
        changed();
      }}
    >
      <EditorContainer>
        <Editor placeholder={placeholder} />
      </EditorContainer>
    </Plate>
  );
}
