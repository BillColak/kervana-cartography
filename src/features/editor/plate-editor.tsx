import { deserializeMd, serializeMd } from "@platejs/markdown";
import type { TElement } from "platejs";
import { createSlateEditor } from "platejs";
import { Plate, usePlateEditor } from "platejs/react";
import { useEffect, useRef, useState } from "react";

import { EditorKit } from "@/features/editor/kits/editor-kit";
import { Editor, EditorContainer } from "@/features/editor/nodes/editor";
import { useErrorStore } from "@/lib/error-store";
import { splitFrontmatter, tidyMarkdown } from "@/lib/notes";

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
  readOnly?: boolean;
}

export function PlateEditor(props: PlateEditorProps) {
  // If the text can't be read, an empty editor would save over it on the first keystroke.
  const [start] = useState(() => {
    const [frontmatter, body] = splitFrontmatter(props.initialMarkdown);
    try {
      return { frontmatter, value: markdownToValue(body) };
    } catch (err) {
      return { error: String(err) };
    }
  });
  if ("error" in start) {
    return (
      <div className="p-4 text-sm">
        <p className="text-red-600 dark:text-red-400">
          This note has markdown the editor can't open, so it is shown as plain text and can't be
          edited here.
        </p>
        <pre className="mt-3 whitespace-pre-wrap font-mono text-xs">{props.initialMarkdown}</pre>
      </div>
    );
  }
  return (
    <Inner {...props} frontmatter={start.frontmatter ?? ""} value={start.value ?? EMPTY_VALUE} />
  );
}

function Inner({
  frontmatter,
  value,
  placeholder = "Start writing notes...",
  onDirty,
  onSave,
  readOnly,
}: PlateEditorProps & { frontmatter: string; value: TElement[] }) {
  const editor = usePlateEditor({ plugins: EditorKit, value });
  const read = () => tidyMarkdown(serializeMd(editor));
  // The editor also reports changes it makes itself while opening. Those are not edits, and saving
  // them would rewrite notes that were only looked at.
  const [opened] = useState(read);
  const edited = useRef(false);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);

  const save = () => {
    if (!timer.current) return;
    clearTimeout(timer.current);
    timer.current = null;
    try {
      onSave?.(frontmatter + read());
    } catch (err) {
      useErrorStore.getState().pushError(String(err), "Note not saved");
    }
  };
  const latestSave = useRef(save);
  latestSave.current = save;

  // Don't lose the last half second of typing when the editor or the app closes.
  useEffect(() => {
    const flush = () => latestSave.current();
    window.addEventListener("pagehide", flush);
    return () => {
      window.removeEventListener("pagehide", flush);
      flush();
    };
  }, []);

  return (
    <Plate
      editor={editor}
      readOnly={readOnly}
      onValueChange={() => {
        if (!edited.current && read() === opened) return;
        edited.current = true;
        if (timer.current) clearTimeout(timer.current);
        else onDirty?.();
        timer.current = setTimeout(() => latestSave.current(), SAVE_DELAY);
      }}
    >
      <EditorContainer>
        <Editor placeholder={placeholder} />
      </EditorContainer>
    </Plate>
  );
}
